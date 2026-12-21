//! Shared pieces for the kernel's behaviour tests.
#![allow(dead_code)]

pub mod sample;
pub mod tellers;

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use graphreact_kernel::{
    ActivationCtx, Components, Contract, EdgeSpec, EffectRequest, EffectTerms, HandlerError,
    IfFull, Incoming, Kernel, Structure,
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

/// An idempotent adapter that waits at a gate before it answers, and
/// counts the calls it receives.
#[derive(Default)]
pub struct GatedAdapter {
    pub gate: Gate,
    pub calls: AtomicUsize,
}

impl GatedAdapter {
    pub fn call_count(&self) -> usize {
        self.calls.load(Ordering::SeqCst)
    }
}

impl std::fmt::Debug for GatedAdapter {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("GatedAdapter")
    }
}

impl DurableEffectAdapter for GatedAdapter {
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
            tokio::task::block_in_place(|| self.gate.pass());
            EffectReport::ok(json!({ "built": input }))
        })
    }
}

/// Every directory and every file under `root`, with each file's bytes:
/// enough to tell whether anything at all was changed.
pub fn everything_in(
    root: &std::path::Path,
) -> std::collections::BTreeMap<std::path::PathBuf, Option<Vec<u8>>> {
    fn walk(
        dir: &std::path::Path,
        found: &mut std::collections::BTreeMap<std::path::PathBuf, Option<Vec<u8>>>,
    ) {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                found.insert(path.clone(), None);
                walk(&path, found);
            } else {
                let bytes = std::fs::read(&path).unwrap();
                found.insert(path, Some(bytes));
            }
        }
    }
    let mut found = std::collections::BTreeMap::new();
    walk(root, &mut found);
    found
}

/// The last segment of a store's log: the file a writer appends to.
pub fn last_segment(root: &std::path::Path) -> std::path::PathBuf {
    let mut segments: Vec<std::path::PathBuf> = std::fs::read_dir(root.join("segments"))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "grxlog"))
        .collect();
    segments.sort();
    segments.pop().expect("the store has a segment")
}

/// Opens its gates when dropped. Declare one after a kernel whose
/// handlers wait at those gates: if the test fails part-way, the gates
/// open before the kernel is dropped, and its workers can stop.
pub struct OpenOnDrop(pub Vec<Gate>);

impl Drop for OpenOnDrop {
    fn drop(&mut self) {
        for gate in &self.0 {
            gate.open();
        }
    }
}

/// Copy a directory and everything in it.
pub fn copy_dir(from: &std::path::Path, to: &std::path::Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap() {
        let path = entry.unwrap().path();
        let target = to.join(path.file_name().unwrap());
        if path.is_dir() {
            copy_dir(&path, &target);
        } else {
            std::fs::copy(&path, &target).unwrap();
        }
    }
}

// ---------------------------------------------------------------------
// The studio: a writer, a publisher and a critic, with an editor that a
// change can put between the first two. Used to judge and compare runs.
// ---------------------------------------------------------------------

/// What an editor's review gives a draft, review after review. The fake
/// model goes through this list in order and starts again at the end.
pub const REVIEW_QUALITIES: [f64; 5] = [0.7, 0.8, 0.9, 0.8, 0.7];
/// What the fake model gives a first draft.
pub const DRAFT_QUALITY: f64 = 0.5;
pub const WRITE_TOKENS: u64 = 100;
pub const REVIEW_TOKENS: u64 = 40;

/// A language model that is not one, with known behaviour: `write` always
/// gives a draft of the same quality, and `review` gives the next quality
/// from a fixed list. Each costs a fixed number of tokens. It only
/// computes, so it says it is safe on a branch.
#[derive(Debug, Default)]
pub struct FakeModel {
    pub writes: AtomicUsize,
    pub reviews: AtomicUsize,
}

impl DurableEffectAdapter for FakeModel {
    fn replay_policy(&self) -> ReplayPolicy {
        ReplayPolicy::Idempotent
    }

    fn safe_on_branch(&self) -> bool {
        true
    }

    fn execute<'a>(
        &'a self,
        _effect_id: &'a EffectId,
        operation: &'a str,
        input: &'a Value,
    ) -> ReportFuture<'a> {
        Box::pin(async move {
            match operation {
                "write" => {
                    self.writes.fetch_add(1, Ordering::SeqCst);
                    EffectReport::ok(json!({
                        "text": format!("a draft about {}", input["topic"]),
                        "quality": DRAFT_QUALITY,
                    }))
                    .with_counter("tokens", WRITE_TOKENS)
                }
                "review" => {
                    let review = self.reviews.fetch_add(1, Ordering::SeqCst);
                    EffectReport::ok(json!({
                        "text": input["text"],
                        "quality": REVIEW_QUALITIES[review % REVIEW_QUALITIES.len()],
                    }))
                    .with_counter("tokens", REVIEW_TOKENS)
                }
                other => EffectReport::err(graphreact_persistence::EffectAdapterError::Operation {
                    operation: other.to_owned(),
                    message: "the fake model does not do that".into(),
                }),
            }
        })
    }
}

pub fn models(model: Arc<dyn DurableEffectAdapter>) -> EffectAdapterRegistry {
    let mut registry = EffectAdapterRegistry::default();
    registry.register("model", model);
    registry
}

fn ask_the_model(
    ctx: &mut ActivationCtx<'_>,
    operation: &str,
    input: Value,
    result_type: &str,
) -> Result<(), HandlerError> {
    ctx.effect(EffectRequest {
        key: operation.to_owned(),
        adapter: "model".into(),
        operation: operation.to_owned(),
        input,
        result_type: result_type.to_owned(),
        error_type: "model_failed".into(),
    })?;
    Ok(())
}

/// - Writer: a brief asks the model to write; the draft that comes back
///   is sent on.
/// - Editor: a draft asks the model to review it; the reviewed draft is
///   sent on with the quality the review gave it.
/// - Publisher: keeps the quality of each draft it publishes, and says so.
/// - Critic: a judge. It scores the run by the quality of what was
///   published, and whether that was good enough.
pub fn studio() -> Components {
    use graphreact_kernel::Component;
    use graphreact_persistence::{Measure, ScoreSubject};
    Components::new()
        .with(
            "Writer",
            Contract::new()
                .accepts_external(["brief"])
                .accepts(["written", "model_failed"])
                .emits(["draft"]),
            |ctx: &mut ActivationCtx<'_>, message: &Incoming| -> Result<(), HandlerError> {
                match message.message_type.as_str() {
                    "brief" => ask_the_model(
                        ctx,
                        "write",
                        json!({ "topic": message.payload["topic"] }),
                        "written",
                    ),
                    "written" => {
                        ctx.emit("draft", message.payload.clone())?;
                        Ok(())
                    }
                    other => Err(format!("writer cannot handle `{other}`").into()),
                }
            },
        )
        .with(
            "Editor",
            Contract::new()
                .requires(["draft"])
                .accepts(["reviewed", "model_failed"])
                .emits(["draft"]),
            |ctx: &mut ActivationCtx<'_>, message: &Incoming| -> Result<(), HandlerError> {
                match message.message_type.as_str() {
                    "draft" => ask_the_model(
                        ctx,
                        "review",
                        json!({ "text": message.payload["text"] }),
                        "reviewed",
                    ),
                    "reviewed" => {
                        bump(ctx, "reviewed");
                        ctx.emit("draft", message.payload.clone())?;
                        Ok(())
                    }
                    other => Err(format!("editor cannot handle `{other}`").into()),
                }
            },
        )
        .with(
            "Publisher",
            Contract::new().requires(["draft"]).emits(["published"]),
            |ctx: &mut ActivationCtx<'_>, message: &Incoming| -> Result<(), HandlerError> {
                let mut published = ctx
                    .state("published")
                    .and_then(|value| value.as_array().cloned())
                    .unwrap_or_default();
                published.push(message.payload["quality"].clone());
                ctx.set_state("published", Value::Array(published));
                ctx.emit(
                    "published",
                    json!({ "quality": message.payload["quality"] }),
                )?;
                Ok(())
            },
        )
        .register(
            "Critic",
            Component::new(
                Contract::new().accepts(["published"]),
                |ctx: &mut ActivationCtx<'_>, message: &Incoming| -> Result<(), HandlerError> {
                    let quality = message.payload["quality"].as_f64().unwrap_or(0.0);
                    ctx.score(
                        ScoreSubject::Run(message.run_id.clone()),
                        [
                            ("quality", Measure::Number(quality)),
                            ("good", Measure::YesNo(quality >= 0.7)),
                        ],
                    )?;
                    Ok(())
                },
            )
            .judge(),
        )
}

/// writer -> publisher -> critic.
pub fn studio_floor(components: &Components) -> Structure {
    Structure::new()
        .with_node(components.node("writer", "Writer").unwrap())
        .with_node(components.node("publisher", "Publisher").unwrap())
        .with_node(components.node("critic", "Critic").unwrap())
        .with_edge(EdgeSpec::new("writer", "publisher", "handoff").carrying(["draft"]))
        .with_edge(EdgeSpec::new("publisher", "critic", "verdict").carrying(["published"]))
}

/// The change under test: put an editor between writer and publisher.
pub fn add_editor(components: &Components) -> graphreact_kernel::Changeset {
    graphreact_kernel::Changeset::new()
        .add_node(components.node("editor", "Editor").unwrap())
        .remove_edge(EdgeSpec::new("writer", "publisher", "handoff"))
        .add_edge(EdgeSpec::new("writer", "editor", "review").carrying(["draft"]))
        .add_edge(EdgeSpec::new("editor", "publisher", "handoff").carrying(["draft"]))
}

/// What the publisher has published, by quality.
pub fn published(kernel: &Kernel) -> Vec<f64> {
    kernel
        .state("publisher", "published")
        .and_then(|value| value.as_array().cloned())
        .unwrap_or_default()
        .iter()
        .filter_map(Value::as_f64)
        .collect()
}

/// A second change: put a proofreader, which is another editor, between
/// the editor and the publisher. It fits only once there is an editor.
pub fn add_proofreader(components: &Components) -> graphreact_kernel::Changeset {
    let mut proofreader = components.node("editor", "Editor").unwrap();
    proofreader.id = "proofreader".into();
    graphreact_kernel::Changeset::new()
        .add_node(proofreader)
        .remove_edge(EdgeSpec::new("editor", "publisher", "handoff"))
        .add_edge(EdgeSpec::new("editor", "proofreader", "proof").carrying(["draft"]))
        .add_edge(EdgeSpec::new("proofreader", "publisher", "handoff").carrying(["draft"]))
}

// ---------------------------------------------------------------------
// The bench: a builder that turns each brief into a draft, and a reviewer
// that asks about each draft at a desk the test sits behind. Used to
// stage seats, queues and sends that wait.
// ---------------------------------------------------------------------

#[derive(Default)]
struct DeskState {
    asked: Vec<String>,
    answered: std::collections::BTreeSet<String>,
    everyone: bool,
    cancelled: usize,
}

/// An adapter whose calls a test answers one at a time, by name. A call
/// gives its name in its input and waits until the test answers it.
#[derive(Clone, Default)]
pub struct Desk {
    inner: Arc<(Mutex<DeskState>, Condvar)>,
}

impl Desk {
    /// Let the call with this name return.
    pub fn answer(&self, name: &str) {
        let (lock, signal) = &*self.inner;
        lock.lock().unwrap().answered.insert(name.to_owned());
        signal.notify_all();
    }

    /// Let every call return, now and from here on.
    pub fn answer_everyone(&self) {
        let (lock, signal) = &*self.inner;
        lock.lock().unwrap().everyone = true;
        signal.notify_all();
    }

    /// How many calls the kernel has asked the desk to cancel. The desk
    /// takes note and goes on with the call all the same.
    pub fn cancelled(&self) -> usize {
        self.inner.0.lock().unwrap().cancelled
    }

    /// The names of the calls that have arrived, in the order they did.
    pub fn asked(&self) -> Vec<String> {
        self.inner.0.lock().unwrap().asked.clone()
    }

    /// Wait until a call with this name has arrived.
    pub fn wait_asked(&self, name: &str) -> bool {
        let (lock, signal) = &*self.inner;
        let deadline = Instant::now() + PATIENCE;
        let mut state = lock.lock().unwrap();
        while !state.asked.iter().any(|asked| asked == name) {
            let now = Instant::now();
            if now >= deadline {
                return false;
            }
            state = signal.wait_timeout(state, deadline - now).unwrap().0;
        }
        true
    }

    pub fn sit(&self, name: &str) {
        let (lock, signal) = &*self.inner;
        let mut state = lock.lock().unwrap();
        state.asked.push(name.to_owned());
        signal.notify_all();
        while !state.everyone && !state.answered.contains(name) {
            state = signal.wait(state).unwrap();
        }
    }
}

impl std::fmt::Debug for Desk {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Desk")
    }
}

impl DurableEffectAdapter for Desk {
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
            let name = input["name"].as_str().unwrap_or_default().to_owned();
            tokio::task::block_in_place(|| self.sit(&name));
            EffectReport::ok(json!({ "name": name })).with_counter("tokens", REVIEW_TOKENS)
        })
    }

    fn cancel<'a>(
        &'a self,
        _effect_id: &'a EffectId,
    ) -> graphreact_persistence::AdapterFuture<'a, ()> {
        Box::pin(async move {
            self.inner.0.lock().unwrap().cancelled += 1;
            Ok(())
        })
    }
}

/// Answers every call at its desk when dropped. Declare one after a
/// kernel whose calls wait there: if the test fails part-way, the calls
/// return before the kernel is dropped, and it can stop.
pub struct AnswerOnDrop(pub Desk);

impl Drop for AnswerOnDrop {
    fn drop(&mut self) {
        self.0.answer_everyone();
    }
}

/// Add a name to the list a node keeps under `key`.
pub fn note(ctx: &mut ActivationCtx<'_>, key: &str, value: Value) {
    let mut list = ctx
        .state(key)
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    list.push(value);
    ctx.set_state(key, Value::Array(list));
}

/// The list a node keeps under `key`.
pub fn noted(kernel: &Kernel, node: &str, key: &str) -> Vec<Value> {
    kernel
        .state(node, key)
        .and_then(|value| value.as_array().cloned())
        .unwrap_or_default()
}

/// The bench's components. The builder sends a draft for each brief and
/// notes each send it is told was not delivered. The reviewer asks the
/// desk about each draft and notes each answer.
pub fn bench() -> Components {
    Components::new()
        .with(
            "Builder",
            Contract::new()
                .accepts_external(["brief"])
                .accepts([graphreact_persistence::SEND_UNDELIVERED])
                .emits(["draft"]),
            |ctx: &mut ActivationCtx<'_>, message: &Incoming| -> Result<(), HandlerError> {
                if message.message_type == "brief" {
                    // A brief may say what its draft does if the
                    // reviewer is full: be refused at once, or wait so
                    // many milliseconds. Otherwise it waits as long as
                    // the kernel allows.
                    let if_full = match (
                        message.payload["if_full"].as_str(),
                        message.payload["wait_ms"].as_u64(),
                    ) {
                        (Some("refuse"), _) => IfFull::Refuse,
                        (_, Some(ms)) => IfFull::WaitFor(Duration::from_millis(ms)),
                        _ => IfFull::Wait,
                    };
                    ctx.emit_with("draft", message.payload.clone(), if_full)?;
                    note(ctx, "sent", message.payload["name"].clone());
                } else {
                    note(ctx, "undelivered", message.payload.clone());
                }
                Ok(())
            },
        )
        .with(
            "Reviewer",
            Contract::new()
                .accepts(["draft", "reviewed", "review.failed"])
                .accepts_external(["draft"]),
            |ctx: &mut ActivationCtx<'_>, message: &Incoming| -> Result<(), HandlerError> {
                match message.message_type.as_str() {
                    "draft" => {
                        let request = EffectRequest {
                            key: "review".into(),
                            adapter: "desk".into(),
                            operation: "review".into(),
                            input: json!({ "name": message.payload["name"] }),
                            result_type: "reviewed".into(),
                            error_type: "review.failed".into(),
                        };
                        // A draft may say how long its review may take.
                        match message.payload["deadline_ms"].as_u64() {
                            Some(ms) => ctx.effect_within(request, Duration::from_millis(ms))?,
                            None => ctx.effect(request)?,
                        };
                    }
                    "reviewed" => note(ctx, "reviewed", message.payload["name"].clone()),
                    _ => note(ctx, "failed", message.payload.clone()),
                }
                Ok(())
            },
        )
}

/// builder -> reviewer, with the seats and queue limit each is given.
pub fn bench_floor(
    components: &Components,
    builder: (u32, u32),
    reviewer: (u32, u32),
) -> Structure {
    let sized = |id: &str, component: &str, (seats, queue): (u32, u32)| {
        components
            .node(id, component)
            .unwrap()
            .with_capacity(seats)
            .with_queue_limit(queue)
    };
    Structure::new()
        .with_node(sized("builder", "Builder", builder))
        .with_node(sized("reviewer", "Reviewer", reviewer))
        .with_edge(EdgeSpec::new("builder", "reviewer", "review").carrying(["draft"]))
}

/// The adapters the bench needs: the desk.
pub fn desk_registry(desk: &Desk) -> EffectAdapterRegistry {
    let mut registry = EffectAdapterRegistry::default();
    registry.register("desk", Arc::new(desk.clone()));
    registry
}

/// The ids of a node's queued work, as the names in their payloads.
pub fn names(
    messages: impl IntoIterator<Item = graphreact_persistence::DurableMessage>,
) -> Vec<String> {
    messages
        .into_iter()
        .map(|message| {
            message.payload["name"]
                .as_str()
                .unwrap_or_default()
                .to_owned()
        })
        .collect()
}

// ---------------------------------------------------------------------
// The office: the bench, with a lead that funds the reviewer and asks to
// be told when its queue stays full, and a router that sends a draft on
// to a second reviewer when the first refuses it.
// ---------------------------------------------------------------------

/// A second reviewer, funded by the lead, and an edge to it from the
/// router.
pub fn second_reviewer(components: &Components) -> graphreact_kernel::Changeset {
    graphreact_kernel::Changeset::new()
        .add_node(
            components
                .node("reviewer-2", "Reviewer")
                .unwrap()
                .funded_by("lead")
                .with_queue_limit(1),
        )
        .add_edge(EdgeSpec::new("router", "reviewer-2", "review").carrying(["draft"]))
}

pub fn office() -> Components {
    let with_lead = bench().with(
        "Lead",
        Contract::new()
            .accepts_external(["watch", "stop", "busy"])
            .accepts(["queue.full", "grown", "not.grown", "answered", "unanswered"]),
        |ctx: &mut ActivationCtx<'_>, message: &Incoming| -> Result<(), HandlerError> {
            match message.message_type.as_str() {
                // Ask to be told when a queue has stayed full so long.
                "watch" => {
                    let queue = message.payload["queue"].as_str().unwrap_or("reviewer");
                    let after =
                        Duration::from_millis(message.payload["after_ms"].as_u64().unwrap_or(0));
                    let notice_type = message.payload["as"].as_str().unwrap_or("queue.full");
                    if let Err(refused) = ctx.tell_me_when_full(queue, after, notice_type) {
                        note(ctx, "refused", json!(refused.to_string()));
                    }
                    if message.payload["grow"] == true {
                        ctx.set_state("grow", json!(true));
                    }
                    if message.payload["fail"] == true {
                        ctx.set_state("fail", json!(true));
                    }
                }
                "stop" => ctx.stop_telling_me("reviewer"),
                // Keeps the lead's one seat taken until the desk answers.
                "busy" => {
                    ctx.effect(EffectRequest {
                        key: "busy".into(),
                        adapter: "desk".into(),
                        operation: "busy".into(),
                        input: json!({ "name": message.payload["name"] }),
                        result_type: "answered".into(),
                        error_type: "unanswered".into(),
                    })?;
                }
                "queue.full" => {
                    // A lead that was told to fails on every notice.
                    if ctx.state("fail") == Some(&json!(true)) {
                        return Err(String::from("the lead will not hear of it").into());
                    }
                    note(ctx, "notices", message.payload.clone());
                    // Told its reviewer is full, a lead that was asked
                    // to grow pays for a second one.
                    if ctx.state("grow") == Some(&json!(true)) {
                        let lead_components = office();
                        ctx.request_change(graphreact_kernel::ChangeAsk {
                            changeset: second_reviewer(&lead_components),
                            reason: "the reviewer has stayed full".into(),
                            committed_type: "grown".into(),
                            refused_type: "not.grown".into(),
                        })?;
                        ctx.set_state("grow", json!(false));
                    }
                }
                other => note(ctx, "outcomes", json!(other)),
            }
            Ok(())
        },
    );
    with_lead.with(
        "Router",
        Contract::new()
            .accepts_external(["brief"])
            .accepts([graphreact_persistence::SEND_UNDELIVERED])
            .emits(["draft"])
            // Anyone may be given an edge that takes drafts from it.
            .consent_to_emit("draft", graphreact_kernel::Consent::accept_any()),
        |ctx: &mut ActivationCtx<'_>, message: &Incoming| -> Result<(), HandlerError> {
            if message.message_type == "brief" {
                // Offer the draft to the first reviewer, and do not wait
                // if it is full.
                ctx.emit_to_with("reviewer", "draft", message.payload.clone(), IfFull::Refuse)?;
            } else {
                // It was refused, or given up. Send it to the second
                // reviewer if there is one. Otherwise wait a short while
                // for the first, and then look again.
                let draft = message.payload["payload"].clone();
                if ctx.emit_to("reviewer-2", "draft", draft.clone()).is_ok() {
                    note(ctx, "overflowed", draft["name"].clone());
                } else {
                    let a_while = IfFull::WaitFor(Duration::from_millis(150));
                    ctx.emit_to_with("reviewer", "draft", draft, a_while)?;
                }
            }
            Ok(())
        },
    )
}

/// lead funds reviewer; builder -> reviewer; router -> reviewer. The
/// lead has the budget, seats and queue limit given.
pub fn office_floor(
    components: &Components,
    lead: (u64, u32, u32),
    reviewer: (u32, u32),
) -> Structure {
    Structure::new()
        .with_node(
            components
                .node("lead", "Lead")
                .unwrap()
                .with_budget(lead.0)
                .with_capacity(lead.1)
                .with_queue_limit(lead.2),
        )
        .with_node(components.node("builder", "Builder").unwrap())
        .with_node(components.node("router", "Router").unwrap())
        .with_node(
            components
                .node("reviewer", "Reviewer")
                .unwrap()
                .funded_by("lead")
                .with_capacity(reviewer.0)
                .with_queue_limit(reviewer.1),
        )
        .with_edge(EdgeSpec::new("builder", "reviewer", "review").carrying(["draft"]))
        .with_edge(EdgeSpec::new("router", "reviewer", "review").carrying(["draft"]))
}

// ---------------------------------------------------------------------
// Calls that fail: adapters with known behaviour, and a node that makes
// the calls it is told to. Used to stage retries.
// ---------------------------------------------------------------------

/// An adapter that keeps hold of the thread it is called on until its
/// gate opens, where a well-behaved one would step aside. The kernel
/// settles effects on two threads. Two calls to this take both, and
/// nothing else is dispatched until they return.
pub struct Rude {
    pub gate: Gate,
}

impl std::fmt::Debug for Rude {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Rude")
    }
}

impl DurableEffectAdapter for Rude {
    fn replay_policy(&self) -> ReplayPolicy {
        ReplayPolicy::Idempotent
    }

    fn execute<'a>(
        &'a self,
        _effect_id: &'a EffectId,
        _operation: &'a str,
        _input: &'a Value,
    ) -> ReportFuture<'a> {
        Box::pin(async move {
            // Come back on one of the runtime's own threads, and keep it.
            tokio::task::yield_now().await;
            self.gate.pass();
            EffectReport::ok(json!({}))
        })
    }
}

pub const FLAKY_TOKENS: u64 = 7;

/// An adapter that fails the first calls it gets under a name, as many
/// as the call's input says, and then succeeds. Every call counts seven
/// tokens, whether it fails or not. A call's input may say from which
/// call on a failure is final: `final_from`.
pub struct Flaky {
    policy: ReplayPolicy,
    calls: Mutex<std::collections::BTreeMap<String, usize>>,
    /// Where a call whose input says to wait does so before it answers.
    pub gate: Gate,
}

impl std::fmt::Debug for Flaky {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Flaky")
    }
}

impl Default for Flaky {
    fn default() -> Self {
        Self {
            policy: ReplayPolicy::Idempotent,
            calls: Mutex::default(),
            gate: Gate::default(),
        }
    }
}

impl Flaky {
    /// One whose calls are not safe to repeat.
    pub fn not_safe_to_repeat() -> Self {
        Self {
            policy: ReplayPolicy::NonReplayable,
            ..Self::default()
        }
    }

    /// How many calls it has had under a name.
    pub fn calls(&self, name: &str) -> usize {
        self.calls.lock().unwrap().get(name).copied().unwrap_or(0)
    }

    pub fn total_calls(&self) -> usize {
        self.calls.lock().unwrap().values().sum()
    }
}

impl DurableEffectAdapter for Flaky {
    fn replay_policy(&self) -> ReplayPolicy {
        self.policy
    }

    fn execute<'a>(
        &'a self,
        _effect_id: &'a EffectId,
        operation: &'a str,
        input: &'a Value,
    ) -> ReportFuture<'a> {
        Box::pin(async move {
            let name = input["name"].as_str().unwrap_or_default().to_owned();
            let call = {
                let mut calls = self.calls.lock().unwrap();
                let count = calls.entry(name.clone()).or_default();
                *count += 1;
                *count
            };
            if input["wait"] == true {
                tokio::task::block_in_place(|| self.gate.pass());
            }
            let report = if call as u64 <= input["fail"].as_u64().unwrap_or(0) {
                let error = graphreact_persistence::EffectAdapterError::Operation {
                    operation: operation.to_owned(),
                    message: format!("call {call} of `{name}` failed"),
                };
                match input["final_from"].as_u64() {
                    Some(from) if call as u64 >= from => EffectReport::err_final(error),
                    _ => EffectReport::err(error),
                }
            } else {
                EffectReport::ok(json!({ "name": name, "call": call }))
            };
            report.with_counter("tokens", FLAKY_TOKENS)
        })
    }
}

/// A desk whose calls under one name are told apart: the first is asked
/// as `name#1`, the second as `name#2`, and so on. A test can then
/// answer one attempt at an effect and not another.
#[derive(Debug, Default)]
pub struct Numbered {
    pub desk: Desk,
    calls: Mutex<std::collections::BTreeMap<String, usize>>,
}

impl DurableEffectAdapter for Numbered {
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
            let name = input["name"].as_str().unwrap_or_default().to_owned();
            let call = {
                let mut calls = self.calls.lock().unwrap();
                let count = calls.entry(name.clone()).or_default();
                *count += 1;
                *count
            };
            let numbered = format!("{name}#{call}");
            tokio::task::block_in_place(|| self.desk.sit(&numbered));
            EffectReport::ok(json!({ "name": numbered })).with_counter("tokens", REVIEW_TOKENS)
        })
    }
}

/// A node that makes the call it is told to: under which adapter, how
/// many times it may be tried, how long between tries, and how long each
/// try may take. It notes each answer it is given and each failure.
pub fn callers() -> Components {
    with_caller(Components::new())
}

/// These components, and a caller: see [`callers`].
pub fn with_caller(components: Components) -> Components {
    components.with("Caller", caller_contract(), caller(0))
}

/// These components, and a keen caller: one that asks for two more
/// attempts at every call than its message says. It stands for a change
/// under test that asks for more attempts than a recording made.
pub fn with_keen_caller(components: Components) -> Components {
    components.with("Keen", caller_contract(), caller(2))
}

fn caller_contract() -> Contract {
    Contract::new()
        .accepts_external(["call"])
        .accepts(["done", "failed"])
}

/// What a caller does. `more` is how many attempts it asks for beyond
/// those its message names.
fn caller(
    more: u32,
) -> impl Fn(&mut ActivationCtx<'_>, &Incoming) -> Result<(), HandlerError> + Send + Sync + 'static
{
    move |ctx: &mut ActivationCtx<'_>, message: &Incoming| -> Result<(), HandlerError> {
        match message.message_type.as_str() {
            "call" => {
                let said = &message.payload;
                let mut terms = EffectTerms::default();
                if let Some(ms) = said["deadline_ms"].as_u64() {
                    terms = terms.within(Duration::from_millis(ms));
                }
                if let Some(attempts) = said["attempts"].as_u64() {
                    let wait = Duration::from_millis(said["wait_ms"].as_u64().unwrap_or(0));
                    let attempts = u32::try_from(attempts).unwrap_or(u32::MAX);
                    terms = terms.retrying(attempts.saturating_add(more), wait);
                }
                let mut input = json!({
                    "name": said["name"],
                    "fail": said["fail"],
                    "wait": said["wait"],
                });
                // Passed on only where it is said, so that a call with
                // no word of it is the call it always was.
                if let Some(from) = said.get("final_from") {
                    input["final_from"] = from.clone();
                }
                ctx.effect_with(
                    EffectRequest {
                        key: "call".into(),
                        adapter: said["adapter"].as_str().unwrap_or("flaky").to_owned(),
                        operation: "call".into(),
                        input,
                        result_type: "done".into(),
                        error_type: "failed".into(),
                    },
                    terms,
                )?;
            }
            "done" => note(ctx, "done", message.payload.clone()),
            _ => note(ctx, "failed", message.payload.clone()),
        }
        Ok(())
    }
}

// ---------------------------------------------------------------------
// The crew: a worker that can fail, a lead that funds it, a feeder that
// sends it jobs, and a stranger. Used to stage suspension and what the
// host can do to a node and a run.
// ---------------------------------------------------------------------

/// A worker that does the jobs it is given, and fails on a bad one. A
/// mender does every job. A lead funds the worker and is told when it is
/// suspended; what it does then is its policy: nothing, `resume` it,
/// `replace` it, or `resume:` and the name of some other node to resume
/// instead. A feeder sends jobs on to
/// the worker. A stranger funds nothing and takes no word of suspension.
pub fn crew() -> Components {
    let open = Gate::default();
    open.open();
    crew_with(&open)
}

/// The crew, with a gate at which the worker waits before a job that
/// says to.
pub fn crew_with(gate: &Gate) -> Components {
    let worker = |fails: bool| {
        let gate = gate.clone();
        move |ctx: &mut ActivationCtx<'_>, message: &Incoming| -> Result<(), HandlerError> {
            if message.message_type != "job" {
                // An answer, a failure to answer, or a timer.
                note(ctx, &message.message_type, message.payload.clone());
                return Ok(());
            }
            let said = &message.payload;
            if said["wait"] == true {
                gate.pass();
            }
            if fails && said["bad"] == true {
                return Err(String::from("this job cannot be done").into());
            }
            // A job may have the worker set a timer, and ask the desk.
            if let Some(ms) = said["nap_ms"].as_u64() {
                ctx.timer_after("nap", Duration::from_millis(ms), "woke")?;
            }
            if said["ask"] == true {
                ctx.effect(EffectRequest {
                    key: "ask".into(),
                    adapter: "desk".into(),
                    operation: "ask".into(),
                    input: json!({ "name": said["name"] }),
                    result_type: "answered".into(),
                    error_type: "unanswered".into(),
                })?;
            }
            note(ctx, "done", said["name"].clone());
            Ok(())
        }
    };
    let asks = |ctx: &mut ActivationCtx<'_>, message: &Incoming| -> Result<bool, HandlerError> {
        match message.message_type.as_str() {
            "resume" => {
                let node = message.payload["node"].as_str().unwrap_or_default();
                ctx.resume_node(node);
                if message.payload["twice"] == true {
                    ctx.resume_node(node);
                }
                Ok(true)
            }
            // Keeps a seat taken until the desk answers.
            "busy" => {
                ctx.effect(EffectRequest {
                    key: "busy".into(),
                    adapter: "desk".into(),
                    operation: "busy".into(),
                    input: json!({ "name": message.payload["name"] }),
                    result_type: "answered".into(),
                    error_type: "unanswered".into(),
                })?;
                Ok(true)
            }
            "answered" | "unanswered" => Ok(true),
            _ => Ok(false),
        }
    };
    Components::new()
        .with(
            "Worker",
            Contract::new().accepts_external(["job"]).accepts([
                "job",
                "answered",
                "unanswered",
                "woke",
            ]),
            worker(true),
        )
        .with(
            "Mender",
            Contract::new().accepts_external(["job"]).accepts([
                "job",
                "answered",
                "unanswered",
                "woke",
            ]),
            worker(false),
        )
        .with(
            "Lead",
            Contract::new()
                .accepts_external(["policy", "resume", "busy"])
                .accepts([
                    graphreact_persistence::NODE_SUSPENDED,
                    "replaced",
                    "not.replaced",
                    "answered",
                    "unanswered",
                ]),
            move |ctx: &mut ActivationCtx<'_>, message: &Incoming| -> Result<(), HandlerError> {
                if asks(ctx, message)? {
                    return Ok(());
                }
                match message.message_type.as_str() {
                    "policy" => ctx.set_state("policy", message.payload["on_suspension"].clone()),
                    graphreact_persistence::NODE_SUSPENDED => {
                        note(ctx, "told", message.payload.clone());
                        let node = message.payload["node"].as_str().unwrap_or_default();
                        let policy = ctx
                            .state("policy")
                            .and_then(Value::as_str)
                            .unwrap_or("")
                            .to_owned();
                        match policy.as_str() {
                            "resume" => ctx.resume_node(node),
                            // Told of one node, resume another: the one
                            // the policy names.
                            other if other.starts_with("resume:") => {
                                ctx.resume_node(other.trim_start_matches("resume:"));
                            }
                            "replace" => {
                                ctx.request_change(graphreact_kernel::ChangeAsk {
                                    changeset: crew_replacement(),
                                    reason: format!("`{node}` is suspended"),
                                    committed_type: "replaced".into(),
                                    refused_type: "not.replaced".into(),
                                })?;
                            }
                            _ => {}
                        }
                    }
                    other => note(ctx, "outcomes", json!(other)),
                }
                Ok(())
            },
        )
        .with(
            "Stranger",
            Contract::new()
                .accepts_external(["resume", "busy"])
                .accepts(["answered", "unanswered"]),
            move |ctx: &mut ActivationCtx<'_>, message: &Incoming| -> Result<(), HandlerError> {
                asks(ctx, message)?;
                Ok(())
            },
        )
        .with(
            "Feeder",
            Contract::new()
                .accepts_external(["feed"])
                .accepts([graphreact_persistence::SEND_UNDELIVERED])
                .emits(["job"])
                // Anyone may be given an edge that takes jobs from it.
                .consent_to_emit("job", graphreact_kernel::Consent::accept_any()),
            |ctx: &mut ActivationCtx<'_>, message: &Incoming| -> Result<(), HandlerError> {
                if message.message_type == "feed" {
                    ctx.emit("job", message.payload.clone())?;
                    // Told to, it sends a second job behind the first.
                    if let Some(second) = message.payload.get("then") {
                        ctx.emit("job", second.clone())?;
                    }
                    note(ctx, "fed", message.payload["name"].clone());
                } else {
                    note(
                        ctx,
                        "undelivered",
                        message.payload["payload"]["name"].clone(),
                    );
                }
                Ok(())
            },
        )
}

/// What a lead asks for when its policy is to replace: the worker out,
/// and a mender in under the same id, fed as the worker was.
pub fn crew_replacement() -> graphreact_kernel::Changeset {
    graphreact_kernel::Changeset::new()
        .remove_node("worker")
        .add_node(crew().node("worker", "Mender").unwrap().with_queue_limit(2))
        .add_edge(EdgeSpec::new("feeder", "worker", "work").carrying(["job"]))
}

/// lead funds worker; feeder -> worker. The worker has one seat and
/// room for `queue` to wait. `funder` is the node that funds it, or
/// `None` for the host.
pub fn crew_floor(queue: u32, funder: Option<&str>) -> Structure {
    let components = crew();
    let mut worker = components
        .node("worker", "Worker")
        .unwrap()
        .with_queue_limit(queue);
    if let Some(funder) = funder {
        worker = worker.funded_by(funder);
    }
    Structure::new()
        .with_node(components.node("lead", "Lead").unwrap().with_budget(5))
        .with_node(
            components
                .node("stranger", "Stranger")
                .unwrap()
                .with_budget(5),
        )
        .with_node(
            components
                .node("feeder", "Feeder")
                .unwrap()
                .with_capacity(4),
        )
        .with_node(worker)
        .with_edge(EdgeSpec::new("feeder", "worker", "work").carrying(["job"]))
}
