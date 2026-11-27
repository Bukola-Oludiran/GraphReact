//! Creating a branch: what it holds, what it drops, and what it leaves
//! alone.
mod support;

use std::path::Path;
use std::sync::Arc;

use graphreact_kernel::{
    changeset_digest, read_model, ActivationCtx, Branch, BranchError, BranchPlan, Changeset,
    Components, Contract, HandlerError, Incoming, Kernel, KernelConfig, RecordingError, Structure,
};
use graphreact_persistence::{
    DurableEffectAdapter, EffectAdapterRegistry, Party, RunId, RunStatus, RuntimeRecordV1,
    StoreReader,
};
use serde_json::json;
use support::{
    counter, everything_in, insert_reviewer, registry, shipped, shop, shop_floor, Gate,
    GatedAdapter, OpenOnDrop, RecordingAdapter, PATIENCE,
};

fn open_gate() -> Gate {
    let gate = Gate::default();
    gate.open();
    gate
}

fn the_shop() -> Components {
    shop(open_gate(), open_gate())
}

fn parent_shop(root: &Path, tool: Arc<dyn DurableEffectAdapter>) -> Kernel {
    let components = the_shop();
    Kernel::create(
        &KernelConfig::new(root),
        components.clone(),
        registry(tool),
        shop_floor(&components),
    )
    .unwrap()
}

fn open_branch(root: &Path, parent: &Path, tool: Arc<dyn DurableEffectAdapter>) -> Kernel {
    Branch::open(
        &KernelConfig::new(root),
        parent,
        the_shop(),
        registry(tool),
        EffectAdapterRegistry::default(),
    )
    .unwrap()
}

fn records_of(root: &Path) -> Vec<RuntimeRecordV1> {
    StoreReader::open(root).unwrap().read_log().unwrap().records
}

#[test]
fn a_branch_holds_the_parents_records_up_to_the_chosen_run_and_then_its_origin() {
    let dir = tempfile::tempdir().unwrap();
    let (parent_root, branch_root) = (dir.path().join("parent"), dir.path().join("branch"));
    let parent = parent_shop(&parent_root, Arc::new(RecordingAdapter::default()));
    parent.send("ticker", "tick", json!({})).unwrap();
    parent.send("ticker", "tick", json!({})).unwrap();
    parent.send("builder", "brief", json!({"n": 1})).unwrap();
    assert!(parent.wait_idle(PATIENCE));
    let before_the_run = parent.log().unwrap().len();
    let chosen = parent.send("builder", "brief", json!({"n": 2})).unwrap();
    assert!(parent.wait_idle(PATIENCE));
    let later = parent.send("ticker", "tick", json!({})).unwrap();
    assert!(parent.wait_idle(PATIENCE));

    // The parent is still running. A branch only reads it.
    let plan = BranchPlan::new("no change", [chosen.clone()]);
    let origin = Branch::create(&parent_root, &branch_root, &plan).unwrap();
    assert_eq!(origin.position, before_the_run as u64);
    assert_eq!(origin.chosen, vec![chosen.clone()]);
    assert_eq!(origin.label, "no change");
    assert_eq!(origin.changeset, json!([]));
    assert_eq!(origin.changeset_digest, changeset_digest(&Changeset::new()));
    assert!(origin.settings.reuse && origin.settings.follow);
    assert!(origin.dropped_messages.is_empty());
    assert!(origin.dropped_effects.is_empty());

    // Its log is the parent's, record for record, up to just before the
    // chosen run began, and then the one record of its origin.
    let parent_records = parent.log().unwrap();
    let branch_records = records_of(&branch_root);
    assert_eq!(branch_records.len(), before_the_run + 1);
    assert_eq!(
        branch_records[..before_the_run],
        parent_records[..before_the_run]
    );
    assert_eq!(
        branch_records[before_the_run],
        RuntimeRecordV1::branch_started(origin.clone())
    );

    // It is a store of its own, which knows where it came from.
    let (of_parent, of_branch) = (
        StoreReader::open(&parent_root).unwrap(),
        StoreReader::open(&branch_root).unwrap(),
    );
    assert_eq!(origin.parent, *of_parent.deployment_id());
    assert_ne!(of_branch.deployment_id(), of_parent.deployment_id());
    assert_eq!(of_branch.deployment_digest(), of_parent.deployment_digest());

    // Node state is as it was at the branch point. The chosen run and
    // everything after it are not there.
    let model = read_model(&branch_root).unwrap();
    assert!(model.is_branch());
    assert_eq!(model.origin(), Some(&origin));
    assert_eq!(model.node_state("ticker")["ticks"], json!(2));
    assert_eq!(
        model.node_state("shipper")["shipped"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert_eq!(model.run_status(&chosen), None);
    assert_eq!(model.run_status(&later), None);
    assert!(!read_model(&parent_root).unwrap().is_branch());

    // A branch needs a place of its own, and runs the parent knows.
    assert!(matches!(
        Branch::create(&parent_root, &branch_root, &plan),
        Err(BranchError::AlreadyExists(_))
    ));
    assert!(matches!(
        Branch::create(
            &parent_root,
            dir.path().join("nowhere"),
            &BranchPlan::new("a run nobody ran", [RunId::new()])
        ),
        Err(BranchError::Recording(RecordingError::UnknownRun(_)))
    ));
    assert!(!dir.path().join("nowhere").exists());
}

/// A node whose handler waits at a gate, and counts what it handled.
fn waiting_room(gate: Gate) -> Components {
    shop(open_gate(), open_gate()).with(
        "Slow",
        Contract::new().accepts_external(["wait"]),
        move |ctx: &mut ActivationCtx<'_>, _: &Incoming| -> Result<(), HandlerError> {
            gate.pass();
            support::bump(ctx, "handled");
            Ok(())
        },
    )
}

fn waiting_floor(components: &Components) -> Structure {
    shop_floor(components).with_node(components.node("slow", "Slow").unwrap())
}

#[test]
fn work_in_progress_at_the_branch_point_is_dropped_by_the_origin_record_and_never_resumed() {
    let dir = tempfile::tempdir().unwrap();
    let (parent_root, branch_root) = (dir.path().join("parent"), dir.path().join("branch"));
    let at_the_tool = Arc::new(GatedAdapter::default());
    let in_the_handler = Gate::default();
    let components = waiting_room(in_the_handler.clone());
    let parent = Kernel::create(
        &KernelConfig::new(&parent_root),
        components.clone(),
        registry(at_the_tool.clone()),
        waiting_floor(&components),
    )
    .unwrap();
    let _release = OpenOnDrop(vec![at_the_tool.gate.clone(), in_the_handler.clone()]);

    // Unfinished work of three kinds: an effect at the tool, a message
    // whose handler is running, and a message waiting behind it.
    let building = parent.send("builder", "brief", json!({"n": 1})).unwrap();
    assert!(at_the_tool.gate.wait_entered(1));
    let handling = parent.send("slow", "wait", json!({})).unwrap();
    assert!(in_the_handler.wait_entered(1));
    let queued = parent.send("slow", "wait", json!({})).unwrap();
    // A tick that finishes, and then the run to replay, which also does.
    let earlier = parent.send("ticker", "tick", json!({})).unwrap();
    assert!(parent.wait_until(PATIENCE, |model| {
        model.run_status(&earlier) == Some(RunStatus::Succeeded)
    }));
    let chosen = parent.send("ticker", "tick", json!({})).unwrap();
    assert!(parent.wait_until(PATIENCE, |model| {
        model.run_status(&chosen) == Some(RunStatus::Succeeded)
    }));

    let origin = Branch::create(
        &parent_root,
        &branch_root,
        &BranchPlan::new("no change", [chosen.clone()]),
    )
    .unwrap();
    assert_eq!(origin.dropped_effects.len(), 1);
    assert_eq!(origin.dropped_messages.len(), 2);

    // On the branch those runs have ended, dropped, and nothing of them
    // is waiting. What their nodes had already written stays.
    let model = read_model(&branch_root).unwrap();
    for run in [&building, &handling, &queued] {
        assert_eq!(model.run_status(run), Some(RunStatus::Dropped));
    }
    assert!(model.pending_effects().is_empty());
    assert_eq!(model.nodes_with_mail().count(), 0);
    assert_eq!(model.dead_letters().len(), 2);
    assert!(model
        .dead_letters()
        .iter()
        .all(|letter| letter.reason == "left behind at the branch point"));
    assert_eq!(model.node_state("builder")["briefs"], json!(1));
    assert_eq!(model.node_state("ticker")["ticks"], json!(1));

    // A kernel on the branch replays the chosen run and takes up none of
    // the dropped work: the tool is not called, and the slow node, which
    // nothing holds up here, handles nothing.
    let tool = Arc::new(RecordingAdapter::default());
    let unheld = waiting_room(open_gate());
    let branch = Branch::open(
        &KernelConfig::new(&branch_root),
        &parent_root,
        unheld.clone(),
        registry(tool.clone()),
        EffectAdapterRegistry::default(),
    )
    .unwrap();
    let report = branch.replay().unwrap();
    assert_eq!(report.runs, vec![(chosen.clone(), RunStatus::Succeeded)]);
    assert!(branch.wait_idle(PATIENCE));
    assert_eq!(counter(&branch, "ticker", "ticks"), 2);
    assert_eq!(counter(&branch, "slow", "handled"), 0);
    assert_eq!(tool.call_count(), 0);
    branch.shutdown();

    // Nor does a kernel that opens the branch as it would any store.
    let recovered = Kernel::recover(
        &KernelConfig::new(&branch_root),
        unheld,
        registry(tool.clone()),
    )
    .unwrap();
    assert!(recovered.wait_idle(PATIENCE));
    assert_eq!(counter(&recovered, "slow", "handled"), 0);
    assert_eq!(tool.call_count(), 0);
    assert_eq!(recovered.run_status(&building), Some(RunStatus::Dropped));

    // In the parent that work was never dropped. It goes on.
    at_the_tool.gate.open();
    in_the_handler.open();
    assert!(parent.wait_idle(PATIENCE));
    assert_eq!(parent.run_status(&building), Some(RunStatus::Succeeded));
    assert_eq!(counter(&parent, "slow", "handled"), 2);
    assert_eq!(at_the_tool.call_count(), 1);
}

#[test]
fn a_branch_applies_its_changeset_through_the_door_before_the_first_message() {
    let dir = tempfile::tempdir().unwrap();
    let (parent_root, branch_root) = (dir.path().join("parent"), dir.path().join("branch"));
    let parent = parent_shop(&parent_root, Arc::new(RecordingAdapter::default()));
    let chosen = parent.send("builder", "brief", json!({"n": 1})).unwrap();
    assert!(parent.wait_idle(PATIENCE));
    assert_eq!(shipped(&parent)[0]["reviewed"], json!(false));

    let change = insert_reviewer(&the_shop());
    let origin = Branch::create(
        &parent_root,
        &branch_root,
        &BranchPlan::new("with a reviewer", [chosen.clone()]).with_changeset(change.clone()),
    )
    .unwrap();
    assert_eq!(origin.changeset_digest, changeset_digest(&change));
    assert_ne!(origin.changeset_digest, changeset_digest(&Changeset::new()));
    // Creating the branch applied nothing: it runs nothing.
    assert_eq!(read_model(&branch_root).unwrap().version(), 1);

    let tool = Arc::new(RecordingAdapter::default());
    let branch = open_branch(&branch_root, &parent_root, tool.clone());
    assert_eq!(branch.version(), 2);
    branch.replay().unwrap();
    assert_eq!(shipped(&branch)[0]["reviewed"], json!(true));

    // After the origin record comes the change, made by the host through
    // the door, and only then the outside message.
    let records = branch.log().unwrap();
    match &records[1] {
        RuntimeRecordV1::StructureChanged(change) => {
            assert_eq!(change.requested_by, Party::Host);
            assert_eq!(change.cause, None);
            assert_eq!(change.version, 2);
            assert!(change.reason.contains("with a reviewer"));
        }
        other => panic!("expected the change after the origin record, got {other:?}"),
    }
    assert!(matches!(
        &records[2],
        RuntimeRecordV1::RunStarted { message, .. } if message.run_id == chosen
    ));
    // The parent has no reviewer and never will from this.
    assert_eq!(parent.version(), 1);

    // Opening the branch again does not apply the change a second time,
    // or send the message a second time.
    branch.shutdown();
    let again = open_branch(&branch_root, &parent_root, tool);
    assert_eq!(again.version(), 2);
    again.replay().unwrap();
    assert_eq!(shipped(&again).len(), 1);
    assert_eq!(again.log().unwrap().len(), records.len());
}

#[test]
fn a_changeset_that_does_not_fit_makes_no_branch() {
    let dir = tempfile::tempdir().unwrap();
    let (parent_root, branch_root) = (dir.path().join("parent"), dir.path().join("branch"));
    let parent = parent_shop(&parent_root, Arc::new(RecordingAdapter::default()));
    let chosen = parent.send("ticker", "tick", json!({})).unwrap();
    assert!(parent.wait_idle(PATIENCE));

    let refused = Branch::create(
        &parent_root,
        &branch_root,
        &BranchPlan::new("remove what is not there", [chosen])
            .with_changeset(Changeset::new().remove_node("nobody")),
    );
    assert!(matches!(refused, Err(BranchError::Rejected(_))));
    // Nothing was left behind: no branch, and nothing half built.
    let left: Vec<_> = std::fs::read_dir(dir.path())
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect();
    assert_eq!(left, vec![std::ffi::OsString::from("parent")]);
}

#[test]
fn a_branch_is_only_opened_against_the_store_it_was_taken_from() {
    let dir = tempfile::tempdir().unwrap();
    let (parent_root, branch_root) = (dir.path().join("parent"), dir.path().join("branch"));
    let parent = parent_shop(&parent_root, Arc::new(RecordingAdapter::default()));
    parent.send("ticker", "tick", json!({})).unwrap();
    assert!(parent.wait_idle(PATIENCE));
    parent.shutdown();
    // A copy of the parent that then went its own way: the same store by
    // name, with different records from here on.
    let strayed_root = dir.path().join("strayed");
    support::copy_dir(&parent_root, &strayed_root);
    for root in [&parent_root, &strayed_root] {
        let kernel = Kernel::recover(
            &KernelConfig::new(root),
            the_shop(),
            registry(Arc::new(RecordingAdapter::default())),
        )
        .unwrap();
        kernel.send("ticker", "tick", json!({})).unwrap();
        assert!(kernel.wait_idle(PATIENCE));
    }
    let parent = Kernel::recover(
        &KernelConfig::new(&parent_root),
        the_shop(),
        registry(Arc::new(RecordingAdapter::default())),
    )
    .unwrap();
    let chosen = parent.send("ticker", "tick", json!({})).unwrap();
    assert!(parent.wait_idle(PATIENCE));
    Branch::create(
        &parent_root,
        &branch_root,
        &BranchPlan::new("no change", [chosen]),
    )
    .unwrap();
    assert_eq!(
        StoreReader::open(&strayed_root).unwrap().deployment_id(),
        StoreReader::open(&parent_root).unwrap().deployment_id()
    );
    let opened = Branch::open(
        &KernelConfig::new(&branch_root),
        &strayed_root,
        the_shop(),
        registry(Arc::new(RecordingAdapter::default())),
        EffectAdapterRegistry::default(),
    );
    match opened {
        Err(BranchError::ParentMismatch(why)) => {
            assert!(why.contains("not the ones the branch copied"), "{why}");
        }
        other => panic!(
            "expected the strayed copy to be refused, got {:?}",
            other.err()
        ),
    }

    // Another store with the same first structure is not the parent.
    let other_root = dir.path().join("other");
    let other = parent_shop(&other_root, Arc::new(RecordingAdapter::default()));
    other.send("ticker", "tick", json!({})).unwrap();
    assert!(other.wait_idle(PATIENCE));
    let opened = Branch::open(
        &KernelConfig::new(&branch_root),
        &other_root,
        the_shop(),
        registry(Arc::new(RecordingAdapter::default())),
        EffectAdapterRegistry::default(),
    );
    assert!(matches!(opened, Err(BranchError::ParentMismatch(_))));
    assert!(matches!(
        Branch::check_reproduction(&other_root, &branch_root),
        Err(BranchError::ParentMismatch(_))
    ));

    // And a store that is not a branch cannot be opened as one.
    let not_a_branch = Branch::open(
        &KernelConfig::new(&other_root),
        &parent_root,
        the_shop(),
        EffectAdapterRegistry::default(),
        EffectAdapterRegistry::default(),
    );
    assert!(not_a_branch.is_err());
}

#[test]
fn an_outside_message_for_a_node_the_change_removed_is_recorded_and_dead_lettered() {
    let dir = tempfile::tempdir().unwrap();
    let (parent_root, branch_root) = (dir.path().join("parent"), dir.path().join("branch"));
    let parent = parent_shop(&parent_root, Arc::new(RecordingAdapter::default()));
    let chosen = parent.send("ticker", "tick", json!({})).unwrap();
    assert!(parent.wait_idle(PATIENCE));

    Branch::create(
        &parent_root,
        &branch_root,
        &BranchPlan::new("without the ticker", [chosen.clone()])
            .with_changeset(Changeset::new().remove_node("ticker")),
    )
    .unwrap();
    let branch = open_branch(
        &branch_root,
        &parent_root,
        Arc::new(RecordingAdapter::default()),
    );
    let report = branch.replay().unwrap();
    assert_eq!(report.runs, vec![(chosen, RunStatus::Failed)]);
    assert!(!report.follow.reproduced());
    let letters = branch.dead_letters();
    assert_eq!(letters.len(), 1);
    assert!(letters[0].reason.contains("does not exist here"));
}

#[test]
fn the_parent_is_byte_for_byte_unchanged_however_it_was_left() {
    let dir = tempfile::tempdir().unwrap();
    let parent_root = dir.path().join("parent");
    let parent = parent_shop(&parent_root, Arc::new(RecordingAdapter::default()));
    let first = parent.send("builder", "brief", json!({"n": 1})).unwrap();
    let second = parent.send("ticker", "tick", json!({})).unwrap();
    assert!(parent.wait_idle(PATIENCE));
    parent.shutdown();

    // Leave it as a crash might: a record cut short at the end of the
    // log, and no lock file.
    let log_path = support::last_segment(&parent_root);
    let mut torn = std::fs::read(&log_path).unwrap();
    torn.extend_from_slice(b"GRXLOG01 and then the power went");
    std::fs::write(&log_path, &torn).unwrap();
    std::fs::remove_file(parent_root.join("writer.lock")).unwrap();
    let before = everything_in(&parent_root);

    for (name, plan) in [
        (
            "plain",
            BranchPlan::new("no change", [first.clone(), second.clone()]),
        ),
        (
            "reviewed",
            BranchPlan::new("with a reviewer", [first.clone()])
                .with_changeset(insert_reviewer(&the_shop())),
        ),
        ("later", BranchPlan::new("no change", [second.clone()])),
    ] {
        let root = dir.path().join(name);
        Branch::create(&parent_root, &root, &plan).unwrap();
        let branch = open_branch(&root, &parent_root, Arc::new(RecordingAdapter::default()));
        branch.replay().unwrap();
        Branch::check_reproduction(&parent_root, &root).unwrap();
        read_model(&parent_root).unwrap();
        branch.shutdown();
    }
    assert_eq!(everything_in(&parent_root), before);
}
