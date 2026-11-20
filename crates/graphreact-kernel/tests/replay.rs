//! Replaying a recorded run: ids that follow from their cause, the mode
//! that follows the recorded order, and the reproduction check.
mod support;

use std::sync::Arc;

use graphreact_kernel::{Kernel, KernelConfig};
use graphreact_persistence::{EffectId, MessageId, RuntimeRecordV1};
use serde_json::json;
use support::{registry, shop, shop_floor, Gate, RecordingAdapter, PATIENCE};

fn open_gate() -> Gate {
    let gate = Gate::default();
    gate.open();
    gate
}

fn shop_kernel(dir: &std::path::Path) -> Kernel {
    let components = shop(open_gate(), open_gate());
    Kernel::create(
        &KernelConfig::new(dir),
        components.clone(),
        registry(Arc::new(RecordingAdapter::default())),
        shop_floor(&components),
    )
    .unwrap()
}

#[test]
fn the_ids_of_what_an_activation_makes_follow_from_its_input() {
    let dir = tempfile::tempdir().unwrap();
    let kernel = shop_kernel(dir.path());
    kernel.send("builder", "brief", json!({"n": 1})).unwrap();
    assert!(kernel.wait_idle(PATIENCE));
    let log = kernel.log().unwrap();

    let RuntimeRecordV1::RunStarted { message: brief, .. } = &log[0] else {
        panic!("the log starts with the outside message");
    };
    // The effect the builder asked for while handling the brief.
    let effect = log
        .iter()
        .find_map(|record| match record {
            RuntimeRecordV1::ActivationCommitted(commit) if commit.input_message_id == brief.id => {
                commit
                    .effect_intents
                    .first()
                    .map(|intent| intent.id.clone())
            }
            _ => None,
        })
        .unwrap();
    assert_eq!(
        effect,
        EffectId::derived("effect", &[brief.id.as_str(), "0"])
    );

    // Its result, and the draft the builder sent on handling the result.
    let result = log
        .iter()
        .find_map(|record| match record {
            RuntimeRecordV1::EffectCompleted { result_message, .. } => {
                result_message.as_ref().map(|message| message.id.clone())
            }
            _ => None,
        })
        .unwrap();
    assert_eq!(result, MessageId::derived("result", &[effect.as_str()]));
    let draft = log
        .iter()
        .find_map(|record| match record {
            RuntimeRecordV1::ActivationCommitted(commit) if commit.input_message_id == result => {
                commit
                    .emitted_messages
                    .first()
                    .map(|message| message.id.clone())
            }
            _ => None,
        })
        .unwrap();
    assert_eq!(
        draft,
        MessageId::derived("message", &[result.as_str(), "0"])
    );
}

// ---------------------------------------------------------------------
// Following the recorded order, and the reproduction check.
// ---------------------------------------------------------------------

use std::time::Duration;

use graphreact_kernel::{
    normalised, ActivationCtx, Components, Contract, HandlerError, Incoming, ReplayError,
    ReplayOptions, Structure, Submission,
};
use graphreact_persistence::{
    DurableEffectAdapter, EffectAdapterRegistry, EffectReport, ReplayPolicy, ReportFuture, RunId,
    RunStatus,
};
use support::{insert_reviewer, shipped};

fn replaying(
    dir: &std::path::Path,
    components: Components,
    adapters: EffectAdapterRegistry,
    genesis: Structure,
    recording: graphreact_kernel::Recording,
    options: &ReplayOptions,
) -> Kernel {
    Kernel::create_replaying(
        &KernelConfig::new(dir),
        components,
        adapters,
        genesis,
        recording,
        options,
    )
    .unwrap()
}

fn whole_log(kernel: &Kernel) -> Vec<RuntimeRecordV1> {
    kernel.log().unwrap().iter().map(normalised).collect()
}

#[test]
fn a_recorded_run_replayed_in_a_fresh_store_gives_identical_records() {
    let recorded_in = tempfile::tempdir().unwrap();
    let replayed_in = tempfile::tempdir().unwrap();

    // Several runs at once, on several workers, with a slow tool, so the
    // order the records were written in is one of many it could have been.
    let components = shop(open_gate(), open_gate());
    let original = Kernel::create(
        &KernelConfig::new(recorded_in.path()),
        components.clone(),
        registry(Arc::new(RecordingAdapter::with_delay(
            Duration::from_millis(3),
        ))),
        shop_floor(&components),
    )
    .unwrap();
    let mut runs = Vec::new();
    for n in 0..4 {
        runs.push(original.send("builder", "brief", json!({"n": n})).unwrap());
        runs.push(original.send("ticker", "tick", json!({})).unwrap());
    }
    assert!(original.wait_idle(PATIENCE));
    let recording = original.recording(&runs).unwrap();
    assert_eq!(recording.position(), 0);
    assert_eq!(recording.records().len(), original.log().unwrap().len());

    // A different tool, with different timing, in a new store.
    let tool = Arc::new(RecordingAdapter::default());
    let replay = replaying(
        replayed_in.path(),
        components.clone(),
        registry(tool.clone()),
        shop_floor(&components),
        recording.clone(),
        &ReplayOptions::default(),
    );
    let report = replay.replay().unwrap();
    assert!(report.follow.reproduced(), "{}", report.follow);
    assert_eq!(report.follow.followed, recording.records().len());
    assert!(report
        .runs
        .iter()
        .all(|(_, status)| *status == RunStatus::Succeeded));

    // Record for record, the two logs are the same once clock stamps are
    // set aside: the same ids, the same payloads, the same order.
    assert_eq!(whole_log(&replay), whole_log(&original));
    // So is what the nodes ended up knowing.
    assert_eq!(shipped(&replay), shipped(&original));
    assert_eq!(tool.call_count(), 4);
    // The check that reads only logs agrees with the kernel that ran it.
    assert!(recording.compare(&replay.log().unwrap()).reproduced());
}

/// A node that counts, and a node that writes down the time.
fn clocks() -> Components {
    Components::new()
        .with(
            "Counter",
            Contract::new().accepts_external(["tick"]),
            |ctx: &mut ActivationCtx<'_>, _: &Incoming| -> Result<(), HandlerError> {
                support::bump(ctx, "ticks");
                Ok(())
            },
        )
        .with(
            "Stamper",
            Contract::new().accepts_external(["tick"]),
            |ctx: &mut ActivationCtx<'_>, _: &Incoming| -> Result<(), HandlerError> {
                // Reads the clock directly: what it writes depends on
                // when it runs, not only on its state and the message.
                let now = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_nanos();
                ctx.set_state("stamped_at", json!(now.to_string()));
                Ok(())
            },
        )
}

#[test]
fn a_handler_that_reads_the_clock_is_caught_by_the_reproduction_check() {
    let components = clocks();
    let structure = Structure::new()
        .with_node(components.node("counter", "Counter").unwrap())
        .with_node(components.node("stamper", "Stamper").unwrap());
    let record = |node: &str| {
        let dir = tempfile::tempdir().unwrap();
        let kernel = Kernel::create(
            &KernelConfig::new(dir.path()),
            components.clone(),
            EffectAdapterRegistry::default(),
            structure.clone(),
        )
        .unwrap();
        let run = kernel.send(node, "tick", json!({})).unwrap();
        assert!(kernel.wait_idle(PATIENCE));
        kernel.recording(&[run]).unwrap()
    };
    let replay = |recording: graphreact_kernel::Recording| {
        let dir = tempfile::tempdir().unwrap();
        let kernel = replaying(
            dir.path(),
            components.clone(),
            EffectAdapterRegistry::default(),
            structure.clone(),
            recording.clone(),
            &ReplayOptions::default(),
        );
        let report = kernel.replay().unwrap();
        // The check that reads only logs says the same as the live one.
        assert_eq!(recording.compare(&kernel.log().unwrap()), report.follow);
        report
    };

    // The node that keeps to its state and its message reproduces.
    let honest = replay(record("counter"));
    assert!(honest.follow.reproduced(), "{}", honest.follow);

    // The one that reads the clock does not, and the check says where:
    // the outside message matched, and the activation that handled it
    // wrote something else.
    let caught = replay(record("stamper"));
    assert!(!caught.follow.reproduced());
    assert_eq!(caught.follow.followed, 1);
    let difference = caught.follow.difference.unwrap();
    assert_eq!(difference.position, 1);
    match (difference.expected, difference.found) {
        (
            Some(RuntimeRecordV1::ActivationCommitted(recorded)),
            Some(RuntimeRecordV1::ActivationCommitted(replayed)),
        ) => {
            assert_eq!(recorded.input_message_id, replayed.input_message_id);
            assert_eq!(recorded.state_writes[0].key, "stamped_at");
            assert_ne!(recorded.state_writes, replayed.state_writes);
        }
        other => panic!("expected two differing activations, got {other:?}"),
    }
    // The run still finished: after the difference the replay ran freely.
    assert_eq!(caught.runs[0].1, RunStatus::Succeeded);
}

/// Two nodes that each note the order they ran in, in a shared place.
fn two_counters(first_gate: Gate) -> Components {
    Components::new()
        .with(
            "First",
            Contract::new().accepts_external(["go"]),
            move |ctx: &mut ActivationCtx<'_>, _: &Incoming| -> Result<(), HandlerError> {
                first_gate.pass();
                support::bump(ctx, "went");
                Ok(())
            },
        )
        .with(
            "Second",
            Contract::new().accepts_external(["go"]),
            |ctx: &mut ActivationCtx<'_>, _: &Incoming| -> Result<(), HandlerError> {
                support::bump(ctx, "went");
                Ok(())
            },
        )
}

fn order_of_commits(log: &[RuntimeRecordV1], first: &RunId) -> Vec<&'static str> {
    log.iter()
        .filter_map(|record| match record {
            RuntimeRecordV1::ActivationCommitted(commit) => Some(if commit.run_id == *first {
                "first"
            } else {
                "second"
            }),
            _ => None,
        })
        .collect()
}

#[test]
fn a_replay_takes_its_steps_in_the_recorded_order_not_the_order_it_would_choose() {
    let pair = |components: &Components| {
        Structure::new()
            .with_node(components.node("first", "First").unwrap())
            .with_node(components.node("second", "Second").unwrap())
    };
    // The recording: `first` is sent its message first but is held up, so
    // `second` commits before it.
    let held = Gate::default();
    let recorded = two_counters(held.clone());
    let dir = tempfile::tempdir().unwrap();
    let original = Kernel::create(
        &KernelConfig::new(dir.path()).with_workers(2),
        recorded.clone(),
        EffectAdapterRegistry::default(),
        pair(&recorded),
    )
    .unwrap();
    let first = original.send("first", "go", json!({})).unwrap();
    assert!(held.wait_entered(1));
    let second = original.send("second", "go", json!({})).unwrap();
    assert!(original.wait_until(PATIENCE, |model| {
        model.run_status(&second) == Some(RunStatus::Succeeded)
    }));
    held.open();
    assert!(original.wait_idle(PATIENCE));
    let original_log = original.log().unwrap();
    assert_eq!(order_of_commits(&original_log, &first), ["second", "first"]);
    let recording = original
        .recording(&[first.clone(), second.clone()])
        .unwrap();

    // The replay has one worker and nothing holding `first` up. Left to
    // itself it handles the messages in the order they are sent.
    let unheld = two_counters(open_gate());
    let run = |options: &ReplayOptions| {
        let dir = tempfile::tempdir().unwrap();
        let kernel = Kernel::create_replaying(
            &KernelConfig::new(dir.path()).with_workers(1),
            unheld.clone(),
            EffectAdapterRegistry::default(),
            pair(&unheld),
            recording.clone(),
            options,
        )
        .unwrap();
        let report = kernel.replay().unwrap();
        (report, kernel.log().unwrap())
    };

    let (followed, log) = run(&ReplayOptions::default());
    assert!(followed.follow.reproduced(), "{}", followed.follow);
    assert_eq!(order_of_commits(&log, &first), ["second", "first"]);

    let free = ReplayOptions {
        follow: false,
        ..ReplayOptions::default()
    };
    let (unfollowed, log) = run(&free);
    assert_eq!(order_of_commits(&log, &first), ["first", "second"]);
    assert_eq!(unfollowed.follow.followed, 0);
    // The same work was done; only its order differs from the recording,
    // which the check that reads logs reports.
    assert!(!recording.compare(&log).reproduced());
}

/// A tool that takes a different time for each brief, by its number.
#[derive(Debug)]
struct StaggeredTool {
    millis: [u64; 3],
}

impl DurableEffectAdapter for StaggeredTool {
    fn replay_policy(&self) -> ReplayPolicy {
        ReplayPolicy::Idempotent
    }

    fn execute<'a>(
        &'a self,
        _effect_id: &'a EffectId,
        _operation: &'a str,
        input: &'a serde_json::Value,
    ) -> ReportFuture<'a> {
        Box::pin(async move {
            let n = usize::try_from(input["n"].as_u64().unwrap_or(0)).unwrap();
            tokio::time::sleep(Duration::from_millis(self.millis[n])).await;
            EffectReport::ok(json!({ "built": input }))
        })
    }
}

#[test]
fn results_arrive_in_the_recorded_order_however_long_the_replays_calls_take() {
    // The recording: three briefs at once, with a tool that takes a
    // different time for each. Whatever order the three results came
    // back in is the recorded order; nothing here depends on which.
    let components = shop(open_gate(), open_gate());
    let dir = tempfile::tempdir().unwrap();
    let original = Kernel::create(
        &KernelConfig::new(dir.path()),
        components.clone(),
        registry(Arc::new(StaggeredTool {
            millis: [10, 70, 130],
        })),
        shop_floor(&components),
    )
    .unwrap();
    let runs: Vec<RunId> = (0..3)
        .map(|n| original.send("builder", "brief", json!({"n": n})).unwrap())
        .collect();
    assert!(original.wait_idle(PATIENCE));
    let completions = |log: &[RuntimeRecordV1]| -> Vec<usize> {
        log.iter()
            .filter_map(|record| match record {
                RuntimeRecordV1::EffectCompleted {
                    result_message: Some(message),
                    ..
                } => message.payload["built"]["n"]
                    .as_u64()
                    .and_then(|n| usize::try_from(n).ok()),
                _ => None,
            })
            .collect()
    };
    let recorded_order = completions(&original.log().unwrap());
    assert_eq!(recorded_order.len(), 3);
    let recording = original.recording(&runs).unwrap();

    // The replay's tool is set the other way round: whichever brief's
    // result came back first in the recording is the slowest here, and
    // the last is the quickest. Left alone its results would come back
    // in the opposite order. Following holds each until its turn.
    let mut millis = [0_u64; 3];
    for (place, brief) in recorded_order.iter().enumerate() {
        millis[*brief] = [130, 70, 10][place];
    }
    let replayed_in = tempfile::tempdir().unwrap();
    let replay = replaying(
        replayed_in.path(),
        components.clone(),
        registry(Arc::new(StaggeredTool { millis })),
        shop_floor(&components),
        recording,
        &ReplayOptions::default(),
    );
    let report = replay.replay().unwrap();
    assert!(report.follow.reproduced(), "{}", report.follow);
    assert_eq!(completions(&replay.log().unwrap()), recorded_order);
    assert_eq!(whole_log(&replay), whole_log(&original));
}

/// A tool that waits at a gate before answering.
struct GatedTool(Gate);

impl std::fmt::Debug for GatedTool {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("GatedTool")
    }
}

impl DurableEffectAdapter for GatedTool {
    fn replay_policy(&self) -> ReplayPolicy {
        ReplayPolicy::Idempotent
    }

    fn execute<'a>(
        &'a self,
        _effect_id: &'a EffectId,
        _operation: &'a str,
        input: &'a serde_json::Value,
    ) -> ReportFuture<'a> {
        Box::pin(async move {
            tokio::task::block_in_place(|| self.0.pass());
            EffectReport::ok(json!({ "built": input }))
        })
    }
}

/// A tool that never answers.
#[derive(Debug)]
struct SilentTool;

impl DurableEffectAdapter for SilentTool {
    fn replay_policy(&self) -> ReplayPolicy {
        ReplayPolicy::Idempotent
    }

    fn execute<'a>(
        &'a self,
        _effect_id: &'a EffectId,
        _operation: &'a str,
        _input: &'a serde_json::Value,
    ) -> ReportFuture<'a> {
        Box::pin(std::future::pending())
    }
}

#[test]
fn a_change_the_host_made_during_the_recording_is_not_replayed_and_the_check_names_it() {
    // The recording: while the builder's tool is still working, the host
    // puts a reviewer between builder and shipper. The draft that follows
    // goes through the reviewer.
    let at_the_tool = Gate::default();
    let components = shop(open_gate(), open_gate());
    let dir = tempfile::tempdir().unwrap();
    let original = Kernel::create(
        &KernelConfig::new(dir.path()),
        components.clone(),
        registry(Arc::new(GatedTool(at_the_tool.clone()))),
        shop_floor(&components),
    )
    .unwrap();
    let run = original.send("builder", "brief", json!({"n": 1})).unwrap();
    assert!(at_the_tool.wait_entered(1));
    original
        .door()
        .submit(Submission::new(
            insert_reviewer(&components),
            "host",
            "add a reviewer",
        ))
        .unwrap();
    at_the_tool.open();
    assert!(original.wait_idle(PATIENCE));
    assert_eq!(shipped(&original)[0]["reviewed"], json!(true));
    let recording = original.recording(&[run]).unwrap();
    assert_eq!(recording.host_changes(), 1);

    // The replay sends the outside message again and nothing else. No
    // reviewer appears, so the draft goes straight to the shipper.
    let replayed_in = tempfile::tempdir().unwrap();
    let replay = replaying(
        replayed_in.path(),
        components.clone(),
        registry(Arc::new(RecordingAdapter::default())),
        shop_floor(&components),
        recording,
        &ReplayOptions::default(),
    );
    let report = replay.replay().unwrap();
    assert_eq!(replay.version(), 1);
    assert_eq!(shipped(&replay)[0]["reviewed"], json!(false));
    assert!(!report.follow.reproduced());
    assert_eq!(report.follow.host_changes, 1);
    assert!(report
        .follow
        .to_string()
        .contains("the host changed the structure 1 time(s) during the recording"));
    assert_eq!(replay.followed(), Some(report.follow));
}

#[test]
fn the_wait_for_a_run_that_never_ends_is_bounded_and_nothing_further_is_sent() {
    // The recording: one brief finished, and then another.
    let components = shop(open_gate(), open_gate());
    let dir = tempfile::tempdir().unwrap();
    let original = Kernel::create(
        &KernelConfig::new(dir.path()),
        components.clone(),
        registry(Arc::new(RecordingAdapter::default())),
        shop_floor(&components),
    )
    .unwrap();
    let first = original.send("builder", "brief", json!({"n": 1})).unwrap();
    assert!(original.wait_idle(PATIENCE));
    let second = original.send("builder", "brief", json!({"n": 2})).unwrap();
    assert!(original.wait_idle(PATIENCE));
    let recording = original
        .recording(&[first.clone(), second.clone()])
        .unwrap();
    assert_eq!(recording.outside()[1].after, vec![first.clone()]);

    // The replay's tool never answers, so the first run never ends. With
    // or without following, the second message waits for it, and the wait
    // runs out.
    for follow in [true, false] {
        let replayed_in = tempfile::tempdir().unwrap();
        let replay = replaying(
            replayed_in.path(),
            components.clone(),
            registry(Arc::new(SilentTool)),
            shop_floor(&components),
            recording.clone(),
            &ReplayOptions {
                follow,
                wait: Duration::from_millis(300),
            },
        );
        match replay.replay() {
            Err(ReplayError::TimedOut {
                waiting_on,
                waited,
                unsent,
            }) => {
                assert_eq!(waiting_on, vec![first.clone()]);
                assert_eq!(unsent, vec![second.clone()]);
                assert!(waited >= Duration::from_millis(300));
            }
            other => panic!("expected the replay to give up, got {other:?}"),
        }
        // Giving up is recorded, with what was left undone, so that the
        // store itself says its replay was interrupted.
        let interrupted: Vec<_> = replay
            .log()
            .unwrap()
            .into_iter()
            .filter_map(|record| match record {
                RuntimeRecordV1::ReplayInterrupted {
                    kind,
                    unsent,
                    unfinished,
                    ..
                } => Some((kind, unsent, unfinished)),
                _ => None,
            })
            .collect();
        assert_eq!(
            interrupted,
            vec![(
                graphreact_persistence::ReplayInterruption::GaveUp,
                vec![second.clone()],
                vec![first.clone()]
            )]
        );
        // The second run has no record here at all.
        assert_eq!(replay.run_status(&second), None);
        assert_eq!(replay.run_status(&first), Some(RunStatus::Waiting));
        let report = replay.followed().unwrap();
        assert!(!report.reproduced());
        if follow {
            // It followed as far as the call that never came back.
            let difference = report.difference.unwrap();
            assert!(matches!(
                difference.expected,
                Some(RuntimeRecordV1::EffectCompleted { .. })
            ));
            assert_eq!(difference.found, None);
        }

        // Asked again, long after anything was last written here, the
        // replay waits its 300 ms afresh before it gives up. Only time
        // spent waiting counts against it, not time before it was asked.
        std::thread::sleep(Duration::from_millis(400));
        let asked = std::time::Instant::now();
        assert!(matches!(replay.replay(), Err(ReplayError::TimedOut { .. })));
        assert!(
            asked.elapsed() >= Duration::from_millis(300),
            "gave up after {:?}",
            asked.elapsed()
        );
    }
}

#[test]
fn without_following_a_message_still_waits_for_runs_that_had_ended_before_it() {
    // The recording: the first brief finished before the second arrived,
    // and the third arrived straight after the second.
    let components = shop(open_gate(), open_gate());
    let dir = tempfile::tempdir().unwrap();
    let original = Kernel::create(
        &KernelConfig::new(dir.path()),
        components.clone(),
        registry(Arc::new(RecordingAdapter::default())),
        shop_floor(&components),
    )
    .unwrap();
    let first = original.send("builder", "brief", json!({"n": 1})).unwrap();
    assert!(original.wait_idle(PATIENCE));
    let second = original.send("builder", "brief", json!({"n": 2})).unwrap();
    let third = original.send("builder", "brief", json!({"n": 3})).unwrap();
    assert!(original.wait_idle(PATIENCE));
    let recording = original
        .recording(&[first.clone(), second.clone(), third.clone()])
        .unwrap();
    let after: Vec<_> = recording
        .outside()
        .iter()
        .map(|sent| sent.after.clone())
        .collect();
    assert_eq!(after[0], Vec::<RunId>::new());
    assert_eq!(after[1], vec![first.clone()]);
    assert!(after[2].contains(&first));

    // The replay does not follow, and its tool is slow. The second
    // message is still not sent until the first run has ended.
    let replayed_in = tempfile::tempdir().unwrap();
    let replay = replaying(
        replayed_in.path(),
        components.clone(),
        registry(Arc::new(RecordingAdapter::with_delay(
            Duration::from_millis(40),
        ))),
        shop_floor(&components),
        recording,
        &ReplayOptions {
            follow: false,
            ..ReplayOptions::default()
        },
    );
    replay.replay().unwrap();
    let log = replay.log().unwrap();
    let started = |run: &RunId| {
        log.iter()
            .position(|record| {
                matches!(record, RuntimeRecordV1::RunStarted { message, .. } if message.run_id == *run)
            })
            .unwrap()
    };
    let last_of_first = log
        .iter()
        .rposition(|record| {
            matches!(record, RuntimeRecordV1::ActivationCommitted(commit) if commit.run_id == first)
        })
        .unwrap();
    assert!(started(&second) > last_of_first);
    assert!(started(&third) > last_of_first);
    assert_eq!(shipped(&replay).len(), 3);
}

/// A planner that asks for a notebook and, once it has one, writes to it.
fn planning() -> Components {
    Components::new()
        .with(
            "Planner",
            Contract::new()
                .accepts_external(["plan"])
                .accepts(["added", "not_added"])
                .emits(["note"]),
            |ctx: &mut ActivationCtx<'_>, message: &Incoming| -> Result<(), HandlerError> {
                match message.message_type.as_str() {
                    "plan" => {
                        let notebook = graphreact_kernel::NodeSpec {
                            capacity: graphreact_kernel::DEFAULT_CAPACITY,
                            queue_limit: graphreact_kernel::DEFAULT_QUEUE_LIMIT,
                            schedules: std::collections::BTreeMap::new(),
                            id: "notebook".into(),
                            component: "Notebook".into(),
                            version: "1".into(),
                            judge: false,
                            contract: Contract::new().accepts(["note"]),
                            props: json!({}),
                            funder: None,
                            budget: 0,
                        };
                        ctx.request_change(graphreact_kernel::ChangeAsk {
                            changeset: graphreact_kernel::Changeset::new()
                                .add_node(notebook)
                                .add_edge(
                                    graphreact_kernel::EdgeSpec::new(
                                        "planner", "notebook", "notes",
                                    )
                                    .carrying(["note"]),
                                ),
                            reason: "somewhere to write".into(),
                            committed_type: "added".into(),
                            refused_type: "not_added".into(),
                        })?;
                    }
                    "added" => {
                        ctx.emit("note", json!({"text": "begin"}))?;
                    }
                    other => return Err(format!("planner cannot handle `{other}`").into()),
                }
                Ok(())
            },
        )
        .with(
            "Notebook",
            Contract::new().accepts(["note"]),
            |ctx: &mut ActivationCtx<'_>, _: &Incoming| -> Result<(), HandlerError> {
                support::bump(ctx, "notes");
                Ok(())
            },
        )
}

#[test]
fn a_change_a_node_asked_for_is_replayed_because_the_node_asks_again() {
    let components = planning();
    let desk = Structure::new().with_node(
        components
            .node("planner", "Planner")
            .unwrap()
            .with_budget(1),
    );
    let dir = tempfile::tempdir().unwrap();
    let original = Kernel::create(
        &KernelConfig::new(dir.path()),
        components.clone(),
        EffectAdapterRegistry::default(),
        desk.clone(),
    )
    .unwrap();
    let run = original.send("planner", "plan", json!({})).unwrap();
    assert!(original.wait_idle(PATIENCE));
    assert_eq!(original.version(), 2);
    let recording = original.recording(&[run]).unwrap();
    // The change was the run's own doing, so it is part of the recording
    // and is not counted as something the host did.
    assert_eq!(recording.host_changes(), 0);
    assert!(recording
        .records()
        .iter()
        .any(|record| matches!(record, RuntimeRecordV1::StructureChanged(_))));

    let replayed_in = tempfile::tempdir().unwrap();
    let replay = replaying(
        replayed_in.path(),
        components,
        EffectAdapterRegistry::default(),
        desk,
        recording,
        &ReplayOptions::default(),
    );
    let report = replay.replay().unwrap();
    assert!(report.follow.reproduced(), "{}", report.follow);
    assert_eq!(replay.version(), 2);
    assert_eq!(replay.digest(), original.digest());
    assert_eq!(support::counter(&replay, "notebook", "notes"), 1);
    assert_eq!(whole_log(&replay), whole_log(&original));
}
