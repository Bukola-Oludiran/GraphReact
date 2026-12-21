//! Retries: an effect that is safe to repeat may be tried again when an
//! attempt at it fails. Each attempt is a dispatch, a step and a line on
//! the meter. The node hears of the effect once.

mod support;

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use graphreact_kernel::{
    read_model, Branch, BranchPlan, Kernel, KernelConfig, Structure, DEFAULT_STEP_CAP,
};
use graphreact_persistence::{
    EffectAdapterRegistry, EffectOutcome, EffectSource, RunId, RunStatus, RuntimeRecordV1,
    FINAL_FAILURE, NOT_AVAILABLE_ON_BRANCH, TIMED_OUT,
};
use serde_json::{json, Value};
use support::{
    callers, eventually, noted, AnswerOnDrop, Flaky, Gate, Numbered, OpenOnDrop, Rude,
    FLAKY_TOKENS, PATIENCE, REVIEW_TOKENS,
};

/// The adapters a caller may name, and handles on them for the test.
struct Adapters {
    flaky: Arc<Flaky>,
    once: Arc<Flaky>,
    slow: Arc<Numbered>,
    gate: Gate,
}

impl Adapters {
    fn new() -> Self {
        Self {
            flaky: Arc::new(Flaky::default()),
            once: Arc::new(Flaky::not_safe_to_repeat()),
            slow: Arc::new(Numbered::default()),
            gate: Gate::default(),
        }
    }

    fn registry(&self) -> EffectAdapterRegistry {
        let mut registry = EffectAdapterRegistry::default();
        registry.register("flaky", self.flaky.clone());
        registry.register("once", self.once.clone());
        registry.register("slow", self.slow.clone());
        registry.register(
            "rude",
            Arc::new(Rude {
                gate: self.gate.clone(),
            }),
        );
        registry
    }
}

fn floor(seats: u32) -> Structure {
    let components = callers();
    Structure::new()
        .with_node(
            components
                .node("caller", "Caller")
                .unwrap()
                .with_capacity(seats),
        )
        .with_node(components.node("other", "Caller").unwrap())
}

fn start_at(root: &Path, adapters: &Adapters, seats: u32) -> Kernel {
    Kernel::create(
        &KernelConfig::new(root),
        callers(),
        adapters.registry(),
        floor(seats),
    )
    .unwrap()
}

fn start(seats: u32) -> (tempfile::TempDir, Kernel, Adapters) {
    let dir = tempfile::tempdir().unwrap();
    let adapters = Adapters::new();
    let kernel = start_at(dir.path(), &adapters, seats);
    (dir, kernel, adapters)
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

/// Each dispatch in a log: which attempt, how it was settled, and when.
fn dispatches(log: &[RuntimeRecordV1]) -> Vec<(u32, EffectSource, u64)> {
    log.iter()
        .filter_map(|record| match record {
            RuntimeRecordV1::EffectDispatched {
                attempt,
                source,
                dispatched_at_ms,
                ..
            } => Some((*attempt, *source, *dispatched_at_ms)),
            _ => None,
        })
        .collect()
}

fn attempts(log: &[RuntimeRecordV1]) -> Vec<u32> {
    dispatches(log)
        .into_iter()
        .map(|(attempt, _, _)| attempt)
        .collect()
}

/// An attempt that failed and was followed by another, as its record
/// has it.
#[derive(Debug, Clone, PartialEq)]
struct Failed {
    attempt: u32,
    code: String,
    counters: BTreeMap<String, u64>,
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
                counters,
                source,
                failed_at_ms,
                retry_at_ms,
                ..
            } => Some(Failed {
                attempt: *attempt,
                code: code.clone(),
                counters: counters.clone(),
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

#[test]
fn an_effect_that_fails_twice_and_then_succeeds_reaches_its_node_as_one_success() {
    let (dir, kernel, adapters) = start(1);
    let run = call(
        &kernel,
        json!({ "name": "a", "fail": 2, "attempts": 3, "wait_ms": 300 }),
    );
    // While it waits between attempts the effect is still out: the run
    // is open, and the item keeps the node's one seat.
    assert!(eventually(|| failures(&kernel.log().unwrap()).len() == 1));
    assert_eq!(kernel.run_status(&run), Some(RunStatus::Waiting));
    let queued = call(&kernel, json!({ "name": "b" }));
    assert_eq!(kernel.mailbox_len("caller"), 1, "the next call waits");
    assert_eq!(noted(&kernel, "caller", "done"), Vec::<Value>::new());

    assert_eq!(ended(&kernel, &run), Some(RunStatus::Succeeded));
    assert_eq!(ended(&kernel, &queued), Some(RunStatus::Succeeded));
    // The node heard of the effect once: the success, from the third
    // call. It was told of no failure.
    let done = noted(&kernel, "caller", "done");
    assert_eq!(done[0], json!({ "name": "a", "call": 3 }));
    assert_eq!(done.len(), 2);
    assert_eq!(noted(&kernel, "caller", "failed"), Vec::<Value>::new());
    assert_eq!(adapters.flaky.calls("a"), 3);

    // Three dispatches, numbered. Two attempts recorded as failed, each
    // with what it counted and when the next was due, and one result.
    let log: Vec<RuntimeRecordV1> = kernel
        .log()
        .unwrap()
        .into_iter()
        .take_while(|record| !matches!(record, RuntimeRecordV1::EffectCompleted { .. }))
        .collect();
    assert_eq!(attempts(&log), [1, 2, 3]);
    let failed = failures(&log);
    assert_eq!(failed.len(), 2);
    for (number, attempt) in (1u32..).zip(&failed) {
        assert_eq!(attempt.attempt, number);
        assert_eq!(attempt.code, "adapter_error");
        assert_eq!(attempt.counters, tokens(FLAKY_TOKENS));
        assert_eq!(attempt.source, EffectSource::Called);
        assert_eq!(attempt.retry_at_ms, attempt.at_ms + 300);
    }
    // Each next attempt waited out the time it was given.
    let sent = dispatches(&log);
    assert!(sent[1].2 >= failed[0].retry_at_ms);
    assert!(sent[2].2 >= failed[1].retry_at_ms);

    // Every attempt is metered and is a step: two activations and three
    // dispatches.
    assert_eq!(kernel.run_steps(&run).unwrap().steps, 5);
    let meter = kernel.meter("caller").unwrap();
    assert_eq!(meter.effect_dispatches, 4, "three for `a`, one for `b`");
    assert_eq!(meter.failed_attempts, 2);
    assert_eq!(meter.counters, tokens(4 * FLAKY_TOKENS));
    kernel.shutdown();
    // The log reads back the same.
    let model = read_model(dir.path()).unwrap();
    assert_eq!(model.meter("caller"), Some(&meter));
    let spent = model.run_meter(&run).unwrap();
    assert_eq!((spent.calls, spent.failed_attempts), (3, 2));
    assert_eq!(spent.counters, tokens(3 * FLAKY_TOKENS));
    assert!(model.pending_effects().is_empty());
}

#[test]
fn an_effect_that_is_not_safe_to_repeat_is_never_tried_again() {
    let (_dir, kernel, adapters) = start(1);
    // Three attempts are asked for. The adapter says its calls are not
    // safe to repeat, which the handler cannot know.
    let run = call(
        &kernel,
        json!({ "name": "a", "adapter": "once", "fail": 1, "attempts": 3, "wait_ms": 10 }),
    );
    assert_eq!(ended(&kernel, &run), Some(RunStatus::Succeeded));
    // The request was taken, and recorded as one attempt.
    let log = kernel.log().unwrap();
    let asked = log
        .iter()
        .find_map(|record| match record {
            RuntimeRecordV1::ActivationCommitted(commit) => commit.effect_intents.first().cloned(),
            _ => None,
        })
        .unwrap();
    assert_eq!((asked.max_attempts, asked.retry_wait_ms), (1, 0));
    // It was made once. Its failure is the node's.
    assert_eq!(attempts(&log), [1]);
    assert_eq!(failures(&log), Vec::new());
    assert_eq!(adapters.once.calls("a"), 1);
    assert_eq!(noted(&kernel, "caller", "failed").len(), 1);
    assert_eq!(noted(&kernel, "caller", "done"), Vec::<Value>::new());
    std::thread::sleep(Duration::from_millis(200));
    assert_eq!(adapters.once.calls("a"), 1);
}

#[test]
fn when_the_attempts_run_out_the_node_is_given_the_last_failure() {
    let (_dir, kernel, adapters) = start(1);
    let run = call(
        &kernel,
        json!({ "name": "a", "fail": 9, "attempts": 3, "wait_ms": 20 }),
    );
    assert_eq!(ended(&kernel, &run), Some(RunStatus::Succeeded));
    let log = kernel.log().unwrap();
    // Three attempts and no more. The first two are recorded as failed
    // attempts. The third settles the effect, as a failure.
    assert_eq!(attempts(&log), [1, 2, 3]);
    assert_eq!(failures(&log).len(), 2);
    let settled = completions(&log);
    assert_eq!(settled.len(), 1);
    assert!(
        matches!(&settled[0], EffectOutcome::Failed { code, message } if code == "adapter_error" && message.contains("call 3"))
    );
    // The node is told once, by the request's error type, of the last.
    let failed = noted(&kernel, "caller", "failed");
    assert_eq!(failed.len(), 1);
    assert!(failed[0]["error"].as_str().unwrap().contains("call 3"));
    assert_eq!(noted(&kernel, "caller", "done"), Vec::<Value>::new());
    assert_eq!(adapters.flaky.calls("a"), 3);
    assert_eq!(kernel.meter("caller").unwrap().failed_attempts, 2);

    // An effect asked for with no word of retries is made once, as it
    // always was. So is one that asks for fewer than one attempt, which
    // is recorded as one.
    let plain = call(&kernel, json!({ "name": "b", "fail": 1 }));
    let none = call(&kernel, json!({ "name": "c", "fail": 1, "attempts": 0 }));
    for run in [&plain, &none] {
        assert_eq!(ended(&kernel, run), Some(RunStatus::Succeeded));
    }
    assert_eq!(
        (adapters.flaky.calls("b"), adapters.flaky.calls("c")),
        (1, 1)
    );
    let asked: Vec<u32> = kernel
        .log()
        .unwrap()
        .iter()
        .filter_map(|record| match record {
            RuntimeRecordV1::ActivationCommitted(commit) => commit
                .effect_intents
                .first()
                .map(|intent| intent.max_attempts),
            _ => None,
        })
        .collect();
    assert_eq!(asked, [3, 1, 1]);
    assert_eq!(noted(&kernel, "caller", "failed").len(), 3);
}

#[test]
fn a_time_out_is_a_failed_attempt_and_a_call_that_comes_back_after_it_is_late_whatever_is_out() {
    let (_dir, kernel, adapters) = start(1);
    let desk = adapters.slow.desk.clone();
    let _guard = AnswerOnDrop(desk.clone());
    // Each attempt may take 400 ms. Three attempts, 50 ms apart.
    let run = call(
        &kernel,
        json!({ "name": "s", "adapter": "slow", "attempts": 3, "wait_ms": 50, "deadline_ms": 400 }),
    );
    // The first attempt is not answered. Its deadline passes, which is
    // a failed attempt, and the second is made.
    assert!(desk.wait_asked("s#1"));
    assert!(desk.wait_asked("s#2"));
    let log = kernel.log().unwrap();
    let failed = failures(&log);
    assert_eq!(failed.len(), 1);
    assert_eq!((failed[0].attempt, failed[0].code.as_str()), (1, TIMED_OUT));
    assert_eq!(failed[0].counters, BTreeMap::new());
    assert_eq!(attempts(&log), [1, 2]);

    // The first call comes back now, with the second still out. It is
    // not taken for the second's answer: it is late, and discarded.
    desk.answer("s#1");
    assert!(eventually(|| late(&kernel.log().unwrap()) == [1]));
    assert_eq!(completions(&kernel.log().unwrap()), Vec::new());
    assert_eq!(kernel.run_status(&run), Some(RunStatus::Waiting));
    assert_eq!(noted(&kernel, "caller", "done"), Vec::<Value>::new());

    // The second attempt still has its own deadline to itself. It
    // passes too, and the third is made, and answered.
    assert!(desk.wait_asked("s#3"));
    assert_eq!(failures(&kernel.log().unwrap()).len(), 2);
    desk.answer("s#3");
    assert_eq!(ended(&kernel, &run), Some(RunStatus::Succeeded));
    assert_eq!(noted(&kernel, "caller", "done"), [json!({ "name": "s#3" })]);
    assert_eq!(noted(&kernel, "caller", "failed"), Vec::<Value>::new());

    // The second call comes back last of all, after its effect is
    // settled. It is late too.
    desk.answer("s#2");
    assert!(eventually(|| late(&kernel.log().unwrap()) == [1, 2]));
    let meter = kernel.meter("caller").unwrap();
    assert_eq!(meter.effect_dispatches, 3);
    assert_eq!((meter.failed_attempts, meter.late_returns), (2, 2));
    assert_eq!(meter.counters, tokens(3 * REVIEW_TOKENS));
    assert_eq!(meter.late_counters, tokens(2 * REVIEW_TOKENS));
    assert_eq!(kernel.fault(), None);
}

#[test]
fn the_wait_between_attempts_goes_by_the_clock_and_counts_time_with_no_process_running() {
    let dir = tempfile::tempdir().unwrap();
    let adapters = Adapters::new();
    let kernel = start_at(dir.path(), &adapters, 2);
    // Two calls fail once each. One is to be tried again after 800 ms,
    // the other after three seconds.
    let soon = call(
        &kernel,
        json!({ "name": "soon", "fail": 1, "attempts": 2, "wait_ms": 800 }),
    );
    let later = call(
        &kernel,
        json!({ "name": "later", "fail": 1, "attempts": 2, "wait_ms": 3_000 }),
    );
    assert!(eventually(|| failures(&kernel.log().unwrap()).len() == 2));
    let due: Vec<u64> = failures(&kernel.log().unwrap())
        .iter()
        .map(|failed| failed.retry_at_ms)
        .collect();
    let later_due = *due.iter().max().unwrap();
    kernel.shutdown();
    // Nothing runs for longer than the first wait.
    std::thread::sleep(Duration::from_millis(1_200));

    let kernel = Kernel::recover(
        &KernelConfig::new(dir.path()),
        callers(),
        adapters.registry(),
    )
    .unwrap();
    let began = Instant::now();
    // The first fell due while nothing was running, and is made now.
    assert_eq!(ended(&kernel, &soon), Some(RunStatus::Succeeded));
    assert!(
        began.elapsed() < Duration::from_millis(700),
        "the retry took {:?} after the restart",
        began.elapsed()
    );
    // The second is not due yet, and is not made early because the
    // kernel was restarted: it waits out the rest of its time.
    assert_eq!(kernel.run_status(&later), Some(RunStatus::Waiting));
    assert_eq!(adapters.flaky.calls("later"), 1);
    assert_eq!(ended(&kernel, &later), Some(RunStatus::Succeeded));
    let log = kernel.log().unwrap();
    let last = dispatches(&log).pop().unwrap();
    assert!(last.2 >= later_due, "made {} ms early", later_due - last.2);
    // Each effect was dispatched twice in all: the restart made no
    // attempt of its own.
    assert_eq!(attempts(&log), [1, 1, 2, 2]);
    assert_eq!(
        (adapters.flaky.calls("soon"), adapters.flaky.calls("later")),
        (2, 2)
    );
}

#[test]
fn an_attempt_that_would_pass_the_runs_cap_stops_the_run() {
    let (_dir, kernel, adapters) = start(1);
    // Three steps: the activation that asks, and two attempts.
    let run = kernel
        .send_with_cap(
            "caller",
            "call",
            json!({ "name": "a", "fail": 9, "attempts": 5, "wait_ms": 10 }),
            3,
        )
        .unwrap();
    assert_eq!(ended(&kernel, &run), Some(RunStatus::StoppedAtCap));
    assert!(kernel.wait_idle(PATIENCE));
    std::thread::sleep(Duration::from_millis(150));
    let log = kernel.log().unwrap();
    assert_eq!(attempts(&log), [1, 2]);
    assert_eq!(adapters.flaky.calls("a"), 2);
    assert_eq!(kernel.run_steps(&run).unwrap().steps, 3);
    // The effect went with its run: nothing waits to be tried again.
    assert!(kernel.wait_until(Duration::ZERO, |model| model.pending_effects().is_empty()));
    assert_eq!(noted(&kernel, "caller", "failed"), Vec::<Value>::new());
    assert_eq!(kernel.fault(), None);
    assert_eq!(DEFAULT_STEP_CAP, 10_000);
}

#[test]
fn an_attempt_that_cannot_be_dispatched_yet_is_handed_on_once() {
    let dir = tempfile::tempdir().unwrap();
    let adapters = Adapters::new();
    let kernel = start_at(dir.path(), &adapters, 3);
    let _open = OpenOnDrop(vec![adapters.gate.clone()]);
    // One attempt fails, and the next is due in 300 ms.
    let run = call(
        &kernel,
        json!({ "name": "a", "fail": 1, "attempts": 2, "wait_ms": 300 }),
    );
    assert!(eventually(|| failures(&kernel.log().unwrap()).len() == 1));
    // Meanwhile both of the threads that settle effects are taken.
    for _ in 0..2 {
        call(&kernel, json!({ "name": "hog", "adapter": "rude" }));
    }
    assert!(adapters.gate.wait_entered(2));
    // The next attempt falls due, and cannot be dispatched. Records go
    // on being written, and each one has the clock look again.
    std::thread::sleep(Duration::from_millis(450));
    for name in ["x", "y", "z"] {
        kernel
            .send("other", "call", json!({ "name": name }))
            .unwrap();
        std::thread::sleep(Duration::from_millis(30));
    }
    assert_eq!(attempts(&kernel.log().unwrap()), [1, 1, 1]);

    adapters.gate.open();
    assert_eq!(ended(&kernel, &run), Some(RunStatus::Succeeded));
    assert!(kernel.wait_idle(PATIENCE));
    // It was handed on once: one dispatch for its second attempt, and
    // one call.
    assert_eq!(adapters.flaky.calls("a"), 2);
    let mut by_effect = BTreeMap::<_, Vec<u32>>::new();
    for record in kernel.log().unwrap() {
        if let RuntimeRecordV1::EffectDispatched {
            effect_id, attempt, ..
        } = record
        {
            by_effect.entry(effect_id).or_default().push(attempt);
        }
    }
    let retried: Vec<&Vec<u32>> = by_effect
        .values()
        .filter(|attempts| attempts.len() > 1)
        .collect();
    assert_eq!(retried, [&vec![1, 2]]);
    assert_eq!(by_effect.len(), 6, "a, two hogs, and x, y and z");
    assert_eq!(kernel.fault(), None);
}

/// Make a branch of `parent` for a run and replay it.
fn replay(
    parent: &Path,
    root: &Path,
    plan_for: &BranchPlan,
    adapters: &Adapters,
    stand_ins: EffectAdapterRegistry,
) -> (Kernel, Duration) {
    Branch::create(parent, root, plan_for).unwrap();
    let branch = Branch::open(
        &KernelConfig::new(root),
        parent,
        callers(),
        adapters.registry(),
        stand_ins,
    )
    .unwrap();
    let began = Instant::now();
    branch.replay().unwrap();
    (branch, began.elapsed())
}

#[test]
fn on_a_branch_recorded_attempts_are_reused_in_order_without_waiting() {
    let dir = tempfile::tempdir().unwrap();
    let parent_root = dir.path().join("parent");
    let adapters = Adapters::new();
    let parent = start_at(&parent_root, &adapters, 1);
    // The recording: two failed attempts, 700 ms apart, and a success.
    let run = call(
        &parent,
        json!({ "name": "a", "fail": 2, "attempts": 3, "wait_ms": 700 }),
    );
    assert_eq!(ended(&parent, &run), Some(RunStatus::Succeeded));
    let recorded = noted(&parent, "caller", "done");
    parent.shutdown();

    // Reused: each attempt reuses the attempt of the same number, a
    // failure for a failure. Nothing is called, and nothing is waited
    // for between them.
    let here = Adapters::new();
    let (branch, took) = replay(
        &parent_root,
        &dir.path().join("reused"),
        &BranchPlan::new("no change", [run.clone()]),
        &here,
        EffectAdapterRegistry::default(),
    );
    assert!(
        took < Duration::from_millis(1_000),
        "the replay took {took:?}"
    );
    let log = branch.log().unwrap();
    let sent = dispatches(&log);
    assert_eq!(attempts(&log), [1, 2, 3]);
    assert!(sent
        .iter()
        .all(|(_, source, _)| *source == EffectSource::Reused));
    let failed = failures(&log);
    assert_eq!(failed.len(), 2);
    for attempt in &failed {
        assert_eq!(attempt.source, EffectSource::Reused);
        assert_eq!(attempt.retry_at_ms, attempt.at_ms);
        assert_eq!(attempt.counters, tokens(FLAKY_TOKENS));
    }
    assert_eq!(here.flaky.total_calls(), 0);
    assert_eq!(noted(&branch, "caller", "done"), recorded);
    let followed = branch.followed().unwrap();
    assert!(followed.reproduced(), "{followed}");
    let meter = branch.meter("caller").unwrap();
    assert_eq!((meter.reused_calls, meter.failed_attempts), (3, 2));
    assert_eq!(meter.reused_counters, tokens(3 * FLAKY_TOKENS));
    branch.shutdown();

    // Made afresh, at a stand-in that fails as the first did: the
    // attempts are made for real, and the waits are waited.
    let stand_in = Arc::new(Flaky::default());
    let mut stand_ins = EffectAdapterRegistry::default();
    stand_ins.register("flaky", stand_in.clone());
    let (branch, took) = replay(
        &parent_root,
        &dir.path().join("stood-in"),
        &BranchPlan::new("afresh", [run.clone()]).without_reuse(),
        &Adapters::new(),
        stand_ins,
    );
    assert!(
        took >= Duration::from_millis(1_400),
        "the replay took {took:?}"
    );
    assert_eq!(stand_in.calls("a"), 3);
    assert_eq!(noted(&branch, "caller", "done"), recorded);
    branch.shutdown();

    // Made afresh with nothing to call: the adapter may change the
    // outside world, so the call is not made. Not making it again
    // would come to the same, so it is not tried again.
    let here = Adapters::new();
    let (branch, _) = replay(
        &parent_root,
        &dir.path().join("not-made"),
        &BranchPlan::new("not made", [run.clone()]).without_reuse(),
        &here,
        EffectAdapterRegistry::default(),
    );
    let log = branch.log().unwrap();
    assert_eq!(attempts(&log), [1]);
    assert_eq!(failures(&log), Vec::new());
    assert!(
        matches!(&completions(&log)[0], EffectOutcome::Failed { code, .. } if code == NOT_AVAILABLE_ON_BRANCH)
    );
    assert_eq!(here.flaky.total_calls(), 0);
    assert_eq!(noted(&branch, "caller", "failed").len(), 1);
}

#[test]
fn a_failure_its_adapter_reports_as_final_is_never_tried_again_whatever_the_request_asks() {
    let (dir, kernel, adapters) = start(1);
    // Five attempts are asked for. The first failure is final.
    let run = call(
        &kernel,
        json!({ "name": "f", "fail": 9, "final_from": 1, "attempts": 5, "wait_ms": 10 }),
    );
    assert_eq!(ended(&kernel, &run), Some(RunStatus::Succeeded));
    let log = kernel.log().unwrap();
    // One attempt, and it settles the effect: no attempt is recorded as
    // failed and to be followed by another.
    assert_eq!(attempts(&log), [1]);
    assert_eq!(failures(&log), Vec::new());
    let asked = log
        .iter()
        .find_map(|record| match record {
            RuntimeRecordV1::ActivationCommitted(commit) => commit.effect_intents.first().cloned(),
            _ => None,
        })
        .unwrap();
    assert_eq!(
        asked.max_attempts, 5,
        "the request is recorded as it was asked"
    );
    // The record says the failure was final, by its code.
    assert!(matches!(
        completions(&log).as_slice(),
        [EffectOutcome::Failed { code, message }] if code == FINAL_FAILURE && message.contains("call 1")
    ));
    // The node is given it once, and told its kind.
    let told = noted(&kernel, "caller", "failed");
    assert_eq!(told.len(), 1);
    assert_eq!(told[0]["kind"], FINAL_FAILURE);
    assert!(told[0]["error"].as_str().unwrap().contains("call 1"));
    std::thread::sleep(Duration::from_millis(150));
    assert_eq!(adapters.flaky.calls("f"), 1);
    assert_eq!(kernel.meter("caller").unwrap().failed_attempts, 0);

    // A failure that is not final is tried again as before, and one
    // that is final settles the effect where it comes: here the first
    // attempt fails, the second fails for good, and three are left
    // unmade.
    let run = call(
        &kernel,
        json!({ "name": "g", "fail": 9, "final_from": 2, "attempts": 5, "wait_ms": 10 }),
    );
    assert_eq!(ended(&kernel, &run), Some(RunStatus::Succeeded));
    let log = kernel.log().unwrap();
    assert_eq!(attempts(&log), [1, 1, 2]);
    let failed = failures(&log);
    assert_eq!(failed.len(), 1);
    assert_eq!(
        (failed[0].attempt, failed[0].code.as_str()),
        (1, "adapter_error")
    );
    assert!(matches!(
        completions(&log).last(),
        Some(EffectOutcome::Failed { code, message }) if code == FINAL_FAILURE && message.contains("call 2")
    ));
    assert_eq!(adapters.flaky.calls("g"), 2);
    // An ordinary failure of the last attempt is not called final: the
    // kind is for what the adapter said, not for attempts running out.
    let run = call(
        &kernel,
        json!({ "name": "h", "fail": 9, "attempts": 2, "wait_ms": 10 }),
    );
    assert_eq!(ended(&kernel, &run), Some(RunStatus::Succeeded));
    let told = noted(&kernel, "caller", "failed");
    assert_eq!(told.len(), 3);
    assert_eq!(told[2].get("kind"), None);
    kernel.shutdown();
    // The log reads back the same.
    assert!(read_model(dir.path()).unwrap().pending_effects().is_empty());
}

#[test]
fn a_recorded_final_failure_is_reused_as_final_on_a_branch() {
    let dir = tempfile::tempdir().unwrap();
    let parent_root = dir.path().join("parent");
    let adapters = Adapters::new();
    let parent = start_at(&parent_root, &adapters, 1);
    // The recording: one failed attempt, then one that failed for good,
    // with three attempts left unmade.
    let run = call(
        &parent,
        json!({ "name": "g", "fail": 9, "final_from": 2, "attempts": 5, "wait_ms": 10 }),
    );
    assert_eq!(ended(&parent, &run), Some(RunStatus::Succeeded));
    let recorded = noted(&parent, "caller", "failed");
    parent.shutdown();

    // Replayed, the second attempt reuses the recorded failure, and is
    // final here as it was there: the record's code says so. Nothing is
    // called, and no third attempt is made, though the request allows
    // five.
    let here = Adapters::new();
    let (branch, _) = replay(
        &parent_root,
        &dir.path().join("branch"),
        &BranchPlan::new("no change", [run]),
        &here,
        EffectAdapterRegistry::default(),
    );
    let log = branch.log().unwrap();
    assert_eq!(attempts(&log), [1, 2]);
    assert!(dispatches(&log)
        .iter()
        .all(|(_, source, _)| *source == EffectSource::Reused));
    assert_eq!(failures(&log).len(), 1);
    assert!(matches!(
        completions(&log).as_slice(),
        [EffectOutcome::Failed { code, .. }] if code == FINAL_FAILURE
    ));
    assert_eq!(here.flaky.total_calls(), 0);
    assert_eq!(noted(&branch, "caller", "failed"), recorded);
    let followed = branch.followed().unwrap();
    assert!(followed.reproduced(), "{followed}");
}
