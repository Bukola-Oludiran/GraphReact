//! The Pi node, against the stub server, with Pi in a real container.
//! Acceptance test 10 is here.
//!
//! These tests need Docker running and the Pi image on this machine,
//! built from the source under `vendor/pi` as `pi/Dockerfile` says. They
//! fail without, and do not skip.

mod support;

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use graphreact_kernel::{Branch, BranchPlan, Components, Kernel, KernelConfig, Structure};
use graphreact_lab::stub::{Fault, Stub, StubAnswer};
use graphreact_lab::{
    collector, collector_node, dir_digest, outcomes_edge, outcomes_of, pi, pi_node, InFlight,
    Outcome, PiAdapter, PiProps, Prompt, Seeds, COLLECTOR, COMPLETION_TOKENS, MODEL_REQUESTS, PI,
    PI_COMMIT, PI_CONTAINER_LABEL, PI_IMAGE, PI_NODE, PROMPT_TOKENS, TASK, WALL_MS,
};
use graphreact_persistence::{
    EffectAdapterRegistry, EffectOutcome, EffectSource, RunId, RunStatus, RuntimeRecordV1,
};
use serde_json::{json, Value};
use support::{ended, eventually, small, ANSWERS};

const NODE: &str = "pi";

/// One container test at a time.
static RUNNING: Mutex<()> = Mutex::new(());

fn one_at_a_time() -> std::sync::MutexGuard<'static, ()> {
    RUNNING
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

fn prompt() -> Prompt {
    Prompt::new("files", "{task}").unwrap()
}

fn components(offset: u64) -> Components {
    Components::new()
        .register(PI_NODE, pi(prompt(), Seeds::with_offset(offset)))
        .register(COLLECTOR, collector())
}

fn structure(limit: Duration) -> Structure {
    let components = components(0);
    let props = PiProps {
        model: small(),
        settings: support::sampling(),
        limit_ms: u64::try_from(limit.as_millis()).unwrap(),
        attempts: 1,
        retry_wait_ms: 0,
    };
    Structure::new()
        .with_node(pi_node(&components, NODE, &prompt(), &props).unwrap())
        .with_node(collector_node(&components, ANSWERS).unwrap())
        .with_edge(outcomes_edge(NODE, ANSWERS))
}

/// A model that has Pi write one file and then says so. What it writes
/// names the seed it was asked under.
fn writer() -> Stub {
    Stub::start(|request| {
        let told = request["messages"]
            .as_array()
            .is_some_and(|messages| messages.iter().any(|message| message["role"] == "tool"));
        if told {
            StubAnswer::text("I wrote made.txt.")
        } else {
            StubAnswer::tool_call(
                "write",
                &json!({
                    "path": "made.txt",
                    "content": format!("made under seed {}\n", request["seed"]),
                }),
            )
        }
    })
}

/// A workspace with one file in it, and what a request calls it.
fn workspace(root: &Path) -> (PathBuf, Value) {
    let dir = root.join("workspace");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("start.txt"), "here from the start\n").unwrap();
    let named = json!({ "name": "ws", "digest": dir_digest(&dir).unwrap() });
    (dir, named)
}

fn adapters(
    stub: &Stub,
    in_flight: &InFlight,
    artifacts: &Path,
    workspace: &Path,
) -> EffectAdapterRegistry {
    // The stub answers as an Ollama server does, and the adapter asks
    // it what context it ran the model with.
    stub.as_ollama("0.0.0", &[(small().name.as_str(), "5ma11")]);
    stub.loads_with_context(u64::from(support::sampling().context_length));
    let adapter = PiAdapter::new(in_flight.clone(), artifacts)
        .with_ollama_model(small(), &stub.base_url())
        .unwrap()
        .with_workspace("ws", workspace);
    let mut registry = EffectAdapterRegistry::default();
    registry.register(PI, Arc::new(adapter));
    registry
}

fn send(kernel: &Kernel, named: &Value) -> RunId {
    kernel
        .send(
            NODE,
            TASK,
            json!({ "task": "files/made", "prompt": "Write a file called made.txt.", "workspace": named }),
        )
        .unwrap()
}

/// The containers of the adapter's that are on this machine.
fn containers() -> Vec<String> {
    let output = Command::new("docker")
        .args(["ps", "--all", "--quiet", "--filter"])
        .arg(format!("label={PI_CONTAINER_LABEL}"))
        .output()
        .unwrap();
    String::from_utf8_lossy(&output.stdout)
        .lines()
        .map(str::to_owned)
        .collect()
}

fn image_is_here() {
    let found = Command::new("docker")
        .args(["image", "inspect", PI_IMAGE])
        .output()
        .unwrap();
    assert!(
        found.status.success(),
        "the image `{PI_IMAGE}` is not on this machine; build it as crates/graphreact-lab/pi/Dockerfile says"
    );
}

/// The files under an effect's directory of artifacts.
fn events_files(artifacts: &Path) -> Vec<PathBuf> {
    let mut files = Vec::new();
    for effect in std::fs::read_dir(artifacts).into_iter().flatten().flatten() {
        for file in std::fs::read_dir(effect.path())
            .into_iter()
            .flatten()
            .flatten()
        {
            files.push(file.path());
        }
    }
    files.sort();
    files
}

// 10. A Pi node runs against the stub; the stub sees the seed in the
//     request; usage is counted; the event stream is saved; the deadline
//     kills it; file changes stay in the container; on a branch, reuse
//     means Pi is not started.

#[test]
fn test_10_a_pi_node_runs_with_the_seed_in_every_request_and_its_changes_stay_in_the_container() {
    let _one = one_at_a_time();
    image_is_here();
    let dir = tempfile::tempdir().unwrap();
    let stub = writer();
    let (files, named) = workspace(dir.path());
    let before = dir_digest(&files).unwrap();
    let parent = dir.path().join("first");
    let artifacts = dir.path().join("first.artifacts");
    let in_flight = InFlight::new(1);
    let kernel = Kernel::create(
        &KernelConfig::new(&parent),
        components(7),
        adapters(&stub, &in_flight, &artifacts, &files),
        structure(Duration::from_secs(120)),
    )
    .unwrap();

    let run = send(&kernel, &named);
    assert_eq!(ended(&kernel, &run), RunStatus::Succeeded);
    let log = kernel.log().unwrap();

    // Pi ran: it was asked, had its tool called, and said it was done.
    let outcomes = outcomes_of(&log, &run);
    assert_eq!(
        outcomes[0].outcome,
        Outcome::Answer {
            text: "I wrote made.txt.".into()
        },
        "{:?}\n{}",
        outcomes,
        events_files(&artifacts)
            .first()
            .map(|file| std::fs::read_to_string(file).unwrap_or_default())
            .unwrap_or_default()
    );

    // The stub saw the seed in every request, and it is the seed of the
    // message the node was handling, under the store's offset.
    let task_message = log
        .iter()
        .find_map(|record| match record {
            RuntimeRecordV1::RunStarted { message, .. } => Some(message.id.clone()),
            _ => None,
        })
        .unwrap();
    let seed = Seeds::with_offset(7).seed_of(&task_message).value();
    let sent = stub.requests();
    assert_eq!(sent.len(), 2);
    for request in &sent {
        assert_eq!(request["seed"], seed, "{request}");
        assert_eq!(request["model"], "stub-small");
        // And every sampling setting, as the node's props state it:
        // nothing is left to the server.
        assert_eq!(request["temperature"], 0.7, "{request}");
        assert_eq!(request["top_p"], 0.95);
        assert_eq!(request["max_tokens"], 256);
        assert_eq!(request["stop"], json!(["<end>"]));
        assert_eq!(request["frequency_penalty"], 0.0);
        assert_eq!(request["presence_penalty"], 0.25);
        // And how much the model is to think.
        assert_eq!(request["reasoning_effort"], "none");
        assert!(request.get("max_completion_tokens").is_none());
        // The context is stated in the node's request and is not sent.
        assert!(request.get("context_length").is_none());
    }
    // The request in the log names the model, the seed, its offset, the
    // workspace and the Pi it asked for.
    let asked = log
        .iter()
        .find_map(|record| match record {
            RuntimeRecordV1::ActivationCommitted(commit) => commit.effect_intents.first().cloned(),
            _ => None,
        })
        .unwrap();
    assert_eq!(asked.adapter, PI);
    assert_eq!(asked.input["seed"], seed);
    assert_eq!(asked.input["offset"], 7);
    assert_eq!(asked.input["pi"], PI_COMMIT);
    assert_eq!(asked.input["workspace"], named);
    assert_eq!(asked.input["prompt"], "Write a file called made.txt.");
    assert_eq!(
        asked.input["settings"],
        serde_json::to_value(support::sampling()).unwrap()
    );
    assert_eq!(asked.input["limit_ms"], 120_000);

    // Usage is counted: the tokens of both requests, and the requests.
    let meter = kernel.meter(NODE).unwrap();
    assert_eq!(meter.counters[MODEL_REQUESTS], 2);
    assert!(meter.counters[PROMPT_TOKENS] > 0, "{:?}", meter.counters);
    assert!(
        meter.counters[COMPLETION_TOKENS] > 0,
        "{:?}",
        meter.counters
    );
    assert!(meter.counters.contains_key(WALL_MS));

    // The event stream is saved, filed under the effect's id, and is
    // Pi's own stream and nothing else.
    let saved = events_files(&artifacts);
    assert_eq!(saved.len(), 1);
    assert_eq!(
        saved[0],
        artifacts.join(asked.id.as_str()).join("1.events.jsonl")
    );
    let stream = std::fs::read_to_string(&saved[0]).unwrap();
    let kinds: Vec<String> = stream
        .lines()
        .map(|line| {
            serde_json::from_str::<Value>(line).unwrap()["type"]
                .as_str()
                .unwrap()
                .to_owned()
        })
        .collect();
    assert_eq!(kinds.first().map(String::as_str), Some("session"));
    assert!(kinds.iter().any(|kind| kind == "agent_start"));
    assert!(kinds.iter().any(|kind| kind == "tool_execution_end"));
    assert!(!kinds.iter().any(|kind| kind == "grx_lab_ended"));
    // The effect's result does not mention it.
    let result = log
        .iter()
        .find_map(|record| match record {
            RuntimeRecordV1::EffectCompleted {
                outcome: EffectOutcome::Succeeded(result),
                ..
            } => Some(result.clone()),
            _ => None,
        })
        .unwrap();
    assert!(!result.to_string().contains("events"));

    // File changes stay in the container. The result carries Pi's last
    // message and the file it wrote, whole. Nothing on this machine was
    // changed: the workspace is as it was, and has no such file.
    assert_eq!(result["final_message"], "I wrote made.txt.");
    assert_eq!(result["removed"], json!([]));
    let changed = result["changed"].as_array().unwrap();
    assert_eq!(changed.len(), 1, "{changed:?}");
    assert_eq!(changed[0]["path"], "made.txt");
    assert_eq!(changed[0]["content"], format!("made under seed {seed}\n"));
    assert_eq!(dir_digest(&files).unwrap(), before);
    assert!(!files.join("made.txt").exists());
    assert_eq!(std::fs::read_dir(&files).unwrap().count(), 1);
    // And no container is left.
    assert!(eventually(|| containers().is_empty()));
    assert_eq!(in_flight.now(), 0);

    // On a branch, reuse means Pi is not started: the same request is
    // settled from the recording. The server hears nothing, and no
    // stream is saved for the branch, because nothing ran.
    let root = dir.path().join("replay");
    let branch_artifacts = dir.path().join("replay.artifacts");
    Branch::create(&parent, &root, &BranchPlan::new("replay", [run.clone()])).unwrap();
    let replay = Branch::open(
        &KernelConfig::new(&root),
        &parent,
        components(7),
        adapters(&stub, &InFlight::new(1), &branch_artifacts, &files),
        EffectAdapterRegistry::default(),
    )
    .unwrap();
    replay.replay().unwrap();
    assert_eq!(replay.run_status(&run), Some(RunStatus::Succeeded));
    assert_eq!(stub.count(), 2);
    assert!(events_files(&branch_artifacts).is_empty());
    assert!(containers().is_empty());
    let settled: Vec<EffectSource> = replay
        .log()
        .unwrap()
        .iter()
        .filter_map(|record| match record {
            RuntimeRecordV1::EffectCompleted { source, .. } => Some(*source),
            _ => None,
        })
        .collect();
    assert_eq!(settled, [EffectSource::Reused]);
    assert!(replay.followed().unwrap().reproduced());
    assert_eq!(outcomes_of(&replay.log().unwrap(), &run), outcomes);
}

#[test]
fn a_pi_run_under_another_context_than_its_request_states_is_a_final_failure() {
    let _one = one_at_a_time();
    image_is_here();
    let dir = tempfile::tempdir().unwrap();
    let stub = writer();
    let (files, named) = workspace(dir.path());
    let artifacts = dir.path().join("store.artifacts");
    let kernel = Kernel::create(
        &KernelConfig::new(dir.path().join("store")),
        components(0),
        adapters(&stub, &InFlight::new(1), &artifacts, &files),
        structure(Duration::from_secs(120)),
    )
    .unwrap();
    // The server has the model loaded with half the context asked for.
    stub.loads_with_context(2048);

    let run = send(&kernel, &named);
    assert_eq!(ended(&kernel, &run), RunStatus::Succeeded);
    let outcomes = outcomes_of(&kernel.log().unwrap(), &run);
    let Outcome::NoAnswer { kind, error } = &outcomes[0].outcome else {
        panic!("a run under another context gave an answer: {outcomes:?}");
    };
    assert_eq!(kind, "final_failure");
    assert!(error.contains("2048") && error.contains("4096"), "{error}");
    // Pi did run, and what it asked of the model is still counted.
    assert_eq!(kernel.meter(NODE).unwrap().counters[MODEL_REQUESTS], 2);
    assert!(eventually(|| containers().is_empty()));
}

#[test]
fn test_10_the_deadline_kills_pi() {
    let _one = one_at_a_time();
    image_is_here();
    let dir = tempfile::tempdir().unwrap();
    let stub = writer();
    // The model never answers, so Pi would wait on it for ever.
    stub.tell(Fault::Hang);
    let (files, named) = workspace(dir.path());
    let artifacts = dir.path().join("store.artifacts");
    let in_flight = InFlight::new(1);
    let limit = Duration::from_secs(6);
    let kernel = Kernel::create(
        &KernelConfig::new(dir.path().join("store")),
        components(0),
        adapters(&stub, &in_flight, &artifacts, &files),
        structure(limit),
    )
    .unwrap();

    let began = Instant::now();
    let run = send(&kernel, &named);
    assert!(
        eventually(|| stub.in_hand() == 1),
        "Pi never asked its model"
    );
    assert_eq!(containers().len(), 1);
    assert_eq!(ended(&kernel, &run), RunStatus::Succeeded);
    let took = began.elapsed();
    assert!(
        took >= limit && took < limit + Duration::from_secs(20),
        "{took:?}"
    );

    let outcomes = outcomes_of(&kernel.log().unwrap(), &run);
    let Outcome::NoAnswer { kind, error } = &outcomes[0].outcome else {
        panic!("a run that was killed gave an answer: {outcomes:?}");
    };
    assert_eq!(kind, "adapter_error");
    assert!(
        error.contains("had not ended 6000 ms after it was started, and was killed"),
        "{error}"
    );
    // Killed and gone: no container, the request it had out given up,
    // and its place among the calls in flight free.
    assert!(eventually(|| containers().is_empty()));
    assert!(eventually(|| stub.hung_up_on() == 1 && stub.in_hand() == 0));
    assert_eq!(in_flight.now(), 0);
    // What it printed before it was killed is kept all the same.
    let saved = events_files(&artifacts);
    assert_eq!(saved.len(), 1);
    assert!(std::fs::read_to_string(&saved[0])
        .unwrap()
        .contains("agent_start"));
}

#[test]
fn test_10_the_deadline_kills_pi_in_the_middle_of_a_command() {
    let _one = one_at_a_time();
    image_is_here();
    let dir = tempfile::tempdir().unwrap();
    // The model has Pi run a command that takes five minutes. Nothing
    // of Pi's is waiting on the lab while it runs, so nothing but the
    // adapter will stop it.
    let stub = Stub::start(|_| StubAnswer::tool_call("bash", &json!({ "command": "sleep 300" })));
    let (files, named) = workspace(dir.path());
    let in_flight = InFlight::new(1);
    let limit = Duration::from_secs(6);
    let kernel = Kernel::create(
        &KernelConfig::new(dir.path().join("store")),
        components(0),
        adapters(
            &stub,
            &in_flight,
            &dir.path().join("store.artifacts"),
            &files,
        ),
        structure(limit),
    )
    .unwrap();

    let began = Instant::now();
    let run = send(&kernel, &named);
    assert_eq!(ended(&kernel, &run), RunStatus::Succeeded);
    assert!(began.elapsed() >= limit);
    let outcomes = outcomes_of(&kernel.log().unwrap(), &run);
    assert!(
        matches!(&outcomes[0].outcome, Outcome::NoAnswer { error, .. } if error.contains("was killed")),
        "{outcomes:?}"
    );
    // The container is gone at once, and not half a minute later when
    // it would have stopped itself.
    let gone_by = Instant::now() + Duration::from_secs(12);
    while !containers().is_empty() && Instant::now() < gone_by {
        std::thread::sleep(Duration::from_millis(100));
    }
    assert!(containers().is_empty(), "the container outlived its run");
    assert_eq!(stub.count(), 1);
    assert_eq!(in_flight.now(), 0);
}
