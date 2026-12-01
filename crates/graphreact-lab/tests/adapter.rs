//! The model adapter against the stub server, beyond the acceptance
//! tests: which failures are tried again, the limit on a call and the
//! wait for a place, a call that is cancelled, and what the kernel is
//! told of the deadline.

mod support;

use std::time::Duration;

use graphreact_kernel::{Kernel, KernelConfig};
use graphreact_lab::stub::{Fault, Stub, StubAnswer};
use graphreact_lab::{
    InFlight, ModelIdentity, Outcome, SolverProps, COMPLETION_TOKENS, DEFAULT_DECLARED_DEADLINE,
    MODEL, PROMPT_TOKENS, QUEUED_MS, WALL_MS,
};
use graphreact_persistence::{RunId, RunStatus, RuntimeRecordV1};
use support::{
    adapter, coder, components, ended, eventually, outcome, registry, sampling, send, several,
    small, start, SOLVER_NODE,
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
    // A port nothing listens on.
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let nowhere = format!("http://{}/v1", listener.local_addr().unwrap());
    drop(listener);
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
