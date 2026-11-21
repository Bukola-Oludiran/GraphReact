//! A stored sample of a store in log format 7.
//!
//! From the next slice on, every change of the log or bundle format
//! ships with a migration, and with a stored sample of the format it
//! replaces to test the migration against. This is the first sample: a
//! store written by the kernel as it stood at the end of the sixth
//! slice, kept under `tests/samples/log-format-7`, with what it held
//! written beside it in `expected.json`.
//!
//! The sample is never opened where it lies. A test copies it and works
//! on the copy.
//!
//! When the log format next changes, the sample stays as it is: it is
//! then the old format's sample, to be migrated by copy. The tests here
//! that read it with this code become the tests of that migration.

mod support;

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use graphreact_kernel::{
    is_timer, read_model, skew_clock_for_tests, Changeset, Components, HostHold, Kernel,
    KernelConfig, Model, ScheduleSpec, Structure, Submission,
};
use graphreact_persistence::{EffectAdapterRegistry, RunStatus, RuntimeRecordV1, FORMAT_VERSION};
use serde_json::{json, Map, Value};
use support::{
    copy_dir, crew_floor, crew_with, eventually, everything_in, noted, with_caller, Desk, Flaky,
    Gate, PATIENCE,
};

/// Ten years, in milliseconds: long enough that nothing set for it comes
/// due while anyone is looking.
const TEN_YEARS_MS: u64 = 10 * 365 * 24 * 60 * 60 * 1_000;

fn sample_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/samples/log-format-7")
}

fn components() -> Components {
    let open = Gate::default();
    open.open();
    with_caller(crew_with(&open))
}

fn registry() -> EffectAdapterRegistry {
    let mut registry = EffectAdapterRegistry::default();
    registry.register("desk", Arc::new(Desk::default()));
    registry.register("flaky", Arc::new(Flaky::default()));
    registry
}

/// The crew's floor, a caller, and a clockwork: a mender the lead funds,
/// with one seat, that is sent a job every second.
fn floor() -> Structure {
    let components = components();
    crew_floor(2, Some("lead"))
        .with_node(components.node("caller", "Caller").unwrap())
        .with_node(
            components
                .node("clockwork", "Mender")
                .unwrap()
                .funded_by("lead")
                .with_schedule(
                    "beat",
                    ScheduleSpec::every(Duration::from_secs(1), "job", json!({ "name": "beat" })),
                ),
        )
}

/// What a store holds, as plain facts that do not depend on how this
/// code keeps them: enough to tell whether another reading of the same
/// store, or of a migrated copy of it, came to the same state.
fn facts(model: &Model) -> Value {
    let structure = model.structure();
    let mut nodes = Map::new();
    for (id, spec) in &structure.nodes {
        let seats: Vec<Value> = model
            .seats(id)
            .iter()
            .map(|seat| {
                json!({
                    "item": seat.item.as_str(),
                    "run": seat.run_id.as_str(),
                    "outstanding": seat.outstanding,
                    "held": seat.held,
                })
            })
            .collect();
        let queue: Vec<&str> = model.queue(id).map(|message| message.id.as_str()).collect();
        let mail: Vec<&str> = model
            .mailbox(id)
            .into_iter()
            .flatten()
            .map(|message| message.id.as_str())
            .collect();
        let hold = match model.host_hold(id) {
            HostHold::Open => "open",
            HostHold::Paused => "paused",
            HostHold::Draining => "draining",
        };
        let suspended = model.suspension(id).map(|suspension| {
            json!({
                "since_ms": suspension.since_ms,
                "failures": suspension.failures,
                "told": suspension.told,
            })
        });
        let meter = model.meter(id).map(|meter| {
            json!({
                "activations": meter.activations,
                "failed_activations": meter.failed_activations,
                "effect_dispatches": meter.effect_dispatches,
                "failed_attempts": meter.failed_attempts,
                "counters": meter.counters,
            })
        });
        nodes.insert(
            id.clone(),
            json!({
                "component": spec.component,
                "version": spec.version,
                "funder": spec.funder,
                "capacity": spec.capacity,
                "queue_limit": spec.queue_limit,
                "schedules": spec.schedules.keys().collect::<Vec<_>>(),
                "seats": seats,
                "queue": queue,
                "mail": mail,
                "host_hold": hold,
                "suspended": suspended,
                "failures_in_a_row": model.failures_in_a_row(id),
                "state": model.node_state(id),
                "meter": meter,
            }),
        );
    }
    let waiting: Vec<Value> = model
        .waiting_sends()
        .map(|sent| {
            json!({
                "message": sent.message.id.as_str(),
                "from": sent.message.from,
                "to": sent.message.to,
                "since_ms": sent.since_ms,
                "wait_ms": sent.wait_ms,
            })
        })
        .collect();
    let effects: Vec<Value> = model
        .pending_effects()
        .iter()
        .map(|(id, pending)| {
            json!({
                "id": id.as_str(),
                "node": pending.intent.node_id,
                "timer": is_timer(&pending.intent),
                "dispatched": pending.dispatched,
                "attempt": pending.attempt,
                "max_attempts": pending.intent.max_attempts,
                "retry_at_ms": pending.retry_at_ms,
                "due_at_ms": pending.due_at_ms,
            })
        })
        .collect();
    let letters: Vec<Value> = model
        .dead_letters()
        .iter()
        .map(|letter| {
            json!({
                "message": letter.message_id.as_str(),
                "run": letter.run_id.as_str(),
                "node": letter.node_id,
                "reason": letter.reason,
                "sent_again_as": model
                    .resent(&letter.message_id)
                    .iter()
                    .map(graphreact_persistence::RunId::as_str)
                    .collect::<Vec<_>>(),
            })
        })
        .collect();
    let runs: Vec<Value> = model
        .known_runs()
        .iter()
        .map(|run| {
            json!({
                "run": run.as_str(),
                "status": format!("{:?}", model.run_status(run).unwrap_or(RunStatus::Queued)),
                "steps": model.run_steps(run).map(|steps| steps.steps),
            })
        })
        .collect();
    let schedules: Map<String, Value> = model
        .schedule_states()
        .iter()
        .map(|((node, name), state)| {
            (
                format!("{node}/{name}"),
                json!({ "anchor_ms": state.anchor_ms, "last_slot": state.last_slot }),
            )
        })
        .collect();
    json!({
        "version": model.version(),
        "digest": model.digest().hex(),
        "versions": model.history().len(),
        "as_of_ms": model.now_ms(),
        "balances": model.balances(),
        "nodes": nodes,
        "waiting_sends": waiting,
        "pending_effects": effects,
        "dead_letters": letters,
        "runs": runs,
        "schedules": schedules,
    })
}

/// How many records of each kind a log holds, by the kind's name.
fn kinds(log: &[RuntimeRecordV1]) -> Map<String, Value> {
    let mut counts = std::collections::BTreeMap::<String, u64>::new();
    for record in log {
        let debug = format!("{record:?}");
        let name = debug
            .split(|c: char| !c.is_alphanumeric())
            .next()
            .unwrap_or_default()
            .to_owned();
        *counts.entry(name).or_default() += 1;
    }
    counts
        .into_iter()
        .map(|(name, count)| (name, json!(count)))
        .collect()
}

fn ended(kernel: &Kernel, run: &graphreact_persistence::RunId) -> Option<RunStatus> {
    assert!(kernel.wait_until(PATIENCE, |model| {
        model.run_status(run).is_some_and(RunStatus::is_terminal)
    }));
    kernel.run_status(run)
}

/// Wait until the kernel has written nothing for a while. A store with a
/// timer armed and a send waiting is never idle, so this is how a test
/// tells that nothing more is on its way.
fn settled(kernel: &Kernel) -> usize {
    let mut records = kernel.log().unwrap().len();
    loop {
        std::thread::sleep(Duration::from_millis(400));
        let now = kernel.log().unwrap().len();
        if now == records {
            return records;
        }
        records = now;
    }
}

/// Write the sample. This is run by hand, once, when the format is
/// settled:
///
/// ```text
/// GRX_WRITE_SAMPLE=1 cargo test -p graphreact-kernel --test sample_store \
///     -- --ignored --exact write_the_sample
/// ```
///
/// It refuses to write over a sample that is already there.
#[test]
#[ignore = "writes the stored sample of this log format; run by hand, once"]
fn write_the_sample() {
    if std::env::var("GRX_WRITE_SAMPLE").is_err() {
        return;
    }
    let target = sample_dir();
    assert!(
        !target.join("runtime.grxlog").exists(),
        "{} already holds a sample; a stored sample is written once and then left alone",
        target.display()
    );
    let dir = tempfile::tempdir().unwrap();
    let kernel = Kernel::create(
        &KernelConfig::new(dir.path()),
        components(),
        registry(),
        floor(),
    )
    .unwrap();
    let send = |node: &str, message_type: &str, payload: Value| {
        kernel.send(node, message_type, payload).unwrap()
    };

    // A schedule that has fired once, and has then been changed, which
    // makes a second version of the structure.
    assert!(eventually(|| noted(&kernel, "clockwork", "done").len() == 1));
    kernel
        .door()
        .submit(Submission::new(
            Changeset::new().set_schedule(
                "clockwork",
                "beat",
                ScheduleSpec::every(
                    Duration::from_secs(60 * 60),
                    "job",
                    json!({ "name": "beat" }),
                ),
            ),
            "sample",
            "hourly from here on",
        ))
        .unwrap();
    // A seat taken by an item with a timer that will not fire for ten
    // years, and a job queued behind it.
    send(
        "clockwork",
        "job",
        json!({ "name": "napper", "nap_ms": TEN_YEARS_MS }),
    );
    assert!(eventually(|| noted(&kernel, "clockwork", "done").len() == 2));
    send("clockwork", "job", json!({ "name": "behind the napper" }));

    // A call whose first attempt failed, with the next ten years off.
    send(
        "caller",
        "call",
        json!({ "name": "r", "fail": 1, "attempts": 3, "wait_ms": TEN_YEARS_MS }),
    );
    assert!(eventually(|| kernel.log().unwrap().iter().any(|record| {
        matches!(record, RuntimeRecordV1::EffectAttemptFailed { .. })
    })));

    // A job done, and then a worker suspended by three failures, with
    // its funder told.
    let good = send("worker", "job", json!({ "name": "done before" }));
    assert_eq!(ended(&kernel, &good), Some(RunStatus::Succeeded));
    for index in 0..3 {
        let run = send(
            "worker",
            "job",
            json!({ "name": format!("bad-{index}"), "bad": true }),
        );
        assert_eq!(ended(&kernel, &run), Some(RunStatus::Failed));
    }
    assert!(eventually(|| noted(&kernel, "lead", "told").len() == 1));
    // One of the set-aside jobs is sent again, and takes the worker's
    // seat. Two more jobs fill its queue, and a job the feeder sends
    // waits to leave the feeder.
    let letter = kernel.dead_letters().remove(0).message_id;
    kernel.resend(&letter).unwrap();
    send("worker", "job", json!({ "name": "queued-1" }));
    send("worker", "job", json!({ "name": "queued-2" }));
    send("feeder", "feed", json!({ "name": "waiting to leave" }));
    assert!(kernel.wait_until(PATIENCE, |model| model.waiting_sends().count() == 1));
    // The feeder is set draining, with that send still in its hand.
    kernel.drain_node("feeder").unwrap();

    // A paused node with a message it has not handled, and a second
    // message whose run was cancelled.
    kernel.pause_node("stranger").unwrap();
    send("stranger", "resume", json!({ "node": "nobody" }));
    let dropped = send("stranger", "resume", json!({ "node": "nobody" }));
    kernel.cancel_run(&dropped).unwrap();

    settled(&kernel);
    assert_eq!(kernel.fault(), None);
    let log = kernel.log().unwrap();
    kernel.shutdown();

    // The sample is the log and the bundles. The lock file and the
    // empty directories a store also has are made again when it is
    // opened.
    std::fs::create_dir_all(target.join("bundles")).unwrap();
    std::fs::copy(
        dir.path().join("runtime.grxlog"),
        target.join("runtime.grxlog"),
    )
    .unwrap();
    for entry in std::fs::read_dir(dir.path().join("bundles")).unwrap() {
        let path = entry.unwrap().path();
        std::fs::copy(
            &path,
            target.join("bundles").join(path.file_name().unwrap()),
        )
        .unwrap();
    }
    let model = read_model(&target).unwrap();
    let expected = json!({
        "log_format": FORMAT_VERSION,
        "records": log.len(),
        "record_kinds": kinds(&log),
        "state": facts(&model),
    });
    std::fs::write(
        target.join("expected.json"),
        serde_json::to_string_pretty(&expected).unwrap() + "\n",
    )
    .unwrap();
}

/// What was written beside the sample when it was made.
fn expected() -> Value {
    let path = sample_dir().join("expected.json");
    serde_json::from_str(&std::fs::read_to_string(&path).unwrap_or_else(|error| {
        panic!("{}: {error}", path.display());
    }))
    .unwrap()
}

/// A copy of the sample, to work on.
fn copy_of_the_sample() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    copy_dir(&sample_dir(), dir.path());
    dir
}

#[test]
fn the_stored_sample_reads_back_to_what_it_held_when_it_was_written() {
    let expected = expected();
    // The sample is in the format this code writes. When that is no
    // longer so, this test is the wrong test: the sample has to be
    // migrated by copy first, and the copy read.
    assert_eq!(expected["log_format"], json!(FORMAT_VERSION));
    let untouched = everything_in(&sample_dir());

    let copy = copy_of_the_sample();
    let model = read_model(copy.path()).unwrap();
    assert_eq!(facts(&model), expected["state"]);
    let log = graphreact_persistence::StoreReader::open(copy.path())
        .unwrap()
        .read_log()
        .unwrap();
    assert_eq!(json!(log.records.len()), expected["records"]);
    assert_eq!(Value::Object(kinds(&log.records)), expected["record_kinds"]);
    // Reading changed neither the copy's log nor the sample itself.
    assert_eq!(everything_in(&sample_dir()), untouched);
}

#[test]
fn the_stored_sample_holds_what_a_sample_of_this_format_is_meant_to_hold() {
    let copy = copy_of_the_sample();
    let model = read_model(copy.path()).unwrap();
    // Mail queued, and seats taken.
    assert_eq!(model.queue("worker").count(), 2);
    assert_eq!(model.queue("clockwork").count(), 1);
    assert_eq!(model.seats("worker").len(), 1);
    assert_eq!(model.seats("clockwork").len(), 1);
    assert_eq!(model.seats("caller").len(), 1);
    // A send waiting to leave.
    assert_eq!(model.waiting_sends().count(), 1);
    assert_eq!(model.seats("feeder").len(), 1);
    // A timer, armed, and a call between attempts.
    let effects: Vec<_> = model.pending_effects().values().collect();
    assert_eq!(effects.len(), 2);
    let timer = effects
        .iter()
        .find(|pending| is_timer(&pending.intent))
        .unwrap();
    assert!(timer.dispatched && timer.due_at_ms.is_some());
    let call = effects
        .iter()
        .find(|pending| !is_timer(&pending.intent))
        .unwrap();
    assert_eq!((call.attempt, call.dispatched), (2, false));
    assert!(call.retry_at_ms.is_some());
    // A schedule, changed once, that has fired once.
    assert_eq!(model.version(), 2);
    let schedule = model.schedule_states()[&("clockwork".to_owned(), "beat".to_owned())];
    assert!(schedule.anchor_ms.is_some());
    assert_eq!(
        model.structure().nodes["clockwork"].schedules["beat"].every_ms,
        60 * 60 * 1_000
    );
    // A paused node, a draining node and a suspended node.
    assert_eq!(model.host_hold("stranger"), HostHold::Paused);
    assert_eq!(model.host_hold("feeder"), HostHold::Draining);
    let suspension = model.suspension("worker").unwrap();
    assert_eq!((suspension.failures, suspension.told), (3, true));
    // Set-aside messages, one of them sent again, and a cancelled run.
    assert_eq!(model.dead_letters().len(), 4);
    assert_eq!(model.resent(&model.dead_letters()[0].message_id).len(), 1);
    let cancelled = model
        .known_runs()
        .iter()
        .filter(|run| model.run_status(run) == Some(RunStatus::Cancelled))
        .count();
    assert_eq!(cancelled, 1);
    // Balances: the lead began with five, and has paid for the worker's
    // seat, the clockwork's seat and the clockwork's schedule.
    assert_eq!(model.balance("lead"), Some(2));
    assert_eq!(model.balance("stranger"), Some(5));
    // Every kind of record the sixth slice added is in it.
    let kinds = expected()["record_kinds"].clone();
    for kind in [
        "EffectAttemptFailed",
        "SuspensionNoticed",
        "NodeControlled",
        "RunCancelled",
        "MessageResent",
        "ScheduleFired",
        "StructureChanged",
        "MessageDeadLettered",
    ] {
        assert!(kinds[kind].as_u64().unwrap_or(0) > 0, "no `{kind}` record");
    }
}

/// Puts the clock right again, whatever becomes of the test.
struct ClockPutRight;

impl Drop for ClockPutRight {
    fn drop(&mut self) {
        skew_clock_for_tests(0);
    }
}

/// Have every kernel in this process read the clock as a second after
/// the sample's last record. The sample has a schedule and a timer in
/// it, and time with no process running counts toward both: started by
/// the true time, a kernel would fire the schedule for every hour since
/// the sample was written, and in ten years the timer. A test of the
/// sample must come to the same thing whenever it is run.
fn at_the_samples_own_time() -> ClockPutRight {
    let last = expected()["state"]["as_of_ms"].as_u64().unwrap();
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_millis();
    let back = i64::try_from(now).unwrap() - i64::try_from(last + 1_000).unwrap();
    skew_clock_for_tests(-back);
    ClockPutRight
}

#[test]
fn a_kernel_starts_on_a_copy_of_the_stored_sample_and_goes_on_from_it() {
    let _clock = at_the_samples_own_time();
    let copy = copy_of_the_sample();
    let before = facts(&read_model(copy.path()).unwrap());
    let kernel =
        Kernel::recover(&KernelConfig::new(copy.path()), components(), registry()).unwrap();
    settled(&kernel);
    assert_eq!(kernel.fault(), None);
    // Starting made no call and settled nothing. It wrote one record,
    // that the store was down, because a send is waiting on a deadline.
    let log = kernel.log().unwrap();
    assert_eq!(json!(log.len() - 1), expected()["records"]);
    assert!(matches!(log.last(), Some(RuntimeRecordV1::Resumed { .. })));
    let mut after = Value::Null;
    kernel.wait_until(Duration::ZERO, |model| {
        after = facts(model);
        true
    });
    for part in [
        "version",
        "digest",
        "balances",
        "nodes",
        "waiting_sends",
        "pending_effects",
        "dead_letters",
        "runs",
        "schedules",
    ] {
        assert_eq!(after[part], before[part], "{part}");
    }

    // It goes on from there. The worker is resumed: the job that was
    // sent again fails again, and the two that were queued are done,
    // and the feeder's send gets in and is done.
    kernel.resume_node("worker").unwrap();
    assert!(eventually(|| noted(&kernel, "worker", "done")
        == [
            json!("done before"),
            json!("queued-1"),
            json!("queued-2"),
            json!("waiting to leave")
        ]));
    // The stranger is resumed, and handles the message it had.
    kernel.resume_node("stranger").unwrap();
    assert!(kernel.wait_until(PATIENCE, |model| model
        .mailbox("stranger")
        .is_none_or(std::collections::VecDeque::is_empty)));
    assert_eq!(kernel.fault(), None);
}
