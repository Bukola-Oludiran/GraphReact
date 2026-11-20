//! A crash on a branch between the record that says a call's result will
//! be reused and the record that gives the result.
mod support;

use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;

use graphreact_kernel::{
    compare, read_model, ActivationCtx, Branch, BranchPlan, Components, Contract, EffectRequest,
    HandlerError, Incoming, Kernel, KernelConfig, Structure, Warning,
};
use graphreact_persistence::{
    DurableEffectAdapter, EffectAdapterRegistry, EffectId, EffectOutcome, EffectReport,
    EffectSource, ReplayInterruption, ReplayPolicy, ReportFuture, RunStatus, RuntimeRecordV1,
};
use serde_json::{json, Value};
use support::{copy_dir, Gate, OpenOnDrop, PATIENCE};

/// A press that must never be called twice for one sheet, and may change
/// the outside world. It can be made to wait at a gate before answering.
#[derive(Default)]
struct Press {
    calls: AtomicUsize,
    gate: Option<Gate>,
}

impl std::fmt::Debug for Press {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Press")
    }
}

impl DurableEffectAdapter for Press {
    fn replay_policy(&self) -> ReplayPolicy {
        ReplayPolicy::NonReplayable
    }

    fn execute<'a>(
        &'a self,
        _effect_id: &'a EffectId,
        _operation: &'a str,
        input: &'a Value,
    ) -> ReportFuture<'a> {
        Box::pin(async move {
            let serial = self.calls.fetch_add(1, Ordering::SeqCst) + 1;
            if let Some(gate) = &self.gate {
                tokio::task::block_in_place(|| gate.pass());
            }
            EffectReport::ok(json!({ "pressed": input["item"], "serial": serial }))
                .with_counter("ink", 7)
        })
    }
}

fn presses(press: Arc<Press>) -> EffectAdapterRegistry {
    let mut registry = EffectAdapterRegistry::default();
    registry.register("press", press);
    registry
}

/// A maker that has each order pressed and keeps the sheet, and a
/// bystander whose handler waits at a gate.
fn workshop(bystander: Gate) -> Components {
    Components::new()
        .with(
            "Maker",
            Contract::new()
                .accepts_external(["order"])
                .accepts(["made", "not_made"]),
            |ctx: &mut ActivationCtx<'_>, message: &Incoming| -> Result<(), HandlerError> {
                match message.message_type.as_str() {
                    "order" => {
                        ctx.effect(EffectRequest {
                            key: "sheet".into(),
                            adapter: "press".into(),
                            operation: "print".into(),
                            input: json!({ "item": message.payload["item"] }),
                            result_type: "made".into(),
                            error_type: "not_made".into(),
                        })?;
                    }
                    "made" => ctx.set_state("made", message.payload.clone()),
                    other => return Err(format!("maker cannot handle `{other}`").into()),
                }
                Ok(())
            },
        )
        .with(
            "Bystander",
            Contract::new().accepts_external(["wait"]),
            move |ctx: &mut ActivationCtx<'_>, _: &Incoming| -> Result<(), HandlerError> {
                bystander.pass();
                support::bump(ctx, "handled");
                Ok(())
            },
        )
}

fn floor(components: &Components) -> Structure {
    Structure::new()
        .with_node(components.node("maker", "Maker").unwrap())
        .with_node(components.node("bystander", "Bystander").unwrap())
}

fn open_gate() -> Gate {
    let gate = Gate::default();
    gate.open();
    gate
}

fn effect_records(root: &Path) -> (Vec<EffectSource>, Vec<(EffectSource, EffectOutcome)>) {
    let mut dispatched = Vec::new();
    let mut completed = Vec::new();
    let log = graphreact_persistence::StoreReader::open(root)
        .unwrap()
        .read_log()
        .unwrap();
    for record in log.records {
        match record {
            RuntimeRecordV1::EffectDispatched { source, .. } => dispatched.push(source),
            RuntimeRecordV1::EffectCompleted {
                source, outcome, ..
            } => completed.push((source, outcome)),
            _ => {}
        }
    }
    (dispatched, completed)
}

#[test]
fn a_crash_between_a_reused_dispatch_and_its_result_is_settled_again_without_a_call() {
    let dir = tempfile::tempdir().unwrap();
    let (parent_root, branch_root, crashed_root) = (
        dir.path().join("parent"),
        dir.path().join("branch"),
        dir.path().join("crashed"),
    );

    // The recording. While the maker's sheet is at the press, a bystander
    // handles a message of another run. So the log has, in this order:
    // the sheet dispatched, the bystander's activation, the sheet's
    // result.
    let at_the_press = Gate::default();
    let parent_press = Arc::new(Press {
        gate: Some(at_the_press.clone()),
        ..Press::default()
    });
    let components = workshop(open_gate());
    let parent = Kernel::create(
        &KernelConfig::new(&parent_root),
        components.clone(),
        presses(parent_press.clone()),
        floor(&components),
    )
    .unwrap();
    let _release = OpenOnDrop(vec![at_the_press.clone()]);
    let order = parent
        .send("maker", "order", json!({"item": "card"}))
        .unwrap();
    assert!(at_the_press.wait_entered(1));
    let aside = parent.send("bystander", "wait", json!({})).unwrap();
    assert!(parent.wait_until(PATIENCE, |model| {
        model.run_status(&aside) == Some(RunStatus::Succeeded)
    }));
    at_the_press.open();
    assert!(parent.wait_idle(PATIENCE));
    let sheet = parent.state("maker", "made").unwrap();
    let parent_steps = parent.run_steps(&order).unwrap().steps;
    parent.shutdown();
    assert_eq!(parent_press.calls.load(Ordering::SeqCst), 1);

    // The replay follows that order. Its bystander is held at a gate, so
    // it stops exactly where the test needs it: the sheet's dispatch is
    // on disk, marked reused, and its result must wait its turn behind
    // the bystander's activation, which cannot commit.
    let held = Gate::default();
    let first_press = Arc::new(Press::default());
    Branch::create(
        &parent_root,
        &branch_root,
        &BranchPlan::new("no change", [order.clone(), aside.clone()])
            .with_wait(Duration::from_secs(60)),
    )
    .unwrap();
    let branch = Arc::new(
        Branch::open(
            &KernelConfig::new(&branch_root),
            &parent_root,
            workshop(held.clone()),
            presses(first_press.clone()),
            EffectAdapterRegistry::default(),
        )
        .unwrap(),
    );
    let _release_held = OpenOnDrop(vec![held.clone()]);
    let replaying = {
        let branch = Arc::clone(&branch);
        std::thread::spawn(move || branch.replay().map(|_| ()))
    };
    assert!(held.wait_entered(1));

    // The crash: the store exactly as it is on disk at this moment.
    // Twice over, to open it afterwards in two ways.
    let crashed_too = dir.path().join("crashed-too");
    copy_dir(&branch_root, &crashed_root);
    copy_dir(&branch_root, &crashed_too);
    let crashed = read_model(&crashed_root).unwrap();
    let pending: Vec<_> = crashed.pending_effects().values().collect();
    assert_eq!(pending.len(), 1);
    assert!(pending[0].dispatched);
    assert_eq!(pending[0].source, Some(EffectSource::Reused));
    assert_eq!(pending[0].intent.replay_policy, ReplayPolicy::NonReplayable);
    assert_eq!(crashed.run_status(&order), Some(RunStatus::Waiting));
    let (dispatched, completed) = effect_records(&crashed_root);
    assert_eq!(dispatched, [EffectSource::Reused]);
    assert!(completed.is_empty());

    // Let the replay that did not crash finish, and put it away.
    held.open();
    replaying.join().unwrap().unwrap();
    assert_eq!(first_press.calls.load(Ordering::SeqCst), 0);
    drop(branch);

    // A new process opens the crashed store. The effect was dispatched
    // and has no result, and its adapter must never be called twice. But
    // that dispatch called nothing: it said the result would be reused.
    // So it is settled again, by reuse again, and not written off as
    // something that may or may not have happened.
    let second_press = Arc::new(Press::default());
    let recovered = Branch::open(
        &KernelConfig::new(&crashed_root),
        &parent_root,
        workshop(open_gate()),
        presses(second_press.clone()),
        EffectAdapterRegistry::default(),
    )
    .unwrap();
    let report = recovered.replay().unwrap();
    assert!(recovered.wait_idle(PATIENCE));
    assert_eq!(second_press.calls.load(Ordering::SeqCst), 0);
    assert_eq!(
        report.runs,
        vec![
            (order.clone(), RunStatus::Succeeded),
            (aside.clone(), RunStatus::Succeeded)
        ]
    );
    // The maker has the sheet the recording made, and no other.
    assert_eq!(recovered.state("maker", "made"), Some(sheet));
    recovered.shutdown();

    // Two dispatches, both reused, and one result, reused. The second
    // dispatch is a step like the first.
    let (dispatched, completed) = effect_records(&crashed_root);
    assert_eq!(dispatched, [EffectSource::Reused, EffectSource::Reused]);
    assert_eq!(completed.len(), 1);
    assert_eq!(completed[0].0, EffectSource::Reused);
    assert!(matches!(completed[0].1, EffectOutcome::Succeeded(_)));
    let recovered = read_model(&crashed_root).unwrap();
    assert_eq!(recovered.run_steps(&order).unwrap().steps, parent_steps + 1);

    // The store says its replay was interrupted, and by what: a kernel
    // found it part-way, with both runs begun and neither ended.
    let interruptions = recovered.replay_interruptions();
    assert_eq!(interruptions.len(), 1);
    assert_eq!(interruptions[0].kind, ReplayInterruption::FoundPartWay);
    assert!(interruptions[0].unsent.is_empty());
    assert_eq!(
        interruptions[0].unfinished,
        vec![order.clone(), aside.clone()]
    );
    // The replay that was never interrupted has no such record.
    assert!(read_model(&branch_root)
        .unwrap()
        .replay_interruptions()
        .is_empty());

    // Opened like any other store, with no recording to reuse from, the
    // crashed branch is still known for what it is: the log is made to
    // say its replay was found part-way. The call that cannot be reused
    // now is not made either, since the press may change the world.
    let third_press = Arc::new(Press::default());
    let plainly = Kernel::recover(
        &KernelConfig::new(&crashed_too),
        workshop(open_gate()),
        presses(third_press.clone()),
    )
    .unwrap();
    assert!(plainly.wait_idle(PATIENCE));
    assert_eq!(third_press.calls.load(Ordering::SeqCst), 0);
    plainly.shutdown();
    let plainly = read_model(&crashed_too).unwrap();
    assert_eq!(plainly.replay_interruptions().len(), 1);
    assert_eq!(
        plainly.replay_interruptions()[0].kind,
        ReplayInterruption::FoundPartWay
    );
    // Both runs have ended there now, so opening it again finds nothing
    // part-way and adds no second record.
    Kernel::recover(
        &KernelConfig::new(&crashed_too),
        workshop(open_gate()),
        presses(third_press),
    )
    .unwrap()
    .shutdown();
    assert_eq!(
        read_model(&crashed_too)
            .unwrap()
            .replay_interruptions()
            .len(),
        1
    );

    // The comparison flags the one that was. Nothing else about that
    // store gives it away: both its runs ended well, as in the other.
    let comparison = compare([&parent_root, &branch_root, &crashed_root]).unwrap();
    let group = comparison.one_labelled("no change").unwrap();
    assert_eq!((group.stores, group.runs, group.unfinished), (2, 4, 0));
    assert_eq!(
        group.warnings,
        vec![
            Warning::EveryRepeatReused,
            Warning::ReplayInterrupted {
                store: crashed_root.clone(),
                times: 1
            }
        ]
    );
}
