//! Acceptance tests for the sixth slice: failure.
//!
//! Each test is numbered as in `docs/kernel/README.md`, under "Failure".
//! Test 7 starts a kernel in a child process and kills it outright.

mod support;

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::time::{Duration, Instant};

use graphreact_kernel::{
    flow_view, read_model, Branch, BranchPlan, Components, HostHold, Kernel, KernelConfig,
    SendError, Structure,
};
use graphreact_persistence::{
    DeadLetterCause, DurableEffectAdapter, EffectAdapterError, EffectAdapterRegistry, EffectId,
    EffectOutcome, EffectReport, EffectSource, MessageId, NodeControl, ReplayPolicy, ReportFuture,
    RunId, RunStatus, RuntimeRecordV1,
};
use serde_json::{json, Value};
use support::{
    crew_floor, crew_with, eventually, noted, with_caller, AnswerOnDrop, Desk, Flaky, Gate,
    OpenOnDrop, FLAKY_TOKENS, PATIENCE,
};

const MODE_ENV: &str = "GRX_KERNEL_SLICE6_MODE";
const ROOT_ENV: &str = "GRX_KERNEL_SLICE6_ROOT";

/// An adapter that fails the first calls it gets under a name, as many
/// as the call's input says, and then succeeds. It keeps its count of
/// calls on disk, so the count outlives the process that made them.
#[derive(Debug)]
struct OnDisk {
    dir: PathBuf,
}

impl OnDisk {
    fn calls(&self, name: &str) -> u64 {
        std::fs::read_to_string(self.dir.join(name))
            .ok()
            .and_then(|count| count.trim().parse().ok())
            .unwrap_or(0)
    }
}

impl DurableEffectAdapter for OnDisk {
    fn replay_policy(&self) -> ReplayPolicy {
        ReplayPolicy::Idempotent
    }

    fn execute<'a>(
        &'a self,
        _effect_id: &'a EffectId,
        operation: &'a str,
        input: &'a Value,
    ) -> ReportFuture<'a> {
        Box::pin(async move {
            let name = input["name"].as_str().unwrap_or_default().to_owned();
            let call = self.calls(&name) + 1;
            std::fs::create_dir_all(&self.dir).unwrap();
            std::fs::write(self.dir.join(&name), call.to_string()).unwrap();
            let report = if call <= input["fail"].as_u64().unwrap_or(0) {
                EffectReport::err(EffectAdapterError::Operation {
                    operation: operation.to_owned(),
                    message: format!("call {call} of `{name}` failed"),
                })
            } else {
                EffectReport::ok(json!({ "name": name, "call": call }))
            };
            report.with_counter("tokens", FLAKY_TOKENS)
        })
    }
}

/// The adapters a caller may name, and handles on them for the test.
struct Adapters {
    desk: Desk,
    flaky: Arc<OnDisk>,
    once: Arc<Flaky>,
}

impl Adapters {
    /// Fresh ones, whose calls under `flaky` are counted under `root`.
    fn at(root: &Path) -> Self {
        Self {
            desk: Desk::default(),
            flaky: Arc::new(OnDisk {
                dir: root.join("calls"),
            }),
            once: Arc::new(Flaky::not_safe_to_repeat()),
        }
    }

    fn registry(&self) -> EffectAdapterRegistry {
        let mut registry = EffectAdapterRegistry::default();
        registry.register("desk", Arc::new(self.desk.clone()));
        registry.register("flaky", self.flaky.clone());
        registry.register("once", self.once.clone());
        registry
    }
}

fn components(gate: &Gate) -> Components {
    with_caller(crew_with(gate))
}

/// lead funds worker; feeder -> worker; a stranger and a caller beside
/// them. The worker has one seat and room for two to wait.
fn floor() -> Structure {
    crew_floor(2, Some("lead")).with_node(
        components(&Gate::default())
            .node("caller", "Caller")
            .unwrap(),
    )
}

/// A kernel on a new store under `root`, and what its nodes wait at.
struct Rig {
    // The two guards come first. A struct's fields are dropped in the
    // order they are written, and the kernel cannot stop while one of
    // its handlers waits at a gate or one of its calls at the desk. If a
    // test fails part-way, the guards let those go before the kernel is
    // dropped, so the test fails instead of hanging.
    _answer: AnswerOnDrop,
    _open: OpenOnDrop,
    kernel: Kernel,
    adapters: Adapters,
    gate: Gate,
}

fn start(root: &Path) -> Rig {
    let adapters = Adapters::at(root);
    let gate = Gate::default();
    let kernel = Kernel::create(
        &KernelConfig::new(root.join("store")),
        components(&gate),
        adapters.registry(),
        floor(),
    )
    .unwrap();
    Rig {
        _answer: AnswerOnDrop(adapters.desk.clone()),
        _open: OpenOnDrop(vec![gate.clone()]),
        kernel,
        adapters,
        gate,
    }
}

fn call(kernel: &Kernel, said: Value) -> RunId {
    kernel.send("caller", "call", said).unwrap()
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

fn policy(kernel: &Kernel, on_suspension: &str) {
    let run = kernel
        .send("lead", "policy", json!({ "on_suspension": on_suspension }))
        .unwrap();
    assert_eq!(ended(kernel, &run), Some(RunStatus::Succeeded));
}

/// The attempts dispatched in a log, in order.
fn attempts(log: &[RuntimeRecordV1]) -> Vec<u32> {
    log.iter()
        .filter_map(|record| match record {
            RuntimeRecordV1::EffectDispatched { attempt, .. } => Some(*attempt),
            _ => None,
        })
        .collect()
}

/// The attempts recorded as failed and followed by another, in order.
fn failed_attempts(log: &[RuntimeRecordV1]) -> Vec<u32> {
    log.iter()
        .filter_map(|record| match record {
            RuntimeRecordV1::EffectAttemptFailed { attempt, .. } => Some(*attempt),
            _ => None,
        })
        .collect()
}

fn outcomes(log: &[RuntimeRecordV1]) -> Vec<EffectOutcome> {
    log.iter()
        .filter_map(|record| match record {
            RuntimeRecordV1::EffectCompleted { outcome, .. } => Some(outcome.clone()),
            _ => None,
        })
        .collect()
}

/// For each failed handler in a log, whether its record suspends.
fn suspends(log: &[RuntimeRecordV1]) -> Vec<bool> {
    log.iter()
        .filter_map(|record| match record {
            RuntimeRecordV1::MessageDeadLettered {
                cause: DeadLetterCause::HandlerFailed,
                suspends_node,
                ..
            } => Some(*suspends_node),
            _ => None,
        })
        .collect()
}

fn notices(log: &[RuntimeRecordV1]) -> usize {
    log.iter()
        .filter(|record| matches!(record, RuntimeRecordV1::SuspensionNoticed { .. }))
        .count()
}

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

fn done(kernel: &Kernel) -> Vec<Value> {
    noted(kernel, "worker", "done")
}

fn waiting_sends(kernel: &Kernel) -> usize {
    let mut waiting = 0;
    kernel.wait_until(Duration::ZERO, |model| {
        waiting = model.waiting_sends().count();
        true
    });
    waiting
}

fn suspended(kernel: &Kernel, node: &str) -> bool {
    let mut suspended = false;
    kernel.wait_until(Duration::ZERO, |model| {
        suspended = model.suspension(node).is_some();
        true
    });
    suspended
}

// ---------------------------------------------------------------------
// 1. An effect failing twice then succeeding, with three attempts,
//    reaches the node as one success with three dispatches metered.
// ---------------------------------------------------------------------
#[test]
fn test_1_an_effect_that_fails_twice_and_then_succeeds_reaches_the_node_as_one_success() {
    let dir = tempfile::tempdir().unwrap();
    let Rig {
        kernel, adapters, ..
    } = &start(dir.path());
    let run = call(
        kernel,
        json!({ "name": "a", "fail": 2, "attempts": 3, "wait_ms": 150 }),
    );
    assert_eq!(ended(kernel, &run), Some(RunStatus::Succeeded));
    // One success reaches the node, from the third call, and no failure.
    assert_eq!(
        noted(kernel, "caller", "done"),
        [json!({ "name": "a", "call": 3 })]
    );
    assert_eq!(noted(kernel, "caller", "failed"), Vec::<Value>::new());
    assert_eq!(adapters.flaky.calls("a"), 3);
    // Three dispatches, each numbered, each a step and each metered. The
    // two that failed are recorded as failed attempts.
    let log = kernel.log().unwrap();
    assert_eq!(attempts(&log), [1, 2, 3]);
    assert_eq!(failed_attempts(&log), [1, 2]);
    assert!(matches!(
        outcomes(&log).as_slice(),
        [EffectOutcome::Succeeded(_)]
    ));
    let meter = kernel.meter("caller").unwrap();
    assert_eq!(meter.effect_dispatches, 3);
    assert_eq!(meter.failed_attempts, 2);
    assert_eq!(meter.counters["tokens"], 3 * FLAKY_TOKENS);
    assert_eq!(kernel.run_steps(&run).unwrap().steps, 5);
}

// ---------------------------------------------------------------------
// 2. An effect not safe to repeat is never retried.
// ---------------------------------------------------------------------
#[test]
fn test_2_an_effect_that_is_not_safe_to_repeat_is_never_retried() {
    let dir = tempfile::tempdir().unwrap();
    let Rig {
        kernel, adapters, ..
    } = &start(dir.path());
    let run = call(
        kernel,
        json!({ "name": "a", "adapter": "once", "fail": 1, "attempts": 3, "wait_ms": 20 }),
    );
    assert_eq!(ended(kernel, &run), Some(RunStatus::Succeeded));
    std::thread::sleep(Duration::from_millis(200));
    let log = kernel.log().unwrap();
    assert_eq!(attempts(&log), [1]);
    assert_eq!(failed_attempts(&log), Vec::<u32>::new());
    assert_eq!(adapters.once.calls("a"), 1);
    // The node is given the failure of the one call that was made.
    assert_eq!(noted(kernel, "caller", "failed").len(), 1);
    assert_eq!(noted(kernel, "caller", "done"), Vec::<Value>::new());
}

// ---------------------------------------------------------------------
// 3. When attempts run out the node gets the failure.
// ---------------------------------------------------------------------
#[test]
fn test_3_when_the_attempts_run_out_the_node_gets_the_failure() {
    let dir = tempfile::tempdir().unwrap();
    let Rig {
        kernel, adapters, ..
    } = &start(dir.path());
    let run = call(
        kernel,
        json!({ "name": "a", "fail": 9, "attempts": 3, "wait_ms": 20 }),
    );
    assert_eq!(ended(kernel, &run), Some(RunStatus::Succeeded));
    std::thread::sleep(Duration::from_millis(200));
    let log = kernel.log().unwrap();
    assert_eq!(attempts(&log), [1, 2, 3]);
    assert_eq!(failed_attempts(&log), [1, 2]);
    assert_eq!(adapters.flaky.calls("a"), 3);
    // One failure reaches the node: the last attempt's.
    let failed = noted(kernel, "caller", "failed");
    assert_eq!(failed.len(), 1);
    assert!(failed[0]["error"].as_str().unwrap().contains("call 3"));
    assert_eq!(noted(kernel, "caller", "done"), Vec::<Value>::new());
}

// ---------------------------------------------------------------------
// 4. A node failing the set number of times is suspended, takes no
//    work, and its funder is told while back-pressure builds.
// ---------------------------------------------------------------------
#[test]
fn test_4_a_node_that_fails_three_times_is_suspended_and_its_funder_told_as_back_pressure_builds() {
    let dir = tempfile::tempdir().unwrap();
    let Rig { kernel, .. } = &start(dir.path());
    fail(kernel, 3);
    // The third failure suspends it, and says so in its own record.
    assert!(suspended(kernel, "worker"));
    assert_eq!(suspends(&kernel.log().unwrap()), [false, false, true]);
    // Its funder is told, once, by a run of the word's own.
    assert!(eventually(|| noted(kernel, "lead", "told").len() == 1));
    let told = noted(kernel, "lead", "told").remove(0);
    assert_eq!(
        (&told["node"], &told["failures"]),
        (&json!("worker"), &json!(3))
    );
    assert_eq!(notices(&kernel.log().unwrap()), 1);

    // It takes no work. Mail goes on arriving: a seat's worth and a
    // queue's worth go in and are not handled.
    let waiting: Vec<RunId> = ["a", "b", "c"]
        .iter()
        .map(|name| job(kernel, json!({ "name": name })))
        .collect();
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(done(kernel), Vec::<Value>::new());
    for run in &waiting {
        assert_eq!(kernel.run_status(run), Some(RunStatus::Running));
    }
    // Then back-pressure: the host is refused, and a sender waits,
    // keeping its seat.
    assert!(matches!(
        kernel.send("worker", "job", json!({ "name": "d" })),
        Err(SendError::Suspended(_))
    ));
    kernel
        .send("feeder", "feed", json!({ "name": "e" }))
        .unwrap();
    assert!(eventually(|| waiting_sends(kernel) == 1));
    let view = flow_view(dir.path().join("store")).unwrap();
    assert_eq!(view.nodes["worker"].queue_depth, 2);
    assert_eq!(view.nodes["worker"].seats_in_use, 1);
    assert_eq!(view.nodes["feeder"].sends_waiting, 1);
    assert_eq!(view.nodes["feeder"].seats_in_use, 1);
    let shown = view.nodes["worker"].suspended.clone().unwrap();
    assert_eq!((shown.failures, shown.funder_told), (3, true));
    assert_eq!(shown.funder.as_deref(), Some("lead"));
    assert_eq!(kernel.version(), 1, "none of it is a structural change");
}

// ---------------------------------------------------------------------
// 5. The funder replaces it and work resumes.
// ---------------------------------------------------------------------
#[test]
fn test_5_the_funder_replaces_the_node_and_work_resumes() {
    let dir = tempfile::tempdir().unwrap();
    let Rig { kernel, gate, .. } = &start(dir.path());
    policy(kernel, "replace");
    fail(kernel, 2);
    // The third bad job is held at a gate while a queue builds behind
    // it and a send waits to get in.
    let third = job(
        kernel,
        json!({ "name": "bad-2", "bad": true, "wait": true }),
    );
    assert!(gate.wait_entered(1));
    let queued = [
        job(kernel, json!({ "name": "q1" })),
        job(kernel, json!({ "name": "q2" })),
    ];
    let fed: Vec<RunId> = ["f1", "f2"]
        .iter()
        .map(|name| {
            kernel
                .send("feeder", "feed", json!({ "name": name }))
                .unwrap()
        })
        .collect();
    assert!(kernel.wait_until(PATIENCE, |model| model.waiting_sends().count() == 2));
    gate.open();
    assert_eq!(ended(kernel, &third), Some(RunStatus::Failed));

    // The lead is told, and replaces the worker through the door, by a
    // request of its own: a new version, with a mender under the id.
    assert!(eventually(|| kernel.version() == 2));
    assert_eq!(kernel.structure().nodes["worker"].component, "Mender");
    assert!(eventually(
        || noted(kernel, "lead", "outcomes") == [json!("replaced")]
    ));
    assert!(!suspended(kernel, "worker"));
    // What the old worker had went with it, and the sender of what
    // never got in is told.
    for run in queued.iter().chain([&fed[0]]) {
        assert_eq!(ended(kernel, run), Some(RunStatus::Failed));
    }
    assert_eq!(ended(kernel, &fed[1]), Some(RunStatus::Succeeded));
    assert_eq!(noted(kernel, "feeder", "undelivered"), [json!("f2")]);

    // Work resumes, for jobs from outside and jobs along the edge.
    let after = [
        job(kernel, json!({ "name": "g1" })),
        kernel
            .send("feeder", "feed", json!({ "name": "f3" }))
            .unwrap(),
    ];
    for run in &after {
        assert_eq!(ended(kernel, run), Some(RunStatus::Succeeded));
    }
    assert!(eventually(|| done(kernel) == [json!("g1"), json!("f3")]));
    assert_eq!(kernel.fault(), None);
}

// ---------------------------------------------------------------------
// 6. Pause, resume, drain, cancel and re-send behave as described.
// ---------------------------------------------------------------------
#[test]
fn test_6_pause_resume_drain_cancel_and_re_send_behave_as_described() {
    let dir = tempfile::tempdir().unwrap();
    let Rig {
        kernel,
        adapters,
        gate,
        ..
    } = &start(dir.path());
    let desk = &adapters.desk;

    // Pause: it handles nothing, and still takes mail.
    kernel.pause_node("worker").unwrap();
    let paused = job(kernel, json!({ "name": "p" }));
    std::thread::sleep(Duration::from_millis(200));
    assert_eq!(kernel.run_status(&paused), Some(RunStatus::Running));
    assert_eq!(done(kernel), Vec::<Value>::new());
    // Resume: it handles what it took.
    kernel.resume_node("worker").unwrap();
    assert_eq!(ended(kernel, &paused), Some(RunStatus::Succeeded));
    assert_eq!(done(kernel), [json!("p")]);

    // Drain: it handles what it has in hand and in its queue, and takes
    // in nothing new, as if it were full.
    let in_hand = job(kernel, json!({ "name": "h", "wait": true }));
    assert!(gate.wait_entered(1));
    let queued = job(kernel, json!({ "name": "q" }));
    kernel.drain_node("worker").unwrap();
    assert!(matches!(
        kernel.send("worker", "job", json!({ "name": "x" })),
        Err(SendError::Draining(_))
    ));
    let fed = kernel
        .send("feeder", "feed", json!({ "name": "f" }))
        .unwrap();
    assert!(eventually(|| waiting_sends(kernel) == 1));
    gate.open();
    for run in [&in_hand, &queued] {
        assert_eq!(ended(kernel, run), Some(RunStatus::Succeeded));
    }
    // Empty, it stays closed until it is resumed.
    std::thread::sleep(Duration::from_millis(200));
    assert_eq!(waiting_sends(kernel), 1);
    assert_eq!(kernel.mailbox_len("worker"), 0);
    kernel.resume_node("worker").unwrap();
    assert_eq!(ended(kernel, &fed), Some(RunStatus::Succeeded));
    assert_eq!(
        done(kernel),
        [json!("p"), json!("h"), json!("q"), json!("f")]
    );

    // Cancel: the run ends cancelled, its seat is freed, its call is
    // asked to stop, and what comes back for it is set aside.
    let run = job(kernel, json!({ "name": "c", "ask": true }));
    assert!(desk.wait_asked("c"));
    kernel.cancel_run(&run).unwrap();
    assert_eq!(kernel.run_status(&run), Some(RunStatus::Cancelled));
    let next = job(kernel, json!({ "name": "n" }));
    assert_eq!(ended(kernel, &next), Some(RunStatus::Succeeded));
    assert!(eventually(|| desk.cancelled() == 1));
    desk.answer("c");
    assert!(eventually(|| kernel.dead_letters().len() == 1));
    assert_eq!(noted(kernel, "worker", "answered"), Vec::<Value>::new());

    // Re-send: the set-aside message is sent again from its body in the
    // log, as work, in a run of its own. The first run stays as it
    // ended.
    let letter: MessageId = kernel.dead_letters().remove(0).message_id;
    let again = kernel.resend(&letter).unwrap();
    assert_eq!(ended(kernel, &again), Some(RunStatus::Succeeded));
    assert_eq!(
        noted(kernel, "worker", "answered"),
        [json!({ "name": "c" })]
    );
    assert_eq!(kernel.run_status(&run), Some(RunStatus::Cancelled));

    // All of it is recorded, and none of it is a structural change.
    let log = kernel.log().unwrap();
    assert_eq!(
        controls(&log),
        [
            ("worker".to_owned(), NodeControl::Pause),
            ("worker".to_owned(), NodeControl::Resume),
            ("worker".to_owned(), NodeControl::Drain),
            ("worker".to_owned(), NodeControl::Resume),
        ]
    );
    assert!(log.iter().any(
        |record| matches!(record, RuntimeRecordV1::RunCancelled { run_id, .. } if *run_id == run)
    ));
    assert!(log.iter().any(
        |record| matches!(record, RuntimeRecordV1::MessageResent { original, .. } if *original == letter)
    ));
    assert_eq!(kernel.version(), 1);
}

// ---------------------------------------------------------------------
// 7. All of it survives a crash.
// ---------------------------------------------------------------------

fn run_named(said: &Value, name: &str) -> RunId {
    RunId::parse(said[name].as_str().unwrap()).unwrap()
}

/// Run a kernel as the first process would, say what it did, and wait to
/// be killed.
#[test]
#[ignore = "child process; started by the acceptance tests"]
fn slice6_worker() {
    let (Ok(mode), Ok(root)) = (std::env::var(MODE_ENV), std::env::var(ROOT_ENV)) else {
        return;
    };
    let root = PathBuf::from(root);
    assert_eq!(mode, "all", "unknown mode `{mode}`");
    // The whole rig is kept until the process is killed. Letting go of
    // any of it would answer the calls that are out.
    let rig = start(&root);
    let (kernel, desk) = (&rig.kernel, rig.adapters.desk.clone());

    // A call whose first attempt has failed, with the next a while off.
    let retried = call(
        kernel,
        json!({ "name": "r", "fail": 1, "attempts": 2, "wait_ms": 1_500 }),
    );
    assert!(eventually(|| failed_attempts(&kernel.log().unwrap()) == [1]));
    // The caller is being drained, with that call still to come back.
    kernel.drain_node("caller").unwrap();

    // A worker suspended by three failures, its funder told, with a job
    // in its hand that it has not handled.
    let failed = fail(kernel, 3);
    assert!(eventually(|| noted(kernel, "lead", "told").len() == 1));
    let kept = job(kernel, json!({ "name": "kept" }));
    // One of the jobs it failed, sent again: that waits in its queue.
    let letter = kernel.dead_letters().remove(0).message_id;
    let resent = kernel.resend(&letter).unwrap();

    // A paused node with a message it has not handled, and another
    // whose run is then cancelled.
    kernel.pause_node("stranger").unwrap();
    let held = kernel
        .send("stranger", "resume", json!({ "node": "nobody" }))
        .unwrap();
    let dropped = kernel
        .send("stranger", "resume", json!({ "node": "nobody" }))
        .unwrap();
    kernel.cancel_run(&dropped).unwrap();
    // A run cancelled with a call out, which never comes back.
    let cut_off = kernel
        .send("lead", "busy", json!({ "name": "cut" }))
        .unwrap();
    assert!(desk.wait_asked("cut"));
    kernel.cancel_run(&cut_off).unwrap();

    let ready = json!({
        "retried": retried.as_str(),
        "failed": failed.iter().map(RunId::as_str).collect::<Vec<_>>(),
        "kept": kept.as_str(),
        "resent": resent.as_str(),
        "letter": letter.as_str(),
        "held": held.as_str(),
        "dropped": dropped.as_str(),
        "cut_off": cut_off.as_str(),
        "records": kernel.log().unwrap().len(),
    });
    std::mem::forget(rig);
    // Written to one side and moved into place, so that the test never
    // reads half of it.
    let writing = root.join("ready.json.writing");
    std::fs::write(&writing, serde_json::to_vec(&ready).unwrap()).unwrap();
    std::fs::rename(writing, root.join("ready.json")).unwrap();
    loop {
        std::thread::park();
    }
}

/// Run the first process until it reports ready, then kill it. Returns
/// what it reported.
fn run_and_kill(root: &Path) -> Value {
    let stderr = std::fs::File::create(root.join("child-stderr.log")).unwrap();
    let mut child = Command::new(std::env::current_exe().unwrap())
        .args(["--ignored", "--exact", "slice6_worker", "--nocapture"])
        .env(MODE_ENV, "all")
        .env(ROOT_ENV, root)
        .stdout(Stdio::null())
        .stderr(stderr)
        .spawn()
        .unwrap();
    let deadline = Instant::now() + Duration::from_secs(60);
    let ready = root.join("ready.json");
    while !ready.exists() {
        if let Some(status) = child.try_wait().unwrap() {
            panic!(
                "the first process exited ({status}) before it was ready:\n{}",
                std::fs::read_to_string(root.join("child-stderr.log")).unwrap_or_default()
            );
        }
        assert!(
            Instant::now() < deadline,
            "the first process did not become ready"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
    child.kill().unwrap();
    let status = child.wait().unwrap();
    assert!(!status.success(), "the first process must die by the kill");
    serde_json::from_str(&std::fs::read_to_string(ready).unwrap()).unwrap()
}

#[test]
fn test_7_all_of_it_survives_a_crash() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let said = run_and_kill(root);
    let store = root.join("store");
    let (retried, kept, resent) = (
        run_named(&said, "retried"),
        run_named(&said, "kept"),
        run_named(&said, "resent"),
    );
    let (held, dropped, cut_off) = (
        run_named(&said, "held"),
        run_named(&said, "dropped"),
        run_named(&said, "cut_off"),
    );
    let letter = MessageId::parse(said["letter"].as_str().unwrap()).unwrap();

    // What the log alone says, before anything is started on it.
    let before = read_model(&store).unwrap();
    // The call is at its second attempt, which is not out, and has a
    // time to be made at.
    let waiting: Vec<_> = before
        .pending_effects()
        .values()
        .filter(|pending| pending.intent.run_id == retried)
        .collect();
    assert_eq!(waiting.len(), 1);
    assert_eq!((waiting[0].attempt, waiting[0].dispatched), (2, false));
    let retry_at = waiting[0].retry_at_ms.unwrap();
    // The worker is suspended, with its funder told and its count kept.
    let suspension = before.suspension("worker").unwrap();
    assert_eq!((suspension.failures, suspension.told), (3, true));
    assert_eq!(before.failures_in_a_row("worker"), 3);
    // The host's pause and drain stand.
    assert_eq!(before.host_hold("stranger"), HostHold::Paused);
    assert_eq!(before.host_hold("caller"), HostHold::Draining);
    assert_eq!(before.host_hold("worker"), HostHold::Open);
    // The cancelled runs are cancelled, and the message sent again is
    // known to have been.
    assert_eq!(before.run_status(&dropped), Some(RunStatus::Cancelled));
    assert_eq!(before.run_status(&cut_off), Some(RunStatus::Cancelled));
    assert_eq!(before.resent(&letter), std::slice::from_ref(&resent));
    assert_eq!(before.run_status(&kept), Some(RunStatus::Running));
    assert_eq!(before.run_status(&held), Some(RunStatus::Running));
    assert_eq!(before.version(), 1);

    // A new process recovers on the store. Its adapters are new ones:
    // the calls the first process made are known only from disk.
    let adapters = Adapters::at(root);
    let gate = Gate::default();
    let _answer = AnswerOnDrop(adapters.desk.clone());
    let kernel = Kernel::recover(
        &KernelConfig::new(&store),
        components(&gate),
        adapters.registry(),
    )
    .unwrap();

    // The second attempt is made, once, no sooner than it was due, and
    // succeeds. The caller is draining, and still handles the answer.
    assert_eq!(ended(&kernel, &retried), Some(RunStatus::Succeeded));
    assert_eq!(
        noted(&kernel, "caller", "done"),
        [json!({ "name": "r", "call": 2 })]
    );
    assert_eq!(adapters.flaky.calls("r"), 2);
    let log = kernel.log().unwrap();
    let dispatched: Vec<(u32, u64)> = log
        .iter()
        .filter_map(|record| match record {
            RuntimeRecordV1::EffectDispatched {
                effect_id,
                attempt,
                dispatched_at_ms,
                ..
            } if *effect_id == waiting[0].intent.id => Some((*attempt, *dispatched_at_ms)),
            _ => None,
        })
        .collect();
    assert_eq!(dispatched.len(), 2);
    assert_eq!((dispatched[0].0, dispatched[1].0), (1, 2));
    assert!(dispatched[1].1 >= retry_at);
    // Draining still: it takes in nothing new.
    assert!(matches!(
        kernel.send("caller", "call", json!({ "name": "new" })),
        Err(SendError::Draining(_))
    ));

    // The call of the cancelled run was cut off by the kill. It is not
    // made again: whether it happened is not known, and nothing waits
    // for it.
    assert!(log.iter().any(|record| matches!(
        record,
        RuntimeRecordV1::EffectCompleted {
            outcome: EffectOutcome::Indeterminate,
            source: EffectSource::Called,
            ..
        }
    )));
    assert_eq!(adapters.desk.asked(), Vec::<String>::new());
    assert_eq!(kernel.run_status(&cut_off), Some(RunStatus::Cancelled));
    assert_eq!(kernel.run_status(&dropped), Some(RunStatus::Cancelled));

    // The worker is still suspended and the stranger still paused:
    // neither has handled what it has, and the lead is not told again.
    std::thread::sleep(Duration::from_millis(300));
    assert!(suspended(&kernel, "worker"));
    assert_eq!(kernel.run_status(&kept), Some(RunStatus::Running));
    assert_eq!(kernel.run_status(&held), Some(RunStatus::Running));
    assert_eq!(notices(&kernel.log().unwrap()), 1);
    assert_eq!(done(&kernel), Vec::<Value>::new());

    // Each is resumed, and goes on from where it was.
    kernel.resume_node("stranger").unwrap();
    assert_eq!(ended(&kernel, &held), Some(RunStatus::Succeeded));
    let resuming = kernel
        .send("lead", "resume", json!({ "node": "worker" }))
        .unwrap();
    assert_eq!(ended(&kernel, &resuming), Some(RunStatus::Succeeded));
    assert_eq!(ended(&kernel, &kept), Some(RunStatus::Succeeded));
    assert_eq!(done(&kernel), [json!("kept")]);
    // The job that was sent again fails again, as the bad job it is.
    assert_eq!(ended(&kernel, &resent), Some(RunStatus::Failed));
    kernel.resume_node("caller").unwrap();
    let after = call(&kernel, json!({ "name": "new" }));
    assert_eq!(ended(&kernel, &after), Some(RunStatus::Succeeded));
    assert_eq!(kernel.fault(), None);
}

// ---------------------------------------------------------------------
// 8. A recorded run with retries replays to identical records.
// ---------------------------------------------------------------------
#[test]
fn test_8_a_recorded_run_with_retries_replays_to_identical_records() {
    let dir = tempfile::tempdir().unwrap();
    let (parent_root, branch_root) = (dir.path().join("parent"), dir.path().join("branch"));
    std::fs::create_dir_all(&parent_root).unwrap();
    let parent = start(&parent_root);
    // The recording: two failed attempts, half a second apart, a third
    // that succeeds, and a second call that uses up its attempts.
    let runs = [
        call(
            &parent.kernel,
            json!({ "name": "a", "fail": 2, "attempts": 3, "wait_ms": 500 }),
        ),
        call(
            &parent.kernel,
            json!({ "name": "b", "fail": 9, "attempts": 2, "wait_ms": 100 }),
        ),
    ];
    for run in &runs {
        assert_eq!(ended(&parent.kernel, run), Some(RunStatus::Succeeded));
    }
    let recorded = (
        noted(&parent.kernel, "caller", "done"),
        noted(&parent.kernel, "caller", "failed"),
    );
    let recording = parent.kernel.recording(&runs).unwrap();
    parent.kernel.shutdown();

    Branch::create(
        parent_root.join("store"),
        &branch_root,
        &BranchPlan::new("no change", runs.clone()),
    )
    .unwrap();
    // The branch has adapters of its own, which are never called.
    std::fs::create_dir_all(dir.path().join("elsewhere")).unwrap();
    let adapters = Adapters::at(&dir.path().join("elsewhere"));
    let branch = Branch::open(
        &KernelConfig::new(&branch_root),
        parent_root.join("store"),
        components(&Gate::default()),
        adapters.registry(),
        EffectAdapterRegistry::default(),
    )
    .unwrap();
    let began = Instant::now();
    let report = branch.replay().unwrap();
    // Every attempt reuses the recorded attempt of its number, with no
    // wait between them.
    assert!(
        began.elapsed() < Duration::from_millis(900),
        "the replay took {:?}",
        began.elapsed()
    );
    assert_eq!(
        (adapters.flaky.calls("a"), adapters.flaky.calls("b")),
        (0, 0)
    );
    // The same records, from the first to the last.
    assert!(report.follow.reproduced(), "{}", report.follow);
    assert_eq!(report.follow.recorded, recording.records().len());
    let log = branch.log().unwrap();
    assert_eq!(attempts(&log), [1, 2, 3, 1, 2]);
    assert_eq!(failed_attempts(&log), [1, 2, 1]);
    assert!(log.iter().all(|record| !matches!(
        record,
        RuntimeRecordV1::EffectDispatched { source, .. } if *source != EffectSource::Reused
    )));
    // And the node was told the same.
    assert_eq!(
        (
            noted(&branch, "caller", "done"),
            noted(&branch, "caller", "failed")
        ),
        recorded
    );
    branch.shutdown();
    // The same again by reading the two stores, with nothing running.
    let check = Branch::check_reproduction(parent_root.join("store"), &branch_root).unwrap();
    assert!(check.reproduced(), "{check}");
}
