//! Shared pieces for the kernel's behaviour tests.
#![allow(dead_code)]

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use graphreact_kernel::{
    ActivationCtx, Components, Contract, EdgeSpec, EffectRequest, HandlerError, Incoming, Kernel,
    Structure,
};
use graphreact_persistence::{
    DurableEffectAdapter, EffectAdapterRegistry, EffectId, EffectReport, ReplayPolicy, ReportFuture,
};
use serde_json::{json, Value};

pub const PATIENCE: Duration = Duration::from_secs(10);

/// A point in a handler that a test can see being reached and can hold shut.
#[derive(Clone, Default)]
pub struct Gate {
    inner: Arc<(Mutex<GateState>, Condvar)>,
}

#[derive(Default)]
struct GateState {
    entered: usize,
    open: bool,
}

impl Gate {
    /// Called by a handler: note the arrival, then wait until opened.
    pub fn pass(&self) {
        let (lock, signal) = &*self.inner;
        let mut state = lock.lock().unwrap();
        state.entered += 1;
        signal.notify_all();
        while !state.open {
            state = signal.wait(state).unwrap();
        }
    }

    /// Wait until `count` handlers have reached the gate.
    pub fn wait_entered(&self, count: usize) -> bool {
        let (lock, signal) = &*self.inner;
        let deadline = Instant::now() + PATIENCE;
        let mut state = lock.lock().unwrap();
        while state.entered < count {
            let Some(left) = deadline.checked_duration_since(Instant::now()) else {
                return false;
            };
            state = signal.wait_timeout(state, left).unwrap().0;
        }
        true
    }

    pub fn entered(&self) -> usize {
        self.inner.0.lock().unwrap().entered
    }

    pub fn open(&self) {
        let (lock, signal) = &*self.inner;
        lock.lock().unwrap().open = true;
        signal.notify_all();
    }
}

/// An idempotent adapter that records every call it receives.
#[derive(Debug, Default)]
pub struct RecordingAdapter {
    pub calls: Mutex<Vec<(EffectId, String)>>,
    pub delay: Duration,
    in_flight: AtomicUsize,
    pub most_in_flight: AtomicUsize,
}

impl RecordingAdapter {
    pub fn with_delay(delay: Duration) -> Self {
        Self {
            delay,
            ..Self::default()
        }
    }

    pub fn call_count(&self) -> usize {
        self.calls.lock().unwrap().len()
    }
}

impl DurableEffectAdapter for RecordingAdapter {
    fn replay_policy(&self) -> ReplayPolicy {
        ReplayPolicy::Idempotent
    }

    fn execute<'a>(
        &'a self,
        effect_id: &'a EffectId,
        operation: &'a str,
        input: &'a Value,
    ) -> ReportFuture<'a> {
        Box::pin(async move {
            self.calls
                .lock()
                .unwrap()
                .push((effect_id.clone(), operation.to_owned()));
            let now = self.in_flight.fetch_add(1, Ordering::SeqCst) + 1;
            self.most_in_flight.fetch_max(now, Ordering::SeqCst);
            if !self.delay.is_zero() {
                tokio::time::sleep(self.delay).await;
            }
            self.in_flight.fetch_sub(1, Ordering::SeqCst);
            EffectReport::ok(json!({ "built": input }))
        })
    }
}

pub fn registry(adapter: Arc<dyn DurableEffectAdapter>) -> EffectAdapterRegistry {
    let mut registry = EffectAdapterRegistry::default();
    registry.register("tool", adapter);
    registry
}

/// Add one to a counter kept in a node's state.
pub fn bump(ctx: &mut ActivationCtx<'_>, key: &str) -> u64 {
    let next = ctx.state(key).and_then(Value::as_u64).unwrap_or(0) + 1;
    ctx.set_state(key, json!(next));
    next
}

/// Read a counter kept in a node's state.
pub fn counter(kernel: &Kernel, node: &str, key: &str) -> u64 {
    kernel
        .state(node, key)
        .and_then(|value| value.as_u64())
        .unwrap_or(0)
}

/// What the shipper has shipped: one entry per draft, saying who handed it
/// over and whether a reviewer had marked it.
pub fn shipped(kernel: &Kernel) -> Vec<Value> {
    kernel
        .state("shipper", "shipped")
        .and_then(|value| value.as_array().cloned())
        .unwrap_or_default()
}

pub fn builder_contract() -> Contract {
    Contract::new()
        .accepts_external(["brief"])
        .accepts(["built", "build_failed"])
        .emits(["draft"])
}

pub fn reviewer_contract() -> Contract {
    Contract::new().requires(["draft"]).emits(["draft"])
}

pub fn shipper_contract() -> Contract {
    Contract::new().requires(["draft"])
}

pub fn ticker_contract() -> Contract {
    Contract::new().accepts_external(["tick"])
}

/// The shop used by the door and acceptance tests.
///
/// - Builder: a brief asks the `tool` adapter to compile; the result is
///   handled as a second activation, which passes `builder_gate` and then
///   emits a draft.
/// - Reviewer: passes `reviewer_gate`, marks the draft and passes it on.
/// - Shipper: records each draft it receives.
/// - Ticker: counts ticks. It has no edges; it stands for every other node.
pub fn shop(builder_gate: Gate, reviewer_gate: Gate) -> Components {
    Components::new()
        .with(
            "Builder",
            builder_contract(),
            move |ctx: &mut ActivationCtx<'_>, message: &Incoming| -> Result<(), HandlerError> {
                match message.message_type.as_str() {
                    "brief" => {
                        bump(ctx, "briefs");
                        ctx.effect(EffectRequest {
                            key: "compile".into(),
                            adapter: "tool".into(),
                            operation: message.payload["operation"]
                                .as_str()
                                .unwrap_or("compile")
                                .to_owned(),
                            input: message.payload.clone(),
                            result_type: "built".into(),
                            error_type: "build_failed".into(),
                        })?;
                    }
                    "built" => {
                        builder_gate.pass();
                        bump(ctx, "drafts");
                        ctx.emit("draft", message.payload.clone())?;
                    }
                    other => return Err(format!("builder cannot handle `{other}`").into()),
                }
                Ok(())
            },
        )
        .with(
            "Reviewer",
            reviewer_contract(),
            move |ctx: &mut ActivationCtx<'_>, message: &Incoming| -> Result<(), HandlerError> {
                reviewer_gate.pass();
                bump(ctx, "reviewed");
                let mut payload = message.payload.clone();
                payload["reviewed"] = json!(true);
                ctx.emit("draft", payload)?;
                Ok(())
            },
        )
        .with(
            "Shipper",
            shipper_contract(),
            |ctx: &mut ActivationCtx<'_>, message: &Incoming| -> Result<(), HandlerError> {
                let mut list = ctx
                    .state("shipped")
                    .and_then(|value| value.as_array().cloned())
                    .unwrap_or_default();
                list.push(json!({
                    "from": message.from,
                    "reviewed": message.payload["reviewed"].as_bool().unwrap_or(false),
                }));
                ctx.set_state("shipped", Value::Array(list));
                Ok(())
            },
        )
        .with(
            "Ticker",
            ticker_contract(),
            |ctx: &mut ActivationCtx<'_>, _: &Incoming| -> Result<(), HandlerError> {
                bump(ctx, "ticks");
                Ok(())
            },
        )
}

/// builder -> shipper, with a ticker on the side.
pub fn shop_floor(components: &Components) -> Structure {
    Structure::new()
        .with_node(components.node("builder", "Builder").unwrap())
        .with_node(components.node("shipper", "Shipper").unwrap())
        .with_node(components.node("ticker", "Ticker").unwrap())
        .with_edge(EdgeSpec::new("builder", "shipper", "handoff").carrying(["draft"]))
}

/// The change under test: put a reviewer between builder and shipper.
pub fn insert_reviewer(components: &Components) -> graphreact_kernel::Changeset {
    graphreact_kernel::Changeset::new()
        .add_node(components.node("reviewer", "Reviewer").unwrap())
        .remove_edge(EdgeSpec::new("builder", "shipper", "handoff"))
        .add_edge(EdgeSpec::new("builder", "reviewer", "review").carrying(["draft"]))
        .add_edge(EdgeSpec::new("reviewer", "shipper", "handoff").carrying(["draft"]))
}

/// Poll for something the kernel's own condition variable does not cover.
pub fn eventually(mut condition: impl FnMut() -> bool) -> bool {
    let deadline = Instant::now() + PATIENCE;
    while Instant::now() < deadline {
        if condition() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    condition()
}
