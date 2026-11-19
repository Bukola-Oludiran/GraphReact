//! The per-run cap: one count of steps per outside message, enforced.

mod support;

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;

use graphreact_kernel::{
    ActivationCtx, ChangeAsk, Changeset, Components, Contract, EdgeSpec, EffectRequest,
    HandlerError, Incoming, Kernel, KernelConfig, RunSteps, Structure, DEFAULT_STEP_CAP,
};
use graphreact_persistence::{
    AdapterFuture, DeadLetterCause, DurableEffectAdapter, EffectAdapterRegistry, EffectId,
    EffectOutcome, EffectReport, RefusalKind, ReplayPolicy, ReportFuture, RunId, RunStatus,
    RuntimeRecordV1,
};
use serde_json::{json, Value};
use support::{bump, counter, eventually, Gate, PATIENCE};

/// An adapter that can be slow, can hang, and notes when it is asked to stop.
#[derive(Debug, Default)]
struct Slow {
    delay: Duration,
    hang: bool,
    calls: AtomicUsize,
    cancels: AtomicUsize,
}

impl DurableEffectAdapter for Slow {
    fn replay_policy(&self) -> ReplayPolicy {
        ReplayPolicy::Idempotent
    }

    fn execute<'a>(
        &'a self,
        _effect_id: &'a EffectId,
        _operation: &'a str,
        input: &'a Value,
    ) -> ReportFuture<'a> {
        Box::pin(async move {
            self.calls.fetch_add(1, Ordering::SeqCst);
            if self.hang {
                std::future::pending::<()>().await;
            }
            tokio::time::sleep(self.delay).await;
            EffectReport::ok(input.clone()).with_counter("tokens", 3)
        })
    }

    fn cancel<'a>(&'a self, _effect_id: &'a EffectId) -> AdapterFuture<'a, ()> {
        Box::pin(async move {
            self.cancels.fetch_add(1, Ordering::SeqCst);
            Ok(())
        })
    }
}

fn registry(adapter: &Arc<Slow>) -> EffectAdapterRegistry {
    let mut registry = EffectAdapterRegistry::default();
    registry.register("tool", adapter.clone());
    registry
}

/// ping and pong send a ball to each other for ever. A starter can serve
/// the ball, ask for an effect, and ask for a change, in one activation.
fn components(slow_gate: Gate) -> Components {
    let rally = |ctx: &mut ActivationCtx<'_>, _: &Incoming| -> Result<(), HandlerError> {
        bump(ctx, "hits");
        ctx.emit("ball", Value::Null)?;
        Ok(())
    };
    Components::new()
        .with(
            "Ping",
            Contract::new()
                .accepts_external(["ball"])
                .requires(["ball"])
                .emits(["ball"]),
            rally,
        )
        .with(
            "Pong",
            Contract::new().requires(["ball"]).emits(["ball"]),
            rally,
        )
        .with(
            "Starter",
            Contract::new()
                .accepts_external(["go"])
                .accepts(["done", "failed", "committed", "refused"])
                .emits(["ball"]),
            |ctx: &mut ActivationCtx<'_>, message: &Incoming| -> Result<(), HandlerError> {
                if message.message_type != "go" {
                    bump(ctx, "answers");
                    return Ok(());
                }
                if message.payload["effect"] == json!(true) {
                    ctx.effect(EffectRequest {
                        key: "work".into(),
                        adapter: "tool".into(),
                        operation: "work".into(),
                        input: Value::Null,
                        result_type: "done".into(),
                        error_type: "failed".into(),
                    })?;
                }
                if message.payload["change"] == json!(true) {
                    ctx.request_change(ChangeAsk {
                        changeset: Changeset::new().remove_node("helper"),
                        reason: "remove my helper".into(),
                        committed_type: "committed".into(),
                        refused_type: "refused".into(),
                    })?;
                }
                if message.payload["serve"] == json!(true) {
                    ctx.emit("ball", Value::Null)?;
                }
                bump(ctx, "started");
                Ok(())
            },
        )
        .with(
            "Helper",
            Contract::new().accepts_external(["tick"]),
            move |ctx: &mut ActivationCtx<'_>, _: &Incoming| -> Result<(), HandlerError> {
                slow_gate.pass();
                bump(ctx, "ticks");
                Ok(())
            },
        )
}

struct World {
    dir: tempfile::TempDir,
    kernel: Kernel,
    adapter: Arc<Slow>,
    gate: Gate,
}

fn structure(components: &Components) -> Structure {
    let ball =
        |source: &str, target: &str| EdgeSpec::new(source, target, "rally").carrying(["ball"]);
    Structure::new()
        .with_node(components.node("ping", "Ping").unwrap())
        .with_node(components.node("pong", "Pong").unwrap())
        .with_node(
            components
                .node("starter", "Starter")
                .unwrap()
                .with_budget(1),
        )
        .with_node(
            components
                .node("helper", "Helper")
                .unwrap()
                .funded_by("starter"),
        )
        .with_edge(ball("ping", "pong"))
        .with_edge(ball("pong", "ping"))
        .with_edge(ball("starter", "ping"))
}

fn world(adapter: Slow, config: impl FnOnce(KernelConfig) -> KernelConfig) -> World {
    let gate = Gate::default();
    let components = components(gate.clone());
    let adapter = Arc::new(adapter);
    let dir = tempfile::tempdir().unwrap();
    let kernel = Kernel::create(
        &config(KernelConfig::new(dir.path())),
        components.clone(),
        registry(&adapter),
        structure(&components),
    )
    .unwrap();
    World {
        dir,
        kernel,
        adapter,
        gate,
    }
}

fn stops(kernel: &Kernel) -> Vec<(RunId, u64, u64, usize)> {
    kernel
        .log()
        .unwrap()
        .into_iter()
        .filter_map(|record| match record {
            RuntimeRecordV1::RunStopped {
                run_id,
                cap,
                steps,
                dead_lettered,
                ..
            } => Some((run_id, cap, steps, dead_lettered.len())),
            _ => None,
        })
        .collect()
}

fn count(kernel: &Kernel, wanted: fn(&RuntimeRecordV1) -> bool) -> usize {
    kernel
        .log()
        .unwrap()
        .iter()
        .filter(|record| wanted(record))
        .count()
}

#[test]
fn two_nodes_sending_to_each_other_for_ever_stop_at_the_cap() {
    let world = world(Slow::default(), |config| config);
    let kernel = &world.kernel;

    let run = kernel
        .send_with_cap("ping", "ball", Value::Null, 20)
        .unwrap();
    assert!(kernel.wait_idle(PATIENCE));

    assert_eq!(kernel.run_status(&run), Some(RunStatus::StoppedAtCap));
    assert_eq!(
        kernel.run_steps(&run),
        Some(RunSteps { steps: 20, cap: 20 })
    );
    // Exactly twenty activations committed, and not one more.
    assert_eq!(
        counter(kernel, "ping", "hits") + counter(kernel, "pong", "hits"),
        20
    );
    assert_eq!(
        count(kernel, |record| matches!(
            record,
            RuntimeRecordV1::ActivationCommitted(_)
        )),
        20
    );
    // One record stops the run and says why, and dead-letters the ball
    // that was in the air, by id.
    assert_eq!(stops(kernel), vec![(run.clone(), 20, 20, 1)]);
    let dead = kernel.dead_letters();
    assert_eq!(dead.len(), 1);
    assert_eq!(dead[0].reason, "run stopped at its cap of 20 steps");
    assert_eq!(dead[0].run_id, run);
    assert_eq!(
        count(kernel, |record| matches!(
            record,
            RuntimeRecordV1::MessageDeadLettered { .. }
        )),
        0,
        "the dead letter is inside the stop record"
    );
    assert!(matches!(
        kernel.log().unwrap().last(),
        Some(RuntimeRecordV1::RunStopped { .. })
    ));

    // Other runs are untouched, and so is the kernel.
    let other = kernel
        .send_with_cap("ping", "ball", Value::Null, 4)
        .unwrap();
    assert!(kernel.wait_idle(PATIENCE));
    assert_eq!(kernel.run_status(&other), Some(RunStatus::StoppedAtCap));
    assert_eq!(kernel.fault(), None);
}

#[test]
fn the_kernel_default_applies_unless_a_message_brings_its_own_cap() {
    assert_eq!(
        KernelConfig::new("unused").default_step_cap,
        DEFAULT_STEP_CAP
    );
    let world = world(Slow::default(), |config| config.with_default_step_cap(6));
    let kernel = &world.kernel;

    let by_default = kernel.send("ping", "ball", Value::Null).unwrap();
    let own = kernel
        .send_with_cap("ping", "ball", Value::Null, 9)
        .unwrap();
    assert!(kernel.wait_idle(PATIENCE));
    assert_eq!(kernel.run_steps(&by_default).map(|run| run.steps), Some(6));
    assert_eq!(kernel.run_steps(&own).map(|run| run.steps), Some(9));

    // The cap is in the log with the message that started the run.
    let caps: Vec<u64> = kernel
        .log()
        .unwrap()
        .iter()
        .filter_map(|record| match record {
            RuntimeRecordV1::RunStarted { step_cap, .. } => Some(*step_cap),
            _ => None,
        })
        .collect();
    assert_eq!(caps, vec![6, 9]);
}

#[test]
fn a_run_inside_its_cap_ends_normally_and_an_effect_dispatch_is_a_step() {
    let world = world(Slow::default(), |config| config);
    let kernel = &world.kernel;

    // One activation to ask, one dispatch, one activation for the answer.
    let run = kernel
        .send_with_cap("starter", "go", json!({"effect": true}), 3)
        .unwrap();
    assert!(kernel.wait_idle(PATIENCE));
    assert_eq!(kernel.run_status(&run), Some(RunStatus::Succeeded));
    assert_eq!(kernel.run_steps(&run), Some(RunSteps { steps: 3, cap: 3 }));
    assert_eq!(counter(kernel, "starter", "answers"), 1);
    assert!(stops(kernel).is_empty());

    // With one step fewer the answer is never handled.
    let short = kernel
        .send_with_cap("starter", "go", json!({"effect": true}), 2)
        .unwrap();
    assert!(kernel.wait_idle(PATIENCE));
    assert_eq!(kernel.run_status(&short), Some(RunStatus::StoppedAtCap));
    assert_eq!(counter(kernel, "starter", "answers"), 1);

    // With one step the effect is never dispatched at all.
    let calls_before = world.adapter.calls.load(Ordering::SeqCst);
    let shortest = kernel
        .send_with_cap("starter", "go", json!({"effect": true}), 1)
        .unwrap();
    assert!(kernel.wait_until(PATIENCE, |model| model.is_stopped(&shortest)));
    assert!(kernel.wait_idle(PATIENCE));
    assert_eq!(world.adapter.calls.load(Ordering::SeqCst), calls_before);
    assert_eq!(kernel.run_steps(&shortest).map(|run| run.steps), Some(1));
}

#[test]
fn a_failed_activation_is_not_a_step() {
    let components = Components::new().with(
        "Fragile",
        Contract::new().accepts_external(["go"]),
        |_: &mut ActivationCtx<'_>, message: &Incoming| -> Result<(), HandlerError> {
            if message.payload["fail"] == json!(true) {
                return Err("no".into());
            }
            Ok(())
        },
    );
    let structure = Structure::new().with_node(components.node("fragile", "Fragile").unwrap());
    let dir = tempfile::tempdir().unwrap();
    let kernel = Kernel::create(
        &KernelConfig::new(dir.path()),
        components,
        EffectAdapterRegistry::default(),
        structure,
    )
    .unwrap();
    // The handler runs and fails. That is not a step: the run has taken
    // none, and it ends failed, not stopped.
    let failed = kernel
        .send_with_cap("fragile", "go", json!({"fail": true}), 1)
        .unwrap();
    assert!(kernel.wait_idle(PATIENCE));
    assert_eq!(kernel.run_status(&failed), Some(RunStatus::Failed));
    assert_eq!(kernel.run_steps(&failed).map(|run| run.steps), Some(0));
    assert_eq!(kernel.meter("fragile").unwrap().failed_activations, 1);

    // A cap of nought allows no step at all, so nothing is even started.
    let none = kernel.send_with_cap("fragile", "go", json!({}), 0).unwrap();
    assert!(kernel.wait_idle(PATIENCE));
    assert_eq!(kernel.run_status(&none), Some(RunStatus::StoppedAtCap));
    assert_eq!(kernel.meter("fragile").unwrap().activations, 0);
}

#[test]
fn an_effect_in_flight_at_the_stop_is_asked_to_stop_still_recorded_and_its_result_dead_lettered() {
    let world = world(
        Slow {
            delay: Duration::from_millis(1_200),
            ..Slow::default()
        },
        |config| config,
    );
    let kernel = &world.kernel;

    // The starter asks for slow work and serves the ball. The rally uses
    // up the cap long before the work returns.
    let run = kernel
        .send_with_cap("starter", "go", json!({"effect": true, "serve": true}), 8)
        .unwrap();
    assert!(kernel.wait_until(PATIENCE, |model| model.is_stopped(&run)));
    assert_eq!(kernel.run_status(&run), Some(RunStatus::StoppedAtCap));
    assert!(eventually(
        || world.adapter.cancels.load(Ordering::SeqCst) == 1
    ));
    // Nothing waits on the effect any more.
    assert!(kernel.wait_idle(PATIENCE));
    assert_eq!(
        count(kernel, |record| matches!(
            record,
            RuntimeRecordV1::EffectCompleted { .. }
        )),
        0,
        "the effect is still in flight"
    );

    // It completes anyway. That is recorded, counters and all, and the
    // result is dead-lettered instead of handled.
    assert!(eventually(|| {
        count(kernel, |record| {
            matches!(
                record,
                RuntimeRecordV1::MessageDeadLettered {
                    cause: DeadLetterCause::RunStopped,
                    resulting_status: RunStatus::StoppedAtCap,
                    ..
                }
            )
        }) == 1
    }));
    let log = kernel.log().unwrap();
    let completed = log
        .iter()
        .position(|record| {
            matches!(
                record,
                RuntimeRecordV1::EffectCompleted {
                    outcome: EffectOutcome::Succeeded(_),
                    result_message: Some(_),
                    ..
                }
            )
        })
        .unwrap();
    let stopped = log
        .iter()
        .position(|record| matches!(record, RuntimeRecordV1::RunStopped { .. }))
        .unwrap();
    assert!(stopped < completed, "the effect completed after the stop");
    assert_eq!(counter(kernel, "starter", "answers"), 0);
    assert_eq!(kernel.meter("starter").unwrap().counters["tokens"], 3);
    assert_eq!(kernel.run_status(&run), Some(RunStatus::StoppedAtCap));
    assert_eq!(kernel.run_steps(&run).map(|run| run.steps), Some(8));
}

#[test]
fn a_stopped_run_stays_stopped_after_a_restart_and_its_effect_is_not_called_again() {
    let world = world(
        Slow {
            hang: true,
            ..Slow::default()
        },
        |config| config,
    );
    let run = world
        .kernel
        .send_with_cap("starter", "go", json!({"effect": true, "serve": true}), 8)
        .unwrap();
    assert!(world
        .kernel
        .wait_until(PATIENCE, |model| model.is_stopped(&run)));
    assert!(world.kernel.wait_idle(PATIENCE));
    let steps = world.kernel.run_steps(&run);
    let World { dir, kernel, .. } = world;
    kernel.shutdown();

    let again = Arc::new(Slow::default());
    let kernel = Kernel::recover(
        &KernelConfig::new(dir.path()),
        components(Gate::default()),
        registry(&again),
    )
    .unwrap();
    assert!(kernel.wait_idle(PATIENCE));
    assert_eq!(kernel.run_status(&run), Some(RunStatus::StoppedAtCap));
    assert_eq!(kernel.run_steps(&run), steps);
    assert_eq!(again.calls.load(Ordering::SeqCst), 0, "not called again");
    assert!(matches!(
        kernel.log().unwrap().last(),
        Some(RuntimeRecordV1::EffectCompleted {
            outcome: EffectOutcome::Indeterminate,
            result_message: None,
            ..
        })
    ));
}

#[test]
fn an_activation_that_would_take_the_run_past_its_cap_is_discarded() {
    let gate = Gate::default();
    let slow_gate = gate.clone();
    let slow_is_inside = gate.clone();
    let components = Components::new()
        .with(
            "Fan",
            Contract::new().accepts_external(["go"]).emits(["job"]),
            |ctx: &mut ActivationCtx<'_>, _: &Incoming| -> Result<(), HandlerError> {
                assert_eq!(ctx.emit("job", Value::Null)?, 2);
                Ok(())
            },
        )
        .with(
            "SlowWorker",
            Contract::new().requires(["job"]),
            move |ctx: &mut ActivationCtx<'_>, _: &Incoming| -> Result<(), HandlerError> {
                slow_gate.pass();
                bump(ctx, "done");
                Ok(())
            },
        )
        .with(
            "FastWorker",
            Contract::new().requires(["job"]),
            move |ctx: &mut ActivationCtx<'_>, _: &Incoming| -> Result<(), HandlerError> {
                // Do not finish until the slow worker is inside its
                // handler, so that both are in progress at once.
                assert!(slow_is_inside.wait_entered(1));
                bump(ctx, "done");
                Ok(())
            },
        );
    let job = |target: &str| EdgeSpec::new("fan", target, "work").carrying(["job"]);
    let structure = Structure::new()
        .with_node(components.node("fan", "Fan").unwrap())
        .with_node(components.node("slow", "SlowWorker").unwrap())
        .with_node(components.node("fast", "FastWorker").unwrap())
        .with_edge(job("slow"))
        .with_edge(job("fast"));
    let dir = tempfile::tempdir().unwrap();
    let kernel = Kernel::create(
        &KernelConfig::new(dir.path()),
        components,
        EffectAdapterRegistry::default(),
        structure,
    )
    .unwrap();

    // Two steps: the fan-out, and one of the two workers. The fast one
    // takes the second while the slow one is still inside its handler.
    let run = kernel.send_with_cap("fan", "go", Value::Null, 2).unwrap();
    assert!(gate.wait_entered(1));
    assert!(kernel.wait_until(PATIENCE, |model| {
        model.node_state("fast").get("done") == Some(&json!(1))
    }));
    assert_eq!(kernel.run_status(&run), Some(RunStatus::Running));

    // The slow worker finishes. Committing it would be a third step, so
    // the run is stopped, its input dead-lettered, and its work discarded.
    gate.open();
    assert!(kernel.wait_idle(PATIENCE));
    assert_eq!(kernel.run_status(&run), Some(RunStatus::StoppedAtCap));
    assert_eq!(kernel.run_steps(&run), Some(RunSteps { steps: 2, cap: 2 }));
    assert_eq!(
        counter(&kernel, "slow", "done"),
        0,
        "nothing of it was committed"
    );
    assert_eq!(kernel.meter("slow"), None);
    assert_eq!(stops(&kernel), vec![(run, 2, 2, 1)]);
    assert_eq!(kernel.dead_letters()[0].node_id, "slow");
}

#[test]
fn a_request_whose_run_was_stopped_while_the_door_waited_is_refused_and_not_answered() {
    // The starter serves to ping, whose rally with pong uses up the cap,
    // while the starter's own helper request waits at the door behind a
    // busy helper. The request belongs to the run that gets stopped.
    let world = world(Slow::default(), |config| config);
    let kernel = &world.kernel;

    kernel.send("helper", "tick", Value::Null).unwrap();
    assert!(world.gate.wait_entered(1));

    let run = kernel
        .send_with_cap("starter", "go", json!({"change": true, "serve": true}), 6)
        .unwrap();
    assert!(kernel.wait_until(PATIENCE, |model| model.is_stopped(&run)));
    // The door is still waiting for the helper. Nothing has changed.
    assert_eq!(kernel.version(), 1);

    world.gate.open();
    assert!(kernel.wait_idle(PATIENCE));
    // The request was refused because its run had stopped, and the starter
    // was not told: a stopped run is sent nothing further.
    assert_eq!(kernel.version(), 1);
    assert!(kernel.structure().nodes.contains_key("helper"));
    let log = kernel.log().unwrap();
    let Some(RuntimeRecordV1::ChangeRefused {
        kind,
        outcome_message,
        run_id,
        ..
    }) = log
        .iter()
        .find(|record| matches!(record, RuntimeRecordV1::ChangeRefused { .. }))
    else {
        panic!("the request should have been refused: {log:#?}");
    };
    assert_eq!(*kind, RefusalKind::RunStopped);
    assert!(outcome_message.is_none());
    assert_eq!(*run_id, run);
    assert_eq!(counter(kernel, "starter", "answers"), 0);
    assert_eq!(
        counter(kernel, "helper", "ticks"),
        1,
        "the helper's own run finished"
    );
}
