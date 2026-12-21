//! Recovery paths the acceptance walkthrough does not reach.

mod support;

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use graphreact_kernel::{
    ActivationCtx, Changeset, Components, Contract, EffectRequest, HandlerError, Incoming, Kernel,
    KernelConfig, KernelError, Structure, Submission, EFFECT,
};
use graphreact_persistence::{
    AttemptId, CorrelationId, DurableEffectAdapter, DurableMessage, EffectAdapterRegistry,
    EffectId, EffectOutcome, EffectReport, LocalConfig, LocalPersistence, MessageId,
    PersistenceEngine, ReplayPolicy, ReportFuture, RunStatus, RuntimeRecordV1,
};
use serde_json::Value;
use support::{bump, counter, PATIENCE};

/// Counts calls. Optionally never returns, to leave an effect in flight.
#[derive(Debug)]
struct Probe {
    policy: ReplayPolicy,
    hang: bool,
    calls: Arc<AtomicUsize>,
}

impl DurableEffectAdapter for Probe {
    fn replay_policy(&self) -> ReplayPolicy {
        self.policy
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
            EffectReport::ok(input.clone())
        })
    }
}

fn probe(policy: ReplayPolicy, hang: bool) -> (EffectAdapterRegistry, Arc<AtomicUsize>) {
    let calls = Arc::new(AtomicUsize::new(0));
    let mut registry = EffectAdapterRegistry::default();
    registry.register(
        "tool",
        Arc::new(Probe {
            policy,
            hang,
            calls: Arc::clone(&calls),
        }),
    );
    (registry, calls)
}

fn components() -> Components {
    Components::new()
        .with(
            "Worker",
            Contract::new()
                .accepts_external(["go"])
                .accepts(["done", "failed"]),
            |ctx: &mut ActivationCtx<'_>, message: &Incoming| -> Result<(), HandlerError> {
                if message.message_type == "go" {
                    ctx.effect(EffectRequest {
                        key: "work".into(),
                        adapter: "tool".into(),
                        operation: "work".into(),
                        input: Value::Null,
                        result_type: "done".into(),
                        error_type: "failed".into(),
                    })?;
                } else {
                    bump(ctx, "done");
                }
                Ok(())
            },
        )
        .with(
            "Keeper",
            Contract::new().accepts_external(["tick"]),
            |ctx: &mut ActivationCtx<'_>, _: &Incoming| -> Result<(), HandlerError> {
                bump(ctx, "ticks");
                Ok(())
            },
        )
}

fn floor(components: &Components) -> Structure {
    Structure::new()
        .with_node(components.node("worker", "Worker").unwrap())
        .with_node(components.node("keeper", "Keeper").unwrap())
}

/// Start a kernel, send one `go`, and stop it with the effect dispatched
/// but never finished.
fn stop_with_effect_in_flight(
    config: &KernelConfig,
    policy: ReplayPolicy,
) -> graphreact_persistence::RunId {
    let (adapters, calls) = probe(policy, true);
    let kernel = Kernel::create(config, components(), adapters, floor(&components())).unwrap();
    let run = kernel.send("worker", "go", Value::Null).unwrap();
    assert!(support::eventually(|| calls.load(Ordering::SeqCst) == 1));
    assert_eq!(kernel.run_status(&run), Some(RunStatus::Waiting));
    kernel.shutdown();
    run
}

#[test]
fn a_non_replayable_effect_that_may_have_happened_is_not_called_again() {
    let dir = tempfile::tempdir().unwrap();
    let config = KernelConfig::new(dir.path());
    let run = stop_with_effect_in_flight(&config, ReplayPolicy::NonReplayable);

    let (adapters, calls) = probe(ReplayPolicy::NonReplayable, false);
    let kernel = Kernel::recover(&config, components(), adapters).unwrap();
    assert!(kernel.wait_idle(PATIENCE));

    assert_eq!(
        calls.load(Ordering::SeqCst),
        0,
        "the adapter is not called again"
    );
    assert_eq!(kernel.run_status(&run), Some(RunStatus::Indeterminate));
    assert_eq!(counter(&kernel, "worker", "done"), 0);
    let log = kernel.log().unwrap();
    assert!(matches!(
        log.last(),
        Some(RuntimeRecordV1::EffectCompleted {
            outcome: EffectOutcome::Indeterminate,
            result_message: None,
            ..
        })
    ));
}

#[test]
fn an_idempotent_effect_that_was_interrupted_is_called_again() {
    let dir = tempfile::tempdir().unwrap();
    let config = KernelConfig::new(dir.path());
    let run = stop_with_effect_in_flight(&config, ReplayPolicy::Idempotent);

    let (adapters, calls) = probe(ReplayPolicy::Idempotent, false);
    let kernel = Kernel::recover(&config, components(), adapters).unwrap();
    assert!(kernel.wait_idle(PATIENCE));
    assert_eq!(calls.load(Ordering::SeqCst), 1);
    assert_eq!(counter(&kernel, "worker", "done"), 1);
    assert_eq!(kernel.run_status(&run), Some(RunStatus::Succeeded));
}

#[test]
fn a_result_recorded_for_a_removed_node_just_before_a_crash_is_dead_lettered_on_recovery() {
    let dir = tempfile::tempdir().unwrap();
    let config = KernelConfig::new(dir.path());
    let (adapters, calls) = probe(ReplayPolicy::Idempotent, true);
    let kernel = Kernel::create(&config, components(), adapters, floor(&components())).unwrap();
    let run = kernel.send("worker", "go", Value::Null).unwrap();
    assert!(support::eventually(|| calls.load(Ordering::SeqCst) == 1));
    kernel
        .door()
        .submit(Submission::new(
            Changeset::new().remove_node("worker"),
            "test",
            "remove worker",
        ))
        .unwrap();
    let intent = kernel
        .log()
        .unwrap()
        .into_iter()
        .find_map(|record| match record {
            RuntimeRecordV1::ActivationCommitted(mut commit) => commit.effect_intents.pop(),
            _ => None,
        })
        .unwrap();
    kernel.shutdown();

    // The crash window: the result reached the log, its dead letter did not.
    {
        let store = LocalPersistence::open(LocalConfig::discover(dir.path()).unwrap()).unwrap();
        let result = DurableMessage {
            id: MessageId::new(),
            run_id: run.clone(),
            attempt_id: AttemptId::new(),
            correlation_id: CorrelationId::new(),
            from: EFFECT.into(),
            to: "worker".into(),
            message_type: "done".into(),
            payload: Value::Null,
            ttl: 1,
            created_at_ms: 0,
            direct: false,
        };
        futures_block_on(store.commit(
            1,
            &[RuntimeRecordV1::EffectCompleted {
                effect_id: intent.id,
                outcome: EffectOutcome::Succeeded(Value::Null),
                result_message: Some(result),
                completed_at_ms: 0,
                counters: std::collections::BTreeMap::new(),
                source: graphreact_persistence::EffectSource::Called,
            }],
        ))
        .unwrap();
    }

    let (adapters, calls) = probe(ReplayPolicy::Idempotent, false);
    let kernel = Kernel::recover(&config, components(), adapters).unwrap();
    assert!(kernel.wait_idle(PATIENCE));
    assert_eq!(kernel.version(), 2);
    assert_eq!(calls.load(Ordering::SeqCst), 0, "the effect had finished");
    let dead = kernel.dead_letters();
    assert_eq!(dead.len(), 1);
    assert_eq!(
        dead[0].reason,
        "node `worker`, which asked for this, was removed in version 2"
    );
    assert_eq!(kernel.run_status(&run), Some(RunStatus::Failed));
    assert!(matches!(
        kernel.log().unwrap().last(),
        Some(RuntimeRecordV1::MessageDeadLettered { .. })
    ));
}

#[test]
fn recovery_refuses_a_store_it_cannot_trust() {
    let dir = tempfile::tempdir().unwrap();
    let config = KernelConfig::new(dir.path());
    let (adapters, _) = probe(ReplayPolicy::Idempotent, false);
    let kernel = Kernel::create(&config, components(), adapters, floor(&components())).unwrap();
    kernel
        .door()
        .submit(Submission::new(
            Changeset::new().remove_node("worker"),
            "test",
            "remove worker",
        ))
        .unwrap();
    let current = kernel.digest();
    kernel.shutdown();

    // Code for a node in the structure is missing.
    let (adapters, _) = probe(ReplayPolicy::Idempotent, false);
    assert!(matches!(
        Kernel::recover(&config, Components::new(), adapters),
        Err(KernelError::InvalidStructure(_))
    ));

    // The bundle for the current version has gone from the lineage.
    std::fs::remove_file(
        dir.path()
            .join("bundles")
            .join(format!("{}.grxbundle", current.hex())),
    )
    .unwrap();
    let (adapters, _) = probe(ReplayPolicy::Idempotent, false);
    assert!(matches!(
        Kernel::recover(&config, components(), adapters),
        Err(KernelError::LineageBroken { version: 2 })
    ));
}

/// Drive a persistence future that never actually waits.
fn futures_block_on<T>(future: impl std::future::Future<Output = T>) -> T {
    tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap()
        .block_on(future)
}

#[test]
fn outside_mail_still_waiting_at_a_crash_is_handled_after_recovery() {
    use graphreact_kernel::{ActivationCtx, HandlerError, Incoming};
    use graphreact_persistence::RunStatus;
    use support::{copy_dir, Gate, OpenOnDrop};

    // A node that takes one type, and only from outside.
    let waiting_room = |gate: Gate| {
        Components::new().with(
            "Slow",
            Contract::new().accepts_external(["wait"]),
            move |ctx: &mut ActivationCtx<'_>, _: &Incoming| -> Result<(), HandlerError> {
                gate.pass();
                bump(ctx, "handled");
                Ok(())
            },
        )
    };
    let dir = tempfile::tempdir().unwrap();
    let (root, crashed) = (dir.path().join("store"), dir.path().join("crashed"));
    let held = Gate::default();
    let components = waiting_room(held.clone());
    let kernel = Kernel::create(
        &KernelConfig::new(&root),
        components.clone(),
        EffectAdapterRegistry::default(),
        Structure::new().with_node(components.node("slow", "Slow").unwrap()),
    )
    .unwrap();
    let _release = OpenOnDrop(vec![held.clone()]);
    // One message whose handler is running, and one waiting behind it.
    let first = kernel.send("slow", "wait", serde_json::json!({})).unwrap();
    assert!(held.wait_entered(1));
    let second = kernel.send("slow", "wait", serde_json::json!({})).unwrap();

    // The crash: the store as it is on disk now. Neither is handled.
    copy_dir(&root, &crashed);
    held.open();
    assert!(kernel.wait_idle(PATIENCE));
    kernel.shutdown();

    let open = Gate::default();
    open.open();
    let recovered = Kernel::recover(
        &KernelConfig::new(&crashed),
        waiting_room(open),
        EffectAdapterRegistry::default(),
    )
    .unwrap();
    assert!(recovered.wait_idle(PATIENCE));
    // Both are still owed, and both are handled: nothing that came in
    // from outside is lost to a crash.
    assert_eq!(recovered.dead_letters(), Vec::new());
    assert_eq!(counter(&recovered, "slow", "handled"), 2);
    for run in [&first, &second] {
        assert_eq!(recovered.run_status(run), Some(RunStatus::Succeeded));
    }
}

#[test]
fn a_store_can_be_opened_again_though_a_call_of_the_stopped_kernel_never_returned() {
    use support::{bench, bench_floor, desk_registry, noted, Desk};
    let dir = tempfile::tempdir().unwrap();
    let config = KernelConfig::new(dir.path());
    // A desk that holds its caller's thread until it is answered.
    let desk = Desk::default();
    let components = bench();
    let kernel = Kernel::create(
        &config,
        components.clone(),
        desk_registry(&desk),
        bench_floor(&components, (1, 100), (1, 100)),
    )
    .unwrap();
    let run = kernel
        .send("reviewer", "draft", serde_json::json!({ "name": "d1" }))
        .unwrap();
    assert!(desk.wait_asked("d1"));
    kernel.shutdown();

    // The call is still out, and will be for as long as this test
    // likes. The kernel has let go of the store all the same: it can be
    // opened at once, and the call is made again.
    let second_desk = Desk::default();
    let recovered = Kernel::recover(&config, bench(), desk_registry(&second_desk)).unwrap();
    assert!(second_desk.wait_asked("d1"));
    second_desk.answer("d1");
    assert!(recovered.wait_idle(PATIENCE));
    assert_eq!(recovered.run_status(&run), Some(RunStatus::Succeeded));

    // The first call returns at last. Its kernel is gone, so its answer
    // goes nowhere: the store has the one result it had.
    let records = recovered.log().unwrap().len();
    desk.answer_everyone();
    std::thread::sleep(std::time::Duration::from_millis(100));
    assert_eq!(recovered.log().unwrap().len(), records);
    assert_eq!(noted(&recovered, "reviewer", "reviewed").len(), 1);
    assert_eq!(recovered.fault(), None);
}
