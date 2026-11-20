//! The funder notice: a node is told when a queue it funds has stayed
//! full for the time it set.

mod support;

use std::path::Path;
use std::time::Duration;

use graphreact_kernel::{
    ActivationCtx, Branch, BranchPlan, Changeset, Components, Contract, EdgeSpec, EffectRequest,
    HandlerError, Incoming, Kernel, KernelConfig, Structure, Submission, FLOW,
};
use graphreact_persistence::{EffectAdapterRegistry, RunId, RunStatus, RuntimeRecordV1};
use serde_json::{json, Value};
use support::{
    desk_registry, eventually, noted, office, office_floor, AnswerOnDrop, Desk, PATIENCE,
};

/// An office whose reviewer has one seat and room for one to wait, and
/// whose lead has the seats and queue limit given.
fn start_at(root: &Path, lead: (u32, u32)) -> (Kernel, Desk, AnswerOnDrop) {
    let desk = Desk::default();
    let components = office();
    let kernel = Kernel::create(
        &KernelConfig::new(root),
        components.clone(),
        desk_registry(&desk),
        office_floor(&components, (5, lead.0, lead.1), (1, 1)),
    )
    .unwrap();
    let guard = AnswerOnDrop(desk.clone());
    (kernel, desk, guard)
}

fn start(lead: (u32, u32)) -> (tempfile::TempDir, Kernel, Desk, AnswerOnDrop) {
    let dir = tempfile::tempdir().unwrap();
    let (kernel, desk, guard) = start_at(dir.path(), lead);
    (dir, kernel, desk, guard)
}

fn watch(kernel: &Kernel, after_ms: u64) -> RunId {
    let run = kernel
        .send(
            "lead",
            "watch",
            json!({ "queue": "reviewer", "after_ms": after_ms }),
        )
        .unwrap();
    assert!(kernel.wait_until(PATIENCE, |model| {
        model.run_status(&run) == Some(RunStatus::Succeeded)
    }));
    run
}

fn draft(kernel: &Kernel, name: &str) -> RunId {
    kernel
        .send("reviewer", "draft", json!({ "name": name }))
        .unwrap()
}

fn notices(kernel: &Kernel) -> Vec<Value> {
    noted(kernel, "lead", "notices")
}

fn noticed_records(kernel: &Kernel) -> Vec<(graphreact_persistence::DurableMessage, String, u64)> {
    kernel
        .log()
        .unwrap()
        .into_iter()
        .filter_map(|record| match record {
            RuntimeRecordV1::QueueFullNoticed {
                message,
                queue,
                full_for_ms,
                ..
            } => Some((message, queue, full_for_ms)),
            _ => None,
        })
        .collect()
}

#[test]
fn a_node_is_told_when_a_queue_it_funds_has_stayed_full_for_the_time_it_set() {
    let (_dir, kernel, desk, _guard) = start((1, 100));
    let asking = watch(&kernel, 80);
    // The ask stands though the activation that made it is long done
    // and its seat free.
    let mut seats = usize::MAX;
    kernel.wait_until(Duration::ZERO, |model| {
        seats = model.seats("lead").len();
        true
    });
    assert_eq!(seats, 0);

    // One draft in hand and one waiting: the reviewer is full.
    let first = draft(&kernel, "d1");
    let second = draft(&kernel, "d2");
    assert!(desk.wait_asked("d1"));
    assert!(eventually(|| notices(&kernel).len() == 1));
    let told = notices(&kernel).remove(0);
    assert_eq!(told["queue"], "reviewer");
    assert!(told["full_for_ms"].as_u64().unwrap() >= 80);

    // The notice is one record, which starts a run of its own.
    let records = noticed_records(&kernel);
    assert_eq!(records.len(), 1);
    let (message, queue, full_for_ms) = &records[0];
    assert_eq!((message.from.as_str(), message.to.as_str()), (FLOW, "lead"));
    assert_eq!(message.message_type, "queue.full");
    assert_eq!(queue, "reviewer");
    assert!(*full_for_ms >= 80);
    assert!(![&asking, &first, &second].contains(&&message.run_id));
    assert!(kernel.wait_until(PATIENCE, |model| {
        model.run_status(&message.run_id) == Some(RunStatus::Succeeded)
    }));
    assert_eq!(kernel.run_steps(&message.run_id).unwrap().cap, 10_000);

    // One notice for one spell of fullness, however long it lasts.
    std::thread::sleep(Duration::from_millis(250));
    assert_eq!(notices(&kernel).len(), 1);

    // The queue gets room, and fills again: a new spell, a new notice.
    desk.answer("d1");
    assert!(desk.wait_asked("d2"));
    draft(&kernel, "d3");
    assert!(eventually(|| notices(&kernel).len() == 2));
    desk.answer_everyone();
    assert!(kernel.wait_idle(PATIENCE));
}

#[test]
fn a_queue_that_does_not_stay_full_long_enough_raises_nothing() {
    let (_dir, kernel, desk, _guard) = start((1, 100));
    watch(&kernel, 400);
    draft(&kernel, "d1");
    draft(&kernel, "d2");
    assert!(desk.wait_asked("d1"));
    std::thread::sleep(Duration::from_millis(100));
    // Room again after a tenth of a second.
    desk.answer("d1");
    assert!(desk.wait_asked("d2"));
    std::thread::sleep(Duration::from_millis(500));
    assert_eq!(notices(&kernel), Vec::<Value>::new());
    assert_eq!(noticed_records(&kernel).len(), 0);
}

#[test]
fn a_node_is_told_only_of_queues_it_funds_and_only_by_a_type_it_takes() {
    let (_dir, kernel, _desk, _guard) = start((1, 100));
    // The lead does not fund the builder.
    let run = kernel
        .send(
            "lead",
            "watch",
            json!({ "queue": "builder", "after_ms": 10 }),
        )
        .unwrap();
    assert!(kernel.wait_until(PATIENCE, |model| {
        model.run_status(&run) == Some(RunStatus::Succeeded)
    }));
    // And it does not accept this type.
    let run = kernel
        .send(
            "lead",
            "watch",
            json!({ "queue": "reviewer", "after_ms": 10, "as": "alarm" }),
        )
        .unwrap();
    assert!(kernel.wait_until(PATIENCE, |model| {
        model.run_status(&run) == Some(RunStatus::Succeeded)
    }));
    let refused: Vec<String> = noted(&kernel, "lead", "refused")
        .iter()
        .map(|reason| reason.as_str().unwrap().to_owned())
        .collect();
    assert_eq!(refused.len(), 2);
    assert!(refused[0].contains("does not fund `builder`"));
    assert!(refused[1].contains("does not accept `alarm`"));
    let mut watches = usize::MAX;
    kernel.wait_until(Duration::ZERO, |model| {
        watches = model.watches().len();
        true
    });
    assert_eq!(watches, 0);
}

#[test]
fn the_ask_lasts_until_it_is_withdrawn_or_the_node_stops_funding_the_queue() {
    // Withdrawn.
    let (_dir, kernel, desk, _guard) = start((1, 100));
    watch(&kernel, 60);
    let stop = kernel.send("lead", "stop", Value::Null).unwrap();
    assert!(kernel.wait_until(PATIENCE, |model| {
        model.run_status(&stop) == Some(RunStatus::Succeeded)
    }));
    draft(&kernel, "d1");
    draft(&kernel, "d2");
    assert!(desk.wait_asked("d1"));
    std::thread::sleep(Duration::from_millis(250));
    assert_eq!(notices(&kernel), Vec::<Value>::new());

    // No longer the funder: the host takes the reviewer over.
    let (_dir, kernel, desk, _guard) = start((1, 100));
    watch(&kernel, 60);
    kernel
        .door()
        .submit(Submission::new(
            Changeset::new().change_funder("reviewer", None),
            "test",
            "the host funds the reviewer now",
        ))
        .unwrap();
    draft(&kernel, "d1");
    draft(&kernel, "d2");
    assert!(desk.wait_asked("d1"));
    std::thread::sleep(Duration::from_millis(250));
    assert_eq!(notices(&kernel), Vec::<Value>::new());
    let mut watches = usize::MAX;
    kernel.wait_until(Duration::ZERO, |model| {
        watches = model.watches().len();
        true
    });
    assert_eq!(watches, 0);
}

#[test]
fn a_notice_waits_for_room_at_the_node_it_is_for() {
    // The lead has one seat and no room to wait.
    let (_dir, kernel, desk, _guard) = start((1, 0));
    watch(&kernel, 60);
    // The lead's one seat is taken until the desk answers.
    kernel
        .send("lead", "busy", json!({ "name": "lead-busy" }))
        .unwrap();
    assert!(desk.wait_asked("lead-busy"));
    draft(&kernel, "d1");
    draft(&kernel, "d2");
    assert!(desk.wait_asked("d1"));
    // Well past the time it set, and nothing: the lead is full.
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(noticed_records(&kernel).len(), 0);

    // The lead gets room. The reviewer is still full, so it is told.
    desk.answer("lead-busy");
    assert!(eventually(|| notices(&kernel).len() == 1));
    assert!(noticed_records(&kernel)[0].2 >= 300);
}

/// How long the slow reviewer takes over an answer. See the test.
static SLOW_MS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

fn slow_office() -> Components {
    office().with(
        "SlowReviewer",
        Contract::new()
            .accepts(["draft", "reviewed", "review.failed"])
            .accepts_external(["draft"]),
        |ctx: &mut ActivationCtx<'_>, message: &Incoming| -> Result<(), HandlerError> {
            if message.message_type == "draft" {
                ctx.effect(EffectRequest {
                    key: "review".into(),
                    adapter: "desk".into(),
                    operation: "review".into(),
                    input: json!({ "name": message.payload["name"] }),
                    result_type: "reviewed".into(),
                    error_type: "review.failed".into(),
                })?;
            } else {
                let slow = SLOW_MS.load(std::sync::atomic::Ordering::SeqCst);
                std::thread::sleep(Duration::from_millis(slow));
            }
            Ok(())
        },
    )
}

#[test]
fn a_recorded_notice_is_sent_again_and_the_clock_raises_none_while_following() {
    let dir = tempfile::tempdir().unwrap();
    let (parent_root, branch_root) = (dir.path().join("parent"), dir.path().join("branch"));
    let (quiet_root, quiet_branch) = (dir.path().join("quiet"), dir.path().join("quiet-branch"));

    // First: a recording with a notice in it, replayed with no change.
    let (parent, desk, _guard) = start_at(&parent_root, (1, 100));
    let mut runs = vec![watch(&parent, 60)];
    runs.push(draft(&parent, "d1"));
    runs.push(draft(&parent, "d2"));
    assert!(desk.wait_asked("d1"));
    assert!(eventually(|| notices(&parent).len() == 1));
    let notice_run = noticed_records(&parent)[0].0.run_id.clone();
    assert!(parent.wait_until(PATIENCE, |model| {
        model.run_status(&notice_run) == Some(RunStatus::Succeeded)
    }));
    desk.answer_everyone();
    assert!(parent.wait_idle(PATIENCE));
    parent.shutdown();
    // The notice's run is chosen with the rest, in the order they began.
    runs.push(notice_run);
    Branch::create(
        &parent_root,
        &branch_root,
        &BranchPlan::new("no change", runs),
    )
    .unwrap();
    let branch_desk = Desk::default();
    branch_desk.answer_everyone();
    let branch = Branch::open(
        &KernelConfig::new(&branch_root),
        &parent_root,
        office(),
        desk_registry(&branch_desk),
        EffectAdapterRegistry::default(),
    )
    .unwrap();
    branch.replay().unwrap();
    assert!(branch.wait_idle(PATIENCE));
    let followed = branch.followed().unwrap();
    assert!(followed.reproduced(), "{followed}");
    // The lead was told once, by the recorded notice, with its recorded
    // id.
    assert_eq!(notices(&branch).len(), 1);
    assert_eq!(noticed_records(&branch).len(), 1);
    branch.shutdown();

    // Second: a recording with no notice, because the queue was full
    // for less than the 300 ms the lead set.
    let desk = Desk::default();
    let components = slow_office();
    let floor = Structure::new()
        .with_node(components.node("lead", "Lead").unwrap().with_budget(5))
        .with_node(
            components
                .node("reviewer", "SlowReviewer")
                .unwrap()
                .funded_by("lead")
                .with_queue_limit(1),
        )
        .with_node(components.node("builder", "Builder").unwrap())
        .with_edge(EdgeSpec::new("builder", "reviewer", "review").carrying(["draft"]));
    let quiet = Kernel::create(
        &KernelConfig::new(&quiet_root),
        components.clone(),
        desk_registry(&desk),
        floor,
    )
    .unwrap();
    let _quiet_guard = AnswerOnDrop(desk.clone());
    let mut runs = vec![watch(&quiet, 300)];
    runs.push(draft(&quiet, "d1"));
    runs.push(draft(&quiet, "d2"));
    assert!(desk.wait_asked("d1"));
    desk.answer_everyone();
    assert!(quiet.wait_idle(PATIENCE));
    assert_eq!(noticed_records(&quiet).len(), 0);
    quiet.shutdown();

    // On the branch the reviewer takes 700 ms over the first answer, so
    // its queue is full for far longer than 300 ms. By the clock the
    // lead would be told. The recording has no notice, and while it is
    // followed the clock raises none.
    Branch::create(&quiet_root, &quiet_branch, &BranchPlan::new("slow", runs)).unwrap();
    let branch_desk = Desk::default();
    branch_desk.answer_everyone();
    let branch = Branch::open(
        &KernelConfig::new(&quiet_branch),
        &quiet_root,
        components,
        desk_registry(&branch_desk),
        EffectAdapterRegistry::default(),
    )
    .unwrap();
    SLOW_MS.store(700, std::sync::atomic::Ordering::SeqCst);
    branch.replay().unwrap();
    assert!(branch.wait_idle(PATIENCE));
    SLOW_MS.store(0, std::sync::atomic::Ordering::SeqCst);
    assert!(branch.followed().unwrap().reproduced());
    assert_eq!(noticed_records(&branch).len(), 0);
    assert_eq!(notices(&branch), Vec::<Value>::new());
}
