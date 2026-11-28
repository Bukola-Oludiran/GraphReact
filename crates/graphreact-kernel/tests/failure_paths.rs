//! Paths of failure that the sixth slice listed as not tested, each with
//! a test: retries on a branch and after a restart, an effect of a node
//! that is then removed, which the ruling on it then changed, a cancel of a run with a send or a request
//! outstanding, word of a suspension for a funder that is itself
//! stopped, timers at a node that is not working, each kind of set-aside
//! message sent again, and the setting for how many failures suspend.
//!
//! With them, what the ruling on a node that takes no more changed: such
//! a node is full only if nothing has stopped it.

mod support;

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use graphreact_kernel::{
    flow_view, read_model, Branch, BranchPlan, Changeset, Components, HostHold, Kernel,
    KernelConfig, NoRoom, ResendError, SendError, Structure, Submission,
};
use graphreact_persistence::{
    ActivationFlow, DeadLetterCause, EffectAdapterRegistry, EffectOutcome, EffectSource, MessageId,
    NodeControl, RefusalKind, RunId, RunStatus, RuntimeRecordV1, NOT_AVAILABLE_ON_BRANCH,
    TIMED_OUT,
};
use serde_json::{json, Value};
use support::{
    crew_floor, crew_replacement, crew_with, eventually, noted, with_caller, with_keen_caller,
    AnswerOnDrop, Desk, Flaky, Gate, Numbered, OpenOnDrop, RecordingAdapter, FLAKY_TOKENS,
    PATIENCE, REVIEW_TOKENS,
};

/// A kernel on the crew's floor with a caller beside it, and handles on
/// what its nodes wait at.
struct Rig {
    // The two guards come first. A struct's fields are dropped in the
    // order they are written, and the kernel cannot stop while one of
    // its handlers waits at a gate or one of its calls at the desk. If a
    // test fails part-way, the guards let those go before the kernel is
    // dropped, so the test fails instead of hanging.
    _answer: (AnswerOnDrop, AnswerOnDrop),
    _open: OpenOnDrop,
    kernel: Kernel,
    dir: tempfile::TempDir,
    desk: Desk,
    flaky: Arc<Flaky>,
    /// Where a job that says to wait is held.
    gate: Gate,
}

/// The adapters a node may name, and handles on them.
#[derive(Clone)]
struct Tools {
    desk: Desk,
    flaky: Arc<Flaky>,
    slow: Arc<Numbered>,
}

impl Tools {
    fn new() -> Self {
        Self {
            desk: Desk::default(),
            flaky: Arc::new(Flaky::default()),
            slow: Arc::new(Numbered::default()),
        }
    }

    fn registry(&self) -> EffectAdapterRegistry {
        let mut registry = EffectAdapterRegistry::default();
        registry.register("desk", Arc::new(self.desk.clone()));
        registry.register("flaky", self.flaky.clone());
        registry.register("slow", self.slow.clone());
        registry
    }
}

fn components(gate: &Gate) -> Components {
    with_keen_caller(with_caller(crew_with(gate)))
}

/// The crew's floor, with a caller.
fn floor(queue: u32, funder: Option<&str>) -> Structure {
    let gate = Gate::default();
    crew_floor(queue, funder).with_node(components(&gate).node("caller", "Caller").unwrap())
}

fn rig_on(structure: Structure, config: impl FnOnce(KernelConfig) -> KernelConfig) -> Rig {
    let dir = tempfile::tempdir().unwrap();
    let (tools, gate) = (Tools::new(), Gate::default());
    let kernel = Kernel::create(
        &config(KernelConfig::new(dir.path())),
        components(&gate),
        tools.registry(),
        structure,
    )
    .unwrap();
    Rig {
        _answer: (
            AnswerOnDrop(tools.desk.clone()),
            AnswerOnDrop(tools.slow.desk.clone()),
        ),
        _open: OpenOnDrop(vec![gate.clone(), tools.flaky.gate.clone()]),
        dir,
        kernel,
        desk: tools.desk,
        flaky: tools.flaky,
        gate,
    }
}

fn rig(queue: u32, funder: Option<&str>) -> Rig {
    rig_on(floor(queue, funder), |config| config)
}

fn job_at(kernel: &Kernel, node: &str, said: Value) -> RunId {
    kernel.send(node, "job", said).unwrap()
}

fn job(kernel: &Kernel, said: Value) -> RunId {
    job_at(kernel, "worker", said)
}

fn call(kernel: &Kernel, said: Value) -> RunId {
    kernel.send("caller", "call", said).unwrap()
}

fn ended(kernel: &Kernel, run: &RunId) -> Option<RunStatus> {
    assert!(kernel.wait_until(PATIENCE, |model| {
        model.run_status(run).is_some_and(RunStatus::is_terminal)
    }));
    kernel.run_status(run)
}

/// Send `count` bad jobs to a node, one after the other, and wait for
/// each to fail.
fn fail_at(kernel: &Kernel, node: &str, count: usize) -> Vec<RunId> {
    (0..count)
        .map(|index| {
            let run = job_at(
                kernel,
                node,
                json!({ "name": format!("bad-{index}"), "bad": true }),
            );
            assert_eq!(ended(kernel, &run), Some(RunStatus::Failed));
            run
        })
        .collect()
}

fn fail(kernel: &Kernel, count: usize) -> Vec<RunId> {
    fail_at(kernel, "worker", count)
}

fn done(kernel: &Kernel) -> Vec<Value> {
    noted(kernel, "worker", "done")
}

/// Read something off the kernel's model as it stands.
fn with_model<T>(kernel: &Kernel, read: impl FnOnce(&graphreact_kernel::Model) -> T) -> T {
    let mut read = Some(read);
    let mut found = None;
    kernel.wait_until(Duration::ZERO, |model| {
        if let Some(read) = read.take() {
            found = Some(read(model));
        }
        true
    });
    found.expect("the model was read")
}

fn suspended(kernel: &Kernel, node: &str) -> bool {
    with_model(kernel, |model| model.suspension(node).is_some())
}

fn waiting_sends(kernel: &Kernel) -> usize {
    with_model(kernel, |model| model.waiting_sends().count())
}

/// Each dispatch in a log: which attempt, and how it was settled.
fn dispatches(log: &[RuntimeRecordV1]) -> Vec<(u32, EffectSource)> {
    log.iter()
        .filter_map(|record| match record {
            RuntimeRecordV1::EffectDispatched {
                attempt, source, ..
            } => Some((*attempt, *source)),
            _ => None,
        })
        .collect()
}

fn attempts(log: &[RuntimeRecordV1]) -> Vec<u32> {
    dispatches(log)
        .into_iter()
        .map(|(attempt, _)| attempt)
        .collect()
}

/// An attempt that failed and was followed by another, as its record
/// has it.
#[derive(Debug, Clone, PartialEq)]
struct Failed {
    attempt: u32,
    code: String,
    message: String,
    source: EffectSource,
    at_ms: u64,
    retry_at_ms: u64,
}

fn failures(log: &[RuntimeRecordV1]) -> Vec<Failed> {
    log.iter()
        .filter_map(|record| match record {
            RuntimeRecordV1::EffectAttemptFailed {
                attempt,
                code,
                message,
                source,
                failed_at_ms,
                retry_at_ms,
                ..
            } => Some(Failed {
                attempt: *attempt,
                code: code.clone(),
                message: message.clone(),
                source: *source,
                at_ms: *failed_at_ms,
                retry_at_ms: *retry_at_ms,
            }),
            _ => None,
        })
        .collect()
}

fn completions(log: &[RuntimeRecordV1]) -> Vec<EffectOutcome> {
    log.iter()
        .filter_map(|record| match record {
            RuntimeRecordV1::EffectCompleted { outcome, .. } => Some(outcome.clone()),
            _ => None,
        })
        .collect()
}

/// Which attempts came back late, in the order they did.
fn late(log: &[RuntimeRecordV1]) -> Vec<u32> {
    log.iter()
        .filter_map(|record| match record {
            RuntimeRecordV1::EffectReturnedLate { attempt, .. } => Some(*attempt),
            _ => None,
        })
        .collect()
}

fn tokens(count: u64) -> BTreeMap<String, u64> {
    BTreeMap::from([("tokens".to_owned(), count)])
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

/// Each word of a suspension in a log: its run, and the node it is about.
fn words(log: &[RuntimeRecordV1]) -> Vec<(RunId, String)> {
    log.iter()
        .filter_map(|record| match record {
            RuntimeRecordV1::SuspensionNoticed { message, node, .. } => {
                Some((message.run_id.clone(), node.clone()))
            }
            _ => None,
        })
        .collect()
}

fn policy(kernel: &Kernel, on_suspension: &str) {
    let run = kernel
        .send("lead", "policy", json!({ "on_suspension": on_suspension }))
        .unwrap();
    assert_eq!(ended(kernel, &run), Some(RunStatus::Succeeded));
}

/// Make a branch of `parent` and open it, with these stand-ins.
///
/// A plan that does not say how long its replay may wait is given ten
/// seconds, where a branch has eleven minutes unless told otherwise. A
/// replay that is stuck then fails its test soon.
fn branch_of(
    parent: &Path,
    root: &Path,
    plan_for: &BranchPlan,
    stand_ins: EffectAdapterRegistry,
) -> (Kernel, Tools) {
    let mut plan_for = plan_for.clone();
    if plan_for.wait == graphreact_kernel::DEFAULT_REPLAY_WAIT {
        plan_for.wait = Duration::from_secs(10);
    }
    let plan_for = &plan_for;
    Branch::create(parent, root, plan_for).unwrap();
    let (tools, gate) = (Tools::new(), Gate::default());
    gate.open();
    tools.desk.answer_everyone();
    let branch = Branch::open(
        &KernelConfig::new(root),
        parent,
        components(&gate),
        tools.registry(),
        stand_ins,
    )
    .unwrap();
    (branch, tools)
}

// ---------------------------------------------------------------------
// Retries.
// ---------------------------------------------------------------------

#[test]
fn on_a_branch_a_change_that_asks_for_more_attempts_goes_past_the_recordings_last_with_a_call_of_its_own(
) {
    let dir = tempfile::tempdir().unwrap();
    let parent_root = dir.path().join("parent");
    let (tools, gate) = (Tools::new(), Gate::default());
    let parent = Kernel::create(
        &KernelConfig::new(&parent_root),
        components(&gate),
        tools.registry(),
        floor(2, None),
    )
    .unwrap();
    // The recording: two attempts, both failed. The second settled the
    // effect, and the node was given the failure.
    let run = call(
        &parent,
        json!({ "name": "a", "fail": 2, "attempts": 2, "wait_ms": 10 }),
    );
    assert_eq!(ended(&parent, &run), Some(RunStatus::Succeeded));
    assert_eq!(attempts(&parent.log().unwrap()), [1, 2]);
    assert_eq!(noted(&parent, "caller", "failed").len(), 1);
    parent.shutdown();

    // The change under test puts a keen caller in the caller's place:
    // it asks for two attempts more than its message says.
    let keen = || {
        Changeset::new()
            .remove_node("caller")
            .add_node(components(&gate).node("caller", "Keen").unwrap())
    };
    // With something to call. The first two attempts reuse the
    // recording's two, a failure for a failure, and nothing is waited
    // for between them. The recording's second settled its effect.
    // Here there are attempts left, so it is one more that failed, and
    // the third is a call of the branch's own.
    let stand_in = Arc::new(RecordingAdapter::default());
    let mut stand_ins = EffectAdapterRegistry::default();
    stand_ins.register("flaky", stand_in.clone());
    let (branch, here) = branch_of(
        &parent_root,
        &dir.path().join("stood-in"),
        &BranchPlan::new("keen", [run.clone()]).with_changeset(keen()),
        stand_ins,
    );
    branch.replay().unwrap();
    let log = branch.log().unwrap();
    let asked = log
        .iter()
        .find_map(|record| match record {
            RuntimeRecordV1::ActivationCommitted(commit) => commit.effect_intents.first().cloned(),
            _ => None,
        })
        .unwrap();
    assert_eq!(asked.max_attempts, 4);
    assert_eq!(
        dispatches(&log),
        [
            (1, EffectSource::Reused),
            (2, EffectSource::Reused),
            (3, EffectSource::StandIn)
        ]
    );
    let failed = failures(&log);
    assert_eq!(failed.len(), 2);
    for (number, attempt) in (1u32..).zip(&failed) {
        assert_eq!(attempt.attempt, number);
        assert_eq!(attempt.source, EffectSource::Reused);
        assert_eq!(attempt.retry_at_ms, attempt.at_ms, "nothing to wait for");
    }
    assert_eq!(stand_in.call_count(), 1);
    assert_eq!(here.flaky.total_calls(), 0);
    assert_eq!(noted(&branch, "caller", "done").len(), 1);
    assert_eq!(noted(&branch, "caller", "failed"), Vec::<Value>::new());
    // The replay differed where the keen caller asked, and says so.
    assert!(!branch.followed().unwrap().reproduced());
    branch.shutdown();

    // With nothing to call. The adapter may change the outside world,
    // so the third attempt is not made, and an attempt that was not
    // made is not tried again: the fourth is never dispatched.
    let (branch, here) = branch_of(
        &parent_root,
        &dir.path().join("not-made"),
        &BranchPlan::new("keen", [run]).with_changeset(keen()),
        EffectAdapterRegistry::default(),
    );
    branch.replay().unwrap();
    let log = branch.log().unwrap();
    assert_eq!(
        dispatches(&log),
        [
            (1, EffectSource::Reused),
            (2, EffectSource::Reused),
            (3, EffectSource::NotAvailable)
        ]
    );
    assert_eq!(failures(&log).len(), 2);
    assert!(matches!(
        completions(&log).as_slice(),
        [EffectOutcome::Failed { code, .. }] if code == NOT_AVAILABLE_ON_BRANCH
    ));
    assert_eq!(here.flaky.total_calls(), 0);
    let told = noted(&branch, "caller", "failed");
    assert_eq!(told.len(), 1);
    assert_eq!(told[0]["kind"], NOT_AVAILABLE_ON_BRANCH);
}

#[test]
fn attempts_that_timed_out_and_came_back_late_are_carried_over_to_a_branch_attempt_by_attempt() {
    let dir = tempfile::tempdir().unwrap();
    let parent_root = dir.path().join("parent");
    let (tools, gate) = (Tools::new(), Gate::default());
    let parent = Kernel::create(
        &KernelConfig::new(&parent_root),
        components(&gate),
        tools.registry(),
        floor(2, None),
    )
    .unwrap();
    let desk = tools.slow.desk.clone();
    let _guard = AnswerOnDrop(desk.clone());
    // The recording: three attempts, each allowed 400 ms. The first two
    // time out. Then, with the third still out, the second call comes
    // back, and after it the first: late in the other order from the one
    // they were made in. Then the third is answered.
    let run = call(
        &parent,
        json!({ "name": "s", "adapter": "slow", "attempts": 3, "wait_ms": 50, "deadline_ms": 400 }),
    );
    for name in ["s#1", "s#2", "s#3"] {
        assert!(desk.wait_asked(name));
    }
    desk.answer("s#2");
    assert!(eventually(|| late(&parent.log().unwrap()) == [2]));
    desk.answer("s#1");
    assert!(eventually(|| late(&parent.log().unwrap()) == [2, 1]));
    desk.answer("s#3");
    assert_eq!(ended(&parent, &run), Some(RunStatus::Succeeded));
    let recorded = parent.log().unwrap();
    let timed_out: Vec<&str> = failures(&recorded)
        .iter()
        .map(|failed| failed.code.as_str())
        .map(|code| {
            if code == TIMED_OUT {
                "timed out"
            } else {
                "other"
            }
        })
        .collect();
    assert_eq!(timed_out, ["timed out", "timed out"]);
    let meter = parent.meter("caller").unwrap();
    parent.shutdown();

    // Replayed, nothing is called. Each attempt reuses the attempt of
    // its number, and what each counted when it came back late is
    // written where the recording has it: the second's first, then the
    // first's. Both wait at once to be written, and each is written in
    // its own place. Several replays, since which got in first was once
    // a matter of chance.
    for index in 0..4 {
        let (branch, here) = branch_of(
            &parent_root,
            &dir.path().join(format!("branch-{index}")),
            &BranchPlan::new("no change", [run.clone()]),
            EffectAdapterRegistry::default(),
        );
        branch.replay().unwrap();
        let log = branch.log().unwrap();
        assert_eq!(late(&log), [2, 1], "replay {index}");
        let followed = branch.followed().unwrap();
        assert!(followed.reproduced(), "replay {index}: {followed}");
        assert_eq!(here.slow.desk.asked(), Vec::<String>::new());
        assert!(dispatches(&log)
            .iter()
            .all(|(_, source)| *source == EffectSource::Reused));
        // The late counts are metered as late, and as reused.
        let replayed = branch.meter("caller").unwrap();
        assert_eq!(replayed.late_returns, 2);
        assert_eq!(replayed.late_counters, tokens(2 * REVIEW_TOKENS));
        assert_eq!(replayed.late_counters, meter.late_counters);
        assert_eq!(replayed.counters, meter.counters);
        assert_eq!(replayed.reused_counters, meter.counters);
    }
}

#[test]
fn a_call_to_an_adapter_that_is_no_longer_registered_is_tried_again_like_any_failure() {
    let dir = tempfile::tempdir().unwrap();
    let (tools, gate) = (Tools::new(), Gate::default());
    let kernel = Kernel::create(
        &KernelConfig::new(dir.path()),
        components(&gate),
        tools.registry(),
        floor(2, None),
    )
    .unwrap();
    // One attempt fails at the adapter, and the next is due in 700 ms.
    let run = call(
        &kernel,
        json!({ "name": "n", "fail": 1, "attempts": 3, "wait_ms": 700 }),
    );
    assert!(eventually(|| failures(&kernel.log().unwrap()).len() == 1));
    kernel.shutdown();

    // The kernel is started again with no such adapter. A handler
    // cannot ask for an adapter that is not registered, so this is how
    // a call comes to be made to one. The second attempt has nothing to
    // call, which is a failure like any, and so has the third. The node
    // is given that.
    let mut without = EffectAdapterRegistry::default();
    without.register("desk", Arc::new(tools.desk.clone()));
    let kernel =
        Kernel::recover(&KernelConfig::new(dir.path()), components(&gate), without).unwrap();
    assert_eq!(ended(&kernel, &run), Some(RunStatus::Succeeded));
    let log = kernel.log().unwrap();
    assert_eq!(attempts(&log), [1, 2, 3]);
    let failed = failures(&log);
    assert_eq!(failed.len(), 2);
    assert!(failed[0].message.contains("call 1 of `n` failed"));
    assert!(failed[1].message.contains("`flaky` is not registered"));
    assert!(failed[1].retry_at_ms >= failed[1].at_ms + 700);
    assert!(matches!(
        completions(&log).as_slice(),
        [EffectOutcome::Failed { message, .. }] if message.contains("`flaky` is not registered")
    ));
    let told = noted(&kernel, "caller", "failed");
    assert_eq!(told.len(), 1);
    assert!(told[0]["error"]
        .as_str()
        .unwrap()
        .contains("is not registered"));
    assert_eq!(tools.flaky.calls("n"), 1);
    assert_eq!(kernel.meter("caller").unwrap().failed_attempts, 2);
}

/// Take the caller out of the structure, which makes version 2.
fn remove_the_caller(kernel: &Kernel) {
    kernel
        .door()
        .submit(Submission::new(
            Changeset::new().remove_node("caller"),
            "test",
            "take the caller out",
        ))
        .unwrap();
}

/// The one message set aside because its node was removed in version 2.
fn set_aside_for_the_removed_node(kernel: &Kernel) -> MessageId {
    let letters = kernel.dead_letters();
    assert_eq!(letters.len(), 1, "{letters:?}");
    assert!(
        letters[0].reason.contains("was removed in version 2"),
        "{}",
        letters[0].reason
    );
    assert!(kernel.log().unwrap().iter().any(|record| matches!(
        record,
        RuntimeRecordV1::MessageDeadLettered { message_id, cause: DeadLetterCause::TargetGone, .. }
            if *message_id == letters[0].message_id
    )));
    letters[0].message_id.clone()
}

/// The meter of the caller that was removed in version 2.
fn retired_meter_of_the_caller(kernel: &Kernel) -> graphreact_kernel::NodeMeter {
    assert_eq!(kernel.meter("caller"), None);
    kernel
        .retired_meters()
        .iter()
        .find(|retired| retired.node_id == "caller" && retired.removed_in == 2)
        .unwrap()
        .meter
        .clone()
}

#[test]
fn an_attempt_that_is_out_when_its_node_is_removed_is_left_to_return_and_no_other_is_made() {
    let Rig { kernel, flaky, .. } = &rig(2, None);
    // A call that fails every time, with three attempts asked for. The
    // first is out, held at the adapter, when its node is removed.
    let run = call(
        kernel,
        json!({ "name": "r", "fail": 9, "attempts": 3, "wait_ms": 10, "wait": true }),
    );
    assert!(flaky.gate.wait_entered(1));
    remove_the_caller(kernel);
    // The attempt that is out is left to return: nothing is written for
    // the effect by the removal, and the run goes on waiting for it.
    assert_eq!(kernel.run_status(&run), Some(RunStatus::Waiting));
    assert_eq!(completions(&kernel.log().unwrap()), Vec::new());

    // It returns, failed. With its node there that would be followed by
    // another attempt. Its node is gone, so it is the last: the failure
    // settles the effect, and no new attempt is made.
    flaky.gate.open();
    assert_eq!(ended(kernel, &run), Some(RunStatus::Failed));
    assert!(kernel.wait_idle(PATIENCE));
    let log = kernel.log().unwrap();
    assert_eq!(attempts(&log), [1]);
    assert_eq!(failures(&log), Vec::new());
    assert_eq!(flaky.calls("r"), 1);
    assert!(matches!(
        completions(&log).as_slice(),
        [EffectOutcome::Failed { code, message }]
            if code == "adapter_error" && message.contains("call 1 of `r` failed")
    ));
    // Its word is set aside: the node that asked is gone.
    set_aside_for_the_removed_node(kernel);
    // What the attempt counted went to the meter of the node that
    // asked, which was retired with it.
    let meter = retired_meter_of_the_caller(kernel);
    assert_eq!((meter.effect_dispatches, meter.failed_attempts), (1, 0));
    assert_eq!(meter.counters, tokens(FLAKY_TOKENS));
    assert_eq!(kernel.fault(), None);
}

#[test]
fn an_effect_between_attempts_when_its_node_is_removed_is_ended_at_once_and_not_tried_again() {
    let Rig { kernel, flaky, .. } = &rig(2, None);
    // One attempt has failed, and the next is ten minutes off, when the
    // node is removed.
    let run = call(
        kernel,
        json!({ "name": "r", "fail": 9, "attempts": 3, "wait_ms": 600_000 }),
    );
    assert!(eventually(|| failures(&kernel.log().unwrap()).len() == 1));
    assert_eq!(kernel.run_status(&run), Some(RunStatus::Waiting));
    remove_the_caller(kernel);

    // No new attempt is made for an effect once its node is gone, so
    // there is nothing to wait ten minutes for. The effect is ended at
    // once, in place of its second attempt, and its run with it.
    assert_eq!(ended(kernel, &run), Some(RunStatus::Failed));
    assert!(kernel.wait_idle(PATIENCE));
    let log = kernel.log().unwrap();
    assert_eq!(attempts(&log), [1]);
    assert_eq!(failures(&log).len(), 1);
    assert_eq!(flaky.calls("r"), 1);
    // The record says no attempt was made and why, and that nothing
    // was called for it.
    let ends: Vec<_> = log
        .iter()
        .filter_map(|record| match record {
            RuntimeRecordV1::EffectCompleted {
                outcome: EffectOutcome::Failed { code, message },
                source,
                counters,
                result_message,
                ..
            } => Some((
                code.as_str(),
                message.as_str(),
                *source,
                counters.clone(),
                result_message.clone().unwrap(),
            )),
            _ => None,
        })
        .collect();
    assert_eq!(ends.len(), 1);
    let (code, message, source, counters, word) = &ends[0];
    assert_eq!(*code, graphreact_kernel::NODE_REMOVED);
    assert_eq!(
        *message,
        "attempt 2 was not made: node `caller` was removed in version 2"
    );
    assert_eq!(*source, EffectSource::NotAvailable);
    assert_eq!(*counters, BTreeMap::new());
    assert_eq!(word.payload["kind"], graphreact_kernel::NODE_REMOVED);
    // That word is what is set aside.
    assert_eq!(set_aside_for_the_removed_node(kernel), word.id);
    // One dispatch and one failed attempt are on the removed node's
    // meter, and nothing for the attempt that was not made.
    let meter = retired_meter_of_the_caller(kernel);
    assert_eq!((meter.effect_dispatches, meter.failed_attempts), (1, 1));
    assert_eq!(meter.counters, tokens(FLAKY_TOKENS));
    // Nothing was called for that end, so it is no result a replay may
    // reuse: the recording has the one failed attempt, and no more.
    assert_eq!(
        kernel
            .recording(std::slice::from_ref(&run))
            .unwrap()
            .reusable_results(),
        1
    );
    assert_eq!(kernel.fault(), None);
}

#[test]
fn a_call_left_out_at_a_stop_is_not_made_again_after_a_restart_if_its_node_was_removed() {
    let dir = tempfile::tempdir().unwrap();
    let (tools, gate) = (Tools::new(), Gate::default());
    let kernel = Kernel::create(
        &KernelConfig::new(dir.path()),
        components(&gate),
        tools.registry(),
        floor(2, None),
    )
    .unwrap();
    // A call that is safe to repeat is out, held at the adapter, when
    // its node is removed and the kernel is then stopped.
    let run = call(&kernel, json!({ "name": "r", "wait": true }));
    assert!(tools.flaky.gate.wait_entered(1));
    remove_the_caller(&kernel);
    kernel.shutdown();
    tools.flaky.gate.open();

    // A call that is safe to repeat and was out at a stop is made again
    // when the store is next opened. This one is not: making it again
    // would be a new attempt for a node that is gone. The call that was
    // out will not return now, so whether it happened is not known, and
    // that is what is recorded, as it is for a call of a stopped run.
    let again = Tools::new();
    again.flaky.gate.open();
    let kernel = Kernel::recover(
        &KernelConfig::new(dir.path()),
        components(&gate),
        again.registry(),
    )
    .unwrap();
    assert_eq!(ended(&kernel, &run), Some(RunStatus::Indeterminate));
    assert!(kernel.wait_idle(PATIENCE));
    assert_eq!(again.flaky.total_calls(), 0);
    let log = kernel.log().unwrap();
    assert_eq!(attempts(&log), [1]);
    assert_eq!(completions(&log), [EffectOutcome::Indeterminate]);
    // Nothing came back, so there is no word to set aside.
    assert_eq!(kernel.dead_letters().len(), 0);
    assert_eq!(kernel.fault(), None);
}

// ---------------------------------------------------------------------
// Cancelling a run.
// ---------------------------------------------------------------------

#[test]
fn cancelling_a_run_sets_aside_a_send_of_its_that_was_waiting_to_leave() {
    // The worker has one seat and no room for anything to wait.
    let Rig { kernel, desk, .. } = &rig(0, None);
    let busy = job(kernel, json!({ "name": "busy", "ask": true }));
    assert!(desk.wait_asked("busy"));
    let fed = kernel
        .send("feeder", "feed", json!({ "name": "f" }))
        .unwrap();
    assert!(eventually(|| waiting_sends(kernel) == 1));
    // The send waits to leave, and the feeder's item keeps its seat.
    assert_eq!(with_model(kernel, |model| model.seats("feeder").len()), 1);

    kernel.cancel_run(&fed).unwrap();
    assert_eq!(kernel.run_status(&fed), Some(RunStatus::Cancelled));
    // The send is set aside by the record that cancels the run, by id.
    // It waits no longer, and the feeder's seat is free.
    let set_aside = cancelled(&kernel.log().unwrap(), &fed).unwrap();
    assert_eq!(set_aside.len(), 1);
    assert_eq!(waiting_sends(kernel), 0);
    assert_eq!(with_model(kernel, |model| model.seats("feeder").len()), 0);
    let letters = kernel.dead_letters();
    assert_eq!(letters.len(), 1);
    assert_eq!(letters[0].message_id, set_aside[0]);
    assert_eq!(letters[0].node_id, "worker");
    assert_eq!(letters[0].reason, "run cancelled by the host");
    // It stopped waiting without ever getting in.
    let (stopped, arrived) = with_model(kernel, |model| {
        let passage = model.passage(&set_aside[0]).unwrap();
        (passage.stopped_waiting_at_ms, passage.arrived_at_ms)
    });
    assert!(stopped.is_some() && arrived.is_none());
    // The feeder is not told that its send was not delivered: a
    // cancelled run is sent nothing further, and nothing gave the send
    // up.
    assert!(!kernel
        .log()
        .unwrap()
        .iter()
        .any(|record| matches!(record, RuntimeRecordV1::SendGivenUp { .. })));
    desk.answer("busy");
    assert_eq!(ended(kernel, &busy), Some(RunStatus::Succeeded));
    assert!(kernel.wait_idle(PATIENCE));
    assert_eq!(noted(kernel, "feeder", "undelivered"), Vec::<Value>::new());
    assert_eq!(done(kernel), [json!("busy")]);
}

#[test]
fn a_change_asked_for_by_a_run_that_is_then_cancelled_is_refused_and_nobody_is_told() {
    // The lead funds the worker, and its policy is to replace it. A
    // second worker stands by, to keep the door busy.
    let gate = Gate::default();
    let structure =
        floor(5, Some("lead")).with_node(components(&gate).node("second", "Mender").unwrap());
    let Rig { kernel, gate, .. } = &rig_on(structure, |config| config);
    policy(kernel, "replace");
    // The second worker is held in a handler, and the host asks for a
    // change that touches it. The door waits for that handler, and
    // while it waits no other change is looked at.
    job_at(kernel, "second", json!({ "name": "s", "wait": true }));
    assert!(gate.wait_entered(1));
    std::thread::scope(|scope| {
        let hosts = scope.spawn(|| {
            kernel.door().submit(Submission::new(
                Changeset::new().set_queue_limit("second", 7),
                "test",
                "more room for the second",
            ))
        });
        std::thread::sleep(Duration::from_millis(150));
        // The worker is suspended, the lead is told, and it asks for
        // the worker to be replaced. Its request waits behind the
        // host's.
        fail(kernel, 3);
        assert!(kernel.wait_until(PATIENCE, |model| model.pending_requests().len() == 1));
        std::thread::sleep(Duration::from_millis(150));
        assert_eq!(
            with_model(kernel, |model| model.pending_requests().len()),
            1
        );
        let (word, _) = words(&kernel.log().unwrap()).remove(0);
        assert_eq!(kernel.run_status(&word), Some(RunStatus::Waiting));

        // The run that asked is cancelled, with its request not settled.
        kernel.cancel_run(&word).unwrap();
        assert_eq!(kernel.run_status(&word), Some(RunStatus::Cancelled));
        assert_eq!(
            with_model(kernel, |model| model.pending_requests().len()),
            1
        );

        // The host's change goes through. Then the door comes to the
        // request, and refuses it: its run was stopped.
        gate.open();
        assert_eq!(hosts.join().unwrap().unwrap().version, 2);
        assert!(kernel.wait_until(PATIENCE, |model| model.pending_requests().is_empty()));
        let refused: Vec<_> = kernel
            .log()
            .unwrap()
            .into_iter()
            .filter_map(|record| match record {
                RuntimeRecordV1::ChangeRefused {
                    run_id,
                    kind,
                    outcome_message,
                    ..
                } => Some((run_id, kind, outcome_message)),
                _ => None,
            })
            .collect();
        assert_eq!(refused.len(), 1);
        assert_eq!(refused[0].0, word);
        assert_eq!(refused[0].1, RefusalKind::RunStopped);
        // The lead is not told: a cancelled run is sent nothing further.
        assert_eq!(refused[0].2, None);
    });
    assert!(kernel.wait_idle(PATIENCE));
    // Nothing was replaced. The worker is as it was, and suspended.
    assert_eq!(kernel.version(), 2);
    assert_eq!(kernel.structure().nodes["worker"].component, "Worker");
    assert!(suspended(kernel, "worker"));
    assert_eq!(noted(kernel, "lead", "outcomes"), Vec::<Value>::new());
    assert_eq!(noted(kernel, "lead", "told").len(), 1);
    assert_eq!(kernel.fault(), None);
}

// ---------------------------------------------------------------------
// Suspension.
// ---------------------------------------------------------------------

#[test]
fn word_of_a_suspension_is_sent_to_a_funder_that_is_paused_and_waits_there() {
    let Rig { dir, kernel, .. } = &rig(5, Some("lead"));
    policy(kernel, "resume");
    kernel.pause_node("lead").unwrap();
    fail(kernel, 3);
    assert!(suspended(kernel, "worker"));
    // A paused node takes mail, so the word is sent: the lead has been
    // told, as far as the log goes. It handles nothing while paused.
    assert!(eventually(|| words(&kernel.log().unwrap()).len() == 1));
    std::thread::sleep(Duration::from_millis(200));
    assert_eq!(noted(kernel, "lead", "told"), Vec::<Value>::new());
    assert!(suspended(kernel, "worker"));
    assert!(
        flow_view(dir.path()).unwrap().nodes["worker"]
            .suspended
            .as_ref()
            .unwrap()
            .funder_told
    );
    assert_eq!(words(&kernel.log().unwrap()).len(), 1, "told once");
    // Resumed, the lead handles the word, and resumes the worker.
    kernel.resume_node("lead").unwrap();
    assert!(eventually(|| !suspended(kernel, "worker")));
    assert_eq!(noted(kernel, "lead", "told").len(), 1);
}

#[test]
fn word_of_a_suspension_waits_while_the_funder_is_draining_and_is_sent_when_it_is_resumed() {
    let Rig { dir, kernel, .. } = &rig(5, Some("lead"));
    policy(kernel, "resume");
    // A draining node takes in nothing new, and the word is new work.
    kernel.drain_node("lead").unwrap();
    fail(kernel, 3);
    assert!(suspended(kernel, "worker"));
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(words(&kernel.log().unwrap()), Vec::new());
    assert!(
        !flow_view(dir.path()).unwrap().nodes["worker"]
            .suspended
            .as_ref()
            .unwrap()
            .funder_told
    );
    // The lead is resumed, and is told then, the worker being suspended
    // still.
    kernel.resume_node("lead").unwrap();
    assert!(eventually(|| words(&kernel.log().unwrap()).len() == 1));
    assert!(eventually(|| !suspended(kernel, "worker")));
}

#[test]
fn word_of_a_suspension_is_sent_to_a_funder_that_is_itself_suspended_and_waits_there() {
    // No desk is registered here, so a lead that is told to be busy
    // fails: it asks for an adapter that is not there.
    let dir = tempfile::tempdir().unwrap();
    let gate = Gate::default();
    gate.open();
    let kernel = &Kernel::create(
        &KernelConfig::new(dir.path()),
        components(&gate),
        EffectAdapterRegistry::default(),
        floor(5, Some("lead")),
    )
    .unwrap();
    policy(kernel, "resume");
    for index in 0..3 {
        let run = kernel
            .send("lead", "busy", json!({ "name": index }))
            .unwrap();
        assert_eq!(ended(kernel, &run), Some(RunStatus::Failed));
    }
    // The lead is suspended. The host funds it, so nobody is told.
    assert!(suspended(kernel, "lead"));
    assert_eq!(words(&kernel.log().unwrap()), Vec::new());

    // Now the worker it funds is suspended. A suspended node takes
    // mail, so word is sent to the lead all the same, and waits.
    fail(kernel, 3);
    assert!(suspended(kernel, "worker"));
    assert!(eventually(|| words(&kernel.log().unwrap()).len() == 1));
    let (word, about) = words(&kernel.log().unwrap()).remove(0);
    assert_eq!(about, "worker");
    std::thread::sleep(Duration::from_millis(200));
    assert_eq!(noted(kernel, "lead", "told"), Vec::<Value>::new());
    assert_eq!(kernel.run_status(&word), Some(RunStatus::Running));
    assert!(suspended(kernel, "worker") && suspended(kernel, "lead"));

    // The host resumes the lead. It handles the word, and resumes the
    // worker.
    kernel.resume_node("lead").unwrap();
    assert_eq!(ended(kernel, &word), Some(RunStatus::Succeeded));
    assert!(eventually(|| !suspended(kernel, "worker")));
    assert_eq!(noted(kernel, "lead", "told").len(), 1);
}

#[test]
fn a_funder_resumes_one_node_in_the_activation_that_handles_word_of_another() {
    // The lead funds two workers.
    let gate = Gate::default();
    let structure = floor(5, Some("lead")).with_node(
        components(&gate)
            .node("worker2", "Worker")
            .unwrap()
            .funded_by("lead")
            .with_queue_limit(5),
    );
    let Rig { kernel, .. } = &rig_on(structure, |config| config);
    // The second is suspended. The lead is told, and does nothing.
    fail_at(kernel, "worker2", 3);
    assert!(suspended(kernel, "worker2"));
    assert!(eventually(|| noted(kernel, "lead", "told").len() == 1));
    let waiting = job_at(kernel, "worker2", json!({ "name": "w" }));
    // From now on, told of any node, the lead resumes the second.
    policy(kernel, "resume:worker2");
    fail(kernel, 3);
    assert!(suspended(kernel, "worker"));
    assert!(eventually(|| noted(kernel, "lead", "told").len() == 2));

    // Handling word of the first worker, it resumed the second: a node
    // it funds that was suspended, though not the one the word was
    // about. The first stays suspended.
    assert_eq!(ended(kernel, &waiting), Some(RunStatus::Succeeded));
    assert!(!suspended(kernel, "worker2"));
    assert!(suspended(kernel, "worker"));
    assert_eq!(noted(kernel, "worker2", "done"), [json!("w")]);
    let log = kernel.log().unwrap();
    let said = words(&log);
    assert_eq!(said.len(), 2);
    assert_eq!(said[1].1, "worker");
    let flows: Vec<ActivationFlow> = log
        .iter()
        .filter_map(|record| match record {
            RuntimeRecordV1::ActivationCommitted(commit) if commit.run_id == said[1].0 => {
                Some(commit.flow.clone())
            }
            _ => None,
        })
        .collect();
    assert_eq!(flows.len(), 1);
    assert_eq!(flows[0].resumed, ["worker2"]);
    assert_eq!(flows[0].refused_resumes, Vec::<String>::new());
}

#[test]
fn a_kernel_started_with_another_figure_applies_it_from_then_on_and_what_the_log_says_stands() {
    let dir = tempfile::tempdir().unwrap();
    let start = |suspend_after: Option<u32>, first: bool| {
        let gate = Gate::default();
        gate.open();
        let mut config = KernelConfig::new(dir.path());
        if let Some(failures) = suspend_after {
            config = config.with_suspend_after(failures);
        }
        if first {
            Kernel::create(
                &config,
                components(&gate),
                Tools::new().registry(),
                floor(5, None),
            )
            .unwrap()
        } else {
            Kernel::recover(&config, components(&gate), Tools::new().registry()).unwrap()
        }
    };
    let in_a_row = |kernel: &Kernel| with_model(kernel, |model| model.failures_in_a_row("worker"));

    // Under the kernel's own figure, three, two failures suspend nothing.
    let kernel = start(None, true);
    fail(&kernel, 2);
    assert!(!suspended(&kernel, "worker"));
    kernel.shutdown();

    // Started again with two. The two failures in the log are still
    // two in a row, and no record of them says it suspends: what the
    // log says stands, and the node is not suspended by the restart.
    let kernel = start(Some(2), false);
    assert_eq!(in_a_row(&kernel), 2);
    assert!(!suspended(&kernel, "worker"));
    // The next failure is judged by the new figure. It is the third in
    // a row, which is at least two, and its record suspends.
    fail(&kernel, 1);
    assert!(suspended(&kernel, "worker"));
    assert_eq!(
        with_model(&kernel, |model| model
            .suspension("worker")
            .unwrap()
            .failures),
        3
    );
    kernel.shutdown();

    // Started again with nine. The node is still suspended: the log
    // says so.
    let kernel = start(Some(9), false);
    assert!(suspended(&kernel, "worker"));
    kernel.resume_node("worker").unwrap();
    // Now three in a row suspend nothing.
    fail(&kernel, 3);
    assert!(!suspended(&kernel, "worker"));
    assert_eq!(in_a_row(&kernel), 3);
    kernel.shutdown();

    // And back under three: the count of three is kept, no record of
    // those says it suspends, and the next failure does.
    let kernel = start(None, false);
    assert!(!suspended(&kernel, "worker"));
    assert_eq!(in_a_row(&kernel), 3);
    fail(&kernel, 1);
    assert!(suspended(&kernel, "worker"));
    assert_eq!(
        with_model(&kernel, |model| model
            .suspension("worker")
            .unwrap()
            .failures),
        4
    );
    let suspends: Vec<bool> = kernel
        .log()
        .unwrap()
        .iter()
        .filter_map(|record| match record {
            RuntimeRecordV1::MessageDeadLettered {
                cause: DeadLetterCause::HandlerFailed,
                suspends_node,
                ..
            } => Some(*suspends_node),
            _ => None,
        })
        .collect();
    assert_eq!(
        suspends,
        [false, false, true, false, false, false, true],
        "which failures say they suspend"
    );
}

// ---------------------------------------------------------------------
// What the host can do.
// ---------------------------------------------------------------------

#[test]
fn draining_a_node_that_is_paused_has_it_finish_what_it_has_and_take_in_nothing_new() {
    let Rig { kernel, .. } = &rig(2, None);
    kernel.pause_node("worker").unwrap();
    // One job in its seat and one in its queue, and neither handled.
    let held = [
        job(kernel, json!({ "name": "a" })),
        job(kernel, json!({ "name": "b" })),
    ];
    std::thread::sleep(Duration::from_millis(150));
    assert_eq!(done(kernel), Vec::<Value>::new());

    // The later of a pause and a drain stands. Draining, the node
    // works: it handles what it has.
    kernel.drain_node("worker").unwrap();
    assert_eq!(
        with_model(kernel, |model| model.host_hold("worker")),
        HostHold::Draining
    );
    for run in &held {
        assert_eq!(ended(kernel, run), Some(RunStatus::Succeeded));
    }
    assert_eq!(done(kernel), [json!("a"), json!("b")]);
    // And it takes in nothing new: the host is refused, and a node's
    // send waits.
    assert!(matches!(
        kernel.send("worker", "job", json!({ "name": "c" })),
        Err(SendError::Draining(_))
    ));
    let fed = kernel
        .send("feeder", "feed", json!({ "name": "f" }))
        .unwrap();
    assert!(eventually(|| waiting_sends(kernel) == 1));
    assert_eq!(
        controls(&kernel.log().unwrap()),
        [
            ("worker".to_owned(), NodeControl::Pause),
            ("worker".to_owned(), NodeControl::Drain)
        ]
    );
    // One resume ends it.
    kernel.resume_node("worker").unwrap();
    assert_eq!(ended(kernel, &fed), Some(RunStatus::Succeeded));
    assert_eq!(done(kernel), [json!("a"), json!("b"), json!("f")]);
}

/// Wait until the worker's timer is armed.
fn timer_armed(kernel: &Kernel) -> bool {
    kernel.wait_until(PATIENCE, |model| {
        model
            .pending_effects()
            .values()
            .any(|pending| pending.dispatched && pending.due_at_ms.is_some())
    })
}

#[test]
fn a_timer_that_fires_at_a_paused_node_is_recorded_when_it_is_due_and_its_word_waits() {
    let Rig { kernel, .. } = &rig(2, None);
    let run = job(kernel, json!({ "name": "n", "nap_ms": 300 }));
    assert!(timer_armed(kernel));
    kernel.pause_node("worker").unwrap();
    // The timer fires on time: its firing is the clock's, not the
    // node's. The word waits, since a paused node handles nothing.
    assert!(eventually(|| completions(&kernel.log().unwrap()).len() == 1));
    std::thread::sleep(Duration::from_millis(150));
    assert_eq!(noted(kernel, "worker", "woke"), Vec::<Value>::new());
    assert_eq!(kernel.run_status(&run), Some(RunStatus::Running));
    assert!(with_model(kernel, |model| model
        .pending_effects()
        .is_empty()));
    kernel.resume_node("worker").unwrap();
    assert_eq!(ended(kernel, &run), Some(RunStatus::Succeeded));
    assert_eq!(noted(kernel, "worker", "woke").len(), 1);
}

#[test]
fn a_timer_that_fires_at_a_suspended_node_is_recorded_when_it_is_due_and_its_word_waits() {
    let Rig { kernel, .. } = &rig(5, None);
    // Two seats: one for a job that sets a timer, one for the jobs that
    // fail.
    kernel
        .door()
        .submit(Submission::new(
            Changeset::new().set_capacity("worker", 2),
            "test",
            "a second seat",
        ))
        .unwrap();
    let run = job(kernel, json!({ "name": "n", "nap_ms": 700 }));
    assert!(timer_armed(kernel));
    fail(kernel, 3);
    assert!(suspended(kernel, "worker"));
    assert_eq!(
        completions(&kernel.log().unwrap()),
        Vec::new(),
        "not due yet"
    );
    // It fires when it is due, though its node is suspended.
    assert!(eventually(|| completions(&kernel.log().unwrap()).len() == 1));
    std::thread::sleep(Duration::from_millis(150));
    assert_eq!(noted(kernel, "worker", "woke"), Vec::<Value>::new());
    assert_eq!(kernel.run_status(&run), Some(RunStatus::Running));
    kernel.resume_node("worker").unwrap();
    assert_eq!(ended(kernel, &run), Some(RunStatus::Succeeded));
    assert_eq!(noted(kernel, "worker", "woke").len(), 1);
}

// ---------------------------------------------------------------------
// Sending a set-aside message again.
// ---------------------------------------------------------------------

/// The message a record sent again, and what it names.
fn resent(
    log: &[RuntimeRecordV1],
    run: &RunId,
) -> (graphreact_persistence::DurableMessage, MessageId) {
    log.iter()
        .find_map(|record| match record {
            RuntimeRecordV1::MessageResent {
                message, original, ..
            } if message.run_id == *run => Some((message.clone(), original.clone())),
            _ => None,
        })
        .unwrap()
}

#[test]
fn a_send_set_aside_with_its_cancelled_run_is_sent_again_from_who_it_was_from() {
    let Rig { kernel, desk, .. } = &rig(2, None);
    // The worker is busy, and a job the feeder sent waits in its queue
    // when the feeder's run is cancelled.
    let busy = job(kernel, json!({ "name": "busy", "ask": true }));
    assert!(desk.wait_asked("busy"));
    let fed = kernel
        .send("feeder", "feed", json!({ "name": "f" }))
        .unwrap();
    assert!(kernel.wait_until(PATIENCE, |model| model.queue("worker").count() == 1));
    kernel.cancel_run(&fed).unwrap();
    let letter = cancelled(&kernel.log().unwrap(), &fed).unwrap().remove(0);

    // Its body is in the record of the activation that sent it. Sent
    // again it is a job from the feeder still, and is judged as one.
    let again = kernel.resend(&letter).unwrap();
    let (message, original) = resent(&kernel.log().unwrap(), &again);
    assert_eq!(original, letter);
    assert_eq!(
        (message.from.as_str(), message.to.as_str()),
        ("feeder", "worker")
    );
    assert_eq!(message.payload, json!({ "name": "f" }));
    desk.answer("busy");
    for run in [&busy, &again] {
        assert_eq!(ended(kernel, run), Some(RunStatus::Succeeded));
    }
    assert_eq!(done(kernel), [json!("busy"), json!("f")]);
    assert_eq!(kernel.run_status(&fed), Some(RunStatus::Cancelled));
}

#[test]
fn work_set_aside_when_its_run_was_stopped_at_its_cap_is_sent_again_in_a_run_with_the_default_cap()
{
    let Rig { kernel, .. } = &rig(2, None);
    // One step: the feeder's. The worker's would be one too many, so
    // the run is stopped, and the job set aside.
    let capped = kernel
        .send_with_cap("feeder", "feed", json!({ "name": "f" }), 1)
        .unwrap();
    assert_eq!(ended(kernel, &capped), Some(RunStatus::StoppedAtCap));
    let letters = kernel.dead_letters();
    assert_eq!(letters.len(), 1);
    assert!(letters[0].reason.contains("stopped at its cap of 1 steps"));
    assert_eq!(done(kernel), Vec::<Value>::new());

    let again = kernel.resend(&letters[0].message_id).unwrap();
    assert_eq!(ended(kernel, &again), Some(RunStatus::Succeeded));
    assert_eq!(done(kernel), [json!("f")]);
    assert_eq!(
        kernel.run_steps(&again).unwrap().cap,
        graphreact_kernel::DEFAULT_STEP_CAP
    );
}

#[test]
fn a_message_sent_again_and_set_aside_again_is_sent_again_from_the_record_that_sent_it() {
    let Rig { dir, kernel, .. } = &rig(2, None);
    // A job the worker fails is set aside. Sent again, the worker fails
    // it again, and it is set aside again, as a message of its own.
    let first = fail(kernel, 1).remove(0);
    let letter = kernel.dead_letters().remove(0).message_id;
    let second = kernel.resend(&letter).unwrap();
    assert_eq!(ended(kernel, &second), Some(RunStatus::Failed));
    let letters = kernel.dead_letters();
    assert_eq!(letters.len(), 2);
    let again = letters[1].message_id.clone();
    assert_ne!(again, letter);
    // The worker is replaced by one that does every job.
    kernel
        .door()
        .submit(Submission::new(crew_replacement(), "test", "a mender"))
        .unwrap();

    // The second set-aside message has its body in the record that
    // sent it again, and nowhere else. It is found there.
    let third = kernel.resend(&again).unwrap();
    assert_eq!(ended(kernel, &third), Some(RunStatus::Succeeded));
    assert_eq!(done(kernel), [json!("bad-0")]);
    let (message, original) = resent(&kernel.log().unwrap(), &third);
    assert_eq!(original, again);
    assert_eq!(message.payload, json!({ "name": "bad-0", "bad": true }));
    // Each records what came of it.
    let model = read_model(dir.path()).unwrap();
    assert_eq!(model.resent(&letter), std::slice::from_ref(&second));
    assert_eq!(model.resent(&again), [third]);
    for run in [&first, &second] {
        assert_eq!(kernel.run_status(run), Some(RunStatus::Failed));
    }
}

#[test]
fn a_message_left_behind_at_a_branch_point_is_sent_again_on_the_branch_from_the_records_it_copied()
{
    let dir = tempfile::tempdir().unwrap();
    let parent_root = dir.path().join("parent");
    let (tools, gate) = (Tools::new(), Gate::default());
    let _answer = AnswerOnDrop(tools.desk.clone());
    let parent = Kernel::create(
        &KernelConfig::new(&parent_root),
        components(&gate),
        tools.registry(),
        floor(2, None),
    )
    .unwrap();
    // The worker is busy, a job waits behind it, and then comes the
    // run the branch is taken for.
    job(&parent, json!({ "name": "busy", "ask": true }));
    assert!(tools.desk.wait_asked("busy"));
    let queued = job(&parent, json!({ "name": "q" }));
    let chosen = parent
        .send("stranger", "resume", json!({ "node": "nobody" }))
        .unwrap();
    assert_eq!(ended(&parent, &chosen), Some(RunStatus::Succeeded));
    parent.shutdown();

    // On the branch the job that was waiting is set aside by the
    // record that makes the store a branch.
    let (branch, _here) = branch_of(
        &parent_root,
        &dir.path().join("branch"),
        &BranchPlan::new("no change", [chosen]),
        EffectAdapterRegistry::default(),
    );
    let letters = branch.dead_letters();
    let letter = letters
        .iter()
        .find(|letter| letter.run_id == queued)
        .unwrap();
    assert_eq!(letter.reason, "left behind at the branch point");
    assert_eq!(done(&branch), [json!("busy")]);
    // Its body is in the records the branch copied from its parent. It
    // is read from the branch's own log, and sent again there.
    let again = branch.resend(&letter.message_id).unwrap();
    assert_eq!(ended(&branch, &again), Some(RunStatus::Succeeded));
    assert_eq!(done(&branch), [json!("busy"), json!("q")]);
    // The parent is not written to.
    assert!(!read_model(&parent_root)
        .unwrap()
        .known_runs()
        .contains(&again));
}

// ---------------------------------------------------------------------
// A node that takes no more: full, or stopped.
// ---------------------------------------------------------------------

fn no_room(kernel: &Kernel, node: &str) -> (bool, Option<NoRoom>) {
    with_model(kernel, |model| (model.is_full(node), model.no_room(node)))
}

#[test]
fn a_node_that_takes_no_more_is_named_by_what_stopped_it_and_only_an_unstopped_one_is_full() {
    // The worker has one seat and room for one to wait.
    let Rig { kernel, desk, .. } = &rig(1, None);
    assert_eq!(no_room(kernel, "worker"), (false, None));
    // Full: its seat taken by a job at the desk, and its queue at its
    // limit. Nothing has stopped it.
    let busy = job(kernel, json!({ "name": "busy", "ask": true }));
    assert!(desk.wait_asked("busy"));
    let queued = job(kernel, json!({ "name": "q" }));
    assert!(matches!(
        kernel.send("worker", "job", json!({ "name": "x" })),
        Err(SendError::Full(node)) if node == "worker"
    ));
    assert_eq!(no_room(kernel, "worker"), (true, Some(NoRoom::Full)));
    desk.answer("busy");
    for run in [&busy, &queued] {
        assert_eq!(ended(kernel, run), Some(RunStatus::Succeeded));
    }

    // Suspended, with its queue at its limit: it is the suspension that
    // keeps it so, and the host is told that.
    fail(kernel, 3);
    let letter = kernel.dead_letters().remove(0).message_id;
    job(kernel, json!({ "name": "a" }));
    job(kernel, json!({ "name": "b" }));
    let refused = kernel.send("worker", "job", json!({ "name": "x" }));
    assert!(matches!(&refused, Err(SendError::Suspended(node)) if node == "worker"));
    assert!(refused.unwrap_err().to_string().contains("is suspended"));
    assert_eq!(no_room(kernel, "worker"), (false, Some(NoRoom::Suspended)));
    assert!(matches!(
        kernel.resend(&letter),
        Err(ResendError::Suspended(node)) if node == "worker"
    ));

    // Paused as well: what the host did is named before a suspension.
    kernel.pause_node("worker").unwrap();
    assert!(matches!(
        kernel.send("worker", "job", json!({ "name": "x" })),
        Err(SendError::Paused(_))
    ));
    assert_eq!(no_room(kernel, "worker"), (false, Some(NoRoom::Paused)));

    // Draining instead: it would take nothing whatever room it had.
    kernel.drain_node("worker").unwrap();
    assert!(matches!(
        kernel.send("worker", "job", json!({ "name": "x" })),
        Err(SendError::Draining(_))
    ));
    assert_eq!(no_room(kernel, "worker"), (false, Some(NoRoom::Draining)));
    let records = kernel.log().unwrap().len();
    assert!(matches!(
        kernel.resend(&letter),
        Err(ResendError::Draining(node)) if node == "worker"
    ));
    assert_eq!(kernel.log().unwrap().len(), records, "nothing was written");

    // One resume ends the drain and the suspension, and it has room
    // again once it has worked.
    kernel.resume_node("worker").unwrap();
    assert!(kernel.wait_idle(PATIENCE));
    assert_eq!(no_room(kernel, "worker"), (false, None));
}

#[test]
fn a_recorded_message_for_a_node_that_is_stopped_here_is_set_aside_and_the_reason_says_which() {
    let dir = tempfile::tempdir().unwrap();
    let parent_root = dir.path().join("parent");
    let (tools, gate) = (Tools::new(), Gate::default());
    gate.open();
    let parent = Kernel::create(
        &KernelConfig::new(&parent_root),
        components(&gate),
        tools.registry(),
        floor(1, None),
    )
    .unwrap();
    let run = job(&parent, json!({ "name": "g" }));
    assert_eq!(ended(&parent, &run), Some(RunStatus::Succeeded));
    parent.shutdown();

    let reason_on = |name: &str, stop: &dyn Fn(&Kernel)| {
        let (branch, _here) = branch_of(
            &parent_root,
            &dir.path().join(name),
            &BranchPlan::new("no change", [run.clone()]),
            EffectAdapterRegistry::default(),
        );
        // The host stops the worker on the branch before the replay.
        stop(&branch);
        branch.replay().unwrap();
        assert_eq!(branch.run_status(&run), Some(RunStatus::Failed));
        let log = branch.log().unwrap();
        // The cause is the one for a message that found no room.
        assert!(log.iter().any(|record| matches!(
            record,
            RuntimeRecordV1::MessageDeadLettered { run_id, cause: DeadLetterCause::Full, .. }
                if *run_id == run
        )));
        branch
            .dead_letters()
            .into_iter()
            .find(|letter| letter.run_id == run)
            .unwrap()
            .reason
    };
    assert_eq!(
        reason_on("draining", &|branch| branch.drain_node("worker").unwrap()),
        "node `worker` is draining here"
    );
    assert_eq!(
        reason_on("paused", &|branch| {
            branch.pause_node("worker").unwrap();
            job(branch, json!({ "name": "a" }));
            job(branch, json!({ "name": "b" }));
        }),
        "node `worker` is paused, with its queue at its limit, here"
    );
}
