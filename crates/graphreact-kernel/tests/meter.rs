//! The meter: what each node has done, counted from the log. It is
//! recorded and never enforced.

mod support;

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;

use graphreact_kernel::{
    read_model, ActivationCtx, Changeset, Components, Contract, EffectRequest, HandlerError,
    Incoming, Kernel, KernelConfig, NodeMeter, Structure, Submission,
};
use graphreact_persistence::{
    DurableEffectAdapter, EffectAdapterError, EffectAdapterRegistry, EffectId, EffectOutcome,
    EffectReport, ReplayPolicy, ReportFuture, RuntimeRecordV1,
};
use serde_json::Value;
use support::{bump, eventually, PATIENCE};

/// Reports tokens whether the call succeeds or fails.
#[derive(Debug)]
struct Tokens {
    hang: bool,
    delay: Duration,
    calls: Arc<AtomicUsize>,
}

impl DurableEffectAdapter for Tokens {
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
            self.calls.fetch_add(1, Ordering::SeqCst);
            if self.hang {
                std::future::pending::<()>().await;
            }
            tokio::time::sleep(self.delay).await;
            if operation == "fail" {
                EffectReport::err(EffectAdapterError::Operation {
                    operation: operation.to_owned(),
                    message: "overloaded".into(),
                })
                .with_counter("tokens", 5)
            } else {
                EffectReport::ok(input.clone())
                    .with_counter("tokens", 40)
                    .with_counter("calls", 1)
            }
        })
    }
}

fn adapters(hang: bool, delay: Duration) -> (EffectAdapterRegistry, Arc<AtomicUsize>) {
    let calls = Arc::new(AtomicUsize::new(0));
    let mut registry = EffectAdapterRegistry::default();
    registry.register(
        "model",
        Arc::new(Tokens {
            hang,
            delay,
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
                .accepts_external(["work", "fail", "call", "call-fail"])
                .accepts(["done", "failed"]),
            |ctx: &mut ActivationCtx<'_>, message: &Incoming| -> Result<(), HandlerError> {
                match message.message_type.as_str() {
                    "fail" => return Err("no".into()),
                    kind @ ("call" | "call-fail") => {
                        ctx.effect(EffectRequest {
                            key: "ask".into(),
                            adapter: "model".into(),
                            operation: if kind == "call" { "ok" } else { "fail" }.into(),
                            input: Value::Null,
                            result_type: "done".into(),
                            error_type: "failed".into(),
                        })?;
                    }
                    _ => {
                        bump(ctx, "handled");
                    }
                }
                Ok(())
            },
        )
        .with(
            "Idle",
            Contract::new().accepts_external(["work"]),
            |_: &mut ActivationCtx<'_>, _: &Incoming| -> Result<(), HandlerError> { Ok(()) },
        )
}

fn start(adapters: EffectAdapterRegistry) -> (tempfile::TempDir, Kernel) {
    let components = components();
    let structure = Structure::new()
        .with_node(components.node("worker", "Worker").unwrap())
        .with_node(components.node("idle", "Idle").unwrap());
    let dir = tempfile::tempdir().unwrap();
    let kernel = Kernel::create(
        &KernelConfig::new(dir.path()),
        components,
        adapters,
        structure,
    )
    .unwrap();
    (dir, kernel)
}

fn send(kernel: &Kernel, message_type: &str, times: usize) {
    for _ in 0..times {
        kernel.send("worker", message_type, Value::Null).unwrap();
    }
}

#[test]
fn activations_failures_effect_calls_and_adapter_counters_are_counted_per_node() {
    let (registry, calls) = adapters(false, Duration::ZERO);
    let (dir, kernel) = start(registry);

    send(&kernel, "work", 3);
    send(&kernel, "fail", 2);
    send(&kernel, "call", 2);
    send(&kernel, "call-fail", 1);
    assert!(kernel.wait_idle(PATIENCE));
    assert_eq!(calls.load(Ordering::SeqCst), 3);

    let meter = kernel.meter("worker").unwrap();
    assert_eq!(
        meter,
        NodeMeter {
            // 3 pieces of work, 3 that asked for an effect, 3 that handled
            // a result. The 2 that failed are not among them.
            activations: 9,
            failed_activations: 2,
            effect_dispatches: 3,
            // Two calls that succeeded at 40 tokens, one that failed at 5.
            counters: BTreeMap::from([("calls".to_owned(), 2), ("tokens".to_owned(), 85)]),
            // Off a branch every call is made: nothing is reused, nothing
            // goes to a stand-in, nothing is held back.
            ..NodeMeter::default()
        }
    );
    assert_eq!(
        kernel.meter("idle"),
        None,
        "a node that did nothing has no meter"
    );
    // It is recorded, never enforced: nothing was held back.
    assert_eq!(
        kernel.dead_letters().len(),
        2,
        "only the two failed handlers"
    );

    // The counters are stored with the effect's result, failed or not.
    let log = kernel.log().unwrap();
    let failed = log
        .iter()
        .find_map(|record| match record {
            RuntimeRecordV1::EffectCompleted {
                outcome: EffectOutcome::Failed { .. },
                counters,
                ..
            } => Some(counters.clone()),
            _ => None,
        })
        .unwrap();
    assert_eq!(failed, BTreeMap::from([("tokens".to_owned(), 5)]));

    // And the same meter comes back from the log alone.
    let live = kernel.meters();
    kernel.shutdown();
    let model = read_model(dir.path()).unwrap();
    assert_eq!(model.meters(), &live);
}

#[test]
fn an_effect_invoked_twice_across_a_restart_counts_as_two() {
    let (hanging, first_calls) = adapters(true, Duration::ZERO);
    let (dir, kernel) = start(hanging);
    send(&kernel, "call", 1);
    assert!(eventually(|| first_calls.load(Ordering::SeqCst) == 1));
    assert_eq!(kernel.meter("worker").unwrap().effect_dispatches, 1);
    kernel.shutdown();

    let (working, second_calls) = adapters(false, Duration::ZERO);
    let kernel = Kernel::recover(&KernelConfig::new(dir.path()), components(), working).unwrap();
    assert!(kernel.wait_idle(PATIENCE));
    assert_eq!(second_calls.load(Ordering::SeqCst), 1);

    let meter = kernel.meter("worker").unwrap();
    assert_eq!(meter.effect_dispatches, 2, "one effect, invoked twice");
    // Only the call that returned reported anything.
    assert_eq!(meter.counters["tokens"], 40);
    let dispatches = kernel
        .log()
        .unwrap()
        .iter()
        .filter(|record| matches!(record, RuntimeRecordV1::EffectDispatched { .. }))
        .count();
    assert_eq!(dispatches, 2, "each invocation has a record of its own");
}

#[test]
fn a_reused_node_id_starts_a_fresh_meter() {
    let (registry, _) = adapters(false, Duration::ZERO);
    let (_dir, kernel) = start(registry);
    send(&kernel, "work", 2);
    assert!(kernel.wait_idle(PATIENCE));
    assert_eq!(kernel.meter("worker").unwrap().activations, 2);

    let spec = kernel.structure().nodes["worker"].clone();
    let door = kernel.door();
    door.submit(Submission::new(
        Changeset::new().remove_node("worker"),
        "test",
        "remove",
    ))
    .unwrap();
    assert_eq!(kernel.meter("worker"), None);
    door.submit(Submission::new(
        Changeset::new().add_node(spec),
        "test",
        "add again",
    ))
    .unwrap();
    assert_eq!(
        kernel.meter("worker"),
        None,
        "the new node has done nothing"
    );

    send(&kernel, "work", 1);
    assert!(kernel.wait_idle(PATIENCE));
    assert_eq!(kernel.meter("worker").unwrap().activations, 1);

    // The old node's count is kept, apart.
    let retired = kernel.retired_meters();
    assert_eq!(retired.len(), 1);
    assert_eq!(retired[0].node_id, "worker");
    assert_eq!(retired[0].removed_in, 2);
    assert_eq!(retired[0].meter.activations, 2);
}

#[test]
fn an_effect_that_outlives_its_node_counts_towards_the_node_that_asked() {
    let (slow, calls) = adapters(false, Duration::from_millis(300));
    let (_dir, kernel) = start(slow);
    send(&kernel, "call", 1);
    assert!(eventually(|| calls.load(Ordering::SeqCst) == 1));

    // The node is removed and its id reused while the effect is in flight.
    let spec = kernel.structure().nodes["worker"].clone();
    let door = kernel.door();
    door.submit(Submission::new(
        Changeset::new().remove_node("worker"),
        "test",
        "remove",
    ))
    .unwrap();
    door.submit(Submission::new(
        Changeset::new().add_node(spec),
        "test",
        "add again",
    ))
    .unwrap();
    assert!(kernel.wait_idle(PATIENCE));

    // The tokens belong to the node that asked, not to its namesake.
    let retired = kernel.retired_meters();
    assert_eq!(retired[0].meter.counters["tokens"], 40);
    assert_eq!(retired[0].meter.effect_dispatches, 1);
    // Nor is the result delivered to the namesake: it is dead-lettered.
    assert_eq!(
        kernel.meter("worker"),
        None,
        "the new node was not activated"
    );
    let dead = kernel.dead_letters();
    assert_eq!(dead.len(), 1);
    assert_eq!(
        dead[0].reason,
        "node `worker`, which asked for this, was removed in version 2"
    );
}
