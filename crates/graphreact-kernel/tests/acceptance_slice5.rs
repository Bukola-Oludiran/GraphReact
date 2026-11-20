//! The acceptance tests for time: timers, schedules, deadlines on holds
//! and a default deadline for every effect.
//!
//! Where a test needs the kernel to be down, a real process is killed:
//! this test binary is started again as a child, the child runs a kernel
//! until it reports that it is ready, and the test kills it outright.

mod support;

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use graphreact_kernel::{
    ActivationCtx, Branch, BranchPlan, Changeset, Components, Contract, EffectRequest,
    HandlerError, Incoming, Kernel, KernelConfig, ScheduleSpec, Structure, Submission, INGRESS,
};
use graphreact_persistence::{
    DurableMessage, EffectAdapterRegistry, EffectId, EffectOutcome, EffectSource, MessageId, RunId,
    RunStatus, RuntimeRecordV1, StoreReader, HOLD_EXPIRED, TIMED_OUT,
};
use serde_json::{json, Value};
use support::{desk_registry, eventually, note, noted, AnswerOnDrop, Desk, PATIENCE};

const MODE_ENV: &str = "GRX_KERNEL_SLICE5_MODE";
const ROOT_ENV: &str = "GRX_KERNEL_SLICE5_ROOT";

/// One node that can do everything these tests need: nap on a timer and
/// cancel it, note the ticks of a schedule, hold a part, and ask the desk
/// something without saying how long it may take.
fn workers() -> Components {
    Components::new().with(
        "Worker",
        Contract::new()
            .accepts_external(["nap", "cancel", "tick", "part", "ask"])
            .accepts(["woke", "answered", "unanswered", HOLD_EXPIRED]),
        |ctx: &mut ActivationCtx<'_>, message: &Incoming| -> Result<(), HandlerError> {
            match message.message_type.as_str() {
                "nap" => {
                    let ms = message.payload["ms"].as_u64().unwrap_or(0);
                    let timer = ctx.timer_after("wake", Duration::from_millis(ms), "woke")?;
                    ctx.set_state("timer", json!(timer.as_str()));
                }
                "cancel" => {
                    let timer = ctx
                        .state("timer")
                        .and_then(Value::as_str)
                        .unwrap_or_default()
                        .to_owned();
                    ctx.cancel_timer(EffectId::parse(timer)?);
                }
                "woke" => note(ctx, "woke", message.payload.clone()),
                "tick" => note(ctx, "ticks", message.payload.clone()),
                "part" => match message.payload["hold_ms"].as_u64() {
                    Some(ms) => ctx.hold_for(Duration::from_millis(ms)),
                    None => ctx.hold(),
                },
                HOLD_EXPIRED => note(ctx, "expired", message.payload.clone()),
                "ask" => {
                    // No deadline is given.
                    ctx.effect(EffectRequest {
                        key: "ask".into(),
                        adapter: "desk".into(),
                        operation: "ask".into(),
                        input: json!({ "name": message.payload["name"] }),
                        result_type: "answered".into(),
                        error_type: "unanswered".into(),
                    })?;
                }
                "answered" => note(ctx, "answered", message.payload.clone()),
                _ => note(ctx, "unanswered", message.payload.clone()),
            }
            Ok(())
        },
    )
}

fn beat() -> ScheduleSpec {
    ScheduleSpec::every(Duration::from_secs(1), "tick", json!({ "beat": true }))
}

/// One worker with two seats, and a schedule if asked.
fn floor(scheduled: bool) -> Structure {
    let worker = workers().node("worker", "Worker").unwrap().with_capacity(2);
    Structure::new().with_node(if scheduled {
        worker.with_schedule("beat", beat())
    } else {
        worker
    })
}

fn start_with(
    root: &Path,
    desk: &Desk,
    config: impl FnOnce(KernelConfig) -> KernelConfig,
    scheduled: bool,
) -> Kernel {
    Kernel::create(
        &config(KernelConfig::new(root)),
        workers(),
        desk_registry(desk),
        floor(scheduled),
    )
    .unwrap()
}

fn start(root: &Path, scheduled: bool) -> Kernel {
    start_with(root, &Desk::default(), |config| config, scheduled)
}

fn recover(root: &Path) -> Kernel {
    Kernel::recover(
        &KernelConfig::new(root),
        workers(),
        desk_registry(&Desk::default()),
    )
    .unwrap()
}

fn records_of(root: &Path) -> Vec<RuntimeRecordV1> {
    StoreReader::open(root).unwrap().read_log().unwrap().records
}

fn dispatches(log: &[RuntimeRecordV1]) -> Vec<EffectSource> {
    log.iter()
        .filter_map(|record| match record {
            RuntimeRecordV1::EffectDispatched { source, .. } => Some(*source),
            _ => None,
        })
        .collect()
}

/// Each completion: how it ended, the message it carried, when, and how
/// it was settled.
fn completions(
    log: &[RuntimeRecordV1],
) -> Vec<(EffectOutcome, Option<DurableMessage>, u64, EffectSource)> {
    log.iter()
        .filter_map(|record| match record {
            RuntimeRecordV1::EffectCompleted {
                outcome,
                result_message,
                completed_at_ms,
                source,
                ..
            } => Some((
                outcome.clone(),
                result_message.clone(),
                *completed_at_ms,
                *source,
            )),
            _ => None,
        })
        .collect()
}

/// The stamp of the first commit of a run: when it asked for whatever
/// it asked for.
fn asked_at(log: &[RuntimeRecordV1], run: &RunId) -> u64 {
    log.iter()
        .find_map(|record| match record {
            RuntimeRecordV1::ActivationCommitted(commit) if commit.run_id == *run => {
                Some(commit.flow.committed_at_ms)
            }
            _ => None,
        })
        .unwrap()
}

/// Each firing of a schedule: the message, its slot, and how many slots
/// it stands for.
fn firings(log: &[RuntimeRecordV1]) -> Vec<(DurableMessage, u64, u64)> {
    log.iter()
        .filter_map(|record| match record {
            RuntimeRecordV1::ScheduleFired {
                message,
                slot,
                covers,
                ..
            } => Some((message.clone(), *slot, *covers)),
            _ => None,
        })
        .collect()
}

fn restarts(log: &[RuntimeRecordV1]) -> Vec<(u64, u64)> {
    log.iter()
        .filter_map(|record| match record {
            RuntimeRecordV1::Resumed {
                stopped_at_ms,
                resumed_at_ms,
            } => Some((*stopped_at_ms, *resumed_at_ms)),
            _ => None,
        })
        .collect()
}

// ---------------------------------------------------------------------
// The child process.
// ---------------------------------------------------------------------

/// Run a kernel as the first process would, say what it did, and wait to
/// be killed.
#[test]
#[ignore = "child process; started by the acceptance tests"]
fn slice5_worker() {
    let (Ok(mode), Ok(root)) = (std::env::var(MODE_ENV), std::env::var(ROOT_ENV)) else {
        return;
    };
    let root = PathBuf::from(root);
    let store = root.join("store");
    let ready = match mode.as_str() {
        // A timer of 800 ms, asked for and armed.
        "timer" => {
            let kernel = start(&store, false);
            let run = kernel.send("worker", "nap", json!({ "ms": 800 })).unwrap();
            assert!(eventually(|| dispatches(&kernel.log().unwrap()).len() == 1));
            std::mem::forget(kernel);
            json!({ "run": run.as_str() })
        }
        // A schedule that has fired for its first two slots.
        "schedule" => {
            let kernel = start(&store, true);
            assert!(eventually(|| firings(&kernel.log().unwrap()).len() >= 2));
            assert!(eventually(|| noted(&kernel, "worker", "ticks").len() >= 2));
            std::mem::forget(kernel);
            json!({})
        }
        // A part held for a second and a half.
        "hold" => {
            let kernel = start(&store, false);
            let run = kernel
                .send("worker", "part", json!({ "hold_ms": 1_500 }))
                .unwrap();
            assert!(kernel.wait_until(PATIENCE, |model| {
                model.seats("worker").iter().any(|seat| seat.held)
            }));
            std::mem::forget(kernel);
            json!({ "run": run.as_str() })
        }
        other => panic!("unknown mode `{other}`"),
    };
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
/// what it reported and the moment it was killed.
fn run_and_kill(mode: &str, root: &Path) -> (Value, Instant) {
    let stderr = std::fs::File::create(root.join("child-stderr.log")).unwrap();
    let mut child = Command::new(std::env::current_exe().unwrap())
        .args(["--ignored", "--exact", "slice5_worker", "--nocapture"])
        .env(MODE_ENV, mode)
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
    let killed = Instant::now();
    let said = serde_json::from_str(&std::fs::read_to_string(ready).unwrap()).unwrap();
    (said, killed)
}

fn run_named(said: &Value) -> RunId {
    RunId::parse(said["run"].as_str().unwrap()).unwrap()
}

// ---------------------------------------------------------------------
// 1. A timer fires, is recorded, and a replay reuses it without waiting.
// ---------------------------------------------------------------------
#[test]
fn test_1_a_timer_fires_is_recorded_and_a_replay_reuses_it_without_waiting() {
    let dir = tempfile::tempdir().unwrap();
    let (parent_root, branch_root) = (dir.path().join("parent"), dir.path().join("branch"));
    let parent = start(&parent_root, false);
    let began = Instant::now();
    let run = parent
        .send("worker", "nap", json!({ "ms": 2_000 }))
        .unwrap();
    assert!(parent.wait_until(PATIENCE, |model| {
        model.run_status(&run) == Some(RunStatus::Succeeded)
    }));
    // It fired, two seconds after it was asked for and no sooner.
    assert!(began.elapsed() >= Duration::from_secs(2));
    let log = parent.log().unwrap();
    let asked = asked_at(&log, &run);
    let told = noted(&parent, "worker", "woke");
    assert_eq!(told, [json!({ "key": "wake", "due_at_ms": asked + 2_000 })]);
    // It is recorded: one dispatch when it was asked for, and one
    // completion that carries the message the node was sent.
    assert_eq!(dispatches(&log), [EffectSource::Called]);
    let fired = completions(&log);
    assert_eq!(fired.len(), 1);
    assert!(matches!(fired[0].0, EffectOutcome::Succeeded(_)));
    assert_eq!(fired[0].1.as_ref().unwrap().message_type, "woke");
    assert!(fired[0].2 >= asked + 2_000);
    parent.shutdown();

    // A replay reuses the recorded firing. It does not wait two seconds.
    Branch::create(
        &parent_root,
        &branch_root,
        &BranchPlan::new("no change", [run.clone()]),
    )
    .unwrap();
    let branch = Branch::open(
        &KernelConfig::new(&branch_root),
        &parent_root,
        workers(),
        desk_registry(&Desk::default()),
        EffectAdapterRegistry::default(),
    )
    .unwrap();
    let began = Instant::now();
    let report = branch.replay().unwrap();
    let took = began.elapsed();
    assert!(
        took < Duration::from_millis(1_500),
        "the replay took {took:?}"
    );
    assert!(report.follow.reproduced(), "{}", report.follow);
    let log = branch.log().unwrap();
    assert_eq!(dispatches(&log), [EffectSource::Reused]);
    assert_eq!(completions(&log)[0].3, EffectSource::Reused);
    // The node is told exactly what it was told the first time.
    assert_eq!(noted(&branch, "worker", "woke"), told);
    assert_eq!(branch.run_status(&run), Some(RunStatus::Succeeded));
}

// ---------------------------------------------------------------------
// 2. A cancelled timer never fires.
// ---------------------------------------------------------------------
#[test]
fn test_2_a_cancelled_timer_never_fires() {
    let dir = tempfile::tempdir().unwrap();
    let kernel = start(dir.path(), false);
    let run = kernel.send("worker", "nap", json!({ "ms": 400 })).unwrap();
    assert!(eventually(|| dispatches(&kernel.log().unwrap()).len() == 1));
    assert_eq!(kernel.run_status(&run), Some(RunStatus::Waiting));

    let cancelling = kernel.send("worker", "cancel", json!({})).unwrap();
    assert!(kernel.wait_until(PATIENCE, |model| {
        model.run_status(&cancelling) == Some(RunStatus::Succeeded)
    }));
    // The cancel is in the record of the activation that asked for it.
    let cancelled: Vec<usize> = kernel
        .log()
        .unwrap()
        .into_iter()
        .filter_map(|record| match record {
            RuntimeRecordV1::ActivationCommitted(commit) if commit.run_id == cancelling => {
                Some(commit.flow.cancelled_timers.len())
            }
            _ => None,
        })
        .collect();
    assert_eq!(cancelled, [1]);
    // With the timer gone the nap has nothing to wait for.
    assert_eq!(kernel.run_status(&run), Some(RunStatus::Succeeded));
    assert!(kernel.wait_idle(PATIENCE));

    // Well past when it was due, it has not fired, here or in the log.
    std::thread::sleep(Duration::from_millis(700));
    assert_eq!(noted(&kernel, "worker", "woke"), Vec::<Value>::new());
    assert_eq!(completions(&kernel.log().unwrap()).len(), 0);
    kernel.shutdown();
    let model = graphreact_kernel::read_model(dir.path()).unwrap();
    assert!(model.pending_effects().is_empty());
    assert_eq!(model.run_status(&run), Some(RunStatus::Succeeded));
}

// ---------------------------------------------------------------------
// 3. A schedule fires each interval with its own run, and once after
//    downtime spanning three slots.
// ---------------------------------------------------------------------
#[test]
fn test_3_a_schedule_fires_each_interval_with_its_own_run_and_once_after_three_slots_down() {
    let dir = tempfile::tempdir().unwrap();
    let store = dir.path().join("store");
    // The first process runs until the schedule has fired twice. Then it
    // is killed.
    let (_, killed) = run_and_kill("schedule", dir.path());
    let before = records_of(&store);
    let fired_before = firings(&before);
    assert!(fired_before.len() >= 2);
    for (index, (message, slot, covers)) in fired_before.iter().enumerate() {
        // One firing for each slot, each a message from outside.
        assert_eq!((*slot, *covers), (index as u64 + 1, 1));
        assert_eq!(message.from, INGRESS);
    }
    // Each with a run of its own.
    assert_ne!(fired_before[0].0.run_id, fired_before[1].0.run_id);
    let last_before = fired_before.last().unwrap().1;

    // Down for long enough that three slots pass with nothing running.
    std::thread::sleep(Duration::from_millis(3_300).saturating_sub(killed.elapsed()));
    let kernel = recover(&store);
    assert!(eventually(
        || firings(&kernel.log().unwrap()).len() > fired_before.len()
    ));
    let fired = firings(&kernel.log().unwrap());
    let (message, slot, covers) = &fired[fired_before.len()];
    // One firing, for all the slots that were missed.
    assert!(*covers >= 3, "it stands for {covers} slots");
    assert_eq!(*slot, last_before + covers);
    assert!(kernel.wait_until(PATIENCE, |model| {
        model.run_status(&message.run_id) == Some(RunStatus::Succeeded)
    }));
    // And then the schedule goes on as before: the next slot, alone.
    assert!(eventually(
        || firings(&kernel.log().unwrap()).len() > fired_before.len() + 1
    ));
    let fired = firings(&kernel.log().unwrap());
    let (_, next_slot, next_covers) = &fired[fired_before.len() + 1];
    assert_eq!((*next_slot, *next_covers), (slot + 1, 1));
    // The node was sent one message for the three slots, not three:
    // it has had as many ticks as there are firings in the log.
    assert!(eventually(|| {
        noted(&kernel, "worker", "ticks").len() == firings(&kernel.log().unwrap()).len()
    }));
}

// ---------------------------------------------------------------------
// 4. A timer due during downtime fires on restart.
// ---------------------------------------------------------------------
#[test]
fn test_4_a_timer_due_during_downtime_fires_on_restart() {
    let dir = tempfile::tempdir().unwrap();
    let store = dir.path().join("store");
    // The first process asks for a timer of 800 ms and is killed.
    let (said, killed) = run_and_kill("timer", dir.path());
    let run = run_named(&said);
    let before = records_of(&store);
    let asked = asked_at(&before, &run);
    assert_eq!(dispatches(&before), [EffectSource::Called]);
    assert_eq!(completions(&before).len(), 0, "it had not fired");

    // Nothing runs while it comes due.
    std::thread::sleep(Duration::from_millis(1_300).saturating_sub(killed.elapsed()));
    assert_eq!(completions(&records_of(&store)).len(), 0);

    // On restart it fires: time down counted toward it.
    let kernel = recover(&store);
    assert!(kernel.wait_until(PATIENCE, |model| {
        model.run_status(&run) == Some(RunStatus::Succeeded)
    }));
    let log = kernel.log().unwrap();
    let fired = completions(&log);
    assert_eq!(fired.len(), 1);
    assert!(fired[0].2 >= asked + 800);
    assert_eq!(
        noted(&kernel, "worker", "woke"),
        [json!({ "key": "wake", "due_at_ms": asked + 800 })]
    );
    // It was not dispatched again: nothing was called the first time.
    assert_eq!(dispatches(&log), [EffectSource::Called]);
    assert_eq!(kernel.run_steps(&run).unwrap().steps, 3);
}

// ---------------------------------------------------------------------
// 5. A hold past its deadline is released, the node told, and the run
//    can end.
// ---------------------------------------------------------------------
#[test]
fn test_5_a_hold_past_its_deadline_is_released_the_node_told_and_the_run_can_end() {
    let dir = tempfile::tempdir().unwrap();
    // On this kernel a hold lasts 150 ms unless its handler says.
    let kernel = start_with(
        dir.path(),
        &Desk::default(),
        |config| config.with_hold_deadline(Duration::from_millis(150)),
        false,
    );
    let run = kernel.send("worker", "part", json!({})).unwrap();
    assert!(kernel.wait_until(PATIENCE, |model| {
        model.seats("worker").iter().any(|seat| seat.held)
    }));
    assert_eq!(kernel.run_status(&run), Some(RunStatus::Waiting));

    // Nothing releases it. Past its deadline it is held no longer, the
    // node is told, and the run ends.
    assert!(kernel.wait_until(PATIENCE, |model| {
        model.run_status(&run) == Some(RunStatus::Succeeded)
    }));
    let expired: Vec<(MessageId, u64, DurableMessage)> = kernel
        .log()
        .unwrap()
        .into_iter()
        .filter_map(|record| match record {
            RuntimeRecordV1::HoldExpired {
                message_id,
                held_ms,
                told,
                ..
            } => Some((message_id, held_ms, told)),
            _ => None,
        })
        .collect();
    assert_eq!(expired.len(), 1);
    assert!(expired[0].1 >= 150);
    assert_eq!(expired[0].2.message_type, HOLD_EXPIRED);
    assert_eq!(
        noted(&kernel, "worker", "expired"),
        [json!({ "item": expired[0].0.as_str(), "after_ms": 150 })]
    );
    let mut seats = usize::MAX;
    kernel.wait_until(Duration::ZERO, |model| {
        seats = model.seats("worker").len();
        true
    });
    assert_eq!(seats, 0);
}

/// Beside test 5: time with no process running does not count toward a
/// hold, as it does not toward any deadline.
#[test]
fn test_5_time_down_does_not_count_toward_a_hold() {
    let dir = tempfile::tempdir().unwrap();
    let store = dir.path().join("store");
    // The first process holds a part for 1.5 s and is killed.
    let (said, killed) = run_and_kill("hold", dir.path());
    let run = run_named(&said);
    let held_since = asked_at(&records_of(&store), &run);

    // Down for longer than the whole hold.
    std::thread::sleep(Duration::from_millis(2_000).saturating_sub(killed.elapsed()));
    let kernel = recover(&store);
    // The restart is recorded, with how long the store was down.
    let log = kernel.log().unwrap();
    let down: u64 = restarts(&log)
        .iter()
        .map(|(stopped, resumed)| resumed - stopped)
        .sum();
    assert!(down >= 1_900, "down {down} ms");
    // The hold has not run out, though two seconds have passed.
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(kernel.run_status(&run), Some(RunStatus::Waiting));
    assert_eq!(noted(&kernel, "worker", "expired"), Vec::<Value>::new());

    // It runs out once it has been held 1.5 s with a process running.
    assert!(kernel.wait_until(PATIENCE, |model| {
        model.run_status(&run) == Some(RunStatus::Succeeded)
    }));
    let (held_ms, expired_at) = kernel
        .log()
        .unwrap()
        .into_iter()
        .find_map(|record| match record {
            RuntimeRecordV1::HoldExpired {
                held_ms,
                expired_at_ms,
                ..
            } => Some((held_ms, expired_at_ms)),
            _ => None,
        })
        .unwrap();
    assert!(held_ms >= 1_500, "held {held_ms} ms");
    assert!(
        expired_at - held_since >= 1_500 + down,
        "it ran out {} ms after it began, having been down {down} ms",
        expired_at - held_since
    );
}

// ---------------------------------------------------------------------
// 6. An effect with no deadline takes the default and times out.
// ---------------------------------------------------------------------
#[test]
fn test_6_an_effect_with_no_deadline_takes_the_default_and_times_out() {
    let dir = tempfile::tempdir().unwrap();
    let desk = Desk::default();
    // On this kernel an effect has 120 ms unless it says otherwise.
    let kernel = start_with(
        dir.path(),
        &desk,
        |config| config.with_effect_deadline(Duration::from_millis(120)),
        false,
    );
    let _guard = AnswerOnDrop(desk.clone());
    // The desk never answers, and the request names no deadline.
    let run = kernel
        .send("worker", "ask", json!({ "name": "q1" }))
        .unwrap();
    assert!(desk.wait_asked("q1"));
    let recorded: Vec<Option<u64>> = kernel
        .log()
        .unwrap()
        .into_iter()
        .filter_map(|record| match record {
            RuntimeRecordV1::ActivationCommitted(commit) => Some(commit.effect_intents),
            _ => None,
        })
        .flatten()
        .map(|intent| intent.deadline_ms)
        .collect();
    assert_eq!(
        recorded,
        [Some(120)],
        "the default is in the request's record"
    );

    // It does not wait for ever.
    assert!(kernel.wait_until(PATIENCE, |model| {
        model.run_status(&run) == Some(RunStatus::Succeeded)
    }));
    let told = noted(&kernel, "worker", "unanswered");
    assert_eq!(told.len(), 1);
    assert_eq!(told[0]["kind"], TIMED_OUT);
    let log = kernel.log().unwrap();
    let timed_out = completions(&log);
    assert_eq!(timed_out.len(), 1);
    assert!(matches!(&timed_out[0].0, EffectOutcome::Failed { code, .. } if code == TIMED_OUT));
    assert!(timed_out[0].2 >= asked_at(&log, &run) + 120);
}

// ---------------------------------------------------------------------
// 7. A schedule change makes a new version.
// ---------------------------------------------------------------------
#[test]
fn test_7_a_schedule_change_makes_a_new_version() {
    let dir = tempfile::tempdir().unwrap();
    let kernel = start(dir.path(), false);
    assert_eq!(kernel.version(), 1);
    let first = kernel.digest();
    let submit = |changeset: Changeset| {
        kernel
            .door()
            .submit(Submission::new(changeset, "test", "the schedule"))
            .unwrap()
    };

    // Adding a schedule, changing it and removing it are each a change
    // through the door, each a new version with a digest of its own.
    let added = submit(Changeset::new().set_schedule("worker", "beat", beat()));
    assert_eq!(added.version, 2);
    assert_ne!(added.digest, first);
    assert_eq!(kernel.structure().nodes["worker"].schedules["beat"], beat());

    let slower = ScheduleSpec::every(Duration::from_secs(60), "tick", json!({ "beat": true }));
    let changed = submit(Changeset::new().set_schedule("worker", "beat", slower.clone()));
    assert_eq!(changed.version, 3);
    assert_ne!(changed.digest, added.digest);
    assert_eq!(kernel.structure().nodes["worker"].schedules["beat"], slower);

    let removed = submit(Changeset::new().remove_schedule("worker", "beat"));
    assert_eq!(removed.version, 4);
    assert_eq!(removed.digest, first, "the structure it began with");
    assert!(kernel.structure().nodes["worker"].schedules.is_empty());

    // Each is one change record in the log, and can be taken back like
    // any other change.
    let versions: Vec<u64> = kernel
        .log()
        .unwrap()
        .into_iter()
        .filter_map(|record| match record {
            RuntimeRecordV1::StructureChanged(change) => Some(change.version),
            _ => None,
        })
        .collect();
    assert_eq!(versions, [2, 3, 4]);
    let back = kernel.door().revert(4, "test", "put it back").unwrap();
    assert_eq!(back.version, 5);
    assert_eq!(back.digest, changed.digest);
    assert_eq!(kernel.structure().nodes["worker"].schedules["beat"], slower);

    // A schedule the node could not be sent is refused, and makes none.
    let unwanted = ScheduleSpec::every(Duration::from_secs(1), "alarm", json!({}));
    let refused = kernel.door().submit(Submission::new(
        Changeset::new().set_schedule("worker", "alarm", unwanted),
        "test",
        "a type the worker does not take",
    ));
    assert!(refused.is_err());
    assert_eq!(kernel.version(), 5);
}
