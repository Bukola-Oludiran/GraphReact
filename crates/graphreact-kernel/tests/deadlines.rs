//! Deadlines on effects: a call that does not come back in time is
//! settled as timed out, and what it does afterwards is not lost.

mod support;

use std::time::Duration;

use graphreact_kernel::{
    read_model, ActivationCtx, Changeset, Components, Contract, EdgeSpec, EffectRequest,
    HandlerError, Incoming, Kernel, KernelConfig, Structure, Submission,
};
use graphreact_persistence::{
    DeadLetterCause, EffectOutcome, EffectSource, RunStatus, RuntimeRecordV1, TIMED_OUT,
};
use serde_json::json;
use support::{
    bench, bench_floor, desk_registry, eventually, note, noted, AnswerOnDrop, Desk, PATIENCE,
    REVIEW_TOKENS,
};

fn start() -> (tempfile::TempDir, Kernel, Desk, AnswerOnDrop) {
    let desk = Desk::default();
    let components = bench();
    let dir = tempfile::tempdir().unwrap();
    let kernel = Kernel::create(
        &KernelConfig::new(dir.path()),
        components.clone(),
        desk_registry(&desk),
        bench_floor(&components, (1, 100), (1, 100)),
    )
    .unwrap();
    let guard = AnswerOnDrop(desk.clone());
    (dir, kernel, desk, guard)
}

fn completions(kernel: &Kernel) -> Vec<(EffectOutcome, EffectSource, bool)> {
    kernel
        .log()
        .unwrap()
        .into_iter()
        .filter_map(|record| match record {
            RuntimeRecordV1::EffectCompleted {
                outcome,
                source,
                result_message,
                ..
            } => Some((outcome, source, result_message.is_some())),
            _ => None,
        })
        .collect()
}

#[test]
fn a_call_that_does_not_come_back_in_time_is_settled_as_timed_out() {
    let (_dir, kernel, desk, _guard) = start();
    // The desk never answers d1. Its review may take 80 ms.
    let slow = kernel
        .send(
            "reviewer",
            "draft",
            json!({ "name": "d1", "deadline_ms": 80 }),
        )
        .unwrap();
    let next = kernel
        .send("reviewer", "draft", json!({ "name": "d2" }))
        .unwrap();
    assert!(desk.wait_asked("d1"));
    assert_eq!(
        desk.asked(),
        ["d1"],
        "the one seat is taken while the call is out"
    );

    // The deadline passes. The reviewer is told, by the error type it
    // named, with the kind that says why.
    assert!(eventually(
        || noted(&kernel, "reviewer", "failed").len() == 1
    ));
    let told = noted(&kernel, "reviewer", "failed").remove(0);
    assert_eq!(told["kind"], TIMED_OUT);

    // It is recorded like any result: one completion, by the kernel.
    let completed = completions(&kernel);
    assert_eq!(completed.len(), 1);
    assert!(
        matches!(&completed[0].0, EffectOutcome::Failed { code, .. } if code == TIMED_OUT),
        "{completed:?}"
    );
    assert_eq!(completed[0].1, EffectSource::Called);
    assert!(completed[0].2, "the result message is in the same record");

    // The run ends, none the worse: a time-out is an answer the node
    // saw. The seat is freed, and the next draft is taken up.
    assert!(kernel.wait_until(PATIENCE, |model| {
        model.run_status(&slow) == Some(RunStatus::Succeeded)
    }));
    assert!(desk.wait_asked("d2"));
    // The adapter was asked to stop the call.
    assert!(eventually(|| desk.cancelled() == 1));
    desk.answer("d2");
    assert!(kernel.wait_until(PATIENCE, |model| {
        model.run_status(&next) == Some(RunStatus::Succeeded)
    }));
}

#[test]
fn a_call_that_comes_back_late_is_discarded_and_what_it_counted_is_metered_as_late() {
    let (_dir, kernel, desk, _guard) = start();
    let run = kernel
        .send(
            "reviewer",
            "draft",
            json!({ "name": "d1", "deadline_ms": 60 }),
        )
        .unwrap();
    assert!(desk.wait_asked("d1"));
    assert!(kernel.wait_until(PATIENCE, |model| {
        model.run_status(&run) == Some(RunStatus::Succeeded)
    }));
    assert_eq!(
        kernel.meter("reviewer").unwrap().counters.get("tokens"),
        None
    );

    // Now the call comes back, with an answer and a count of tokens.
    desk.answer("d1");
    assert!(eventually(|| kernel
        .meter("reviewer")
        .unwrap()
        .late_returns
        == 1));
    // The answer is discarded: the reviewer never sees it, there is no
    // second completion, and the kernel has not stopped.
    assert_eq!(
        noted(&kernel, "reviewer", "reviewed"),
        Vec::<serde_json::Value>::new()
    );
    assert_eq!(completions(&kernel).len(), 1);
    assert_eq!(kernel.fault(), None);
    assert_eq!(kernel.run_status(&run), Some(RunStatus::Succeeded));

    // What it counted is metered, and marked late, for the node and for
    // the run.
    let meter = kernel.meter("reviewer").unwrap();
    assert_eq!(meter.counters.get("tokens"), Some(&REVIEW_TOKENS));
    assert_eq!(meter.late_counters.get("tokens"), Some(&REVIEW_TOKENS));
    let late: Vec<_> = kernel
        .log()
        .unwrap()
        .into_iter()
        .filter_map(|record| match record {
            RuntimeRecordV1::EffectReturnedLate {
                run_id,
                node_id,
                counters,
                source,
                ..
            } => Some((run_id, node_id, counters, source)),
            _ => None,
        })
        .collect();
    assert_eq!(late.len(), 1);
    assert_eq!(late[0].0, run);
    assert_eq!(late[0].1, "reviewer");
    assert_eq!(late[0].2.get("tokens"), Some(&REVIEW_TOKENS));
    assert_eq!(late[0].3, EffectSource::Called);

    // The same figures come back from the log alone.
    let model = graphreact_kernel::read_model(_dir.path()).unwrap();
    let run_meter = model.run_meter(&run).unwrap();
    assert_eq!(run_meter.late_returns, 1);
    assert_eq!(run_meter.late_counters.get("tokens"), Some(&REVIEW_TOKENS));
    assert_eq!(run_meter.counters.get("tokens"), Some(&REVIEW_TOKENS));
    assert_eq!(model.meter("reviewer"), Some(&meter));
}

#[test]
fn a_call_with_no_deadline_is_waited_for_and_one_that_is_in_time_is_not_timed_out() {
    let (_dir, kernel, desk, _guard) = start();
    let patient = kernel
        .send("reviewer", "draft", json!({ "name": "d1" }))
        .unwrap();
    assert!(desk.wait_asked("d1"));
    std::thread::sleep(Duration::from_millis(150));
    assert_eq!(
        completions(&kernel).len(),
        0,
        "it has the kernel's ten minutes, and they are far off"
    );
    desk.answer("d1");
    assert!(kernel.wait_until(PATIENCE, |model| {
        model.run_status(&patient) == Some(RunStatus::Succeeded)
    }));

    // A generous deadline, and an answer well inside it.
    let quick = kernel
        .send(
            "reviewer",
            "draft",
            json!({ "name": "d2", "deadline_ms": 5_000 }),
        )
        .unwrap();
    assert!(desk.wait_asked("d2"));
    desk.answer("d2");
    assert!(kernel.wait_until(PATIENCE, |model| {
        model.run_status(&quick) == Some(RunStatus::Succeeded)
    }));
    let completed = completions(&kernel);
    assert_eq!(completed.len(), 2);
    assert!(completed
        .iter()
        .all(|(outcome, _, _)| matches!(outcome, EffectOutcome::Succeeded(_))));
    assert_eq!(noted(&kernel, "reviewer", "reviewed").len(), 2);
    assert_eq!(kernel.meter("reviewer").unwrap().late_returns, 0);
    assert_eq!(desk.cancelled(), 0);
}

/// Take the reviewer out, and put another in under the same id.
fn replace_the_reviewer(kernel: &Kernel) {
    let components = bench();
    let door = kernel.door();
    door.submit(Submission::new(
        Changeset::new().remove_node("reviewer"),
        "test",
        "take the reviewer out",
    ))
    .unwrap();
    door.submit(Submission::new(
        Changeset::new()
            .add_node(components.node("reviewer", "Reviewer").unwrap())
            .add_edge(EdgeSpec::new("builder", "reviewer", "review").carrying(["draft"])),
        "test",
        "a new reviewer under the old id",
    ))
    .unwrap();
}

/// The late counts the retired reviewer and the present one have:
/// how many calls came back late, and the tokens those counted.
fn late_counts(model: &graphreact_kernel::Model) -> ((u64, Option<u64>), (u64, Option<u64>)) {
    let of = |meter: &graphreact_kernel::NodeMeter| {
        (
            meter.late_returns,
            meter.late_counters.get("tokens").copied(),
        )
    };
    let retired = model
        .retired_meters()
        .iter()
        .find(|retired| retired.node_id == "reviewer")
        .map_or((0, None), |retired| of(&retired.meter));
    let present = model.meter("reviewer").map_or((0, None), of);
    (retired, present)
}

fn live_late_counts(kernel: &Kernel) -> ((u64, Option<u64>), (u64, Option<u64>)) {
    let mut counts = ((0, None), (0, None));
    kernel.wait_until(Duration::ZERO, |model| {
        counts = late_counts(model);
        true
    });
    counts
}

#[test]
fn a_late_return_for_a_node_removed_after_its_call_timed_out_goes_to_its_retired_meter() {
    let (dir, kernel, desk, _guard) = start();
    let run = kernel
        .send(
            "reviewer",
            "draft",
            json!({ "name": "d1", "deadline_ms": 60 }),
        )
        .unwrap();
    assert!(desk.wait_asked("d1"));
    // The call times out, and the reviewer is told and finishes.
    assert!(kernel.wait_until(PATIENCE, |model| {
        model.run_status(&run) == Some(RunStatus::Succeeded)
    }));

    // Then the reviewer is removed, and another put in under its id.
    replace_the_reviewer(&kernel);

    // The old reviewer's call comes back, and counts its tokens.
    desk.answer("d1");
    assert!(eventually(|| live_late_counts(&kernel).0 .0 == 1));
    // It is metered against the node that asked, which is gone. The
    // node that has its id now made no call and has nothing to its name.
    let counts = live_late_counts(&kernel);
    assert_eq!(counts.0, (1, Some(REVIEW_TOKENS)));
    assert_eq!(counts.1, (0, None));
    assert_eq!(
        kernel
            .meter("reviewer")
            .and_then(|meter| meter.counters.get("tokens").copied()),
        None
    );
    assert_eq!(kernel.fault(), None);

    // The same from the log alone.
    let model = read_model(dir.path()).unwrap();
    assert_eq!(late_counts(&model), counts);
    let run_meter = model.run_meter(&run).unwrap();
    assert_eq!(run_meter.late_returns, 1);
    assert_eq!(run_meter.late_counters.get("tokens"), Some(&REVIEW_TOKENS));
}

#[test]
fn a_call_of_a_removed_node_still_times_out_and_its_late_return_goes_to_the_retired_meter() {
    let (dir, kernel, desk, _guard) = start();
    let run = kernel
        .send(
            "reviewer",
            "draft",
            json!({ "name": "d1", "deadline_ms": 1_200 }),
        )
        .unwrap();
    assert!(desk.wait_asked("d1"));
    // The reviewer is removed while its call is out, well inside the
    // deadline, and another is put in under its id. What follows shows
    // the removal came first: had the call timed out before it, the
    // reviewer would have been told and the run would have ended well.
    replace_the_reviewer(&kernel);

    // The deadline passes. The call is settled as timed out all the
    // same, and its result is for a node that is gone.
    assert!(eventually(|| completions(&kernel).len() == 1));
    let completed = completions(&kernel).remove(0);
    assert!(matches!(&completed.0, EffectOutcome::Failed { code, .. } if code == TIMED_OUT));
    assert!(kernel.wait_until(PATIENCE, |model| {
        model.run_status(&run) == Some(RunStatus::Failed)
    }));
    let dead = kernel.dead_letters();
    assert_eq!(dead.len(), 1);
    assert!(dead[0].reason.contains("was removed in version 2"));
    // The new reviewer was told nothing.
    assert_eq!(
        noted(&kernel, "reviewer", "failed"),
        Vec::<serde_json::Value>::new()
    );
    assert!(eventually(|| desk.cancelled() == 1));

    // The call comes back after that.
    desk.answer("d1");
    assert!(eventually(|| live_late_counts(&kernel).0 .0 == 1));
    let counts = live_late_counts(&kernel);
    assert_eq!(counts.0, (1, Some(REVIEW_TOKENS)));
    assert_eq!(counts.1, (0, None));
    assert_eq!(late_counts(&read_model(dir.path()).unwrap()), counts);
}

/// A worker that, told to start, asks the desk something with a
/// deadline and sets a ball going round between itself and a wall. The
/// ball takes the run to its cap while the question is still out.
fn rally() -> Components {
    Components::new()
        .with(
            "Worker",
            Contract::new()
                .accepts_external(["start"])
                .accepts(["ball", "answered", "unanswered"])
                .emits(["ball"]),
            |ctx: &mut ActivationCtx<'_>, message: &Incoming| -> Result<(), HandlerError> {
                match message.message_type.as_str() {
                    "start" => {
                        let request = EffectRequest {
                            key: "ask".into(),
                            adapter: "desk".into(),
                            operation: "ask".into(),
                            input: json!({ "name": message.payload["name"] }),
                            result_type: "answered".into(),
                            error_type: "unanswered".into(),
                        };
                        let within = message.payload["deadline_ms"].as_u64().unwrap_or(300);
                        ctx.effect_within(request, Duration::from_millis(within))?;
                        ctx.emit("ball", json!({}))?;
                    }
                    "ball" => {
                        ctx.emit("ball", json!({}))?;
                    }
                    other => note(ctx, "told", json!(other)),
                }
                Ok(())
            },
        )
        .with(
            "Wall",
            Contract::new().accepts(["ball"]).emits(["ball"]),
            |ctx: &mut ActivationCtx<'_>, _: &Incoming| -> Result<(), HandlerError> {
                ctx.emit("ball", json!({}))?;
                Ok(())
            },
        )
}

#[test]
fn a_call_of_a_run_that_has_been_stopped_still_times_out_and_its_result_is_dead_lettered() {
    let desk = Desk::default();
    let components = rally();
    // The worker needs a second seat: the item that asked keeps one
    // while its question is out, and the ball needs the other.
    let structure = Structure::new()
        .with_node(
            components
                .node("worker", "Worker")
                .unwrap()
                .with_capacity(2),
        )
        .with_node(components.node("wall", "Wall").unwrap())
        .with_edge(EdgeSpec::new("worker", "wall", "serve").carrying(["ball"]))
        .with_edge(EdgeSpec::new("wall", "worker", "return").carrying(["ball"]));
    let dir = tempfile::tempdir().unwrap();
    let kernel = Kernel::create(
        &KernelConfig::new(dir.path()),
        components,
        desk_registry(&desk),
        structure,
    )
    .unwrap();
    let _guard = AnswerOnDrop(desk.clone());
    // Twelve steps, and a question that may take a second.
    let run = kernel
        .send_with_cap(
            "worker",
            "start",
            json!({ "name": "q1", "deadline_ms": 1_000 }),
            12,
        )
        .unwrap();
    assert!(desk.wait_asked("q1"));
    // The ball takes the run to its cap long before the deadline. The
    // order of the two records, below, shows that it did.
    assert!(kernel.wait_until(PATIENCE, |model| {
        model.run_status(&run) == Some(RunStatus::StoppedAtCap)
    }));
    // The stopped run has given up its seats, the asking item's too.
    let mut seats = usize::MAX;
    kernel.wait_until(Duration::ZERO, |model| {
        seats = model.seats("worker").len();
        true
    });
    assert_eq!(seats, 0);

    // The deadline passes. The call is settled as timed out, like any
    // other, after the record that stopped the run.
    assert!(eventually(|| completions(&kernel).len() == 1));
    let log = kernel.log().unwrap();
    let position = |wanted: fn(&RuntimeRecordV1) -> bool| log.iter().position(wanted).unwrap();
    let stopped = position(|record| matches!(record, RuntimeRecordV1::RunStopped { .. }));
    let timed_out = position(|record| {
        matches!(
            record,
            RuntimeRecordV1::EffectCompleted {
                outcome: EffectOutcome::Failed { code, .. },
                ..
            } if code == TIMED_OUT
        )
    });
    assert!(timed_out > stopped);
    // Its result is for a run that is over: it is dead-lettered, and
    // the worker is never told.
    assert!(eventually(|| {
        kernel.log().unwrap().iter().any(|record| {
            matches!(
                record,
                RuntimeRecordV1::MessageDeadLettered {
                    cause: DeadLetterCause::RunStopped,
                    run_id,
                    ..
                } if *run_id == run
            )
        })
    }));
    assert!(kernel.wait_idle(PATIENCE));
    assert_eq!(
        noted(&kernel, "worker", "told"),
        Vec::<serde_json::Value>::new()
    );
    assert_eq!(kernel.run_status(&run), Some(RunStatus::StoppedAtCap));
    // The desk was asked to stop the call twice: when the run was
    // stopped, and when the call timed out.
    assert!(eventually(|| desk.cancelled() == 2));

    // If the call comes back after all, what it counted is metered,
    // late, against the worker.
    desk.answer("q1");
    assert!(eventually(|| kernel
        .meter("worker")
        .is_some_and(|meter| meter.late_returns == 1)));
    assert_eq!(
        kernel.meter("worker").unwrap().late_counters.get("tokens"),
        Some(&REVIEW_TOKENS)
    );
    assert_eq!(kernel.fault(), None);
    let model = read_model(dir.path()).unwrap();
    assert_eq!(model.run_status(&run), Some(RunStatus::StoppedAtCap));
    assert_eq!(model.meter("worker").unwrap().late_returns, 1);
}

/// The deadline each effect was given, as its commit records it.
fn recorded_deadlines(kernel: &Kernel) -> Vec<Option<u64>> {
    kernel
        .log()
        .unwrap()
        .into_iter()
        .filter_map(|record| match record {
            RuntimeRecordV1::ActivationCommitted(commit) => Some(commit.effect_intents),
            _ => None,
        })
        .flatten()
        .map(|intent| intent.deadline_ms)
        .collect()
}

/// A desk that says how long its calls may take.
#[derive(Debug)]
struct PatientDesk(Desk, Duration);

impl graphreact_persistence::DurableEffectAdapter for PatientDesk {
    fn replay_policy(&self) -> graphreact_persistence::ReplayPolicy {
        self.0.replay_policy()
    }

    fn execute<'a>(
        &'a self,
        effect_id: &'a graphreact_persistence::EffectId,
        operation: &'a str,
        input: &'a serde_json::Value,
    ) -> graphreact_persistence::ReportFuture<'a> {
        self.0.execute(effect_id, operation, input)
    }

    fn default_deadline(&self) -> Option<Duration> {
        Some(self.1)
    }
}

#[test]
fn an_effect_given_no_deadline_takes_the_kernels_and_times_out() {
    let desk = Desk::default();
    let components = bench();
    let dir = tempfile::tempdir().unwrap();
    // This kernel gives an effect 80 ms unless told otherwise.
    let kernel = Kernel::create(
        &KernelConfig::new(dir.path()).with_effect_deadline(Duration::from_millis(80)),
        components.clone(),
        desk_registry(&desk),
        bench_floor(&components, (1, 100), (1, 100)),
    )
    .unwrap();
    let _guard = AnswerOnDrop(desk.clone());
    // The draft says nothing of a deadline, and the desk never answers.
    let run = kernel
        .send("reviewer", "draft", json!({ "name": "d1" }))
        .unwrap();
    assert!(desk.wait_asked("d1"));
    // The deadline that applies is in the record of the request.
    assert_eq!(recorded_deadlines(&kernel), [Some(80)]);
    // It is not waited for without end: it times out like any other.
    assert!(eventually(
        || noted(&kernel, "reviewer", "failed").len() == 1
    ));
    assert_eq!(noted(&kernel, "reviewer", "failed")[0]["kind"], TIMED_OUT);
    assert!(kernel.wait_until(PATIENCE, |model| {
        model.run_status(&run) == Some(RunStatus::Succeeded)
    }));

    // A deadline the handler gives is the one that counts.
    kernel
        .send(
            "reviewer",
            "draft",
            json!({ "name": "d2", "deadline_ms": 5_000 }),
        )
        .unwrap();
    assert!(desk.wait_asked("d2"));
    assert_eq!(recorded_deadlines(&kernel), [Some(80), Some(5_000)]);
    desk.answer("d2");
    assert!(kernel.wait_idle(PATIENCE));
    assert_eq!(noted(&kernel, "reviewer", "reviewed").len(), 1);
}

#[test]
fn an_adapters_own_default_comes_before_the_kernels() {
    let desk = Desk::default();
    let components = bench();
    let dir = tempfile::tempdir().unwrap();
    let mut registry = graphreact_persistence::EffectAdapterRegistry::default();
    // The desk says its calls may take three seconds. The kernel's own
    // default is 80 ms, which this desk's calls would not survive.
    registry.register(
        "desk",
        std::sync::Arc::new(PatientDesk(desk.clone(), Duration::from_secs(3))),
    );
    let kernel = Kernel::create(
        &KernelConfig::new(dir.path()).with_effect_deadline(Duration::from_millis(80)),
        components.clone(),
        registry,
        bench_floor(&components, (1, 100), (1, 100)),
    )
    .unwrap();
    let _guard = AnswerOnDrop(desk.clone());
    let run = kernel
        .send("reviewer", "draft", json!({ "name": "d1" }))
        .unwrap();
    assert!(desk.wait_asked("d1"));
    assert_eq!(recorded_deadlines(&kernel), [Some(3_000)]);
    // Well past the kernel's 80 ms, and nothing has given up.
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(completions(&kernel).len(), 0);
    desk.answer("d1");
    assert!(kernel.wait_until(PATIENCE, |model| {
        model.run_status(&run) == Some(RunStatus::Succeeded)
    }));
    assert_eq!(noted(&kernel, "reviewer", "reviewed").len(), 1);
}

#[test]
fn the_kernels_default_for_an_effect_is_ten_minutes() {
    let (_dir, kernel, desk, _guard) = start();
    kernel
        .send("reviewer", "draft", json!({ "name": "d1" }))
        .unwrap();
    assert!(desk.wait_asked("d1"));
    assert_eq!(recorded_deadlines(&kernel), [Some(600_000)]);
    assert_eq!(
        graphreact_kernel::DEFAULT_EFFECT_DEADLINE,
        Duration::from_secs(600)
    );
}
