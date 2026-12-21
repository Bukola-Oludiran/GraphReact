//! Reading outcomes from a log: only what a collector has taken, and
//! only the run asked about.

mod support;

use graphreact_lab::{outcomes_of, InFlight, Outcome, SolverProps, ANSWER};
use graphreact_persistence::RunStatus;
use support::{coder, ended, eventually, sampling, send, small, start, ANSWERS, SOLVER_NODE};

#[test]
fn an_outcome_still_on_its_way_to_the_collector_is_not_there_yet() {
    let dir = tempfile::tempdir().unwrap();
    let stub = coder();
    let props = SolverProps::new(small(), sampling());
    let kernel = start(dir.path(), &stub, &InFlight::new(1), 0, &props);

    // The collector is stopped, so what the solver sends it waits.
    kernel.pause_node(ANSWERS).unwrap();
    let run = send(&kernel, SOLVER_NODE, "set/waiting", "Add two numbers.");
    assert!(eventually(|| {
        kernel
            .meter(SOLVER_NODE)
            .is_some_and(|meter| meter.activations == 2)
    }));
    assert_eq!(kernel.mailbox_len(ANSWERS), 1);
    assert!(outcomes_of(&kernel.log().unwrap(), &run).is_empty());
    assert_ne!(kernel.run_status(&run), Some(RunStatus::Succeeded));

    // Once the collector has taken it, it is the run's outcome.
    kernel.resume_node(ANSWERS).unwrap();
    assert_eq!(ended(&kernel, &run), RunStatus::Succeeded);
    let outcomes = outcomes_of(&kernel.log().unwrap(), &run);
    assert_eq!(outcomes.len(), 1);
    assert_eq!(
        (outcomes[0].from.as_str(), outcomes[0].to.as_str()),
        (SOLVER_NODE, ANSWERS)
    );
    assert_eq!(outcomes[0].outcome.message_type(), ANSWER);
}

#[test]
fn a_run_is_given_its_own_outcome_and_no_other_runs() {
    let dir = tempfile::tempdir().unwrap();
    let stub = coder();
    let props = SolverProps::new(small(), sampling());
    let kernel = start(dir.path(), &stub, &InFlight::new(1), 0, &props);
    let first = send(&kernel, SOLVER_NODE, "set/a", "Add two numbers.");
    assert_eq!(ended(&kernel, &first), RunStatus::Succeeded);
    let second = send(&kernel, SOLVER_NODE, "set/b", "Reverse a string, slowly.");
    assert_eq!(ended(&kernel, &second), RunStatus::Succeeded);

    let log = kernel.log().unwrap();
    let (of_first, of_second) = (outcomes_of(&log, &first), outcomes_of(&log, &second));
    assert_eq!((of_first.len(), of_second.len()), (1, 1));
    assert_ne!(of_first[0].message, of_second[0].message);
    let (Outcome::Answer { text: a }, Outcome::Answer { text: b }) =
        (&of_first[0].outcome, &of_second[0].outcome)
    else {
        panic!("both tasks were answered");
    };
    assert!(a.contains("Add two numbers.") && b.contains("Reverse a string, slowly."));
}
