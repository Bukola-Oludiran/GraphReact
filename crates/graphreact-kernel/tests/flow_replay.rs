//! Replaying a recording that has queues, sends that waited and sends
//! that were given up in it, with and without a change to seats.

mod support;

use std::path::Path;
use std::time::{Duration, Instant};

use graphreact_kernel::{
    normalised, read_model, ActivationCtx, Branch, BranchPlan, Changeset, Components, Contract,
    EdgeSpec, EffectRequest, HandlerError, Incoming, Kernel, KernelConfig, Structure,
    DEFAULT_SEND_DEADLINE, REPLAY_WAIT_MARGIN,
};
use graphreact_persistence::{
    DeadLetterCause, EffectAdapterRegistry, EffectSource, RunId, RunStatus, RuntimeRecordV1,
    StoreReader,
};
use serde_json::{json, Value};
use support::{
    bench, bench_floor, desk_registry, eventually, names, noted, AnswerOnDrop, Desk, Gate,
    OpenOnDrop, PATIENCE, REVIEW_TOKENS,
};

fn parent_at(root: &Path, desk: &Desk, builder: (u32, u32), reviewer: (u32, u32)) -> Kernel {
    let components = bench();
    Kernel::create(
        &KernelConfig::new(root),
        components.clone(),
        desk_registry(desk),
        bench_floor(&components, builder, reviewer),
    )
    .unwrap()
}

/// Make a branch, open a kernel on it and replay. The branch gets a desk
/// of its own, which answers at once whatever it is asked.
fn replay_on_branch(parent: &Path, root: &Path, plan_for: &BranchPlan) -> (Kernel, Desk) {
    Branch::create(parent, root, plan_for).unwrap();
    let desk = Desk::default();
    desk.answer_everyone();
    let kernel = Branch::open(
        &KernelConfig::new(root),
        parent,
        bench(),
        desk_registry(&desk),
        EffectAdapterRegistry::default(),
    )
    .unwrap();
    kernel.replay().unwrap();
    assert!(kernel.wait_idle(PATIENCE));
    (kernel, desk)
}

fn records_of(root: &Path) -> Vec<RuntimeRecordV1> {
    StoreReader::open(root).unwrap().read_log().unwrap().records
}

fn waiting_to_leave(kernel: &Kernel) -> Vec<String> {
    let mut waiting = Vec::new();
    kernel.wait_until(Duration::ZERO, |model| {
        waiting = names(model.waiting_sends().map(|sent| sent.message.clone()));
        true
    });
    waiting
}

fn strings(values: Vec<Value>) -> Vec<String> {
    values
        .iter()
        .map(|value| value.as_str().unwrap_or_default().to_owned())
        .collect()
}

#[test]
fn a_recording_with_queues_waiting_sends_and_a_give_up_replays_to_identical_records() {
    let dir = tempfile::tempdir().unwrap();
    let (parent_root, branch_root) = (dir.path().join("parent"), dir.path().join("branch"));
    let desk = Desk::default();
    // The reviewer has one seat and room for one to wait.
    let parent = parent_at(&parent_root, &desk, (1, 100), (1, 1));
    let _guard = AnswerOnDrop(desk.clone());
    let brief = |payload: Value| parent.send("builder", "brief", payload).unwrap();
    let mut runs: Vec<RunId> = ["d1", "d2", "d3", "d4"]
        .iter()
        .map(|name| brief(json!({ "name": name })))
        .collect();
    // The fifth draft may wait 60 ms for room.
    runs.push(brief(json!({ "name": "d5", "wait_ms": 60 })));
    assert!(desk.wait_asked("d1"));
    // d2 is queued at the reviewer and d3 waits to leave the builder.
    assert!(eventually(|| waiting_to_leave(&parent) == ["d3"]));
    desk.answer("d1");
    assert!(eventually(|| waiting_to_leave(&parent) == ["d4"]));
    desk.answer("d2");
    // d5's draft finds the reviewer full, waits, and is given up. It
    // waits 60 ms, which a busy machine can let pass between two looks,
    // so it is seen waiting or seen given up. That it waited is shown
    // below, by the record of the give-up.
    assert!(eventually(|| {
        waiting_to_leave(&parent) == ["d5"] || noted(&parent, "builder", "undelivered").len() == 1
    }));
    assert!(eventually(|| noted(&parent, "builder", "undelivered")
        .len()
        == 1));
    desk.answer("d3");
    desk.answer("d4");
    assert!(parent.wait_idle(PATIENCE));
    let reviewed = strings(noted(&parent, "reviewer", "reviewed"));
    assert_eq!(reviewed, ["d1", "d2", "d3", "d4"]);
    parent.shutdown();
    assert!(records_of(&parent_root)
        .iter()
        .any(|record| matches!(record, RuntimeRecordV1::SendGivenUp { .. })));

    // Replayed with no change, reuse on, following the recorded order.
    let plan_for = BranchPlan::new("no change", runs.clone()).with_wait(Duration::from_secs(4));
    let started = Instant::now();
    let (branch, branch_desk) = replay_on_branch(&parent_root, &branch_root, &plan_for);
    let followed = branch.followed().unwrap();
    assert!(followed.reproduced(), "{followed}");
    // Nothing was called, and no clock was waited for: the send was
    // given up where the recording gave it up.
    assert_eq!(branch_desk.asked(), Vec::<String>::new());
    assert!(started.elapsed() < Duration::from_secs(5));
    assert_eq!(strings(noted(&branch, "reviewer", "reviewed")), reviewed);
    assert_eq!(noted(&branch, "builder", "undelivered").len(), 1);
    for run in &runs {
        assert_eq!(branch.run_status(run), Some(RunStatus::Succeeded));
    }
    branch.shutdown();

    // Identical: the parent's records from the branch point on, and what
    // the branch wrote after its origin record, with clock stamps and
    // the mark of a reused call set aside.
    let parent_records = records_of(&parent_root);
    let branch_records = records_of(&branch_root);
    let origin = read_model(&branch_root).unwrap().origin().unwrap().clone();
    let position = usize::try_from(origin.position).unwrap();
    let recorded: Vec<_> = parent_records[position..].iter().map(normalised).collect();
    let replayed: Vec<_> = branch_records[position + 1..]
        .iter()
        .map(normalised)
        .collect();
    assert_eq!(replayed, recorded);
    assert!(Branch::check_reproduction(&parent_root, &branch_root)
        .unwrap()
        .reproduced());
}

#[test]
fn a_branch_that_gives_a_node_fewer_seats_stops_following_where_it_cannot_go_on() {
    let dir = tempfile::tempdir().unwrap();
    let (parent_root, branch_root) = (dir.path().join("parent"), dir.path().join("branch"));
    let desk = Desk::default();
    // Two seats: the reviewer takes the second draft while its call on
    // the first is still out.
    let parent = parent_at(&parent_root, &desk, (1, 100), (2, 100));
    let _guard = AnswerOnDrop(desk.clone());
    let runs: Vec<RunId> = ["d1", "d2"]
        .iter()
        .map(|name| {
            parent
                .send("reviewer", "draft", json!({ "name": name }))
                .unwrap()
        })
        .collect();
    assert!(desk.wait_asked("d1") && desk.wait_asked("d2"));
    desk.answer("d2");
    desk.answer("d1");
    assert!(parent.wait_idle(PATIENCE));
    parent.shutdown();

    // The change under test: one seat. The recording handles the second
    // draft while the first is in hand; here it is still queued. No
    // record would ever differ, so without a rule the replay would stand
    // still for as long as it is allowed to wait.
    let plan_for = BranchPlan::new("one seat", runs.clone())
        .with_changeset(Changeset::new().set_capacity("reviewer", 1))
        .with_wait(Duration::from_secs(4));
    let started = Instant::now();
    let (branch, _desk) = replay_on_branch(&parent_root, &branch_root, &plan_for);
    assert!(
        started.elapsed() < Duration::from_secs(3),
        "it did not wait"
    );

    let followed = branch.followed().unwrap();
    assert!(!followed.reproduced());
    let difference = followed.difference.unwrap();
    // It says where: the recording's next step was to handle the second
    // draft, and nothing was written in its place.
    assert!(
        matches!(&difference.expected, Some(RuntimeRecordV1::ActivationCommitted(commit)) if commit.run_id == runs[1]),
        "{:?}",
        difference.expected
    );
    assert_eq!(difference.found, None);
    // The ordinary scheduler took over and both runs finished.
    for run in &runs {
        assert_eq!(branch.run_status(run), Some(RunStatus::Succeeded));
    }
    assert_eq!(
        strings(noted(&branch, "reviewer", "reviewed")),
        ["d1", "d2"]
    );
    // Nothing says the replay was interrupted: it was not.
    assert!(read_model(&branch_root)
        .unwrap()
        .replay_interruptions()
        .is_empty());
}

#[test]
fn a_branch_with_more_room_stops_following_where_the_recording_gave_a_send_up() {
    let dir = tempfile::tempdir().unwrap();
    let (parent_root, branch_root) = (dir.path().join("parent"), dir.path().join("branch"));
    let desk = Desk::default();
    // The reviewer has no room for a draft to wait.
    let parent = parent_at(&parent_root, &desk, (1, 100), (1, 0));
    let _guard = AnswerOnDrop(desk.clone());
    let first = parent
        .send("builder", "brief", json!({ "name": "d1" }))
        .unwrap();
    assert!(desk.wait_asked("d1"));
    let second = parent
        .send("builder", "brief", json!({ "name": "d2", "wait_ms": 60 }))
        .unwrap();
    assert!(eventually(|| noted(&parent, "builder", "undelivered")
        .len()
        == 1));
    desk.answer("d1");
    assert!(parent.wait_idle(PATIENCE));
    parent.shutdown();

    // The change under test: room for five to wait. Here the second
    // draft goes into the queue, so there is no send to give up.
    let plan_for = BranchPlan::new("room to wait", [first.clone(), second.clone()])
        .with_changeset(Changeset::new().set_queue_limit("reviewer", 5))
        .with_wait(Duration::from_secs(4));
    let started = Instant::now();
    let (branch, _desk) = replay_on_branch(&parent_root, &branch_root, &plan_for);
    assert!(
        started.elapsed() < Duration::from_secs(3),
        "it did not wait"
    );
    let followed = branch.followed().unwrap();
    let difference = followed.difference.unwrap();
    assert!(
        matches!(&difference.expected, Some(RuntimeRecordV1::SendGivenUp { run_id, .. }) if *run_id == second),
        "{:?}",
        difference.expected
    );
    assert_eq!(difference.found, None);
    assert_eq!(
        noted(&branch, "builder", "undelivered"),
        Vec::<Value>::new()
    );
    assert_eq!(branch.run_status(&second), Some(RunStatus::Succeeded));
    assert!(!records_of(&branch_root)
        .iter()
        .any(|record| matches!(record, RuntimeRecordV1::SendGivenUp { .. })));
}

#[test]
fn a_message_from_outside_that_a_replay_sends_to_a_full_node_is_recorded_and_dead_lettered() {
    let dir = tempfile::tempdir().unwrap();
    let (parent_root, branch_root) = (dir.path().join("parent"), dir.path().join("branch"));
    let desk = Desk::default();
    let parent = parent_at(&parent_root, &desk, (1, 100), (1, 100));
    let _guard = AnswerOnDrop(desk.clone());
    let runs: Vec<RunId> = ["d1", "d2", "d3"]
        .iter()
        .map(|name| {
            parent
                .send("reviewer", "draft", json!({ "name": name }))
                .unwrap()
        })
        .collect();
    desk.answer_everyone();
    assert!(parent.wait_idle(PATIENCE));
    parent.shutdown();

    // The change under test: room for one to wait, where three arrived
    // together. The host would have been refused the third.
    let plan_for = BranchPlan::new("short queue", runs.clone())
        .with_changeset(Changeset::new().set_queue_limit("reviewer", 1));
    let (branch, _desk) = replay_on_branch(&parent_root, &branch_root, &plan_for);
    assert_eq!(branch.run_status(&runs[0]), Some(RunStatus::Succeeded));
    assert_eq!(branch.run_status(&runs[1]), Some(RunStatus::Succeeded));
    // The third is in the branch's log, so its run is seen here, and
    // seen to have failed for want of room.
    assert_eq!(branch.run_status(&runs[2]), Some(RunStatus::Failed));
    let dead: Vec<_> = records_of(&branch_root)
        .into_iter()
        .filter_map(|record| match record {
            RuntimeRecordV1::MessageDeadLettered { run_id, cause, .. } => Some((run_id, cause)),
            _ => None,
        })
        .collect();
    assert_eq!(dead, vec![(runs[2].clone(), DeadLetterCause::Full)]);
    assert!(!branch.followed().unwrap().reproduced());
}

#[test]
fn a_reused_time_out_brings_with_it_what_the_call_counted_when_it_came_back_late() {
    let dir = tempfile::tempdir().unwrap();
    let (parent_root, branch_root) = (dir.path().join("parent"), dir.path().join("branch"));
    let desk = Desk::default();
    let parent = parent_at(&parent_root, &desk, (1, 100), (1, 100));
    let _guard = AnswerOnDrop(desk.clone());
    let run = parent
        .send(
            "reviewer",
            "draft",
            json!({ "name": "d1", "deadline_ms": 60 }),
        )
        .unwrap();
    assert!(desk.wait_asked("d1"));
    assert!(parent.wait_until(PATIENCE, |model| {
        model.run_status(&run) == Some(RunStatus::Succeeded)
    }));
    // The call comes back late, and counts 40 tokens.
    desk.answer("d1");
    assert!(eventually(|| parent
        .meter("reviewer")
        .unwrap()
        .late_returns
        == 1));
    let recorded_meter = parent.meter("reviewer").unwrap();
    parent.shutdown();

    let plan_for = BranchPlan::new("no change", [run.clone()]);
    let (branch, branch_desk) = replay_on_branch(&parent_root, &branch_root, &plan_for);
    let followed = branch.followed().unwrap();
    assert!(followed.reproduced(), "{followed}");
    assert_eq!(
        branch_desk.asked(),
        Vec::<String>::new(),
        "nothing was called"
    );
    // The branch's meter shows the same cost, all of it carried over.
    let meter = branch.meter("reviewer").unwrap();
    assert_eq!(meter.counters, recorded_meter.counters);
    assert_eq!(meter.late_counters.get("tokens"), Some(&REVIEW_TOKENS));
    assert_eq!(meter.reused_counters.get("tokens"), Some(&REVIEW_TOKENS));
    assert_eq!(meter.late_returns, 1);
    let late: Vec<EffectSource> = records_of(&branch_root)
        .into_iter()
        .filter_map(|record| match record {
            RuntimeRecordV1::EffectReturnedLate { source, .. } => Some(source),
            _ => None,
        })
        .collect();
    // One copied from the parent before the branch point would be here
    // too; there is none, so this is the one the branch wrote.
    assert_eq!(late, vec![EffectSource::Reused]);
}

/// The bench, with a reviewer that gives every review five seconds,
/// whatever the draft says. Its call is otherwise the bench reviewer's
/// call exactly: the same adapter, operation and input.
fn patient_components() -> Components {
    bench().with(
        "PatientReviewer",
        Contract::new()
            .accepts(["draft", "reviewed", "review.failed"])
            .accepts_external(["draft"]),
        |ctx: &mut ActivationCtx<'_>, message: &Incoming| -> Result<(), HandlerError> {
            match message.message_type.as_str() {
                "draft" => {
                    let request = EffectRequest {
                        key: "review".into(),
                        adapter: "desk".into(),
                        operation: "review".into(),
                        input: json!({ "name": message.payload["name"] }),
                        result_type: "reviewed".into(),
                        error_type: "review.failed".into(),
                    };
                    ctx.effect_within(request, Duration::from_secs(5))?;
                }
                "reviewed" => support::note(ctx, "reviewed", message.payload["name"].clone()),
                _ => support::note(ctx, "failed", message.payload.clone()),
            }
            Ok(())
        },
    )
}

#[test]
fn a_recorded_time_out_is_not_reused_by_a_call_with_another_deadline() {
    let dir = tempfile::tempdir().unwrap();
    let (parent_root, branch_root) = (dir.path().join("parent"), dir.path().join("branch"));
    let desk = Desk::default();
    let parent = parent_at(&parent_root, &desk, (1, 100), (1, 100));
    let _guard = AnswerOnDrop(desk.clone());
    // The review may take 60 ms, and the desk does not answer in time.
    let run = parent
        .send(
            "reviewer",
            "draft",
            json!({ "name": "d1", "deadline_ms": 60 }),
        )
        .unwrap();
    assert!(desk.wait_asked("d1"));
    assert!(parent.wait_until(PATIENCE, |model| {
        model.run_status(&run) == Some(RunStatus::Succeeded)
    }));
    assert_eq!(noted(&parent, "reviewer", "failed").len(), 1);
    desk.answer("d1");
    assert!(eventually(|| parent
        .meter("reviewer")
        .unwrap()
        .late_returns
        == 1));
    parent.shutdown();

    // The change under test puts a patient reviewer in the reviewer's
    // place. It makes the same call and gives it five seconds.
    let components = patient_components();
    let before = bench_floor(&components, (1, 100), (1, 100));
    let after = Structure::new()
        .with_node(
            components
                .node("builder", "Builder")
                .unwrap()
                .with_queue_limit(100),
        )
        .with_node(
            components
                .node("reviewer", "PatientReviewer")
                .unwrap()
                .with_queue_limit(100),
        )
        .with_edge(EdgeSpec::new("builder", "reviewer", "review").carrying(["draft"]));
    let plan_for = BranchPlan::new("patient", [run.clone()])
        .with_changeset(Changeset::between(&before, &after));
    Branch::create(&parent_root, &branch_root, &plan_for).unwrap();
    // On the branch a stand-in answers at once.
    let stand_in = Desk::default();
    stand_in.answer_everyone();
    let branch = Branch::open(
        &KernelConfig::new(&branch_root),
        &parent_root,
        components,
        desk_registry(&Desk::default()),
        desk_registry(&stand_in),
    )
    .unwrap();
    branch.replay().unwrap();
    assert!(branch.wait_idle(PATIENCE));

    // The recording has a result for this very call: it timed out. That
    // says the call did not answer in 60 ms, and nothing about whether
    // it answers in five seconds. So it is not reused: the call is made,
    // by the stand-in, and answers in time.
    let dispatched: Vec<EffectSource> = records_of(&branch_root)
        .into_iter()
        .filter_map(|record| match record {
            RuntimeRecordV1::EffectDispatched { source, .. } => Some(source),
            _ => None,
        })
        .collect();
    assert_eq!(dispatched, vec![EffectSource::StandIn]);
    assert_eq!(stand_in.asked(), ["d1"]);
    assert_eq!(strings(noted(&branch, "reviewer", "reviewed")), ["d1"]);
    assert_eq!(noted(&branch, "reviewer", "failed"), Vec::<Value>::new());
    assert_eq!(branch.run_status(&run), Some(RunStatus::Succeeded));
    // Nothing of the recorded call is carried over: not its time-out,
    // and not what it counted when it came back late.
    let meter = branch.meter("reviewer").unwrap();
    assert_eq!(meter.reused_calls, 0);
    assert_eq!(meter.late_returns, 0);
    assert_eq!(meter.late_counters.get("tokens"), None);
    // The replay says where it left the recording: at the activation
    // that asked for the call, whose deadline is in its record.
    let followed = branch.followed().unwrap();
    assert!(!followed.reproduced());
    assert_eq!(followed.difference.unwrap().position, 1);
}

#[test]
fn a_branch_starts_with_every_seat_free_and_nothing_queued_or_waiting() {
    let dir = tempfile::tempdir().unwrap();
    let (parent_root, branch_root) = (dir.path().join("parent"), dir.path().join("branch"));
    let desk = Desk::default();
    let parent = parent_at(&parent_root, &desk, (1, 100), (1, 0));
    let _guard = AnswerOnDrop(desk.clone());
    // Two runs that are still going when the third begins: one in the
    // reviewer's hand, one waiting to leave the builder.
    parent
        .send("builder", "brief", json!({ "name": "d1" }))
        .unwrap();
    assert!(desk.wait_asked("d1"));
    parent
        .send("builder", "brief", json!({ "name": "d2" }))
        .unwrap();
    assert!(eventually(|| waiting_to_leave(&parent) == ["d2"]));
    let chosen = parent
        .send("builder", "brief", json!({ "name": "d3" }))
        .unwrap();
    desk.answer_everyone();
    assert!(parent.wait_idle(PATIENCE));
    parent.shutdown();

    let plan_for = BranchPlan::new("only the third", [chosen.clone()]);
    let origin = Branch::create(&parent_root, &branch_root, &plan_for).unwrap();
    // The draft in the reviewer's hand had been handled, so it is its
    // effect that is dropped. The draft waiting to leave is a message.
    assert_eq!(origin.dropped_effects.len(), 1);
    assert_eq!(origin.dropped_messages.len(), 1);
    let model = read_model(&branch_root).unwrap();
    for node in ["builder", "reviewer"] {
        assert!(model.seats(node).is_empty(), "{node} has nothing in hand");
        assert_eq!(model.queue(node).count(), 0);
    }
    assert!(!model.has_waiting_sends());

    // The third run finds both nodes free.
    let branch_desk = Desk::default();
    branch_desk.answer_everyone();
    let branch = Branch::open(
        &KernelConfig::new(&branch_root),
        &parent_root,
        bench(),
        desk_registry(&branch_desk),
        EffectAdapterRegistry::default(),
    )
    .unwrap();
    branch.replay().unwrap();
    assert!(branch.wait_idle(PATIENCE));
    assert_eq!(branch.run_status(&chosen), Some(RunStatus::Succeeded));
    assert_eq!(strings(noted(&branch, "reviewer", "reviewed")), ["d3"]);
}

/// How long the slow reviewer takes to handle an answer. A handler that
/// reads this is not deterministic in how long it takes, which is the
/// point: what it writes is the same however long that is.
static SLOW_MS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

fn slow_components() -> Components {
    bench().with(
        "SlowReviewer",
        Contract::new().accepts(["draft", "reviewed", "review.failed"]),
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
                support::note(ctx, "reviewed", message.payload["name"].clone());
            }
            Ok(())
        },
    )
}

#[test]
fn while_a_recording_is_followed_the_clock_gives_up_no_send_of_its_runs() {
    let dir = tempfile::tempdir().unwrap();
    let (parent_root, branch_root) = (dir.path().join("parent"), dir.path().join("branch"));
    let desk = Desk::default();
    let components = slow_components();
    // The reviewer takes one draft and has no room for another to wait.
    let floor = Structure::new()
        .with_node(components.node("builder", "Builder").unwrap())
        .with_node(
            components
                .node("reviewer", "SlowReviewer")
                .unwrap()
                .with_queue_limit(0),
        )
        .with_edge(EdgeSpec::new("builder", "reviewer", "review").carrying(["draft"]));
    let parent = Kernel::create(
        &KernelConfig::new(&parent_root),
        components.clone(),
        desk_registry(&desk),
        floor,
    )
    .unwrap();
    let _guard = AnswerOnDrop(desk.clone());
    let first = parent
        .send("builder", "brief", json!({ "name": "d1" }))
        .unwrap();
    assert!(desk.wait_asked("d1"));
    // The second draft may wait 300 ms. The reviewer is free well
    // within that, so the draft goes through.
    let second = parent
        .send("builder", "brief", json!({ "name": "d2", "wait_ms": 300 }))
        .unwrap();
    assert!(eventually(|| waiting_to_leave(&parent) == ["d2"]));
    desk.answer("d1");
    assert!(desk.wait_asked("d2"));
    desk.answer("d2");
    assert!(parent.wait_idle(PATIENCE));
    parent.shutdown();
    assert!(!records_of(&parent_root)
        .iter()
        .any(|record| matches!(record, RuntimeRecordV1::SendGivenUp { .. })));

    // On the branch the reviewer takes 600 ms over the first answer,
    // twice as long as the second draft may wait. By the clock that
    // send would be given up. The recording did not give it up, so the
    // replay does not either.
    Branch::create(
        &parent_root,
        &branch_root,
        &BranchPlan::new("slow", [first, second]),
    )
    .unwrap();
    let branch_desk = Desk::default();
    branch_desk.answer_everyone();
    let branch = Branch::open(
        &KernelConfig::new(&branch_root),
        &parent_root,
        components,
        desk_registry(&branch_desk),
        EffectAdapterRegistry::default(),
    )
    .unwrap();
    SLOW_MS.store(600, std::sync::atomic::Ordering::SeqCst);
    branch.replay().unwrap();
    assert!(branch.wait_idle(PATIENCE));
    SLOW_MS.store(0, std::sync::atomic::Ordering::SeqCst);
    let followed = branch.followed().unwrap();
    assert!(followed.reproduced(), "{followed}");
    assert_eq!(
        strings(noted(&branch, "reviewer", "reviewed")),
        ["d1", "d2"]
    );
}

/// Two nodes of this kind send each other a draft for every brief they
/// are given, by a plain send, and note what they are told was not
/// delivered. A brief waits at the gate, so a test can have both inside
/// their handlers before either sends.
fn passers(gate: Gate) -> Components {
    Components::new().with(
        "Passer",
        Contract::new()
            .accepts_external(["brief"])
            .accepts(["draft", graphreact_persistence::SEND_UNDELIVERED])
            .emits(["draft"]),
        move |ctx: &mut ActivationCtx<'_>, message: &Incoming| -> Result<(), HandlerError> {
            match message.message_type.as_str() {
                "brief" => {
                    gate.pass();
                    ctx.emit("draft", message.payload.clone())?;
                }
                "draft" => support::note(ctx, "received", message.payload["name"].clone()),
                _ => support::note(ctx, "undelivered", message.payload["payload"].clone()),
            }
            Ok(())
        },
    )
}

/// Each has one seat and no room for anything to wait.
fn passing_floor(components: &Components) -> Structure {
    let passer = |id: &str| components.node(id, "Passer").unwrap().with_queue_limit(0);
    Structure::new()
        .with_node(passer("builder"))
        .with_node(passer("reviewer"))
        .with_edge(EdgeSpec::new("builder", "reviewer", "review").carrying(["draft"]))
        .with_edge(EdgeSpec::new("reviewer", "builder", "rework").carrying(["draft"]))
}

fn given_up_in(root: &Path) -> usize {
    records_of(root)
        .iter()
        .filter(|record| matches!(record, RuntimeRecordV1::SendGivenUp { .. }))
        .count()
}

/// Replay a branch of the jam with the wait given, on a kernel whose
/// sends may wait `deadline`. The two nodes are let send, and so come to
/// wait on each other, `jams_after` into the replay. Returns the kernel,
/// and whether the replay came to its end.
fn replay_the_jam(
    parent: &Path,
    root: &Path,
    runs: &[RunId],
    deadline: Duration,
    wait: Duration,
    jams_after: Duration,
) -> (Kernel, bool) {
    // The scheduler is left to itself, so deadlines go by the clock.
    let plan_for = BranchPlan::new("jam", runs.to_vec())
        .without_following()
        .with_wait(wait);
    Branch::create(parent, root, &plan_for).unwrap();
    let gate = Gate::default();
    let branch = Branch::open(
        &KernelConfig::new(root).with_send_deadline(deadline),
        parent,
        passers(gate.clone()),
        EffectAdapterRegistry::default(),
        EffectAdapterRegistry::default(),
    )
    .unwrap();
    let _open = OpenOnDrop(vec![gate.clone()]);
    // The replay waits for its runs, so it is run aside while the test
    // lets both nodes send at once.
    let replaying = std::thread::spawn(move || {
        let finished = branch.replay().is_ok();
        (branch, finished)
    });
    assert!(gate.wait_entered(2));
    std::thread::sleep(jams_after);
    gate.open();
    replaying.join().unwrap()
}

#[test]
fn a_replay_that_waits_longer_than_a_send_may_sees_a_jam_parted_and_a_shorter_one_gives_up_first() {
    // By default a replay waits as long as a send may wait for room,
    // and a margin, and that is what a branch's origin records.
    let plain = BranchPlan::new("plain", [RunId::new()]);
    assert_eq!(plain.wait, DEFAULT_SEND_DEADLINE + REPLAY_WAIT_MARGIN);
    assert!(plain.wait > DEFAULT_SEND_DEADLINE);

    // The recording: builder and reviewer, both full, each with a send
    // waiting on the other. A send may wait 300 ms.
    let deadline = Duration::from_millis(300);
    let dir = tempfile::tempdir().unwrap();
    let parent_root = dir.path().join("parent");
    let gate = Gate::default();
    let components = passers(gate.clone());
    let parent = Kernel::create(
        &KernelConfig::new(&parent_root).with_send_deadline(deadline),
        components.clone(),
        EffectAdapterRegistry::default(),
        passing_floor(&components),
    )
    .unwrap();
    let _open = OpenOnDrop(vec![gate.clone()]);
    let runs = vec![
        parent
            .send("builder", "brief", json!({ "name": "to-reviewer" }))
            .unwrap(),
        parent
            .send("reviewer", "brief", json!({ "name": "to-builder" }))
            .unwrap(),
    ];
    assert!(gate.wait_entered(2));
    gate.open();
    assert!(eventually(|| waiting_to_leave(&parent).len() == 2));
    // The deadline parts them.
    assert!(parent.wait_idle(PATIENCE));
    parent.shutdown();
    assert!(given_up_in(&parent_root) >= 1);

    // The origin of a branch made with no wait of its own records the
    // default.
    let origin = Branch::create(
        &parent_root,
        dir.path().join("plain"),
        &BranchPlan::new("plain", runs.clone()),
    )
    .unwrap();
    assert_eq!(
        Duration::from_millis(origin.settings.wait_ms),
        DEFAULT_SEND_DEADLINE + REPLAY_WAIT_MARGIN
    );

    // A replay that waits the deadline and a margin: the same jam forms
    // on the branch, the deadline parts it, and the replay sees its
    // runs end.
    let patient_root = dir.path().join("patient");
    let (patient, finished) = replay_the_jam(
        &parent_root,
        &patient_root,
        &runs,
        deadline,
        deadline + Duration::from_secs(5),
        Duration::ZERO,
    );
    assert!(finished, "the jam was parted before the replay gave up");
    assert!(patient.wait_idle(PATIENCE));
    for run in &runs {
        assert_eq!(patient.run_status(run), Some(RunStatus::Succeeded));
    }
    assert!(given_up_in(&patient_root) >= 1);
    assert!(!records_of(&patient_root)
        .iter()
        .any(|record| matches!(record, RuntimeRecordV1::ReplayInterrupted { .. })));
    patient.shutdown();

    // A replay that waits less than a send may: it gives up while the
    // two are still waiting on each other, and its log says so. The jam
    // is parted all the same, a moment later.
    let hasty_root = dir.path().join("hasty");
    let (hasty, finished) = replay_the_jam(
        &parent_root,
        &hasty_root,
        &runs,
        deadline,
        Duration::from_millis(60),
        Duration::ZERO,
    );
    assert!(!finished, "the replay gave up before the deadline");
    assert!(hasty.wait_idle(PATIENCE));
    let interrupted: Vec<Vec<RunId>> = records_of(&hasty_root)
        .into_iter()
        .filter_map(|record| match record {
            RuntimeRecordV1::ReplayInterrupted { unfinished, .. } => Some(unfinished),
            _ => None,
        })
        .collect();
    assert_eq!(interrupted, vec![runs.clone()]);
    for run in &runs {
        assert_eq!(hasty.run_status(run), Some(RunStatus::Succeeded));
    }
    hasty.shutdown();

    // A jam that forms late. A send may wait 700 ms and the replay
    // waits 1.5 s, and the two come to wait on each other a second into
    // the replay. Counted from when the replay began to wait, 1.5 s
    // would be up before the deadline parted them. But the wait is for
    // nothing to be written, and something is: the two sends when the
    // jam forms, and the give-up 700 ms after.
    let late_root = dir.path().join("late");
    let began = Instant::now();
    let (late, finished) = replay_the_jam(
        &parent_root,
        &late_root,
        &runs,
        Duration::from_millis(700),
        Duration::from_millis(1_500),
        Duration::from_secs(1),
    );
    assert!(
        finished,
        "however late the jam forms, the deadline parts it first"
    );
    assert!(
        began.elapsed() >= Duration::from_millis(1_700),
        "the replay went on for longer than its wait"
    );
    for run in &runs {
        assert_eq!(late.run_status(run), Some(RunStatus::Succeeded));
    }
    assert!(given_up_in(&late_root) >= 1);
    assert!(!records_of(&late_root)
        .iter()
        .any(|record| matches!(record, RuntimeRecordV1::ReplayInterrupted { .. })));
}

/// Two of these pass a ball back and forth, counting down, and take
/// 50 ms over each pass.
fn pacers() -> Components {
    Components::new().with(
        "Pacer",
        Contract::new()
            .accepts_external(["serve"])
            .accepts(["ball"])
            .emits(["ball"]),
        |ctx: &mut ActivationCtx<'_>, message: &Incoming| -> Result<(), HandlerError> {
            std::thread::sleep(Duration::from_millis(50));
            let left = message.payload["left"].as_u64().unwrap_or(0);
            if left > 0 {
                ctx.emit("ball", json!({ "left": left - 1 }))?;
            }
            Ok(())
        },
    )
}

#[test]
fn a_replay_that_is_slow_but_moving_is_not_given_up() {
    let dir = tempfile::tempdir().unwrap();
    let (parent_root, branch_root) = (dir.path().join("parent"), dir.path().join("branch"));
    let components = pacers();
    let floor = Structure::new()
        .with_node(components.node("near", "Pacer").unwrap())
        .with_node(components.node("far", "Pacer").unwrap())
        .with_edge(EdgeSpec::new("near", "far", "over").carrying(["ball"]))
        .with_edge(EdgeSpec::new("far", "near", "back").carrying(["ball"]));
    let parent = Kernel::create(
        &KernelConfig::new(&parent_root),
        components.clone(),
        EffectAdapterRegistry::default(),
        floor,
    )
    .unwrap();
    // Two runs, one after the other. Each is fourteen passes of 50 ms:
    // 700 ms, with a record written at every pass.
    let mut runs = Vec::new();
    for _ in 0..2 {
        let run = parent.send("near", "serve", json!({ "left": 13 })).unwrap();
        assert!(parent.wait_until(PATIENCE, |model| {
            model.run_status(&run) == Some(RunStatus::Succeeded)
        }));
        runs.push(run);
    }
    parent.shutdown();

    // The replay may wait 600 ms. Each run takes longer than that, and
    // the second is not sent until the first has ended, so the replay
    // waits more than its 600 ms twice over. It is never idle for 600 ms,
    // though, and that is what the wait is for.
    let plan_for = BranchPlan::new("slow", runs.clone()).with_wait(Duration::from_millis(600));
    Branch::create(&parent_root, &branch_root, &plan_for).unwrap();
    let branch = Branch::open(
        &KernelConfig::new(&branch_root),
        &parent_root,
        components,
        EffectAdapterRegistry::default(),
        EffectAdapterRegistry::default(),
    )
    .unwrap();
    let began = Instant::now();
    let report = branch.replay().unwrap();
    assert!(
        began.elapsed() >= Duration::from_millis(1_300),
        "the replay took {:?}",
        began.elapsed()
    );
    assert!(report.follow.reproduced(), "{}", report.follow);
    for run in &runs {
        assert_eq!(branch.run_status(run), Some(RunStatus::Succeeded));
    }
    assert!(!records_of(&branch_root)
        .iter()
        .any(|record| matches!(record, RuntimeRecordV1::ReplayInterrupted { .. })));
}
