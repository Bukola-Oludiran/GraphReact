//! The acceptance tests that need only the stub server: 1 to 6 of the
//! ten in `docs/lab/README.md`. No test here needs a real model.

mod support;

use std::time::{Duration, Instant};

use graphreact_kernel::{Branch, BranchPlan, Kernel, KernelConfig};
use graphreact_lab::stub::{Fault, Stub, StubAnswer};
use graphreact_lab::{
    first_difference, InFlight, Outcome, Seeds, SolverProps, Why, COMPLETION_TOKENS, PROMPT_TOKENS,
    QUEUED_MS, WALL_MS,
};
use graphreact_persistence::{
    EffectAdapterRegistry, EffectSource, MessageId, RunId, RunStatus, RuntimeRecordV1,
};
use serde_json::{json, Value};
use support::{
    adapter, code_for, coder, components, ended, eventually, outcome, registry, requests_in,
    sampling, send, several, small, start, ANSWERS, PATIENCE, SOLVER_NODE,
};

/// The id of the outside message that began `run`.
fn task_message(log: &[RuntimeRecordV1], run: &RunId) -> MessageId {
    log.iter()
        .find_map(|record| match record {
            RuntimeRecordV1::RunStarted { message, .. } if message.run_id == *run => {
                Some(message.id.clone())
            }
            _ => None,
        })
        .expect("the run began with a message from outside")
}

/// How each call in a log was settled.
fn settled(log: &[RuntimeRecordV1]) -> Vec<EffectSource> {
    log.iter()
        .filter_map(|record| match record {
            RuntimeRecordV1::EffectCompleted { source, .. } => Some(*source),
            _ => None,
        })
        .collect()
}

/// A branch of the store at `parent` for `runs`, opened under `offset`
/// and replayed.
fn replay_on_a_branch(
    parent: &std::path::Path,
    root: &std::path::Path,
    plan: &BranchPlan,
    stub: &Stub,
    offset: u64,
) -> Kernel {
    Branch::create(parent, root, plan).unwrap();
    let kernel = Branch::open(
        &KernelConfig::new(root),
        parent,
        components(offset),
        registry(adapter(stub, &InFlight::new(1), &[small()])),
        EffectAdapterRegistry::default(),
    )
    .unwrap();
    kernel.replay().unwrap();
    kernel
}

// 1. A solver node answers a task; tokens are on the meter; the request
//    shows model identity, seed and settings.
#[test]
fn test_1_a_solver_answers_a_task_with_its_tokens_on_the_meter_and_its_request_in_full() {
    let dir = tempfile::tempdir().unwrap();
    let stub = coder();
    let props = SolverProps::new(small(), sampling());
    let kernel = start(dir.path(), &stub, &InFlight::new(1), 3, &props);

    let run = send(&kernel, SOLVER_NODE, "sums/add", "Add two numbers.");
    assert_eq!(ended(&kernel, &run), RunStatus::Succeeded);

    // The answer is the block of code in the model's reply.
    let sent = stub.requests();
    assert_eq!(sent.len(), 1);
    let Outcome::Answer { text } = outcome(&kernel, &run) else {
        panic!("the task was not answered: {:?}", outcome(&kernel, &run));
    };
    assert!(code_for(&sent[0]).contains(&text), "{text}");
    assert!(text.starts_with("# seed ") && text.ends_with('\n'));

    // The request in the log names the model exactly, the seed, the
    // offset the seed was made under, and every setting.
    let log = kernel.log().unwrap();
    let seed = Seeds::with_offset(3).seed_of(&task_message(&log, &run));
    let asked = requests_in(&log);
    assert_eq!(asked.len(), 1);
    assert_eq!(
        asked[0]["model"],
        json!({"name": "stub-small", "digest": "sha256:5ma11"})
    );
    assert_eq!(asked[0]["seed"], seed.value());
    assert_eq!(asked[0]["offset"], 3);
    assert_eq!(
        asked[0]["settings"],
        serde_json::to_value(sampling()).unwrap()
    );
    assert_eq!(
        asked[0]["messages"],
        json!([
            {"role": "system", "content": "You write Python."},
            {"role": "user", "content":
                "Write a Python function.\n\nAdd two numbers.\n\nAnswer with one block of code."},
        ])
    );

    // And the request the server was sent states the same, each setting
    // by its own name.
    assert_eq!(sent[0]["model"], "stub-small");
    assert_eq!(sent[0]["seed"], seed.value());
    assert_eq!(sent[0]["temperature"], 0.7);
    assert_eq!(sent[0]["top_p"], 0.95);
    assert_eq!(sent[0]["max_tokens"], 256);
    assert_eq!(sent[0]["stop"], json!(["<end>"]));
    assert_eq!(sent[0]["frequency_penalty"], 0.0);
    assert_eq!(sent[0]["presence_penalty"], 0.25);
    assert_eq!(sent[0]["stream"], false);
    assert_eq!(sent[0]["messages"], asked[0]["messages"]);

    // The tokens are on the node's meter and on the run's, with the two
    // times. The stub counts a token for each word.
    // Three words in what the model is told first, thirteen in the task
    // as the prompt puts it.
    let prompt_words = 3 + 13;
    let answer_words = code_for(&sent[0]).split_whitespace().count() as u64;
    let meter = kernel.meter(SOLVER_NODE).unwrap();
    assert_eq!(meter.effect_dispatches, 1);
    assert_eq!(meter.counters[PROMPT_TOKENS], prompt_words);
    assert_eq!(meter.counters[COMPLETION_TOKENS], answer_words);
    assert!(meter.counters.contains_key(WALL_MS));
    assert!(meter.counters.contains_key(QUEUED_MS));
    let of_the_run = graphreact_kernel::read_model(dir.path()).unwrap();
    let of_the_run = of_the_run.run_meter(&run).unwrap();
    assert_eq!(of_the_run.counters[PROMPT_TOKENS], prompt_words);
    assert_eq!(of_the_run.counters[COMPLETION_TOKENS], answer_words);
}

// 2. The same offset twice gives identical records. A different offset
//    gives a different seed.
#[test]
fn test_2_the_same_offset_twice_gives_identical_records_and_another_offset_another_seed() {
    let dir = tempfile::tempdir().unwrap();
    let parent = dir.path().join("first");
    let stub = coder();
    let props = SolverProps::new(small(), sampling());
    let first = start(&parent, &stub, &InFlight::new(1), 5, &props);
    let runs: Vec<RunId> = ["Add two numbers.", "Reverse a string.", "Count the vowels."]
        .iter()
        .enumerate()
        .map(|(at, text)| {
            let run = send(&first, SOLVER_NODE, &format!("set/{at}"), text);
            assert_eq!(ended(&first, &run), RunStatus::Succeeded);
            run
        })
        .collect();
    let recorded = first.recording(&runs).unwrap();
    let first_log = first.log().unwrap();
    let seeds_at = |offset: u64| -> Vec<Value> {
        runs.iter()
            .map(|run| {
                json!(Seeds::with_offset(offset)
                    .seed_of(&task_message(&first_log, run))
                    .value())
            })
            .collect()
    };
    let seeds_sent = |from: usize| -> Vec<Value> {
        stub.requests()[from..]
            .iter()
            .map(|request| request["seed"].clone())
            .collect()
    };
    assert_eq!(seeds_sent(0), seeds_at(5));

    // The same offset again, every call made again. The server is sent
    // the same three requests, and the store holds the same records, the
    // times apart.
    let again = replay_on_a_branch(
        &parent,
        &dir.path().join("again"),
        &BranchPlan::new("same offset", runs.clone()).without_reuse(),
        &stub,
        5,
    );
    assert_eq!(stub.count(), 6);
    assert_eq!(stub.requests()[3..], stub.requests()[..3]);
    let again_recorded = again.recording(&runs).unwrap();
    assert_eq!(
        first_difference(recorded.records(), again_recorded.records()),
        None
    );
    assert_eq!(recorded.records().len(), again_recorded.records().len());
    assert!(settled(&again.log().unwrap())
        .iter()
        .all(|source| *source == EffectSource::Called));

    // Another offset: the same messages, and another seed for each.
    let other = replay_on_a_branch(
        &parent,
        &dir.path().join("other"),
        &BranchPlan::new("repeat", runs.clone()),
        &stub,
        6,
    );
    assert_eq!(stub.count(), 9);
    assert_eq!(seeds_sent(6), seeds_at(6));
    for (under_five, under_six) in seeds_at(5).iter().zip(seeds_at(6)) {
        assert_ne!(*under_five, under_six);
    }
    // So the model answered otherwise, and the records differ from the
    // first request on.
    let other_recorded = other.recording(&runs).unwrap();
    let (at, _, _) = first_difference(recorded.records(), other_recorded.records()).unwrap();
    assert_eq!(at, 1, "the first record after the task itself");
    for run in &runs {
        assert_eq!(other.run_status(run), Some(RunStatus::Succeeded));
        assert_ne!(outcome(&other, run), outcome(&first, run));
        assert_eq!(outcome(&again, run), outcome(&first, run));
    }
    // The offset each call was made under is in its request.
    assert!(requests_in(&other.log().unwrap())
        .iter()
        .all(|request| request["offset"] == 6));
}

// 3. Twenty unusable answers in a row leave the node unsuspended.
#[test]
fn test_3_twenty_unusable_answers_in_a_row_leave_the_node_unsuspended() {
    let dir = tempfile::tempdir().unwrap();
    // What the model says depends on what it is asked, and nothing else.
    let stub = Stub::start(|request| {
        let asked = request["messages"][1]["content"]
            .as_str()
            .unwrap_or_default();
        if asked.contains("no block") {
            StubAnswer::text("I would rather not write any code today.")
        } else if asked.contains("several") {
            StubAnswer::text("```\na = 1\n```\nor else\n```\nb = 2\n```")
        } else if asked.contains("cut off") {
            StubAnswer::text("```python\ndef half(").cut_off()
        } else {
            StubAnswer::text("```python\ndef whole():\n    return 1\n```")
        }
    });
    let props = SolverProps::new(small(), sampling());
    let kernel = start(dir.path(), &stub, &InFlight::new(1), 0, &props);
    // Three failed handlers would suspend a node. These are twenty
    // answers that cannot be read, and not one failed handler.
    assert_eq!(graphreact_kernel::DEFAULT_SUSPEND_AFTER, 3);

    let kinds = [
        ("no block", Why::NoBlock),
        ("several", Why::SeveralBlocks),
        ("cut off", Why::CutOff),
    ];
    for at in 0..20 {
        let (said, why) = kinds[at % kinds.len()];
        let run = send(
            &kernel,
            SOLVER_NODE,
            &format!("bad/{at}"),
            &format!("Task {at}: {said}."),
        );
        assert_eq!(ended(&kernel, &run), RunStatus::Succeeded);
        let Outcome::Unusable {
            why: found,
            reply,
            finish_reason,
        } = outcome(&kernel, &run)
        else {
            panic!("task {at} was not unusable");
        };
        assert_eq!(found, why, "task {at}");
        assert!(!reply.is_empty());
        assert_eq!(finish_reason == "length", why == Why::CutOff);
    }

    let model = graphreact_kernel::read_model(dir.path()).unwrap();
    assert!(model.suspension(SOLVER_NODE).is_none());
    assert_eq!(model.failures_in_a_row(SOLVER_NODE), 0);
    let meter = kernel.meter(SOLVER_NODE).unwrap();
    assert_eq!((meter.activations, meter.failed_activations), (40, 0));
    assert!(kernel.dead_letters().is_empty());

    // And the node still works: the next task is answered.
    let run = send(&kernel, SOLVER_NODE, "good/0", "Task 20: a whole one.");
    assert_eq!(ended(&kernel, &run), RunStatus::Succeeded);
    assert!(outcome(&kernel, &run).is_usable());
}

// 4. A 400 is never retried. A 500 is retried as the request asks. A
//    call that never returns times out at its deadline.
#[test]
fn test_4_a_400_is_never_retried() {
    let dir = tempfile::tempdir().unwrap();
    let stub = coder();
    stub.tell(Fault::Status(400));
    // The request asks for three attempts.
    let props = SolverProps::new(small(), sampling()).retrying(3, Duration::from_millis(5));
    let kernel = start(dir.path(), &stub, &InFlight::new(1), 0, &props);

    let run = send(&kernel, SOLVER_NODE, "sums/add", "Add two numbers.");
    assert_eq!(ended(&kernel, &run), RunStatus::Succeeded);
    let Outcome::NoAnswer { kind, error } = outcome(&kernel, &run) else {
        panic!("a 400 gave an answer");
    };
    assert_eq!(kind, "final_failure");
    assert!(error.contains("answered 400"), "{error}");
    // One call, and no more.
    assert_eq!(stub.count(), 1);
    let meter = kernel.meter(SOLVER_NODE).unwrap();
    assert_eq!((meter.effect_dispatches, meter.failed_attempts), (1, 0));
    std::thread::sleep(Duration::from_millis(100));
    assert_eq!(stub.count(), 1);
}

#[test]
fn test_4_a_500_is_retried_as_the_request_asks() {
    let dir = tempfile::tempdir().unwrap();
    let stub = coder();
    let props = SolverProps::new(small(), sampling()).retrying(3, Duration::from_millis(5));
    let kernel = start(dir.path(), &stub, &InFlight::new(1), 0, &props);

    // Three attempts were asked for, and the server fails every one.
    stub.tell(Fault::Status(500));
    let run = send(&kernel, SOLVER_NODE, "sums/add", "Add two numbers.");
    assert_eq!(ended(&kernel, &run), RunStatus::Succeeded);
    let Outcome::NoAnswer { kind, error } = outcome(&kernel, &run) else {
        panic!("a 500 gave an answer");
    };
    assert_eq!(kind, "adapter_error");
    assert!(error.contains("answered 500"), "{error}");
    assert_eq!(stub.count(), 3);
    // Each attempt was the same request, seed and all.
    let sent = stub.requests();
    assert!(sent[1] == sent[0] && sent[2] == sent[0]);
    let meter = kernel.meter(SOLVER_NODE).unwrap();
    assert_eq!((meter.effect_dispatches, meter.failed_attempts), (3, 2));

    // It fails twice and then answers: the third attempt is the answer.
    stub.forget();
    stub.tell_next(2, Fault::Status(500));
    let run = send(&kernel, SOLVER_NODE, "sums/sub", "Subtract two numbers.");
    assert_eq!(ended(&kernel, &run), RunStatus::Succeeded);
    assert!(outcome(&kernel, &run).is_usable());
    assert_eq!(stub.count(), 6);
}

#[test]
fn test_4_a_500_is_not_retried_by_a_request_that_asks_for_one_attempt() {
    let dir = tempfile::tempdir().unwrap();
    let stub = coder();
    stub.tell(Fault::Status(500));
    let props = SolverProps::new(small(), sampling());
    let kernel = start(dir.path(), &stub, &InFlight::new(1), 0, &props);
    let run = send(&kernel, SOLVER_NODE, "sums/add", "Add two numbers.");
    assert_eq!(ended(&kernel, &run), RunStatus::Succeeded);
    assert!(
        matches!(outcome(&kernel, &run), Outcome::NoAnswer { kind, .. } if kind == "adapter_error")
    );
    assert_eq!(stub.count(), 1);
}

#[test]
fn test_4_a_call_that_never_returns_times_out_at_its_deadline() {
    let dir = tempfile::tempdir().unwrap();
    let stub = coder();
    stub.tell(Fault::Hang);
    let in_flight = InFlight::new(1);
    // A call may take 300 ms from the moment its request is sent.
    let limit = Duration::from_millis(300);
    let props = SolverProps::new(small(), sampling()).with_call_limit(limit);
    let kernel = Kernel::create(
        &KernelConfig::new(dir.path()),
        components(0),
        registry(adapter(&stub, &in_flight, &[small()])),
        support::solo(&props),
    )
    .unwrap();

    let began = Instant::now();
    let run = send(&kernel, SOLVER_NODE, "sums/add", "Add two numbers.");
    assert_eq!(ended(&kernel, &run), RunStatus::Succeeded);
    let took = began.elapsed();
    assert!(took >= limit, "it ended after {took:?}");
    assert!(
        took < limit + Duration::from_secs(5),
        "it ended after {took:?}"
    );

    let Outcome::NoAnswer { kind, error } = outcome(&kernel, &run) else {
        panic!("a call that never returned gave an answer");
    };
    assert_eq!(kind, "adapter_error");
    assert!(error.contains("no answer within 300 ms"), "{error}");
    // The call was given up for good: its connection is closed and its
    // place among the calls in flight is free.
    assert!(eventually(|| stub.hung_up_on() == 1 && stub.in_hand() == 0));
    assert_eq!(in_flight.now(), 0);
    // The time on the meter is the limit, near enough.
    let wall = kernel.meter(SOLVER_NODE).unwrap().counters[WALL_MS];
    assert!((300..2_000).contains(&wall), "{wall}");

    // The next call gets the place.
    stub.forget();
    let run = send(&kernel, SOLVER_NODE, "sums/sub", "Subtract two numbers.");
    assert_eq!(ended(&kernel, &run), RunStatus::Succeeded);
    assert!(outcome(&kernel, &run).is_usable());
}

// 5. The limit on calls in flight holds across several nodes.
#[test]
fn test_5_the_limit_on_calls_in_flight_holds_across_several_nodes() {
    let dir = tempfile::tempdir().unwrap();
    let stub = coder();
    // Long enough that five tasks sent together overlap, however the
    // machine is loaded.
    stub.answer_after(Duration::from_millis(400));
    let in_flight = InFlight::new(2);
    let props = SolverProps::new(small(), sampling());
    let solvers = ["one", "two", "three", "four", "five"];
    let kernel = Kernel::create(
        &KernelConfig::new(dir.path()),
        components(0),
        registry(adapter(&stub, &in_flight, &[small()])),
        several(&solvers, &props),
    )
    .unwrap();

    // Five nodes are each given a task at once.
    let runs: Vec<RunId> = solvers
        .iter()
        .map(|node| send(&kernel, node, &format!("set/{node}"), "Add two numbers."))
        .collect();
    for run in &runs {
        assert_eq!(ended(&kernel, run), RunStatus::Succeeded);
        assert!(outcome(&kernel, run).is_usable());
    }

    // Never more than two calls were out, at the adapter or at the
    // server, and two were out together.
    assert_eq!(stub.count(), 5);
    assert_eq!(stub.most_at_once(), 2);
    assert_eq!(in_flight.most_at_once(), 2);
    assert_eq!(in_flight.now(), 0);
    // The calls that had to wait say how long they waited: three of
    // the five waited for at least one answer before theirs.
    let meters: Vec<_> = solvers
        .iter()
        .map(|node| kernel.meter(node).unwrap().counters)
        .collect();
    let waited: u64 = meters.iter().map(|counters| counters[QUEUED_MS]).sum();
    assert!(waited >= 400, "{waited}: {meters:?}");
    // And the time each call took is its own, not its wait as well.
    assert!(
        meters
            .iter()
            .all(|counters| (400..1_500).contains(&counters[WALL_MS])),
        "{meters:?}"
    );
    assert_eq!(kernel.meter(ANSWERS).unwrap().activations, 5);
}

// 6. A recorded run replayed on a branch makes no call to the server.
#[test]
fn test_6_a_recorded_run_replayed_on_a_branch_makes_no_call_to_the_server() {
    let dir = tempfile::tempdir().unwrap();
    let parent = dir.path().join("first");
    let stub = coder();
    let props = SolverProps::new(small(), sampling());
    let first = start(&parent, &stub, &InFlight::new(1), 5, &props);
    let runs: Vec<RunId> = ["Add two numbers.", "Reverse a string."]
        .iter()
        .enumerate()
        .map(|(at, text)| {
            let run = send(&first, SOLVER_NODE, &format!("set/{at}"), text);
            assert_eq!(ended(&first, &run), RunStatus::Succeeded);
            run
        })
        .collect();
    assert_eq!(stub.count(), 2);

    let root = dir.path().join("replay");
    let replay = replay_on_a_branch(
        &parent,
        &root,
        &BranchPlan::new("replay", runs.clone()),
        &stub,
        5,
    );

    // The server heard nothing more.
    assert_eq!(stub.count(), 2);
    // Every call was settled from the recording, and the replay
    // reproduced it, by the kernel's own check: from the kernel that ran
    // it, and from the two stores.
    assert!(settled(&replay.log().unwrap())
        .iter()
        .all(|source| *source == EffectSource::Reused));
    let followed = replay.followed().unwrap();
    assert!(followed.reproduced(), "{:?}", followed.difference);
    assert!(Branch::check_reproduction(&parent, &root)
        .unwrap()
        .reproduced());
    for run in &runs {
        assert_eq!(replay.run_status(run), Some(RunStatus::Succeeded));
        assert_eq!(outcome(&replay, run), outcome(&first, run));
    }
    // What the reused calls counted is on the branch's meter, marked as
    // reused: tokens and times both.
    let meter = replay.meter(SOLVER_NODE).unwrap();
    let recorded = first.meter(SOLVER_NODE).unwrap();
    assert_eq!(meter.reused_calls, 2);
    assert_eq!(meter.counters, recorded.counters);
    assert_eq!(meter.reused_counters, recorded.counters);
    let _ = PATIENCE;
}
