//! The model adapter against the stub server, beyond the acceptance
//! tests: which failures are tried again, the limit on a call and the
//! wait for a place, a call that is cancelled, what the kernel is told
//! of the deadline, what a model thought, the context it ran with, and
//! the tools a request can carry.

mod support;

use std::time::Duration;

use graphreact_kernel::{Kernel, KernelConfig};
use graphreact_lab::stub::{Fault, Stub, StubAnswer};
use graphreact_lab::{
    ChatAnswer, ChatMessage, ChatRequest, Counted, InFlight, ModelAdapter, ModelIdentity, Outcome,
    Sampling, Seeds, SolverProps, ToolCall, ToolList, Why, ANSWER_TOKENS, CHAT, COMPLETION_TOKENS,
    DEFAULT_DECLARED_DEADLINE, MODEL, PROMPT_TOKENS, QUEUED_MS, THINKING_TOKENS, WALL_MS,
};
use graphreact_persistence::{
    DurableEffectAdapter, EffectId, EffectReport, MessageId, RunId, RunStatus, RuntimeRecordV1,
};
use serde_json::json;
use support::{
    adapter, code_for, coder, components, ended, eventually, outcome, registry, requests_in,
    sampling, send, several, small, start, SOLVER_NODE,
};

/// A kernel whose solver asks for `attempts` at each call, a moment
/// apart.
fn retrying(stub: &Stub, attempts: u32) -> (tempfile::TempDir, Kernel) {
    let dir = tempfile::tempdir().unwrap();
    let props = SolverProps::new(small(), sampling()).retrying(attempts, Duration::from_millis(5));
    let kernel = start(dir.path(), stub, &InFlight::new(1), 0, &props);
    (dir, kernel)
}

fn ask(kernel: &Kernel, name: &str) -> RunId {
    let run = send(kernel, SOLVER_NODE, name, "Add two numbers.");
    assert_eq!(ended(kernel, &run), RunStatus::Succeeded);
    run
}

#[test]
fn a_408_a_425_and_a_429_say_try_again_and_are_tried_again() {
    let stub = coder();
    let (_dir, kernel) = retrying(&stub, 2);
    for (at, status) in [408, 425, 429].into_iter().enumerate() {
        stub.tell_next(1, Fault::Status(status));
        let run = ask(&kernel, &format!("set/{status}"));
        assert!(outcome(&kernel, &run).is_usable(), "{status}");
        // The call that failed, and the one that answered.
        assert_eq!(stub.count(), 2 * (at + 1), "{status}");
    }
    assert_eq!(kernel.meter(SOLVER_NODE).unwrap().failed_attempts, 3);
}

#[test]
fn every_other_4xx_is_final_however_many_attempts_were_asked_for() {
    let stub = coder();
    let (_dir, kernel) = retrying(&stub, 4);
    for (at, status) in [401, 403, 404, 422].into_iter().enumerate() {
        stub.forget();
        stub.tell(Fault::Status(status));
        let run = ask(&kernel, &format!("set/{status}"));
        let Outcome::NoAnswer { kind, error } = outcome(&kernel, &run) else {
            panic!("a {status} gave an answer");
        };
        assert_eq!(kind, "final_failure", "{status}");
        assert!(error.contains(&format!("answered {status}")), "{error}");
        assert_eq!(stub.count(), at + 1, "{status}");
    }
    assert_eq!(kernel.meter(SOLVER_NODE).unwrap().failed_attempts, 0);
}

#[test]
fn a_reply_that_is_not_a_chat_completion_is_a_failure_that_is_tried_again() {
    let stub = coder();
    let (_dir, kernel) = retrying(&stub, 2);
    stub.tell_next(1, Fault::Garbage);
    let run = ask(&kernel, "set/garbage");
    assert!(outcome(&kernel, &run).is_usable());
    assert_eq!(stub.count(), 2);

    // With no attempt left it is a failure, and not a final one.
    stub.tell(Fault::Garbage);
    let run = ask(&kernel, "set/garbage-again");
    let Outcome::NoAnswer { kind, error } = outcome(&kernel, &run) else {
        panic!("garbage gave an answer");
    };
    assert_eq!(kind, "adapter_error");
    assert!(error.contains("not a chat completion"), "{error}");
    assert_eq!(stub.count(), 4);
}

#[test]
fn a_dropped_connection_is_a_failure_that_is_tried_again() {
    let stub = coder();
    let (_dir, kernel) = retrying(&stub, 3);
    stub.tell_next(2, Fault::Drop);
    let run = ask(&kernel, "set/dropped");
    assert!(outcome(&kernel, &run).is_usable());
    assert_eq!(stub.count(), 3);
    assert_eq!(kernel.meter(SOLVER_NODE).unwrap().failed_attempts, 2);
}

#[test]
fn a_server_that_is_not_there_is_a_failure_that_is_tried_again() {
    // A port nothing listens on, and that no stub of another test can
    // be given meanwhile: one only the system may take.
    let nowhere = "http://127.0.0.1:1/v1".to_owned();
    let dir = tempfile::tempdir().unwrap();
    let props = SolverProps::new(small(), sampling()).retrying(2, Duration::from_millis(5));
    let adapter = graphreact_lab::ModelAdapter::new(InFlight::new(1))
        .with_model(small(), &nowhere)
        .unwrap();
    let kernel = Kernel::create(
        &KernelConfig::new(dir.path()),
        components(0),
        registry(adapter),
        support::solo(&props),
    )
    .unwrap();
    let run = ask(&kernel, "set/nowhere");
    let Outcome::NoAnswer { kind, error } = outcome(&kernel, &run) else {
        panic!("nothing gave an answer");
    };
    assert_eq!(kind, "adapter_error");
    assert!(error.contains("could not connect"), "{error}");
    let meter = kernel.meter(SOLVER_NODE).unwrap();
    assert_eq!((meter.effect_dispatches, meter.failed_attempts), (2, 1));
}

#[test]
fn a_model_the_host_named_no_endpoint_for_is_a_final_failure_and_nothing_is_sent() {
    let stub = coder();
    let dir = tempfile::tempdir().unwrap();
    // The structure names one model. The adapter was told of another.
    let props = SolverProps::new(ModelIdentity::named("stub-small"), sampling())
        .retrying(3, Duration::from_millis(5));
    let kernel = Kernel::create(
        &KernelConfig::new(dir.path()),
        components(0),
        registry(adapter(&stub, &InFlight::new(1), &[small()])),
        support::solo(&props),
    )
    .unwrap();
    let run = ask(&kernel, "set/unknown");
    let Outcome::NoAnswer { kind, error } = outcome(&kernel, &run) else {
        panic!("an unknown model gave an answer");
    };
    // The same name with no digest is not the same model.
    assert_eq!(kind, "final_failure");
    assert!(
        error.contains("no endpoint for model `stub-small`"),
        "{error}"
    );
    assert_eq!(stub.count(), 0);
}

#[test]
fn a_call_does_not_time_out_while_it_waits_for_a_place() {
    let stub = coder();
    stub.answer_after(Duration::from_millis(350));
    let in_flight = InFlight::new(1);
    let props = SolverProps::new(small(), sampling()).with_call_limit(Duration::from_millis(500));
    let solvers = ["one", "two", "three"];
    let dir = tempfile::tempdir().unwrap();
    // A call may take half a second once it is sent. The third of three
    // waits longer than that for its place.
    let kernel = Kernel::create(
        &KernelConfig::new(dir.path()),
        components(0),
        registry(adapter(&stub, &in_flight, &[small()])),
        several(&solvers, &props),
    )
    .unwrap();
    let runs: Vec<RunId> = solvers
        .iter()
        .map(|node| send(&kernel, node, &format!("set/{node}"), "Add two numbers."))
        .collect();
    for run in &runs {
        assert_eq!(ended(&kernel, run), RunStatus::Succeeded);
        assert!(outcome(&kernel, run).is_usable());
    }
    let meters: Vec<_> = solvers
        .iter()
        .map(|node| kernel.meter(node).unwrap().counters)
        .collect();
    let longest_wait = meters
        .iter()
        .map(|counters| counters[QUEUED_MS])
        .max()
        .unwrap();
    assert!(longest_wait >= 500, "{meters:?}");
    assert!(
        meters.iter().all(|counters| counters[WALL_MS] < 500),
        "{meters:?}"
    );
    assert_eq!((stub.count(), stub.most_at_once()), (3, 1));
}

#[test]
fn the_kernel_is_told_the_long_deadline_and_it_is_recorded_with_each_request() {
    let stub = coder();
    let (_dir, kernel) = retrying(&stub, 1);
    let run = ask(&kernel, "set/deadline");
    assert!(outcome(&kernel, &run).is_usable());
    let deadlines: Vec<Option<u64>> = kernel
        .log()
        .unwrap()
        .iter()
        .filter_map(|record| match record {
            RuntimeRecordV1::ActivationCommitted(commit) => Some(commit),
            _ => None,
        })
        .flat_map(|commit| &commit.effect_intents)
        .filter(|intent| intent.adapter == MODEL)
        .map(|intent| intent.deadline_ms)
        .collect();
    let a_day = u64::try_from(DEFAULT_DECLARED_DEADLINE.as_millis()).unwrap();
    assert_eq!(deadlines, [Some(a_day)]);
    assert_eq!(a_day, 86_400_000);
}

#[test]
fn cancelling_a_run_stops_its_call_and_gives_its_place_back() {
    let stub = coder();
    stub.tell(Fault::Hang);
    let in_flight = InFlight::new(1);
    let dir = tempfile::tempdir().unwrap();
    let props = SolverProps::new(small(), sampling());
    let kernel = start(dir.path(), &stub, &in_flight, 0, &props);
    let run = send(&kernel, SOLVER_NODE, "set/cancelled", "Add two numbers.");
    assert!(eventually(|| stub.in_hand() == 1));
    assert_eq!(in_flight.now(), 1);

    kernel.cancel_run(&run).unwrap();
    assert_eq!(ended(&kernel, &run), RunStatus::Cancelled);
    // The adapter was asked to stop the call, and did: the connection is
    // closed and the place is free, long before the limit on a call.
    assert!(eventually(|| stub.hung_up_on() == 1 && in_flight.now() == 0));

    // The place goes to the next call.
    stub.forget();
    let run = send(&kernel, SOLVER_NODE, "set/next", "Subtract two numbers.");
    assert_eq!(ended(&kernel, &run), RunStatus::Succeeded);
    assert!(outcome(&kernel, &run).is_usable());
}

#[test]
fn an_endpoint_that_counts_no_tokens_still_answers_and_no_tokens_are_metered() {
    let stub = Stub::start(|_| StubAnswer::text("```\nx = 1\n```").uncounted());
    let (_dir, kernel) = retrying(&stub, 1);
    let run = ask(&kernel, "set/uncounted");
    assert_eq!(
        outcome(&kernel, &run),
        Outcome::Answer {
            text: "x = 1\n".into()
        }
    );
    let counters = kernel.meter(SOLVER_NODE).unwrap().counters;
    assert!(!counters.contains_key(PROMPT_TOKENS) && !counters.contains_key(COMPLETION_TOKENS));
    assert!(counters.contains_key(WALL_MS) && counters.contains_key(QUEUED_MS));
}

#[test]
fn a_call_under_another_limit_is_made_afresh_on_a_branch() {
    use graphreact_kernel::{Branch, BranchPlan, Changeset};
    use graphreact_persistence::EffectAdapterRegistry;
    let dir = tempfile::tempdir().unwrap();
    let stub = coder();
    let parent = dir.path().join("first");
    let under = |limit: u64| {
        SolverProps::new(small(), sampling()).with_call_limit(Duration::from_secs(limit))
    };
    let first = start(&parent, &stub, &InFlight::new(1), 0, &under(60));
    let run = ask(&first, "set/limit");
    assert_eq!(stub.count(), 1);
    // The limit is in the request the log holds.
    let asked = support::requests_in(&first.log().unwrap());
    assert_eq!(asked[0]["call_limit_ms"], 60_000);

    let replay = |name: &str, limit: u64| {
        let root = dir.path().join(name);
        // The change under test: the same node, under another limit.
        let change = Changeset::between(&support::solo(&under(60)), &support::solo(&under(limit)));
        Branch::create(
            &parent,
            &root,
            &BranchPlan::new(name, [run.clone()]).with_changeset(change),
        )
        .unwrap();
        let kernel = Branch::open(
            &KernelConfig::new(&root),
            &parent,
            components(0),
            registry(adapter(&stub, &InFlight::new(1), &[small()])),
            EffectAdapterRegistry::default(),
        )
        .unwrap();
        kernel.replay().unwrap();
        assert_eq!(kernel.run_status(&run), Some(RunStatus::Succeeded));
        kernel
    };
    // Under the same limit the request is the same, and is reused.
    let same = replay("same", 60);
    assert_eq!(stub.count(), 1);
    assert_eq!(same.meter(SOLVER_NODE).unwrap().reused_calls, 1);
    // Under another the call is made again, though the model would
    // answer the same.
    let other = replay("other", 120);
    assert_eq!(stub.count(), 2);
    assert_eq!(other.meter(SOLVER_NODE).unwrap().reused_calls, 0);
    assert_eq!(
        support::requests_in(&other.log().unwrap())[0]["call_limit_ms"],
        120_000
    );
    assert_eq!(stub.requests()[0], stub.requests()[1]);
    assert_eq!(outcome(&other, &run), outcome(&first, &run));
}

#[test]
fn a_request_that_allows_a_call_no_time_is_a_final_failure_and_nothing_is_sent() {
    let stub = coder();
    let dir = tempfile::tempdir().unwrap();
    let props = SolverProps::new(small(), sampling())
        .with_call_limit(Duration::ZERO)
        .retrying(3, Duration::from_millis(5));
    let kernel = start(dir.path(), &stub, &InFlight::new(1), 0, &props);
    let run = ask(&kernel, "set/no-time");
    let Outcome::NoAnswer { kind, error } = outcome(&kernel, &run) else {
        panic!("a call with no time gave an answer");
    };
    assert_eq!(kind, "final_failure");
    assert!(error.contains("no time at all"), "{error}");
    assert_eq!(stub.count(), 0);
    assert_eq!(kernel.meter(SOLVER_NODE).unwrap().effect_dispatches, 1);
}

/// A stub of a model that thinks before it answers unless it is told
/// not to, as Qwen does under Ollama: five words of thought, given
/// apart from the answer and counted in with it.
fn thinker() -> Stub {
    Stub::start(|request| {
        let answer = StubAnswer::text(code_for(request));
        if request["reasoning_effort"] == "none" {
            answer
        } else {
            answer.thinking("first one then the other")
        }
    })
}

/// The model's answers in a log, as the adapter recorded them.
fn answers_in(log: &[RuntimeRecordV1]) -> Vec<ChatAnswer> {
    log.iter()
        .filter_map(|record| match record {
            RuntimeRecordV1::EffectCompleted {
                result_message: Some(message),
                ..
            } => ChatAnswer::from_result(&message.payload).ok(),
            _ => None,
        })
        .collect()
}

/// Put one task to `stub` under `settings`, and give the kernel that
/// did it.
fn asked_under(stub: &Stub, settings: Sampling) -> (tempfile::TempDir, Kernel, RunId) {
    let dir = tempfile::tempdir().unwrap();
    let props = SolverProps::new(small(), settings);
    let kernel = start(dir.path(), stub, &InFlight::new(1), 0, &props);
    let run = ask(&kernel, "set/thinking");
    (dir, kernel, run)
}

#[test]
fn how_much_to_think_is_stated_in_every_request_and_a_model_told_not_to_does_not() {
    let stub = thinker();
    let (_dir, kernel, run) = asked_under(&stub, sampling());
    assert!(outcome(&kernel, &run).is_usable());
    // It is in the request the log holds, and in what was sent.
    let log = kernel.log().unwrap();
    assert_eq!(requests_in(&log)[0]["settings"]["reasoning_effort"], "none");
    assert_eq!(stub.requests()[0]["reasoning_effort"], "none");
    // Nothing was thought, and every token is the answer's.
    let answer = &answers_in(&log)[0];
    assert_eq!(answer.thinking, "");
    let counters = kernel.meter(SOLVER_NODE).unwrap().counters;
    assert_eq!(counters[THINKING_TOKENS], 0);
    assert_eq!(counters[ANSWER_TOKENS], counters[COMPLETION_TOKENS]);
    assert!(counters[COMPLETION_TOKENS] > 0);
}

#[test]
fn what_a_model_thought_is_kept_in_the_log_and_its_tokens_are_a_counter_of_their_own() {
    let stub = thinker();
    let thinking = Sampling {
        reasoning_effort: "high".into(),
        ..sampling()
    };
    let (_dir, kernel, run) = asked_under(&stub, thinking);
    assert_eq!(stub.requests()[0]["reasoning_effort"], "high");
    // The thinking is no part of the answer, which is still one block.
    assert!(outcome(&kernel, &run).is_usable());
    let answer = &answers_in(&kernel.log().unwrap())[0];
    assert_eq!(answer.thinking, "first one then the other");
    assert!(!answer.content.contains("first one then the other"));
    // The stub counted the two together, as Ollama does. The reply was
    // asked for as a stream, and the thinking is the pieces of thinking
    // it brought: five, one for each of the stub's tokens. The result
    // says that is how, and the two counters come to what the endpoint
    // counted.
    assert_eq!(stub.requests()[0]["stream"], true);
    assert_eq!(
        stub.requests()[0]["stream_options"],
        json!({"include_usage": true})
    );
    let usage = answer.usage.unwrap();
    assert_eq!(usage.thinking_counted, Counted::ByPieces);
    assert_eq!(usage.thinking_pieces, Some(5));
    assert_eq!(usage.tokens_in_no_piece(), Some(0));
    let counters = kernel.meter(SOLVER_NODE).unwrap().counters;
    assert_eq!(counters[THINKING_TOKENS], 5);
    assert_eq!(counters[ANSWER_TOKENS], counters[COMPLETION_TOKENS] - 5);
    assert_eq!(counters[THINKING_TOKENS], usage.thinking_tokens);
}

#[test]
fn tokens_that_come_in_no_piece_make_the_count_of_thinking_an_estimate_and_are_given_beside_it() {
    // An endpoint whose model writes three marks that are no text: two
    // around its thinking and one at its end. It counts them, and
    // sends no piece for them.
    let stub = Stub::start(|request| {
        StubAnswer::text(code_for(request))
            .thinking("first one then the other")
            .unspoken(3)
    });
    let (_dir, kernel, _run) = asked_under(&stub, sampling());
    let usage = answers_in(&kernel.log().unwrap())[0].usage.unwrap();
    // Fewer pieces than tokens: a piece is not a token, so the count
    // is shared out by the pieces of each and is no longer exact.
    assert_eq!(usage.thinking_counted, Counted::ByShareOfPieces);
    assert!(!usage.thinking_counted.is_exact());
    assert_eq!(usage.thinking_pieces, Some(5));
    assert_eq!(usage.tokens_in_no_piece(), Some(3));
    let pieces = usage.thinking_pieces.unwrap() + usage.answer_pieces.unwrap();
    assert_eq!(pieces + 3, usage.completion_tokens);
    // The five pieces of thinking, and their share of the three.
    let shared = (usage.completion_tokens * 5 + pieces / 2) / pieces;
    assert_eq!(usage.thinking_tokens, shared);
    assert!((5..=8).contains(&usage.thinking_tokens));
    let counters = kernel.meter(SOLVER_NODE).unwrap().counters;
    assert_eq!(
        counters[THINKING_TOKENS] + counters[ANSWER_TOKENS],
        counters[COMPLETION_TOKENS]
    );
}

#[test]
fn an_endpoint_that_packs_its_pieces_is_seen_and_its_count_of_thinking_is_an_estimate() {
    // Two tokens to a piece: the five words of thought come as three
    // pieces. The result holds what shows it, far more tokens than
    // pieces, and says the count is shared out.
    let stub = Stub::start(|request| {
        StubAnswer::text(code_for(request))
            .thinking("first one then the other")
            .packed(2)
    });
    let (_dir, kernel, _run) = asked_under(&stub, sampling());
    let usage = answers_in(&kernel.log().unwrap())[0].usage.unwrap();
    assert_eq!(usage.thinking_counted, Counted::ByShareOfPieces);
    assert_eq!(usage.thinking_pieces, Some(3));
    let pieces = usage.thinking_pieces.unwrap() + usage.answer_pieces.unwrap();
    assert_eq!(
        usage.tokens_in_no_piece(),
        Some(usage.completion_tokens - pieces)
    );
    assert!(usage.tokens_in_no_piece().unwrap() >= 2);
    // Shared by pieces, the thinking comes near its true five, where
    // its pieces alone would have said three.
    assert!((4..=6).contains(&usage.thinking_tokens), "{usage:?}");
}

#[test]
fn an_endpoint_that_counts_thinking_apart_is_taken_at_its_count() {
    let stub = Stub::start(|request| {
        StubAnswer::text(code_for(request))
            .thinking("first one then the other")
            .counting_thinking()
    });
    let (_dir, kernel, _run) = asked_under(&stub, sampling());
    let answer = &answers_in(&kernel.log().unwrap())[0];
    assert_eq!(answer.usage.unwrap().thinking_counted, Counted::ByEndpoint);
    let counters = kernel.meter(SOLVER_NODE).unwrap().counters;
    // The stub counts a token for each word.
    assert_eq!(counters[THINKING_TOKENS], 5);
    assert_eq!(counters[ANSWER_TOKENS], counters[COMPLETION_TOKENS] - 5);
}

#[test]
fn a_reply_that_ran_out_while_the_model_was_still_thinking_is_cut_off_and_all_thinking() {
    // What stage 1 met: the whole cap gone on thinking, and no answer.
    let stub = Stub::start(|_| {
        StubAnswer::text("")
            .thinking("still working out what to say")
            .cut_off()
    });
    let (_dir, kernel, run) = asked_under(&stub, sampling());
    let Outcome::Unusable { why, reply, .. } = outcome(&kernel, &run) else {
        panic!("a reply with nothing in it was taken for an answer");
    };
    assert_eq!((why, reply.as_str()), (Why::CutOff, ""));
    let answer = &answers_in(&kernel.log().unwrap())[0];
    assert_eq!(answer.thinking, "still working out what to say");
    assert_eq!(answer.usage.unwrap().thinking_counted, Counted::Exactly);
    let counters = kernel.meter(SOLVER_NODE).unwrap().counters;
    assert_eq!(counters[THINKING_TOKENS], 6);
    assert_eq!(counters[ANSWER_TOKENS], 0);
    assert_eq!(counters[COMPLETION_TOKENS], 6);
}

/// A kernel whose adapter was told that the stub is an Ollama server,
/// and so asks it after each call what context the model ran with.
fn on_ollama(stub: &Stub, attempts: u32) -> (tempfile::TempDir, Kernel) {
    stub.as_ollama("0.0.0", &[(small().name.as_str(), "5ma11")]);
    let dir = tempfile::tempdir().unwrap();
    let props = SolverProps::new(small(), sampling()).retrying(attempts, Duration::from_millis(5));
    let adapter = ModelAdapter::new(InFlight::new(1))
        .with_ollama_model(small(), &stub.base_url())
        .unwrap();
    let kernel = Kernel::create(
        &KernelConfig::new(dir.path()),
        components(0),
        registry(adapter),
        several(&[SOLVER_NODE], &props),
    )
    .unwrap();
    (dir, kernel)
}

#[test]
fn the_context_is_stated_in_the_request_and_a_call_answered_under_it_is_an_answer() {
    let stub = coder();
    let (_dir, kernel) = on_ollama(&stub, 1);
    stub.loads_with_context(u64::from(sampling().context_length));
    let run = ask(&kernel, "set/context");
    assert!(outcome(&kernel, &run).is_usable());
    // It is in the request the log holds. It is not sent: an endpoint
    // of this kind has no word for it.
    let request = &requests_in(&kernel.log().unwrap())[0];
    assert_eq!(request["settings"]["context_length"], 4096);
    let sent = &stub.requests()[0];
    for name in ["context_length", "num_ctx", "options"] {
        assert!(sent.get(name).is_none(), "{name}");
    }
}

#[test]
fn a_call_answered_under_another_context_than_its_request_states_is_a_final_failure() {
    let stub = coder();
    let (_dir, kernel) = on_ollama(&stub, 3);
    stub.loads_with_context(2048);
    let run = ask(&kernel, "set/another-context");
    let Outcome::NoAnswer { kind, error } = outcome(&kernel, &run) else {
        panic!("an answer under another context was taken");
    };
    assert_eq!(kind, "final_failure");
    assert!(error.contains("2048") && error.contains("4096"), "{error}");
    // Three attempts were asked for, and it was made once: making it
    // again would get the same.
    assert_eq!(stub.count(), 1);
    // The time the call took is still counted.
    let counters = kernel.meter(SOLVER_NODE).unwrap().counters;
    assert!(counters.contains_key(WALL_MS) && counters.contains_key(QUEUED_MS));
}

#[test]
fn a_runtime_that_does_not_say_what_context_it_ran_is_a_failure_that_is_tried_again() {
    let stub = coder();
    let (_dir, kernel) = on_ollama(&stub, 2);
    // By what it says, it has no model loaded.
    let run = ask(&kernel, "set/unsaid");
    let Outcome::NoAnswer { kind, error } = outcome(&kernel, &run) else {
        panic!("an answer under a context nothing vouches for was taken");
    };
    assert_eq!(kind, "adapter_error");
    assert!(error.contains("could not say"), "{error}");
    assert_eq!(stub.count(), 2);
}

#[test]
fn an_adapter_not_told_that_its_server_is_ollama_asks_it_nothing() {
    let stub = coder();
    stub.as_ollama("0.0.0", &[(small().name.as_str(), "5ma11")]);
    stub.loads_with_context(2048);
    let (_dir, kernel) = retrying(&stub, 1);
    let run = ask(&kernel, "set/unasked");
    assert!(outcome(&kernel, &run).is_usable());
}

/// Ask the adapter one request, with no kernel and no node between.
fn ask_directly(adapter: &ModelAdapter, request: &ChatRequest) -> EffectReport {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    runtime.block_on(adapter.execute(
        &EffectId::derived("effect", &["one"]),
        CHAT,
        &request.to_input(),
    ))
}

#[test]
fn a_request_with_tools_reaches_the_endpoint_as_functions_and_its_calls_come_back() {
    // A stub that calls the last tool it was shown, and says so in
    // words where it was shown none.
    let stub = Stub::start(|request| {
        let shown = request["tools"].as_array().and_then(|tools| tools.last());
        match shown.and_then(|tool| tool["function"]["name"].as_str()) {
            Some(name) => StubAnswer::tool_call(name, &json!({"room": "kitchen"})),
            None => StubAnswer::text("no tool was shown"),
        }
    });
    let adapter = adapter(&stub, &InFlight::new(1), &[small()]);
    let seed = Seeds::with_offset(0).seed_of(&MessageId::derived("message", &["m"]));
    let plain = ChatRequest::new(
        small(),
        sampling(),
        vec![ChatMessage::user("turn on the kitchen light")],
        seed,
        Duration::from_secs(30),
    );
    let tools = concat!(
        r#"[{"name":"start_vacuum","description":"Start the robot vacuum cleaner.","parameters":{"type":"object","properties":{}}},"#,
        r#"{"name":"turn_on_light","description":"Turn on the light in a room.","parameters":{"type":"object","properties":{"room":{"type":"string"}},"required":["room"]}}]"#
    );
    let with_tools = plain.clone().with_tools(ToolList::read(tools).unwrap());

    let report = ask_directly(&adapter, &with_tools);
    let answer = ChatAnswer::from_result(&report.result.clone().unwrap()).unwrap();
    assert_eq!(
        answer.tool_calls,
        [ToolCall {
            name: "turn_on_light".to_owned(),
            arguments: "{\"room\":\"kitchen\"}".to_owned(),
        }]
    );
    assert_eq!(answer.content, "");
    assert_eq!(answer.finish_reason, "tool_calls");
    assert!(report.counters[PROMPT_TOKENS] > 0);
    // What the endpoint was sent: each tool as a function, in the
    // order of the list, and no word on whether to call one.
    let sent = stub.requests();
    let names: Vec<&str> = sent[0]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|tool| {
            assert_eq!(tool["type"], "function");
            tool["function"]["name"].as_str().unwrap()
        })
        .collect();
    assert_eq!(names, ["start_vacuum", "turn_on_light"]);
    assert_eq!(
        sent[0]["tools"][1]["function"]["parameters"]["required"],
        json!(["room"])
    );
    assert!(sent[0].get("tool_choice").is_none());

    // The same request again is answered the same way.
    let again = ask_directly(&adapter, &with_tools);
    assert_eq!(again.result, report.result);

    // Without tools nothing of tools is sent, and the answer has no
    // call and is written as answers were.
    let report = ask_directly(&adapter, &plain);
    let result = report.result.unwrap();
    let answer = ChatAnswer::from_result(&result).unwrap();
    assert_eq!(answer.content, "no tool was shown");
    assert!(answer.tool_calls.is_empty());
    assert!(result.get("tool_calls").is_none());
    assert!(stub.requests()[2].get("tools").is_none());
}
