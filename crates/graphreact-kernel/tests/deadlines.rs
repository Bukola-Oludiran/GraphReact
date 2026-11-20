//! Deadlines on effects: a call that does not come back in time is
//! settled as timed out, and what it does afterwards is not lost.

mod support;

use std::time::Duration;

use graphreact_kernel::{Kernel, KernelConfig};
use graphreact_persistence::{EffectOutcome, EffectSource, RunStatus, RuntimeRecordV1, TIMED_OUT};
use serde_json::json;
use support::{
    bench, bench_floor, desk_registry, eventually, noted, AnswerOnDrop, Desk, PATIENCE,
    REVIEW_TOKENS,
};

fn start() -> (tempfile::TempDir, Kernel, Desk, AnswerOnDrop) {
    let desk = Desk::default();
    let components = bench();
    let dir = tempfile::tempdir().unwrap();
    let kernel = Kernel::create(
        &KernelConfig::new(dir.path()),
        components.clone(),
        desk_registry(&desk),
        bench_floor(&components, (1, 100), (1, 100)),
    )
    .unwrap();
    let guard = AnswerOnDrop(desk.clone());
    (dir, kernel, desk, guard)
}

fn completions(kernel: &Kernel) -> Vec<(EffectOutcome, EffectSource, bool)> {
    kernel
        .log()
        .unwrap()
        .into_iter()
        .filter_map(|record| match record {
            RuntimeRecordV1::EffectCompleted {
                outcome,
                source,
                result_message,
                ..
            } => Some((outcome, source, result_message.is_some())),
            _ => None,
        })
        .collect()
}

#[test]
fn a_call_that_does_not_come_back_in_time_is_settled_as_timed_out() {
    let (_dir, kernel, desk, _guard) = start();
    // The desk never answers d1. Its review may take 80 ms.
    let slow = kernel
        .send(
            "reviewer",
            "draft",
            json!({ "name": "d1", "deadline_ms": 80 }),
        )
        .unwrap();
    let next = kernel
        .send("reviewer", "draft", json!({ "name": "d2" }))
        .unwrap();
    assert!(desk.wait_asked("d1"));
    assert_eq!(
        desk.asked(),
        ["d1"],
        "the one seat is taken while the call is out"
    );

    // The deadline passes. The reviewer is told, by the error type it
    // named, with the kind that says why.
    assert!(eventually(
        || noted(&kernel, "reviewer", "failed").len() == 1
    ));
    let told = noted(&kernel, "reviewer", "failed").remove(0);
    assert_eq!(told["kind"], TIMED_OUT);

    // It is recorded like any result: one completion, by the kernel.
    let completed = completions(&kernel);
    assert_eq!(completed.len(), 1);
    assert!(
        matches!(&completed[0].0, EffectOutcome::Failed { code, .. } if code == TIMED_OUT),
        "{completed:?}"
    );
    assert_eq!(completed[0].1, EffectSource::Called);
    assert!(completed[0].2, "the result message is in the same record");

    // The run ends, none the worse: a time-out is an answer the node
    // saw. The seat is freed, and the next draft is taken up.
    assert!(kernel.wait_until(PATIENCE, |model| {
        model.run_status(&slow) == Some(RunStatus::Succeeded)
    }));
    assert!(desk.wait_asked("d2"));
    // The adapter was asked to stop the call.
    assert!(eventually(|| desk.cancelled() == 1));
    desk.answer("d2");
    assert!(kernel.wait_until(PATIENCE, |model| {
        model.run_status(&next) == Some(RunStatus::Succeeded)
    }));
}

#[test]
fn a_call_that_comes_back_late_is_discarded_and_what_it_counted_is_metered_as_late() {
    let (_dir, kernel, desk, _guard) = start();
    let run = kernel
        .send(
            "reviewer",
            "draft",
            json!({ "name": "d1", "deadline_ms": 60 }),
        )
        .unwrap();
    assert!(desk.wait_asked("d1"));
    assert!(kernel.wait_until(PATIENCE, |model| {
        model.run_status(&run) == Some(RunStatus::Succeeded)
    }));
    assert_eq!(
        kernel.meter("reviewer").unwrap().counters.get("tokens"),
        None
    );

    // Now the call comes back, with an answer and a count of tokens.
    desk.answer("d1");
    assert!(eventually(|| kernel
        .meter("reviewer")
        .unwrap()
        .late_returns
        == 1));
    // The answer is discarded: the reviewer never sees it, there is no
    // second completion, and the kernel has not stopped.
    assert_eq!(
        noted(&kernel, "reviewer", "reviewed"),
        Vec::<serde_json::Value>::new()
    );
    assert_eq!(completions(&kernel).len(), 1);
    assert_eq!(kernel.fault(), None);
    assert_eq!(kernel.run_status(&run), Some(RunStatus::Succeeded));

    // What it counted is metered, and marked late, for the node and for
    // the run.
    let meter = kernel.meter("reviewer").unwrap();
    assert_eq!(meter.counters.get("tokens"), Some(&REVIEW_TOKENS));
    assert_eq!(meter.late_counters.get("tokens"), Some(&REVIEW_TOKENS));
    let late: Vec<_> = kernel
        .log()
        .unwrap()
        .into_iter()
        .filter_map(|record| match record {
            RuntimeRecordV1::EffectReturnedLate {
                run_id,
                node_id,
                counters,
                source,
                ..
            } => Some((run_id, node_id, counters, source)),
            _ => None,
        })
        .collect();
    assert_eq!(late.len(), 1);
    assert_eq!(late[0].0, run);
    assert_eq!(late[0].1, "reviewer");
    assert_eq!(late[0].2.get("tokens"), Some(&REVIEW_TOKENS));
    assert_eq!(late[0].3, EffectSource::Called);

    // The same figures come back from the log alone.
    let model = graphreact_kernel::read_model(_dir.path()).unwrap();
    let run_meter = model.run_meter(&run).unwrap();
    assert_eq!(run_meter.late_returns, 1);
    assert_eq!(run_meter.late_counters.get("tokens"), Some(&REVIEW_TOKENS));
    assert_eq!(run_meter.counters.get("tokens"), Some(&REVIEW_TOKENS));
    assert_eq!(model.meter("reviewer"), Some(&meter));
}

#[test]
fn a_call_with_no_deadline_is_waited_for_and_one_that_is_in_time_is_not_timed_out() {
    let (_dir, kernel, desk, _guard) = start();
    let patient = kernel
        .send("reviewer", "draft", json!({ "name": "d1" }))
        .unwrap();
    assert!(desk.wait_asked("d1"));
    std::thread::sleep(Duration::from_millis(150));
    assert_eq!(
        completions(&kernel).len(),
        0,
        "no deadline, so nothing gives up"
    );
    desk.answer("d1");
    assert!(kernel.wait_until(PATIENCE, |model| {
        model.run_status(&patient) == Some(RunStatus::Succeeded)
    }));

    // A generous deadline, and an answer well inside it.
    let quick = kernel
        .send(
            "reviewer",
            "draft",
            json!({ "name": "d2", "deadline_ms": 5_000 }),
        )
        .unwrap();
    assert!(desk.wait_asked("d2"));
    desk.answer("d2");
    assert!(kernel.wait_until(PATIENCE, |model| {
        model.run_status(&quick) == Some(RunStatus::Succeeded)
    }));
    let completed = completions(&kernel);
    assert_eq!(completed.len(), 2);
    assert!(completed
        .iter()
        .all(|(outcome, _, _)| matches!(outcome, EffectOutcome::Succeeded(_))));
    assert_eq!(noted(&kernel, "reviewer", "reviewed").len(), 2);
    assert_eq!(kernel.meter("reviewer").unwrap().late_returns, 0);
    assert_eq!(desk.cancelled(), 0);
}
