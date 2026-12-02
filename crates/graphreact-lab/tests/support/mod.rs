//! What the lab's tests share: a stub server, an adapter on it, and a
//! kernel with a solver and a collector.

#![allow(dead_code)]

use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use graphreact_kernel::{Components, Kernel, KernelConfig, Structure};
use graphreact_lab::stub::{Stub, StubAnswer};
use graphreact_lab::{
    collector, collector_node, outcomes_edge, outcomes_of, solver, solver_node, InFlight,
    ModelAdapter, ModelIdentity, Outcome, Prompt, Sampling, Seeds, SolverProps, COLLECTOR, MODEL,
    SOLVER, TASK,
};
use graphreact_persistence::{EffectAdapterRegistry, RunId, RunStatus, RuntimeRecordV1};
use serde_json::{json, Value};

/// How long a test waits for something that should happen at once.
pub const PATIENCE: Duration = Duration::from_secs(30);

/// The solver node, and the collector its outcomes go to.
pub const SOLVER_NODE: &str = "solver";
pub const ANSWERS: &str = "answers";

pub fn sampling() -> Sampling {
    Sampling {
        temperature: 0.7,
        top_p: 0.95,
        max_tokens: 256,
        stop: vec!["<end>".to_owned()],
        frequency_penalty: 0.0,
        presence_penalty: 0.25,
        reasoning_effort: "none".into(),
        context_length: 4096,
    }
}

pub fn small() -> ModelIdentity {
    ModelIdentity::named("stub-small").with_digest("sha256:5ma11")
}

pub fn prompt() -> Prompt {
    Prompt::new(
        "plain",
        "Write a Python function.\n\n{task}\n\nAnswer with one block of code.",
    )
    .unwrap()
    .with_system("You write Python.")
}

/// The components of a store whose repeat offset is `offset`.
pub fn components(offset: u64) -> Components {
    Components::new()
        .register(SOLVER, solver(prompt(), Seeds::with_offset(offset)))
        .register(COLLECTOR, collector())
}

/// One solver and the collector.
pub fn solo(props: &SolverProps) -> Structure {
    several(&[SOLVER_NODE], props)
}

/// A solver under each name, all sending to the one collector.
pub fn several(solvers: &[&str], props: &SolverProps) -> Structure {
    let components = components(0);
    let mut structure = Structure::new().with_node(collector_node(&components, ANSWERS).unwrap());
    for name in solvers {
        structure = structure
            .with_node(solver_node(&components, *name, &prompt(), props).unwrap())
            .with_edge(outcomes_edge(name, ANSWERS));
    }
    structure
}

/// An adapter that reaches `model` at the stub.
pub fn adapter(stub: &Stub, in_flight: &InFlight, models: &[ModelIdentity]) -> ModelAdapter {
    models
        .iter()
        .fold(ModelAdapter::new(in_flight.clone()), |adapter, model| {
            adapter.with_model(model.clone(), &stub.base_url()).unwrap()
        })
}

pub fn registry(adapter: ModelAdapter) -> EffectAdapterRegistry {
    let mut registry = EffectAdapterRegistry::default();
    registry.register(MODEL, Arc::new(adapter));
    registry
}

/// A stub whose answer to a task is a block of code that names the seed
/// it was asked under, so that another seed is another answer.
pub fn coder() -> Stub {
    Stub::start(|request| StubAnswer::text(code_for(request)))
}

pub fn code_for(request: &Value) -> String {
    let asked = request["messages"]
        .as_array()
        .and_then(|messages| messages.last())
        .and_then(|message| message["content"].as_str())
        .unwrap_or_default();
    format!(
        "Here it is.\n\n```python\n# seed {}\n# for: {}\ndef answer():\n    return {}\n```\n",
        request["seed"],
        asked.lines().nth(2).unwrap_or_default(),
        asked.len()
    )
}

/// A kernel on a new store under `root`, with one solver, reaching the
/// stub through an adapter of its own.
pub fn start(
    root: &Path,
    stub: &Stub,
    in_flight: &InFlight,
    offset: u64,
    props: &SolverProps,
) -> Kernel {
    Kernel::create(
        &KernelConfig::new(root),
        components(offset),
        registry(adapter(stub, in_flight, std::slice::from_ref(&props.model))),
        solo(props),
    )
    .unwrap()
}

/// Send a task in to `node`.
pub fn send(kernel: &Kernel, node: &str, name: &str, text: &str) -> RunId {
    kernel
        .send(node, TASK, json!({ "task": name, "prompt": text }))
        .unwrap()
}

/// Wait for a run to end, and say how it ended.
pub fn ended(kernel: &Kernel, run: &RunId) -> RunStatus {
    assert!(
        kernel.wait_until(PATIENCE, |model| {
            model.run_status(run).is_some_and(RunStatus::is_terminal)
        }),
        "run {run} did not end: {:?}",
        kernel.run_status(run)
    );
    kernel.run_status(run).unwrap()
}

/// The one outcome of a run that has ended.
pub fn outcome(kernel: &Kernel, run: &RunId) -> Outcome {
    let mut outcomes = outcomes_of(&kernel.log().unwrap(), run);
    assert_eq!(outcomes.len(), 1, "{outcomes:?}");
    outcomes.remove(0).outcome
}

/// The chat requests in a log, as the handlers made them: the input of
/// every effect asked of the model adapter.
pub fn requests_in(log: &[RuntimeRecordV1]) -> Vec<Value> {
    log.iter()
        .filter_map(|record| match record {
            RuntimeRecordV1::ActivationCommitted(commit) => Some(commit),
            _ => None,
        })
        .flat_map(|commit| &commit.effect_intents)
        .filter(|intent| intent.adapter == MODEL)
        .map(|intent| intent.input.clone())
        .collect()
}

/// Wait until `condition` holds, for as long as a test is patient.
pub fn eventually(mut condition: impl FnMut() -> bool) -> bool {
    let deadline = std::time::Instant::now() + PATIENCE;
    while std::time::Instant::now() < deadline {
        if condition() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    condition()
}
