//! What the host can do to a node and a run that is not a structural
//! change: pause, drain and resume a node, cancel a run, and send a
//! set-aside message again. Each is one record.

mod support;

use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use graphreact_kernel::{
    flow_view, read_model, ActivationCtx, Branch, BranchPlan, Changeset, Components, Contract,
    ControlError, HandlerError, HostHold, Incoming, Kernel, KernelConfig, NoRoom, ReplayError,
    ResendError, SendError, Structure, Submission, DEFAULT_STEP_CAP, EFFECT,
};
use graphreact_persistence::{
    DeadLetterCause, EffectAdapterRegistry, MessageId, NodeControl, RunId, RunStatus,
    RuntimeRecordV1,
};
use serde_json::{json, Value};
use support::{
    crew_floor, crew_replacement, crew_with, eventually, noted, with_caller, AnswerOnDrop, Desk,
    Flaky, Gate, OpenOnDrop, PATIENCE,
};

/// A kernel on the crew's floor with a caller beside it, and handles on
/// what its nodes wait at.
struct Rig {
    // The two guards come first. A struct's fields are dropped in the
    // order they are written, and the kernel cannot stop while one of
    // its handlers waits at a gate or one of its calls at the desk. If a
    // test fails part-way, the guards let those go before the kernel is
    // dropped, so the test fails instead of hanging.
    _answer: AnswerOnDrop,
    _open: OpenOnDrop,
    kernel: Kernel,
    dir: tempfile::TempDir,
    desk: Desk,
    flaky: Arc<Flaky>,
    /// Where a job that says to wait is held.
    gate: Gate,
}

fn components(gate: &Gate) -> Components {
    with_caller(crew_with(gate))
}

fn registry(desk: &Desk, flaky: &Arc<Flaky>) -> EffectAdapterRegistry {
    let mut registry = EffectAdapterRegistry::default();
    registry.register("desk", Arc::new(desk.clone()));
    registry.register("flaky", flaky.clone());
    registry
}

fn floor(queue: u32, funder: Option<&str>) -> Structure {
    let gate = Gate::default();
    crew_floor(queue, funder).with_node(components(&gate).node("caller", "Caller").unwrap())
}

fn rig_at(root: &Path, queue: u32, funder: Option<&str>) -> (Kernel, Desk, Arc<Flaky>, Gate) {
    let (desk, flaky, gate) = (Desk::default(), Arc::new(Flaky::default()), Gate::default());
    let kernel = Kernel::create(
        &KernelConfig::new(root),
        components(&gate),
        registry(&desk, &flaky),
        floor(queue, funder),
    )
    .unwrap();
    (kernel, desk, flaky, gate)
}

fn rig(queue: u32, funder: Option<&str>) -> Rig {
    let dir = tempfile::tempdir().unwrap();
    let (kernel, desk, flaky, gate) = rig_at(dir.path(), queue, funder);
    Rig {
        _answer: AnswerOnDrop(desk.clone()),
        _open: OpenOnDrop(vec![gate.clone(), flaky.gate.clone()]),
        dir,
        kernel,
        desk,
        flaky,
        gate,
    }
}

fn job(kernel: &Kernel, said: Value) -> RunId {
    kernel.send("worker", "job", said).unwrap()
}

fn ended(kernel: &Kernel, run: &RunId) -> Option<RunStatus> {
    assert!(kernel.wait_until(PATIENCE, |model| {
        model.run_status(run).is_some_and(RunStatus::is_terminal)
    }));
    kernel.run_status(run)
}

/// Send `count` bad jobs, one after the other, and wait for each to fail.
fn fail(kernel: &Kernel, count: usize) -> Vec<RunId> {
    (0..count)
        .map(|index| {
            let run = job(
                kernel,
                json!({ "name": format!("bad-{index}"), "bad": true }),
            );
            assert_eq!(ended(kernel, &run), Some(RunStatus::Failed));
            run
        })
        .collect()
}

fn done(kernel: &Kernel) -> Vec<Value> {
    noted(kernel, "worker", "done")
}

/// What the host did to nodes, as the log has it.
fn controls(log: &[RuntimeRecordV1]) -> Vec<(String, NodeControl)> {
    log.iter()
        .filter_map(|record| match record {
            RuntimeRecordV1::NodeControlled {
                node_id, control, ..
            } => Some((node_id.clone(), *control)),
            _ => None,
        })
        .collect()
}

fn completions(log: &[RuntimeRecordV1]) -> usize {
    log.iter()
        .filter(|record| matches!(record, RuntimeRecordV1::EffectCompleted { .. }))
        .count()
}

fn dispatches(log: &[RuntimeRecordV1]) -> usize {
    log.iter()
        .filter(|record| matches!(record, RuntimeRecordV1::EffectDispatched { .. }))
        .count()
}

fn waiting_sends(kernel: &Kernel) -> usize {
    let mut waiting = 0;
    kernel.wait_until(Duration::ZERO, |model| {
        waiting = model.waiting_sends().count();
        true
    });
    waiting
}

fn hold_of(kernel: &Kernel, node: &str) -> HostHold {
    let mut hold = HostHold::Open;
    kernel.wait_until(Duration::ZERO, |model| {
        hold = model.host_hold(node);
        true
    });
    hold
}

/// Whether the model calls a node full, and why it takes nothing more.
fn no_room(kernel: &Kernel, node: &str) -> (bool, Option<NoRoom>) {
    let mut found = (false, None);
    kernel.wait_until(Duration::ZERO, |model| {
        found = (model.is_full(node), model.no_room(node));
        true
    });
    found
}

fn suspended(kernel: &Kernel, node: &str) -> bool {
    let mut suspended = false;
    kernel.wait_until(Duration::ZERO, |model| {
        suspended = model.suspension(node).is_some();
        true
    });
    suspended
}

#[test]
fn a_paused_node_handles_nothing_and_still_takes_mail_until_it_is_full() {
    let Rig {
        dir, kernel, desk, ..
    } = &rig(2, None);
    // A job that asks the desk something is in hand when the node is
    // paused.
    let asking = job(kernel, json!({ "name": "a", "ask": true }));
    assert!(desk.wait_asked("a"));
    kernel.pause_node("worker").unwrap();
    // One record, and no structural change.
    let log = kernel.log().unwrap();
    assert!(matches!(
        log.last(),
        Some(RuntimeRecordV1::NodeControlled { node_id, control: NodeControl::Pause, .. })
            if node_id == "worker"
    ));
    assert_eq!(kernel.version(), 1);

    // The answer comes. It is recorded, and it waits: a paused node
    // handles nothing, not even an answer on what it has in hand.
    desk.answer("a");
    assert!(eventually(|| completions(&kernel.log().unwrap()) == 1));
    std::thread::sleep(Duration::from_millis(200));
    assert_eq!(noted(kernel, "worker", "answered"), Vec::<Value>::new());
    assert_eq!(kernel.run_status(&asking), Some(RunStatus::Running));

    // Mail still enters its queue, until that is at its limit. Then the
    // host is refused, and told that the node is paused: a node the
    // host paused is not full.
    let queued = [
        job(kernel, json!({ "name": "b" })),
        job(kernel, json!({ "name": "c" })),
    ];
    let refused = kernel.send("worker", "job", json!({ "name": "d" }));
    assert!(matches!(&refused, Err(SendError::Paused(node)) if node == "worker"));
    assert!(refused.unwrap_err().to_string().contains("is paused"));
    assert_eq!(no_room(kernel, "worker"), (false, Some(NoRoom::Paused)));
    let view = flow_view(dir.path()).unwrap();
    assert!(view.nodes["worker"].paused && !view.nodes["worker"].draining);
    assert_eq!(view.nodes["worker"].queue_depth, 2);
    assert_eq!(done(kernel), [json!("a")]);
    // With nothing else to do the kernel is idle: that mail stays where
    // it is until the node is resumed.
    assert!(kernel.wait_idle(PATIENCE));
    // Pausing it again would change nothing, and is refused.
    assert!(matches!(
        kernel.pause_node("worker"),
        Err(ControlError::Already { node, state: "paused" }) if node == "worker"
    ));

    // Resumed, it handles all of it, oldest first.
    kernel.resume_node("worker").unwrap();
    for run in queued.iter().chain([&asking]) {
        assert_eq!(ended(kernel, run), Some(RunStatus::Succeeded));
    }
    assert_eq!(done(kernel), [json!("a"), json!("b"), json!("c")]);
    assert_eq!(noted(kernel, "worker", "answered").len(), 1);
    assert_eq!(
        controls(&kernel.log().unwrap()),
        [
            ("worker".to_owned(), NodeControl::Pause),
            ("worker".to_owned(), NodeControl::Resume)
        ]
    );
    // There is nothing left to resume, and no such node as `nobody`.
    assert!(matches!(
        kernel.resume_node("worker"),
        Err(ControlError::NotStopped(node)) if node == "worker"
    ));
    assert!(matches!(
        kernel.pause_node("nobody"),
        Err(ControlError::UnknownNode(node)) if node == "nobody"
    ));
    assert_eq!(controls(&kernel.log().unwrap()).len(), 2);
    assert_eq!(kernel.version(), 1);
}

#[test]
fn a_draining_node_finishes_what_it_has_and_takes_in_nothing_new() {
    let Rig {
        dir, kernel, gate, ..
    } = &rig(2, None);
    // One job in hand, held at the gate, and one in the queue, which
    // has room for another.
    let in_hand = job(kernel, json!({ "name": "w", "wait": true }));
    assert!(gate.wait_entered(1));
    let queued = job(kernel, json!({ "name": "q" }));
    kernel.drain_node("worker").unwrap();
    assert_eq!(hold_of(kernel, "worker"), HostHold::Draining);

    // It takes in nothing new, though it has room. The host is refused,
    // and told that the node is draining and not that it is full. A
    // node's send waits to leave.
    let refused = kernel.send("worker", "job", json!({ "name": "x" }));
    assert!(matches!(&refused, Err(SendError::Draining(node)) if node == "worker"));
    assert!(refused.unwrap_err().to_string().contains("is draining"));
    assert_eq!(no_room(kernel, "worker"), (false, Some(NoRoom::Draining)));
    let fed = kernel
        .send("feeder", "feed", json!({ "name": "f" }))
        .unwrap();
    assert!(eventually(|| waiting_sends(kernel) == 1));
    let view = flow_view(dir.path()).unwrap();
    assert!(view.nodes["worker"].draining && !view.nodes["worker"].paused);
    assert_eq!(view.nodes["worker"].queue_depth, 1);

    // It handles what it has in hand and in its queue.
    gate.open();
    for run in [&in_hand, &queued] {
        assert_eq!(ended(kernel, run), Some(RunStatus::Succeeded));
    }
    assert_eq!(done(kernel), [json!("w"), json!("q")]);
    // Empty now, it stays closed.
    std::thread::sleep(Duration::from_millis(200));
    assert_eq!(waiting_sends(kernel), 1);
    assert_eq!(kernel.run_status(&fed), Some(RunStatus::Running));
    assert_eq!(kernel.mailbox_len("worker"), 0);
    assert!(matches!(
        kernel.send("worker", "job", json!({ "name": "y" })),
        Err(SendError::Draining(_))
    ));
    assert!(matches!(
        kernel.drain_node("worker"),
        Err(ControlError::Already {
            state: "draining",
            ..
        })
    ));

    // Paused instead, it takes mail again, and still handles none.
    kernel.pause_node("worker").unwrap();
    assert!(eventually(|| waiting_sends(kernel) == 0));
    assert_eq!(kernel.mailbox_len("worker"), 1);
    std::thread::sleep(Duration::from_millis(200));
    assert_eq!(done(kernel).len(), 2);
    // Resumed, it is as it was before any of this.
    kernel.resume_node("worker").unwrap();
    assert_eq!(ended(kernel, &fed), Some(RunStatus::Succeeded));
    assert_eq!(done(kernel), [json!("w"), json!("q"), json!("f")]);
    assert_eq!(hold_of(kernel, "worker"), HostHold::Open);
    let after = job(kernel, json!({ "name": "z" }));
    assert_eq!(ended(kernel, &after), Some(RunStatus::Succeeded));
}

#[test]
fn resuming_a_draining_node_lets_in_what_was_waiting_to_get_in() {
    let Rig { kernel, .. } = &rig(2, None);
    kernel.drain_node("worker").unwrap();
    let fed = kernel
        .send("feeder", "feed", json!({ "name": "f" }))
        .unwrap();
    assert!(eventually(|| waiting_sends(kernel) == 1));
    kernel.resume_node("worker").unwrap();
    assert_eq!(ended(kernel, &fed), Some(RunStatus::Succeeded));
    assert_eq!(waiting_sends(kernel), 0);
    assert_eq!(done(kernel), [json!("f")]);
}

#[test]
fn the_host_resumes_a_suspended_node_whoever_funds_it() {
    // The lead funds the worker, and does nothing when it is told.
    let Rig { kernel, .. } = &rig(2, Some("lead"));
    fail(kernel, 3);
    assert!(suspended(kernel, "worker"));
    let waiting = job(kernel, json!({ "name": "g" }));
    kernel.resume_node("worker").unwrap();
    assert_eq!(ended(kernel, &waiting), Some(RunStatus::Succeeded));
    assert!(!suspended(kernel, "worker"));
    assert_eq!(
        controls(&kernel.log().unwrap()),
        [("worker".to_owned(), NodeControl::Resume)]
    );
    // Its count of failures began again.
    fail(kernel, 2);
    assert!(!suspended(kernel, "worker"));
}

#[test]
fn a_node_that_takes_a_paused_nodes_id_is_not_paused() {
    let Rig { kernel, .. } = &rig(2, None);
    kernel.pause_node("worker").unwrap();
    assert_eq!(hold_of(kernel, "worker"), HostHold::Paused);
    // The pause was of the node that is gone, not of its id.
    mend(kernel);
    assert_eq!(hold_of(kernel, "worker"), HostHold::Open);
    let run = job(kernel, json!({ "name": "g" }));
    assert_eq!(ended(kernel, &run), Some(RunStatus::Succeeded));
    assert_eq!(done(kernel), [json!("g")]);
}

/// The record that cancelled a run: the messages it set aside.
fn cancelled(log: &[RuntimeRecordV1], run: &RunId) -> Option<Vec<MessageId>> {
    log.iter().find_map(|record| match record {
        RuntimeRecordV1::RunCancelled {
            run_id,
            dead_lettered,
            ..
        } if run_id == run => Some(dead_lettered.clone()),
        _ => None,
    })
}

#[test]
fn cancelling_a_run_sets_its_mail_aside_frees_its_seats_cancels_its_timers_and_asks_its_calls_to_stop(
) {
    let Rig {
        dir, kernel, desk, ..
    } = &rig(2, None);
    // One run. The feeder sends two jobs. The first has the worker's
    // one seat, with a timer set and a call out. The second waits in
    // the worker's queue.
    let run = kernel
        .send(
            "feeder",
            "feed",
            json!({ "name": "j1", "ask": true, "nap_ms": 400, "then": { "name": "j2" } }),
        )
        .unwrap();
    assert!(desk.wait_asked("j1"));
    assert!(eventually(|| dispatches(&kernel.log().unwrap()) == 2));
    // A job of another run waits behind them.
    let other = job(kernel, json!({ "name": "o" }));
    assert_eq!(kernel.run_status(&run), Some(RunStatus::Running));

    kernel.cancel_run(&run).unwrap();
    assert_eq!(kernel.run_status(&run), Some(RunStatus::Cancelled));
    // One record. The job that was waiting is set aside in it, by id.
    let set_aside = cancelled(&kernel.log().unwrap(), &run).unwrap();
    assert_eq!(set_aside.len(), 1);
    let letters = kernel.dead_letters();
    assert_eq!(letters.len(), 1);
    assert_eq!(letters[0].message_id, set_aside[0]);
    assert_eq!(letters[0].reason, "run cancelled by the host");

    // Its seat is free at once, though its call is still out: the other
    // run's job is done.
    assert_eq!(ended(kernel, &other), Some(RunStatus::Succeeded));
    assert_eq!(done(kernel), [json!("j1"), json!("o")]);
    // The call was asked to stop.
    assert!(eventually(|| desk.cancelled() == 1));
    // Its timer went with it. Well past when it was due, it has not
    // fired, and the call is all that is left of the run.
    std::thread::sleep(Duration::from_millis(600));
    assert_eq!(noted(kernel, "worker", "woke"), Vec::<Value>::new());
    assert!(kernel.wait_until(Duration::ZERO, |model| model.pending_effects().len() == 1));

    // The call comes back all the same. That is recorded, and its
    // result is set aside: a cancelled run is sent nothing further.
    desk.answer("j1");
    assert!(eventually(|| kernel.dead_letters().len() == 2));
    let result = kernel.dead_letters().remove(1);
    assert_eq!(result.reason, "its run was cancelled by the host");
    assert!(kernel.log().unwrap().iter().any(|record| matches!(
        record,
        RuntimeRecordV1::MessageDeadLettered { message_id, cause: DeadLetterCause::RunStopped, .. }
            if *message_id == result.message_id
    )));
    assert!(kernel.wait_idle(PATIENCE));
    assert_eq!(noted(kernel, "worker", "answered"), Vec::<Value>::new());
    assert_eq!(kernel.run_status(&run), Some(RunStatus::Cancelled));

    // A run that has ended cannot be cancelled, however it ended, and
    // nor can one the store does not know.
    let records = kernel.log().unwrap().len();
    assert!(matches!(
        kernel.cancel_run(&run),
        Err(ControlError::RunEnded {
            status: RunStatus::Cancelled,
            ..
        })
    ));
    assert!(matches!(
        kernel.cancel_run(&other),
        Err(ControlError::RunEnded {
            status: RunStatus::Succeeded,
            ..
        })
    ));
    assert!(matches!(
        kernel.cancel_run(&RunId::new()),
        Err(ControlError::UnknownRun(_))
    ));
    assert_eq!(kernel.log().unwrap().len(), records);
    // The log reads back the same.
    let model = read_model(dir.path()).unwrap();
    assert_eq!(model.run_status(&run), Some(RunStatus::Cancelled));
    assert!(model.is_cancelled(&run) && model.is_stopped(&run));
    assert!(model.seats("worker").is_empty());
    assert!(model.pending_effects().is_empty());
}

#[test]
fn an_activation_in_progress_when_its_run_is_cancelled_commits_nothing() {
    let Rig { kernel, gate, .. } = &rig(2, None);
    let run = job(kernel, json!({ "name": "w", "wait": true }));
    assert!(gate.wait_entered(1));
    kernel.cancel_run(&run).unwrap();
    // Its input is set aside by the record that cancels the run.
    let set_aside = cancelled(&kernel.log().unwrap(), &run).unwrap();
    assert_eq!(set_aside.len(), 1);
    let records = kernel.log().unwrap().len();
    // The handler finishes. Its work is discarded.
    gate.open();
    assert!(eventually(|| !kernel.is_running("worker")));
    assert_eq!(done(kernel), Vec::<Value>::new());
    assert_eq!(kernel.log().unwrap().len(), records);
    assert_eq!(kernel.run_status(&run), Some(RunStatus::Cancelled));
    // The node is free for other work.
    let after = job(kernel, json!({ "name": "z" }));
    assert_eq!(ended(kernel, &after), Some(RunStatus::Succeeded));
    assert_eq!(kernel.fault(), None);
}

#[test]
fn a_failed_attempt_of_a_cancelled_run_is_not_tried_again() {
    let Rig { kernel, flaky, .. } = &rig(2, None);
    // A call that may be tried five times. Its first attempt is out,
    // held at the adapter's gate, and it will fail.
    let run = kernel
        .send(
            "caller",
            "call",
            json!({ "name": "c", "fail": 9, "attempts": 5, "wait_ms": 10, "wait": true }),
        )
        .unwrap();
    assert!(flaky.gate.wait_entered(1));
    kernel.cancel_run(&run).unwrap();
    flaky.gate.open();
    // The attempt fails. Nothing waits for the run, so that settles the
    // effect: it is not tried again.
    assert!(eventually(|| completions(&kernel.log().unwrap()) == 1));
    assert!(kernel.wait_idle(PATIENCE));
    std::thread::sleep(Duration::from_millis(200));
    let log = kernel.log().unwrap();
    assert_eq!(dispatches(&log), 1);
    assert!(!log
        .iter()
        .any(|record| matches!(record, RuntimeRecordV1::EffectAttemptFailed { .. })));
    assert_eq!(flaky.calls("c"), 1);
    assert_eq!(noted(kernel, "caller", "failed"), Vec::<Value>::new());
}

/// Put a mender in the worker's place, as the host.
fn mend(kernel: &Kernel) {
    kernel
        .door()
        .submit(Submission::new(crew_replacement(), "test", "a mender"))
        .unwrap();
}

#[test]
fn a_set_aside_message_is_sent_again_as_work_in_a_run_of_its_own() {
    let Rig { dir, kernel, .. } = &rig(2, None);
    // A job the worker fails is set aside. It is not the first message
    // the log has, nor the last.
    let before = job(kernel, json!({ "name": "g0" }));
    assert_eq!(ended(kernel, &before), Some(RunStatus::Succeeded));
    let failed = fail(kernel, 1).remove(0);
    let letter = kernel.dead_letters().remove(0);
    let after = job(kernel, json!({ "name": "g1" }));
    assert_eq!(ended(kernel, &after), Some(RunStatus::Succeeded));
    // The worker is replaced by one that does every job.
    mend(kernel);

    let again = kernel.resend(&letter.message_id).unwrap();
    assert_eq!(ended(kernel, &again), Some(RunStatus::Succeeded));
    assert_eq!(done(kernel), [json!("bad-0")]);
    // One record, which carries the message and names the first. The
    // message is the body of the first under a new id, in a new run.
    let log = kernel.log().unwrap();
    let (message, step_cap, original, original_run) = log
        .iter()
        .find_map(|record| match record {
            RuntimeRecordV1::MessageResent {
                message,
                step_cap,
                original,
                original_run,
            } => Some((
                message.clone(),
                *step_cap,
                original.clone(),
                original_run.clone(),
            )),
            _ => None,
        })
        .unwrap();
    assert_eq!((&original, &original_run), (&letter.message_id, &failed));
    assert_ne!(message.id, letter.message_id);
    assert_eq!(message.run_id, again);
    assert_ne!(again, failed);
    assert_eq!(message.to, "worker");
    assert_eq!(message.message_type, "job");
    assert_eq!(message.payload, json!({ "name": "bad-0", "bad": true }));
    assert_eq!(step_cap, DEFAULT_STEP_CAP);
    // The run it was first part of stays as it ended, and the message
    // stays set aside.
    assert_eq!(kernel.run_status(&failed), Some(RunStatus::Failed));
    assert_eq!(kernel.dead_letters(), vec![letter.clone()]);

    // It can be sent again, as often as the host likes.
    let third = kernel.resend(&letter.message_id).unwrap();
    assert_eq!(ended(kernel, &third), Some(RunStatus::Succeeded));
    let model = read_model(dir.path()).unwrap();
    assert_eq!(model.resent(&letter.message_id), [again, third]);
    assert_eq!(model.resent(&message.id), Vec::<RunId>::new());
}

#[test]
fn sending_again_is_refused_and_nothing_is_written_where_the_message_could_not_be_delivered() {
    let Rig { kernel, .. } = &rig(2, None);
    let handled = job(kernel, json!({ "name": "g" }));
    assert_eq!(ended(kernel, &handled), Some(RunStatus::Succeeded));
    fail(kernel, 1);
    let letter = kernel.dead_letters().remove(0);
    let records = || kernel.log().unwrap().len();

    // Only a set-aside message can be sent again.
    let before = records();
    let unknown = MessageId::new();
    assert!(matches!(
        kernel.resend(&unknown),
        Err(ResendError::NotSetAside(id)) if id == unknown
    ));
    // Its node takes no more: paused, with its seat and its queue taken.
    // The error says paused, not full.
    kernel.pause_node("worker").unwrap();
    for name in ["a", "b", "c"] {
        job(kernel, json!({ "name": name }));
    }
    let before_full = records();
    assert!(matches!(
        kernel.resend(&letter.message_id),
        Err(ResendError::Paused(node)) if node == "worker"
    ));
    assert_eq!(records(), before_full);
    assert!(before_full > before);

    // Its node no longer takes the type by the route it came by: a
    // stranger has the id now, and takes no jobs from outside.
    let stranger = crew_with(&Gate::default())
        .node("worker", "Stranger")
        .unwrap();
    kernel
        .door()
        .submit(Submission::new(
            Changeset::new().remove_node("worker").add_node(stranger),
            "test",
            "a stranger in its place",
        ))
        .unwrap();
    let before = records();
    assert!(matches!(
        kernel.resend(&letter.message_id),
        Err(ResendError::NotAccepted { node, message_type })
            if node == "worker" && message_type == "job"
    ));
    // Its node is gone.
    kernel
        .door()
        .submit(Submission::new(
            Changeset::new().remove_node("worker"),
            "test",
            "nobody in its place",
        ))
        .unwrap();
    assert!(matches!(
        kernel.resend(&letter.message_id),
        Err(ResendError::TargetGone(node)) if node == "worker"
    ));
    assert_eq!(records(), before + 1, "the removal, and nothing else");
}

#[test]
fn an_answer_that_was_set_aside_is_sent_again_as_work_and_needs_a_seat() {
    let Rig {
        dir, kernel, desk, ..
    } = &rig(2, None);
    // A call is out when its run is cancelled. Its answer comes back
    // and is set aside.
    let run = job(kernel, json!({ "name": "j", "ask": true }));
    assert!(desk.wait_asked("j"));
    kernel.cancel_run(&run).unwrap();
    desk.answer("j");
    assert!(eventually(|| kernel.dead_letters().len() == 1));
    let letter = kernel.dead_letters().remove(0);

    // Sent again, it is what it was: an answer, from where answers
    // come. The item it answered is gone, so now it is work of its own,
    // and takes a seat like any.
    let again = kernel.resend(&letter.message_id).unwrap();
    assert_eq!(ended(kernel, &again), Some(RunStatus::Succeeded));
    assert_eq!(
        noted(kernel, "worker", "answered"),
        [json!({ "name": "j" })]
    );
    let model = read_model(dir.path()).unwrap();
    let sent = kernel
        .log()
        .unwrap()
        .into_iter()
        .find_map(|record| match record {
            RuntimeRecordV1::MessageResent { message, .. } => Some(message),
            _ => None,
        })
        .unwrap();
    assert_eq!(sent.from, EFFECT);
    let passage = model.passage(&sent.id).unwrap();
    assert!(passage.seated_at_ms.is_some() && passage.freed_at_ms.is_some());
}

#[test]
fn word_that_a_send_was_dropped_with_its_target_cannot_be_sent_again() {
    // The worker takes one job and has no room for another to wait.
    let Rig { kernel, desk, .. } = &rig(0, None);
    job(kernel, json!({ "name": "busy", "ask": true }));
    assert!(desk.wait_asked("busy"));
    let fed = kernel
        .send("feeder", "feed", json!({ "name": "f" }))
        .unwrap();
    assert!(eventually(|| waiting_sends(kernel) == 1));
    // The feeder is paused, the worker removed. The feeder is told its
    // send was dropped, by word that is worked out from the change
    // record and is in no record of its own. It does not handle it.
    kernel.pause_node("feeder").unwrap();
    let receipt = kernel
        .door()
        .submit(Submission::new(
            Changeset::new().remove_node("worker"),
            "test",
            "take the worker out",
        ))
        .unwrap();
    assert_eq!(receipt.undelivered.len(), 1);
    // The run is cancelled, which sets that word aside.
    kernel.cancel_run(&fed).unwrap();
    let word = cancelled(&kernel.log().unwrap(), &fed).unwrap().remove(0);
    assert!(kernel
        .dead_letters()
        .iter()
        .any(|letter| letter.message_id == word));

    // It cannot be sent again: its body is nowhere in the log to read.
    let records = kernel.log().unwrap().len();
    match kernel.resend(&word) {
        Err(ResendError::BodyUnreadable { message, detail }) => {
            assert_eq!(message, word);
            assert!(detail.contains("no record holds it"), "{detail}");
        }
        other => panic!("expected the body to be unreadable, got {other:?}"),
    }
    assert_eq!(kernel.log().unwrap().len(), records);
}

/// Make a branch of `parent` for these runs, open it, and replay.
///
/// A plan that does not say how long its replay may wait is given ten
/// seconds, where a branch has eleven minutes unless told otherwise. A
/// replay that is stuck then fails its test soon.
fn replay(parent: &Path, root: &Path, plan_for: &BranchPlan) -> (Kernel, Result<(), ReplayError>) {
    let mut plan_for = plan_for.clone();
    if plan_for.wait == graphreact_kernel::DEFAULT_REPLAY_WAIT {
        plan_for.wait = Duration::from_secs(10);
    }
    let plan_for = &plan_for;
    Branch::create(parent, root, plan_for).unwrap();
    let (desk, flaky, gate) = (Desk::default(), Arc::new(Flaky::default()), Gate::default());
    gate.open();
    desk.answer_everyone();
    let branch = Branch::open(
        &KernelConfig::new(root),
        parent,
        components(&gate),
        registry(&desk, &flaky),
        EffectAdapterRegistry::default(),
    )
    .unwrap();
    let replayed = branch.replay().map(|_| ());
    (branch, replayed)
}

/// A parent whose host paused the worker between two jobs and resumed
/// it while the second waited, and cancelled a third run while its call
/// was out. Returns the three runs.
fn parent_with_controls(parent: &Kernel, desk: &Desk) -> [RunId; 3] {
    let first = job(parent, json!({ "name": "a" }));
    assert_eq!(ended(parent, &first), Some(RunStatus::Succeeded));
    parent.pause_node("worker").unwrap();
    let second = job(parent, json!({ "name": "b" }));
    parent.resume_node("worker").unwrap();
    assert_eq!(ended(parent, &second), Some(RunStatus::Succeeded));
    let third = job(parent, json!({ "name": "c", "ask": true }));
    assert!(desk.wait_asked("c"));
    parent.cancel_run(&third).unwrap();
    desk.answer("c");
    assert!(eventually(|| parent.dead_letters().len() == 1));
    assert!(parent.wait_idle(PATIENCE));
    [first, second, third]
}

#[test]
fn a_replay_that_is_following_does_what_the_host_did_where_the_recording_has_it() {
    let dir = tempfile::tempdir().unwrap();
    let parent_root = dir.path().join("parent");
    let (parent, desk, _flaky, _gate) = rig_at(&parent_root, 2, None);
    let _answer = AnswerOnDrop(desk.clone());
    let [first, second, third] = parent_with_controls(&parent, &desk);
    // The pause and the resume fell while the first two runs were
    // going. They are in the recording, where they fell: the second job
    // arrived between them.
    let recording = parent.recording(&[first.clone(), second.clone()]).unwrap();
    assert_eq!(recording.host_controls(), 2);
    let kinds: Vec<&str> = recording
        .records()
        .iter()
        .map(|record| match record {
            RuntimeRecordV1::RunStarted { .. } => "started",
            RuntimeRecordV1::ActivationCommitted(_) => "committed",
            RuntimeRecordV1::NodeControlled {
                control: NodeControl::Pause,
                ..
            } => "paused",
            RuntimeRecordV1::NodeControlled {
                control: NodeControl::Resume,
                ..
            } => "resumed",
            _ => "other",
        })
        .collect();
    assert_eq!(
        kinds,
        [
            "started",
            "committed",
            "paused",
            "started",
            "resumed",
            "committed"
        ]
    );
    // A cancel of a chosen run is a record of that run, wherever it
    // falls.
    let with_cancel = parent.recording(std::slice::from_ref(&third)).unwrap();
    assert_eq!(with_cancel.host_controls(), 1);
    assert!(with_cancel.records().iter().any(
        |record| matches!(record, RuntimeRecordV1::RunCancelled { run_id, .. } if *run_id == third)
    ));
    // Even where it is the last thing that happened to the run: a
    // message that a paused node never handled.
    parent.pause_node("stranger").unwrap();
    let fourth = parent
        .send("stranger", "resume", json!({ "node": "nobody" }))
        .unwrap();
    parent.cancel_run(&fourth).unwrap();
    let last_of_all = parent.recording(std::slice::from_ref(&fourth)).unwrap();
    assert_eq!(last_of_all.records().len(), 2, "its arrival and its cancel");
    assert_eq!(last_of_all.host_controls(), 1);
    // A pause that no record of a chosen run comes after did not fall
    // while they were going, and is no part of their recording. Nor is
    // the cancel of a run that is not chosen, though that is counted.
    parent.pause_node("lead").unwrap();
    let fifth = job(&parent, json!({ "name": "e" }));
    assert_eq!(ended(&parent, &fifth), Some(RunStatus::Succeeded));
    let around = parent
        .recording(&[first.clone(), second.clone(), fifth.clone()])
        .unwrap();
    assert!(!around
        .records()
        .iter()
        .any(|record| matches!(record, RuntimeRecordV1::RunCancelled { .. })));
    // Two pauses and a resume of nodes in it, and two cancels beside it.
    assert_eq!(
        controls(around.records()).len(),
        4,
        "the worker's two, the stranger's and the lead's"
    );
    assert_eq!(around.host_controls(), 6);
    // For the first two runs alone, all that came after the second is
    // no part of the recording, and is not counted.
    let recording = parent.recording(&[first.clone(), second.clone()]).unwrap();
    assert_eq!(
        controls(recording.records()),
        [
            ("worker".to_owned(), NodeControl::Pause),
            ("worker".to_owned(), NodeControl::Resume)
        ]
    );
    assert_eq!(recording.host_controls(), 2);
    parent.shutdown();

    // Replayed, the worker is paused and resumed where it was, by one
    // record each as the host's own are, and the check has nothing left
    // to count.
    let followed_root = dir.path().join("followed");
    let (branch, replayed) = replay(
        &parent_root,
        &followed_root,
        &BranchPlan::new("no change", [first.clone(), second.clone()]),
    );
    replayed.unwrap();
    assert_eq!(
        controls(&branch.log().unwrap()),
        [
            ("worker".to_owned(), NodeControl::Pause),
            ("worker".to_owned(), NodeControl::Resume)
        ]
    );
    let followed = branch.followed().unwrap();
    assert!(followed.reproduced(), "{followed}");
    assert_eq!((followed.host_controls, followed.host_changes), (0, 0));
    assert_eq!(hold_of(&branch, "worker"), HostHold::Open);
    branch.shutdown();
    let check = Branch::check_reproduction(&parent_root, &followed_root).unwrap();
    assert!(check.reproduced());
    assert_eq!(check.host_controls, 0);

    // The cancelled run is cancelled here too, where it was: its answer
    // is set aside and never handled.
    let cancelled_root = dir.path().join("cancelled");
    let (branch, replayed) = replay(
        &parent_root,
        &cancelled_root,
        &BranchPlan::new("no change", [third.clone()]),
    );
    replayed.unwrap();
    assert_eq!(branch.run_status(&third), Some(RunStatus::Cancelled));
    // A cancelled run has ended though its call is still to come back,
    // and the recording has that too. The replay is not over until it
    // has written it: the answer is set aside by the time it returns.
    assert_eq!(branch.dead_letters().len(), 1);
    assert!(branch.followed().unwrap().reproduced());
    assert_eq!(noted(&branch, "worker", "answered"), Vec::<Value>::new());
    assert_eq!(
        cancelled(&branch.log().unwrap(), &third).map(|set_aside| set_aside.len()),
        Some(0)
    );
    assert_eq!(branch.dead_letters().len(), 1);
    branch.shutdown();
    let check = Branch::check_reproduction(&parent_root, &cancelled_root).unwrap();
    assert!(check.reproduced(), "{check}");
    assert_eq!(check.host_controls, 0);
}

#[test]
fn once_following_has_ended_nothing_the_host_did_is_applied_and_the_check_counts_it() {
    let dir = tempfile::tempdir().unwrap();
    let parent_root = dir.path().join("parent");
    let (parent, desk, _flaky, _gate) = rig_at(&parent_root, 2, None);
    let _answer = AnswerOnDrop(desk.clone());
    let [first, second, third] = parent_with_controls(&parent, &desk);
    parent.shutdown();

    // A replay that does not follow applies none of it. The worker is
    // never paused, the two jobs are done all the same, and the check
    // says what was left out.
    let free_root = dir.path().join("free");
    let (branch, replayed) = replay(
        &parent_root,
        &free_root,
        &BranchPlan::new("no change", [first.clone(), second.clone()]).without_following(),
    );
    replayed.unwrap();
    assert_eq!(controls(&branch.log().unwrap()), Vec::new());
    for run in [&first, &second] {
        assert_eq!(branch.run_status(run), Some(RunStatus::Succeeded));
    }
    let followed = branch.followed().unwrap();
    assert_eq!((followed.followed, followed.host_controls), (0, 2));
    branch.shutdown();
    // Read from the two stores, the replay matches the recording up to
    // the pause, which it does not have.
    let check = Branch::check_reproduction(&parent_root, &free_root).unwrap();
    assert!(!check.reproduced());
    assert_eq!((check.followed, check.host_controls), (2, 2));
    assert!(matches!(
        check
            .difference
            .as_ref()
            .and_then(|difference| difference.expected.as_ref()),
        Some(RuntimeRecordV1::NodeControlled {
            control: NodeControl::Pause,
            ..
        })
    ));
    assert!(check
        .to_string()
        .contains("2 time(s) during the recording that the replay did not apply"));

    // A cancelled run that is not followed is not cancelled: its answer
    // is handled, where the recording set it aside.
    let (branch, replayed) = replay(
        &parent_root,
        &dir.path().join("uncancelled"),
        &BranchPlan::new("no change", [third.clone()]).without_following(),
    );
    replayed.unwrap();
    assert_eq!(branch.run_status(&third), Some(RunStatus::Succeeded));
    assert_eq!(noted(&branch, "worker", "answered").len(), 1);
    assert_eq!(branch.followed().unwrap().host_controls, 1);
    branch.shutdown();
}

#[test]
fn a_replay_that_differed_applies_nothing_the_host_did_after_that() {
    let dir = tempfile::tempdir().unwrap();
    let parent_root = dir.path().join("parent");
    let (parent, _desk, _flaky, _gate) = rig_at(&parent_root, 2, None);
    // The recording: three failures suspend the worker, the host
    // resumes it, and it does a job.
    let mut runs = fail(&parent, 3);
    parent.resume_node("worker").unwrap();
    let good = job(&parent, json!({ "name": "g" }));
    assert_eq!(ended(&parent, &good), Some(RunStatus::Succeeded));
    runs.push(good);
    assert_eq!(parent.recording(&runs).unwrap().host_controls(), 1);
    parent.shutdown();

    // With no change, the replay follows all of it: the same failures
    // suspend the worker, the recorded resume is applied, and the job is
    // done.
    let (branch, replayed) = replay(
        &parent_root,
        &dir.path().join("same"),
        &BranchPlan::new("no change", runs.clone()),
    );
    replayed.unwrap();
    let followed = branch.followed().unwrap();
    assert!(followed.reproduced(), "{followed}");
    assert_eq!(followed.host_controls, 0);
    assert_eq!(
        controls(&branch.log().unwrap()),
        [("worker".to_owned(), NodeControl::Resume)]
    );
    assert!(!suspended(&branch, "worker"));
    branch.shutdown();

    // Under a mender the first job is done where the recording has it
    // fail. Following ends there. The resume that the recording has
    // later is not applied, and the check counts it.
    let (branch, replayed) = replay(
        &parent_root,
        &dir.path().join("mended"),
        &BranchPlan::new("a mender", runs.clone()).with_changeset(crew_replacement()),
    );
    replayed.unwrap();
    let followed = branch.followed().unwrap();
    assert_eq!(followed.followed, 1, "the first job's arrival");
    assert!(matches!(
        followed
            .difference
            .as_ref()
            .and_then(|difference| difference.found.as_ref()),
        Some(RuntimeRecordV1::ActivationCommitted(_))
    ));
    assert_eq!(followed.host_controls, 1);
    assert_eq!(controls(&branch.log().unwrap()), Vec::new());
    for run in &runs {
        assert_eq!(branch.run_status(run), Some(RunStatus::Succeeded));
    }
}

#[test]
fn a_recorded_pause_that_cannot_be_applied_here_ends_following() {
    let dir = tempfile::tempdir().unwrap();
    let parent_root = dir.path().join("parent");
    let (parent, _desk, _flaky, _gate) = rig_at(&parent_root, 2, None);
    // The recording: a job, the stranger paused, a job, the stranger
    // resumed, a job.
    let first = job(&parent, json!({ "name": "a" }));
    assert_eq!(ended(&parent, &first), Some(RunStatus::Succeeded));
    parent.pause_node("stranger").unwrap();
    let second = job(&parent, json!({ "name": "b" }));
    assert_eq!(ended(&parent, &second), Some(RunStatus::Succeeded));
    parent.resume_node("stranger").unwrap();
    let third = job(&parent, json!({ "name": "c" }));
    assert_eq!(ended(&parent, &third), Some(RunStatus::Succeeded));
    parent.shutdown();

    // The change under test takes the stranger away. The recording
    // pauses it next, and here there is no such node to pause. That is
    // a step that cannot be taken: following ends there, with nothing
    // written in its place, and the resume that comes later is not
    // applied either.
    let (branch, replayed) = replay(
        &parent_root,
        &dir.path().join("branch"),
        &BranchPlan::new("no stranger", [first, second.clone(), third.clone()])
            .with_changeset(Changeset::new().remove_node("stranger")),
    );
    replayed.unwrap();
    let followed = branch.followed().unwrap();
    assert_eq!(followed.followed, 2, "the first job and no more");
    let difference = followed.difference.clone().unwrap();
    assert!(matches!(
        &difference.expected,
        Some(RuntimeRecordV1::NodeControlled { node_id, control: NodeControl::Pause, .. })
            if node_id == "stranger"
    ));
    assert_eq!(difference.found, None);
    assert_eq!(followed.host_controls, 2);
    assert_eq!(controls(&branch.log().unwrap()), Vec::new());
    // The rest of the replay goes on without following.
    for run in [&second, &third] {
        assert_eq!(branch.run_status(run), Some(RunStatus::Succeeded));
    }
}

#[test]
fn a_message_sent_again_is_replayed_as_it_was_sent_again() {
    let dir = tempfile::tempdir().unwrap();
    let parent_root = dir.path().join("parent");
    let (parent, desk, _flaky, _gate) = rig_at(&parent_root, 2, None);
    let _answer = AnswerOnDrop(desk.clone());
    // An answer is set aside, and the host sends it again. Its run is
    // the recording.
    let run = job(&parent, json!({ "name": "j", "ask": true }));
    assert!(desk.wait_asked("j"));
    parent.cancel_run(&run).unwrap();
    desk.answer("j");
    assert!(eventually(|| parent.dead_letters().len() == 1));
    let letter = parent.dead_letters().remove(0).message_id;
    let again = parent.resend(&letter).unwrap();
    assert_eq!(ended(&parent, &again), Some(RunStatus::Succeeded));
    let sent = |log: Vec<RuntimeRecordV1>| {
        log.into_iter()
            .find_map(|record| match record {
                RuntimeRecordV1::MessageResent {
                    message, original, ..
                } => Some((message, original)),
                _ => None,
            })
            .unwrap()
    };
    let recorded = sent(parent.log().unwrap());
    parent.shutdown();

    // Replayed, the same record is written: the same message, naming
    // the same first. It is an answer, of a type the worker does not
    // take from outside, and it is judged by the route it first came
    // by, so it is handled here as it was there.
    let (branch, replayed) = replay(
        &parent_root,
        &dir.path().join("branch"),
        &BranchPlan::new("no change", [again.clone()]),
    );
    replayed.unwrap();
    assert_eq!(sent(branch.log().unwrap()), recorded);
    assert_eq!(recorded.1, letter);
    assert_eq!(branch.run_status(&again), Some(RunStatus::Succeeded));
    assert_eq!(noted(&branch, "worker", "answered").len(), 1);
    let followed = branch.followed().unwrap();
    assert!(followed.reproduced(), "{followed}");
}

#[test]
fn a_branch_keeps_suspension_and_the_count_of_failures_and_drops_the_hosts_pauses_and_drains() {
    let dir = tempfile::tempdir().unwrap();
    let (parent_root, branch_root) = (dir.path().join("parent"), dir.path().join("branch"));
    let (parent, _desk, _flaky, _gate) = rig_at(&parent_root, 2, None);
    // The worker is suspended by its own failures. The host pauses the
    // feeder and drains the lead.
    fail(&parent, 3);
    parent.pause_node("feeder").unwrap();
    parent.drain_node("lead").unwrap();
    // A run after all that, to branch at.
    let run = parent
        .send("stranger", "resume", json!({ "node": "nobody" }))
        .unwrap();
    assert_eq!(ended(&parent, &run), Some(RunStatus::Succeeded));
    parent.shutdown();
    let before = read_model(&parent_root).unwrap();
    assert_eq!(before.host_hold("feeder"), HostHold::Paused);
    assert_eq!(before.host_hold("lead"), HostHold::Draining);

    Branch::create(
        &parent_root,
        &branch_root,
        &BranchPlan::new("no change", [run]),
    )
    .unwrap();
    // The suspension came of the runs, and is kept, with the count.
    let model = read_model(&branch_root).unwrap();
    assert_eq!(model.suspension("worker").unwrap().failures, 3);
    assert_eq!(model.failures_in_a_row("worker"), 3);
    assert!(!model.works("worker"));
    // What the host did to nodes is the host's, and is not carried over.
    assert_eq!(model.host_hold("feeder"), HostHold::Open);
    assert_eq!(model.host_hold("lead"), HostHold::Open);
    assert!(model.works("feeder"));
}

#[test]
fn following_ends_where_the_recording_handles_a_message_at_a_node_that_is_not_working_here() {
    let dir = tempfile::tempdir().unwrap();
    let parent_root = dir.path().join("parent");
    let (parent, _desk, _flaky, parent_gate) = rig_at(&parent_root, 2, None);
    // The recording: a job that waits at the gate and is done, and then
    // another job.
    parent_gate.open();
    let slow = job(&parent, json!({ "name": "w", "wait": true }));
    assert_eq!(ended(&parent, &slow), Some(RunStatus::Succeeded));
    let good = job(&parent, json!({ "name": "g" }));
    assert_eq!(ended(&parent, &good), Some(RunStatus::Succeeded));
    parent.shutdown();

    // Replayed, the first job stands at the gate, and while it does the
    // host pauses the worker on the branch: a pause the recording does
    // not have. The first job is finished and the second arrives, as
    // recorded. The recording handles the second job next. Here it is
    // in the hand of a node that is not working, and no record would
    // ever show that. Following ends there, at once, and not when the
    // replay has waited as long as it may.
    let branch_root = dir.path().join("branch");
    Branch::create(
        &parent_root,
        &branch_root,
        &BranchPlan::new("no change", [slow.clone(), good.clone()])
            .with_wait(Duration::from_secs(3)),
    )
    .unwrap();
    let (desk, flaky, gate) = (Desk::default(), Arc::new(Flaky::default()), Gate::default());
    let branch = Branch::open(
        &KernelConfig::new(&branch_root),
        &parent_root,
        components(&gate),
        registry(&desk, &flaky),
        EffectAdapterRegistry::default(),
    )
    .unwrap();
    // Declared after the branch, so that it is dropped before it.
    let _open = OpenOnDrop(vec![gate.clone()]);
    std::thread::scope(|scope| {
        let replaying = scope.spawn(|| branch.replay());
        assert!(gate.wait_entered(1));
        branch.pause_node("worker").unwrap();
        let began = std::time::Instant::now();
        gate.open();
        assert!(eventually(|| branch
            .followed()
            .unwrap()
            .difference
            .is_some()));
        assert!(
            began.elapsed() < Duration::from_millis(1_500),
            "following ended after {:?}",
            began.elapsed()
        );
        let followed = branch.followed().unwrap();
        let difference = followed.difference.clone().unwrap();
        assert!(matches!(
            &difference.expected,
            Some(RuntimeRecordV1::ActivationCommitted(commit)) if commit.run_id == good
        ));
        assert_eq!(difference.found, None);
        // The first job, start to finish, and the second job's arrival
        // were matched. The host's own pause here is no record of a
        // replayed run, and was passed over.
        assert_eq!(followed.followed, 3);
        assert_eq!(followed.host_controls, 0);
        assert_eq!(hold_of(&branch, "worker"), HostHold::Paused);
        // The job is never done, so in the end the replay gives up on
        // its run.
        assert!(matches!(
            replaying.join().unwrap(),
            Err(ReplayError::TimedOut { waiting_on, .. }) if waiting_on == [good.clone()]
        ));
    });
    assert_eq!(branch.run_status(&slow), Some(RunStatus::Succeeded));
    assert_eq!(branch.run_status(&good), Some(RunStatus::Running));
}

/// A parent whose host paused the stranger before two jobs and resumed
/// it between them. Returns the two runs.
fn parent_that_resumes_what_it_paused_earlier(parent: &Kernel) -> [RunId; 2] {
    parent.pause_node("stranger").unwrap();
    let first = job(parent, json!({ "name": "a" }));
    assert_eq!(ended(parent, &first), Some(RunStatus::Succeeded));
    parent.resume_node("stranger").unwrap();
    let second = job(parent, json!({ "name": "b" }));
    assert_eq!(ended(parent, &second), Some(RunStatus::Succeeded));
    [first, second]
}

#[test]
fn a_recorded_resume_with_nothing_to_resume_on_the_branch_is_skipped_and_following_goes_on() {
    let dir = tempfile::tempdir().unwrap();
    let (parent_root, branch_root) = (dir.path().join("parent"), dir.path().join("branch"));
    let (parent, _desk, _flaky, _gate) = rig_at(&parent_root, 2, None);
    // The stranger is paused before the runs to be replayed begin, and
    // resumed while they are going.
    let [first, second] = parent_that_resumes_what_it_paused_earlier(&parent);
    assert_eq!(
        parent
            .recording(&[first.clone(), second.clone()])
            .unwrap()
            .host_controls(),
        1
    );
    parent.shutdown();

    // A branch drops the host's pauses, so the stranger is not paused
    // there. The recording resumes it, and here there is nothing to
    // resume. The step is skipped, with nothing written, and following
    // goes on to the end of the recording.
    let (branch, replayed) = replay(
        &parent_root,
        &branch_root,
        &BranchPlan::new("no change", [first, second.clone()]),
    );
    replayed.unwrap();
    assert_eq!(hold_of(&branch, "stranger"), HostHold::Open);
    let followed = branch.followed().unwrap();
    assert!(followed.reproduced(), "{followed}");
    assert_eq!(followed.followed, followed.recorded);
    assert_eq!((followed.resumes_skipped, followed.host_controls), (1, 0));
    assert!(
        followed.to_string().contains("1 resume(s)"),
        "the report says what was skipped: {followed}"
    );
    // The pause is among the records the branch copied, and the origin
    // record that follows it drops it. No resume was written.
    assert_eq!(
        controls(&branch.log().unwrap()),
        [("stranger".to_owned(), NodeControl::Pause)]
    );
    assert_eq!(branch.run_status(&second), Some(RunStatus::Succeeded));
    branch.shutdown();
    // Read from the two stores afterwards, the check says the same.
    let check = Branch::check_reproduction(&parent_root, &branch_root).unwrap();
    assert_eq!(check, followed);
}

#[test]
fn a_recorded_resume_of_a_node_that_is_not_on_the_branch_still_ends_following() {
    let dir = tempfile::tempdir().unwrap();
    let (parent_root, branch_root) = (dir.path().join("parent"), dir.path().join("branch"));
    let (parent, _desk, _flaky, _gate) = rig_at(&parent_root, 2, None);
    let [first, second] = parent_that_resumes_what_it_paused_earlier(&parent);
    parent.shutdown();

    // The change under test takes the stranger away. A resume of a node
    // that is not there is not a resume with nothing to resume: it is a
    // step that cannot be taken, and following ends at it.
    let (branch, replayed) = replay(
        &parent_root,
        &branch_root,
        &BranchPlan::new("no stranger", [first, second.clone()])
            .with_changeset(Changeset::new().remove_node("stranger")),
    );
    replayed.unwrap();
    let followed = branch.followed().unwrap();
    assert!(!followed.reproduced());
    assert_eq!((followed.resumes_skipped, followed.host_controls), (0, 1));
    assert!(matches!(
        followed
            .difference
            .as_ref()
            .and_then(|difference| difference.expected.as_ref()),
        Some(RuntimeRecordV1::NodeControlled {
            control: NodeControl::Resume,
            ..
        })
    ));
    // The run goes on by itself and ends.
    assert_eq!(branch.run_status(&second), Some(RunStatus::Succeeded));
    branch.shutdown();
    let check = Branch::check_reproduction(&parent_root, &branch_root).unwrap();
    assert_eq!((check.resumes_skipped, check.reproduced()), (0, false));
}

#[test]
fn a_following_replay_whose_runs_have_ended_waits_for_the_rest_of_the_recording_and_then_stops() {
    let dir = tempfile::tempdir().unwrap();
    let (first_store, desk, _flaky, _gate) = rig_at(&dir.path().join("first"), 2, None);
    let _answer = AnswerOnDrop(desk.clone());
    // The third run was cancelled while its call was out, and the call
    // came back afterwards.
    let [first, second, third] = parent_with_controls(&first_store, &desk);
    let recording = first_store
        .recording(&[first.clone(), second.clone(), third.clone()])
        .unwrap();
    first_store.shutdown();

    // Replayed into a new store, where the call is made afresh, at a
    // desk that never answers.
    let (desk, flaky, gate) = (Desk::default(), Arc::new(Flaky::default()), Gate::default());
    gate.open();
    let wait = Duration::from_millis(1_500);
    let again = Kernel::create_replaying(
        &KernelConfig::new(dir.path().join("again")),
        components(&gate),
        registry(&desk, &flaky),
        floor(2, None),
        recording,
        &graphreact_kernel::ReplayOptions { follow: true, wait },
    )
    .unwrap();
    // Declared after the kernel, so that the desk answers before the
    // kernel is dropped.
    let _answer_here = AnswerOnDrop(desk.clone());
    let started = Instant::now();
    let report = again.replay().unwrap();
    // The run was cancelled where the recording cancelled it, and has
    // ended. The recording has more: the call coming back. So the
    // replay was not over. It waited as long as it may with nothing
    // written, and then stopped following, where the recording has the
    // call's return.
    assert!(started.elapsed() >= wait, "{:?}", started.elapsed());
    assert_eq!(
        report.runs,
        [
            (first, RunStatus::Succeeded),
            (second, RunStatus::Succeeded),
            (third, RunStatus::Cancelled)
        ]
    );
    assert!(!report.follow.reproduced());
    let difference = report.follow.difference.clone().unwrap();
    assert!(matches!(
        difference.expected,
        Some(RuntimeRecordV1::EffectCompleted { .. })
    ));
    assert_eq!(difference.found, None);
    assert_eq!(report.follow.followed, report.follow.recorded - 2);
    // That is a replay that differed, not one that gave up: nothing
    // says it was interrupted, and it can be asked again.
    assert!(!again
        .log()
        .unwrap()
        .iter()
        .any(|record| matches!(record, RuntimeRecordV1::ReplayInterrupted { .. })));
    assert_eq!(again.fault(), None);
}

#[test]
fn a_recorded_drain_is_applied_and_holds_back_what_it_held_back() {
    let dir = tempfile::tempdir().unwrap();
    let parent_root = dir.path().join("parent");
    let (parent, _desk, _flaky, _gate) = rig_at(&parent_root, 2, None);
    // The recording: the worker is set draining, a job the feeder sends
    // waits to get in, the worker is resumed, and the job is done.
    let before = job(&parent, json!({ "name": "a" }));
    assert_eq!(ended(&parent, &before), Some(RunStatus::Succeeded));
    parent.drain_node("worker").unwrap();
    let fed = parent
        .send("feeder", "feed", json!({ "name": "f" }))
        .unwrap();
    assert!(eventually(|| waiting_sends(&parent) == 1));
    parent.resume_node("worker").unwrap();
    assert_eq!(ended(&parent, &fed), Some(RunStatus::Succeeded));
    parent.shutdown();

    // Replayed, the worker is draining when the feeder sends, so the
    // send waits here as it did there, and gets in at the resume. Were
    // the drain not applied, the send would go straight in, and no
    // record would show the difference.
    let (branch, replayed) = replay(
        &parent_root,
        &dir.path().join("branch"),
        &BranchPlan::new("no change", [before, fed.clone()]),
    );
    replayed.unwrap();
    assert_eq!(
        controls(&branch.log().unwrap()),
        [
            ("worker".to_owned(), NodeControl::Drain),
            ("worker".to_owned(), NodeControl::Resume)
        ]
    );
    let followed = branch.followed().unwrap();
    assert!(followed.reproduced(), "{followed}");
    // The send waited on the branch too: the model has when it began
    // to, and that it then got in.
    let model = read_model(dir.path().join("branch")).unwrap();
    let waited = model
        .passages()
        .values()
        .filter(|passage| passage.run_id == fed && passage.from == "feeder")
        .filter(|passage| passage.sent_at_ms.is_some() && passage.arrived_at_ms.is_some())
        .count();
    assert_eq!(waited, 1);
    assert_eq!(done(&branch), [json!("a"), json!("f")]);
}

#[test]
fn a_replay_into_a_new_store_does_what_the_host_did_too() {
    let dir = tempfile::tempdir().unwrap();
    let (first_store, desk, _flaky, _gate) = rig_at(&dir.path().join("first"), 2, None);
    let _answer = AnswerOnDrop(desk.clone());
    let [first, second, third] = parent_with_controls(&first_store, &desk);
    let recording = first_store
        .recording(&[first, second, third.clone()])
        .unwrap();
    assert_eq!(recording.host_controls(), 3);
    first_store.shutdown();

    // The same structure, a store with nothing in it, and the same
    // recording: not a branch. The call is made afresh here, and the
    // desk answers at once. The worker is paused and resumed, and the
    // third run cancelled, where the recording has them.
    let (desk, flaky, gate) = (Desk::default(), Arc::new(Flaky::default()), Gate::default());
    gate.open();
    desk.answer_everyone();
    let again = Kernel::create_replaying(
        &KernelConfig::new(dir.path().join("again")),
        components(&gate),
        registry(&desk, &flaky),
        floor(2, None),
        recording,
        // A short wait, so that a replay that is stuck fails soon.
        &graphreact_kernel::ReplayOptions {
            follow: true,
            wait: Duration::from_secs(10),
        },
    )
    .unwrap();
    // A cancelled run has ended though its call is still to come back.
    // The recording has that too, and a replay that is following is
    // not over until it has written everything the recording has: what
    // it reports when it returns is the whole of it, reproduced.
    let report = again.replay().unwrap();
    assert!(report.follow.reproduced(), "{}", report.follow);
    let followed = again.followed().unwrap();
    assert_eq!(followed, report.follow);
    assert_eq!(followed.host_controls, 0);
    assert_eq!(
        controls(&again.log().unwrap()),
        [
            ("worker".to_owned(), NodeControl::Pause),
            ("worker".to_owned(), NodeControl::Resume)
        ]
    );
    assert_eq!(again.run_status(&third), Some(RunStatus::Cancelled));
}

type Leaked = Arc<Mutex<Option<Arc<Kernel>>>>;

#[test]
fn the_hosts_controls_refuse_to_be_used_from_inside_a_handler() {
    let leaked: Leaked = Arc::default();
    let reachable = Arc::clone(&leaked);
    let components = Components::new().with(
        "Meddler",
        Contract::new().accepts_external(["go"]),
        move |ctx: &mut ActivationCtx<'_>, message: &Incoming| -> Result<(), HandlerError> {
            let kernel = reachable
                .lock()
                .unwrap()
                .clone()
                .expect("the kernel was leaked");
            let refused = [
                matches!(
                    kernel.pause_node("meddler"),
                    Err(ControlError::CalledFromHandler)
                ),
                matches!(
                    kernel.drain_node("meddler"),
                    Err(ControlError::CalledFromHandler)
                ),
                matches!(
                    kernel.resume_node("meddler"),
                    Err(ControlError::CalledFromHandler)
                ),
                matches!(
                    kernel.cancel_run(&message.run_id),
                    Err(ControlError::CalledFromHandler)
                ),
                matches!(
                    kernel.resend(&message.id),
                    Err(ResendError::CalledFromHandler)
                ),
            ];
            ctx.set_state("refused", json!(refused));
            Ok(())
        },
    );
    let structure = Structure::new().with_node(components.node("meddler", "Meddler").unwrap());
    let dir = tempfile::tempdir().unwrap();
    let kernel = Arc::new(
        Kernel::create(
            &KernelConfig::new(dir.path()),
            components,
            EffectAdapterRegistry::default(),
            structure,
        )
        .unwrap(),
    );
    *leaked.lock().unwrap() = Some(Arc::clone(&kernel));
    let run = kernel.send("meddler", "go", json!({})).unwrap();
    assert_eq!(ended(&kernel, &run), Some(RunStatus::Succeeded));
    assert_eq!(
        kernel.state("meddler", "refused"),
        Some(json!([true, true, true, true, true]))
    );
    // Nothing was written for any of it.
    assert!(!kernel.log().unwrap().iter().any(|record| matches!(
        record,
        RuntimeRecordV1::NodeControlled { .. }
            | RuntimeRecordV1::RunCancelled { .. }
            | RuntimeRecordV1::MessageResent { .. }
    )));
    // In the host's hands, on the host's thread, the same calls work.
    kernel.pause_node("meddler").unwrap();
    kernel.resume_node("meddler").unwrap();
    leaked.lock().unwrap().take();
}
