//! The Needle adapter, against real containers and a stand-in engine.
//!
//! These tests need Docker running and the judge's image on this
//! machine. They fail without, and do not skip. No test loads the
//! weights of a model: the engine is a stand-in, a Python file whose
//! answer is a fixed function of what it is given, loaded by the
//! adapter's own program where it would load the engine's library.

mod support;

use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use graphreact_kernel::{Components, Kernel, KernelConfig, Structure};
use graphreact_lab::{
    collector, collector_node, needle_caller, needle_caller_version, outcomes_edge, read_reply,
    role_node, tool_list, Call, CallTask, InFlight, ModelIdentity, NeedleAdapter, NeedleProps,
    NeedleRequest, Outcome, TaskSet, ANSWER_COUNT, ANSWER_MS, ASK, AS_SHIPPED, COLLECTOR,
    DECODE_TPS, DEFAULT_MAX_TOKENS, DEFAULT_THREADS, DEPTH, FACTS, LOAD_MS, NEEDLE, NEEDLE_CALLER,
    PEAK_RAM_MB, PREFILL_TPS, PREFIX_TOKENS, QUEUED_MS, STAND_IN_ENGINE, STAND_IN_WEIGHTS, TASK,
    TIMINGS, TOOLS_MS, WALL_MS,
};
use graphreact_persistence::{
    DurableEffectAdapter, EffectAdapterRegistry, EffectId, EffectReport, RunStatus,
};
use serde_json::{json, Value};

use support::{ended, eventually, outcome};

/// The judge's image, as the lab's task sets name it.
fn image() -> String {
    TaskSet::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/tasks/sums"))
        .unwrap()
        .image
}

/// A stand-in engine and a file it loads, in `dir`, and an adapter on
/// them.
fn adapter(dir: &Path) -> NeedleAdapter {
    let engine = dir.join("stand_in.py");
    let weights = dir.join("stand-in.cact");
    std::fs::write(&engine, STAND_IN_ENGINE).unwrap();
    std::fs::write(&weights, format!("{STAND_IN_WEIGHTS}and nothing else\n")).unwrap();
    NeedleAdapter::new(InFlight::new(1), image())
        .with_engine("stand-in/1", &engine)
        .unwrap()
        .with_model("stand-in", &weights)
        .unwrap()
}

fn request(adapter: &NeedleAdapter, tools: &[&str], words: &str) -> NeedleRequest {
    NeedleRequest {
        model: adapter.models().next().unwrap().clone(),
        engine: adapter.engine().unwrap().clone(),
        facts: FACTS.to_owned(),
        tools: tool_list(tools).unwrap(),
        words: words.to_owned(),
        max_tokens: DEFAULT_MAX_TOKENS,
        depth: DEPTH,
        gate: AS_SHIPPED.to_owned(),
        threads: DEFAULT_THREADS,
        call_limit_ms: 60_000,
    }
}

fn ask(adapter: &NeedleAdapter, request: &NeedleRequest) -> EffectReport {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    runtime.block_on(adapter.execute(
        &EffectId::derived("effect", &["one"]),
        ASK,
        &request.to_input(),
    ))
}

const FIVE: [&str; 5] = [
    "set_wifi",
    "turn_on_light",
    "start_timer",
    "play_song",
    "get_battery_level",
];

#[test]
fn a_request_is_answered_from_a_container_and_the_same_request_the_same_way() {
    let dir = tempfile::tempdir().unwrap();
    let adapter = adapter(dir.path());
    let request = request(&adapter, &FIVE, "turn on the kitchen light");
    let report = ask(&adapter, &request);
    let answer = report.result.clone().unwrap();
    // The reply is the engine's, less its three timings.
    let reply = &answer["reply"];
    let read = read_reply(reply).unwrap();
    assert_eq!(
        read.calls,
        [Call::new("turn_on_light", json!({"room": "kitchen"}))]
    );
    assert!(read.withheld.is_empty());
    assert_eq!(read.confidence, Some(1.0));
    for name in TIMINGS {
        assert!(reply.get(name).is_none(), "{name}");
    }
    assert_eq!(reply["validation"]["rules"], json!([]));
    // What was counted: the engine's three numbers, the tokens of the
    // fixed part, each step's time, and the call's own.
    assert_eq!(report.counters[PREFILL_TPS], 100);
    assert_eq!(report.counters[DECODE_TPS], 50);
    assert_eq!(report.counters[PEAK_RAM_MB], 13);
    let fixed = (FACTS.len() + request.tools.len()) / 4;
    assert_eq!(report.counters[PREFIX_TOKENS], fixed as u64);
    for name in [
        LOAD_MS,
        TOOLS_MS,
        ANSWER_MS,
        ANSWER_COUNT,
        QUEUED_MS,
        WALL_MS,
    ] {
        assert!(report.counters.contains_key(name), "{name}");
    }
    // The steps are inside the call.
    let inside = report.counters[LOAD_MS] + report.counters[TOOLS_MS] + report.counters[ANSWER_MS];
    assert!(inside <= report.counters[WALL_MS]);

    // The same bytes again: the same answer, whatever the times.
    let again = ask(&adapter, &request);
    assert_eq!(again.result.unwrap(), answer);

    // A number, and words in quotes, are taken from the request.
    let timer = ask(
        &adapter,
        &request_of(&adapter, "start a timer for 12 minutes"),
    );
    assert_eq!(
        read_reply(&timer.result.unwrap()["reply"]).unwrap().calls,
        [Call::new("start_timer", json!({"minutes": 12}))]
    );
    // A call that lacks an argument is withheld, and none is made.
    let withheld = ask(&adapter, &request_of(&adapter, "play that song I like"));
    let read = read_reply(&withheld.result.unwrap()["reply"]).unwrap();
    assert!(read.calls.is_empty());
    assert_eq!(read.withheld, [Call::new("play_song", json!({}))]);
    // No word of any tool: no call, and none withheld.
    let none = ask(&adapter, &request_of(&adapter, "order me a pizza"));
    let read = read_reply(&none.result.unwrap()["reply"]).unwrap();
    assert!(read.calls.is_empty() && read.withheld.is_empty());
    assert_eq!(read.confidence, Some(0.05));

    assert!(eventually(|| adapter.containers().unwrap().is_empty()));
}

fn request_of(adapter: &NeedleAdapter, words: &str) -> NeedleRequest {
    request(adapter, &FIVE, words)
}

#[test]
fn the_engine_is_given_the_facts_the_threads_and_the_room_of_the_request() {
    let dir = tempfile::tempdir().unwrap();
    let adapter = adapter(dir.path());
    let mut request = request_of(&adapter, "stand-in: echo");
    request.facts = "date: 2026-12-07 Mon 09:00; locale: en-GB".to_owned();
    request.threads = 3;
    request.max_tokens = 77;
    let reply = ask(&adapter, &request).result.unwrap();
    assert_eq!(
        reply["reply"]["reasoning"],
        "facts=date: 2026-12-07 Mon 09:00; locale: en-GB; threads=3; max_tokens=77; tools=5"
    );
}

#[test]
fn what_the_engine_refuses_is_final_and_a_program_that_fails_may_be_tried_again() {
    let dir = tempfile::tempdir().unwrap();
    let adapter = adapter(dir.path());
    let failure = |words: &str| {
        let report = ask(&adapter, &request_of(&adapter, words));
        (report.final_failure, report.result.unwrap_err().to_string())
    };
    // The engine refuses to answer.
    let (is_final, said) = failure("stand-in: refuse");
    assert!(is_final, "{said}");
    assert!(
        said.contains("refused at `answer` with -3") && said.contains("told to refuse"),
        "{said}"
    );
    // It writes what is no JSON object.
    let (is_final, said) = failure("stand-in: say this is no JSON");
    assert!(is_final, "{said}");
    assert!(
        said.contains("not a JSON object: this is no JSON"),
        "{said}"
    );
    // The program itself fails: that says nothing of the engine.
    let (is_final, said) = failure("stand-in: crash");
    assert!(!is_final, "{said}");
    assert!(said.contains("told to crash"), "{said}");
    // The tools are not a list: refused where they are read.
    let mut request = request_of(&adapter, "turn on the kitchen light");
    request.tools = "{}".to_owned();
    let report = ask(&adapter, &request);
    assert!(report.final_failure);
    let said = report.result.unwrap_err().to_string();
    assert!(said.contains("refused at `tools` with -2"), "{said}");

    // Weights the engine does not load: refused at the first step.
    let other = tempfile::tempdir().unwrap();
    let engine = other.path().join("stand_in.py");
    let weights = other.path().join("other.cact");
    std::fs::write(&engine, STAND_IN_ENGINE).unwrap();
    std::fs::write(&weights, "something else").unwrap();
    let adapter = NeedleAdapter::new(InFlight::new(1), image())
        .with_engine("stand-in/1", &engine)
        .unwrap()
        .with_model("other", &weights)
        .unwrap();
    let report = ask(&adapter, &request_of(&adapter, "turn on the kitchen light"));
    assert!(report.final_failure);
    let said = report.result.unwrap_err().to_string();
    assert!(said.contains("refused at `load` with -1"), "{said}");
    assert!(eventually(|| adapter.containers().unwrap().is_empty()));
}

#[test]
fn a_call_past_its_limit_is_killed_may_be_tried_again_and_leaves_no_container() {
    let dir = tempfile::tempdir().unwrap();
    let adapter = adapter(dir.path());
    let mut request = request_of(&adapter, "stand-in: sleep 60");
    request.call_limit_ms = 3_000;
    let began = Instant::now();
    let report = ask(&adapter, &request);
    assert!(began.elapsed() < Duration::from_secs(30));
    assert!(!report.final_failure);
    let said = report.result.unwrap_err().to_string();
    assert!(said.contains("had not answered 3000 ms"), "{said}");
    assert!(report.counters[WALL_MS] >= 3_000);
    assert!(eventually(|| adapter.containers().unwrap().is_empty()));
}

#[test]
fn an_image_that_is_not_here_is_not_pulled() {
    let dir = tempfile::tempdir().unwrap();
    let engine = dir.path().join("stand_in.py");
    let weights = dir.path().join("stand-in.cact");
    std::fs::write(&engine, STAND_IN_ENGINE).unwrap();
    std::fs::write(&weights, STAND_IN_WEIGHTS).unwrap();
    let nowhere = "python@sha256:0000000000000000000000000000000000000000000000000000000000000000";
    let adapter = NeedleAdapter::new(InFlight::new(1), nowhere)
        .with_engine("stand-in/1", &engine)
        .unwrap()
        .with_model("stand-in", &weights)
        .unwrap();
    let report = ask(&adapter, &request_of(&adapter, "turn on the kitchen light"));
    let said = report.result.unwrap_err().to_string();
    assert!(said.contains("the call's container ended with"), "{said}");
}

fn props(adapter: &NeedleAdapter) -> NeedleProps {
    NeedleProps {
        model: adapter.models().next().unwrap().clone(),
        engine: adapter.engine().unwrap().clone(),
        facts: FACTS.to_owned(),
        max_tokens: DEFAULT_MAX_TOKENS,
        depth: DEPTH,
        gate: AS_SHIPPED.to_owned(),
        threads: DEFAULT_THREADS,
        call_limit_ms: 60_000,
        attempts: 2,
        retry_wait_ms: 10,
    }
}

const CALLER: &str = "caller";
const ANSWERS: &str = "answers";

fn kernel(root: &Path, adapter: NeedleAdapter) -> Kernel {
    let components = Components::new()
        .register(NEEDLE_CALLER, needle_caller())
        .register(COLLECTOR, collector());
    let structure = Structure::new()
        .with_node(
            role_node(
                &components,
                CALLER,
                NEEDLE_CALLER,
                &needle_caller_version(),
                &props(&adapter),
            )
            .unwrap(),
        )
        .with_node(collector_node(&components, ANSWERS).unwrap())
        .with_edge(outcomes_edge(CALLER, ANSWERS));
    let mut registry = EffectAdapterRegistry::default();
    registry.register(NEEDLE, Arc::new(adapter));
    Kernel::create(&KernelConfig::new(root), components, registry, structure).unwrap()
}

fn task(name: &str, words: &str) -> Value {
    serde_json::to_value(CallTask {
        task: name.to_owned(),
        words: words.to_owned(),
        tools: tool_list(&FIVE).unwrap(),
        facts: None,
    })
    .unwrap()
}

/// What a store counted for a run.
fn meter_of(root: &Path, run: &graphreact_persistence::RunId) -> graphreact_kernel::RunMeter {
    graphreact_kernel::read_model(root)
        .unwrap()
        .run_meter(run)
        .cloned()
        .unwrap()
}

#[test]
fn a_node_asks_once_for_a_task_and_its_outcome_is_the_reply_as_it_stands() {
    let dir = tempfile::tempdir().unwrap();
    let adapter = adapter(dir.path());
    let identity: ModelIdentity = adapter.models().next().unwrap().clone();
    let root = dir.path().join("store");
    let kernel = kernel(&root, adapter);

    let run = kernel
        .send(CALLER, TASK, task("t/light", "turn on the kitchen light"))
        .unwrap();
    assert_eq!(ended(&kernel, &run), RunStatus::Succeeded);
    let Outcome::Answer { text } = outcome(&kernel, &run) else {
        panic!("the engine answered");
    };
    let reply: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(
        read_reply(&reply).unwrap().calls,
        [Call::new("turn_on_light", json!({"room": "kitchen"}))]
    );

    // The request in the log is everything that decides the call.
    let log = kernel.log().unwrap();
    let asked: Vec<&Value> = log
        .iter()
        .filter_map(|record| match record {
            graphreact_persistence::RuntimeRecordV1::ActivationCommitted(commit) => Some(commit),
            _ => None,
        })
        .flat_map(|commit| &commit.effect_intents)
        .filter(|intent| intent.adapter == NEEDLE)
        .map(|intent| &intent.input)
        .collect();
    assert_eq!(asked.len(), 1);
    let request = NeedleRequest::from_input(asked[0]).unwrap();
    assert_eq!(request.model, identity);
    assert_eq!(request.words, "turn on the kitchen light");
    assert_eq!(request.tools, tool_list(&FIVE).unwrap());
    assert_eq!(request.facts, FACTS);
    assert_eq!((request.depth, request.gate.as_str()), (DEPTH, AS_SHIPPED));
    // The times of the call are counted for the run.
    let meter = meter_of(&root, &run);
    assert_eq!(meter.calls, 1);
    assert!(meter.counters.contains_key(TOOLS_MS) && meter.counters.contains_key(WALL_MS));

    // A call the engine refuses is made once, and its outcome says so.
    let refused = kernel
        .send(CALLER, TASK, task("t/refused", "stand-in: refuse"))
        .unwrap();
    ended(&kernel, &refused);
    let Outcome::NoAnswer { kind, error } = outcome(&kernel, &refused) else {
        panic!("the engine refused");
    };
    assert_eq!(kind, "final_failure");
    assert!(error.contains("told to refuse"), "{error}");
    assert_eq!(meter_of(&root, &refused).calls, 1);

    // A program that fails is tried as often as the node's props allow.
    let crashed = kernel
        .send(CALLER, TASK, task("t/crashed", "stand-in: crash"))
        .unwrap();
    ended(&kernel, &crashed);
    let Outcome::NoAnswer { kind, .. } = outcome(&kernel, &crashed) else {
        panic!("the program failed");
    };
    assert_ne!(kind, "final_failure");
    assert_eq!(meter_of(&root, &crashed).calls, 2);
    kernel.shutdown();
}
