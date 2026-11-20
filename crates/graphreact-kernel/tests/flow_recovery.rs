//! Recovery with work part-way through the flow: mail queued, seats
//! taken, sends waiting to leave, and deadlines running.
//!
//! The crash is staged by copying the store while the kernel is held
//! still, not by killing a process. That is what a crash would leave
//! only because every record is synced to disk as it is written.

mod support;

use std::collections::BTreeMap;
use std::time::Duration;

use graphreact_kernel::{read_model, Kernel, KernelConfig, Model};
use graphreact_persistence::{EffectOutcome, RunStatus, RuntimeRecordV1, TIMED_OUT};
use serde_json::{json, Value};
use support::{
    bench, bench_floor, copy_dir, desk_registry, eventually, noted, AnswerOnDrop, Desk, PATIENCE,
};

/// Who has what, by message id: enough to tell whether two models agree
/// about every seat, every queue and every send that is waiting.
#[derive(Debug, PartialEq)]
struct Picture {
    seats: BTreeMap<String, Vec<(String, u32, bool)>>,
    ready: BTreeMap<String, Vec<String>>,
    queued: BTreeMap<String, Vec<String>>,
    waiting: Vec<(String, String, Option<String>, u64)>,
}

fn picture(model: &Model) -> Picture {
    let nodes = ["builder", "reviewer"];
    let ids = |messages: Vec<&graphreact_persistence::DurableMessage>| {
        messages
            .iter()
            .map(|message| message.id.to_string())
            .collect::<Vec<_>>()
    };
    Picture {
        seats: nodes
            .iter()
            .map(|node| {
                let seats = model
                    .seats(node)
                    .iter()
                    .map(|seat| (seat.item.to_string(), seat.outstanding, seat.held))
                    .collect();
                ((*node).to_owned(), seats)
            })
            .collect(),
        ready: nodes
            .iter()
            .map(|node| {
                let mail = model
                    .mailbox(node)
                    .map(|mail| mail.iter().collect())
                    .unwrap_or_default();
                ((*node).to_owned(), ids(mail))
            })
            .collect(),
        queued: nodes
            .iter()
            .map(|node| ((*node).to_owned(), ids(model.queue(node).collect())))
            .collect(),
        waiting: model
            .waiting_sends()
            .map(|sent| {
                (
                    sent.message.id.to_string(),
                    sent.message.to.clone(),
                    sent.item.as_ref().map(|item| item.item.to_string()),
                    sent.wait_ms,
                )
            })
            .collect(),
    }
}

fn live_picture(kernel: &Kernel) -> Picture {
    let mut taken = None;
    kernel.wait_until(Duration::ZERO, |model| {
        taken = Some(picture(model));
        true
    });
    taken.unwrap()
}

fn strings(values: Vec<Value>) -> Vec<String> {
    values
        .iter()
        .map(|value| value.as_str().unwrap_or_default().to_owned())
        .collect()
}

#[test]
fn a_crash_with_mail_queued_seats_taken_and_a_send_waiting_recovers_exactly() {
    let desk = Desk::default();
    let components = bench();
    let dir = tempfile::tempdir().unwrap();
    // The reviewer has one seat and room for one to wait.
    let kernel = Kernel::create(
        &KernelConfig::new(dir.path()),
        components.clone(),
        desk_registry(&desk),
        bench_floor(&components, (1, 100), (1, 1)),
    )
    .unwrap();
    let _guard = AnswerOnDrop(desk.clone());
    let runs: Vec<_> = ["d1", "d2", "d3", "d4"]
        .iter()
        .map(|name| {
            kernel
                .send("builder", "brief", json!({ "name": name }))
                .unwrap()
        })
        .collect();
    assert!(desk.wait_asked("d1"));
    // d1 is in the reviewer's hand with its call out, d2 is in its
    // queue, d3 is waiting to leave the builder, which keeps its seat
    // for it, and the fourth brief is queued at the builder.
    assert!(eventually(|| live_picture(&kernel).waiting.len() == 1));
    assert!(eventually(
        || !kernel.is_running("builder") && !kernel.is_running("reviewer")
    ));
    let before = live_picture(&kernel);
    assert_eq!(before.seats["reviewer"].len(), 1);
    assert_eq!(before.queued["reviewer"].len(), 1);
    assert_eq!(before.seats["builder"].len(), 1);
    assert_eq!(before.queued["builder"].len(), 1);

    // The crash: the store as it is on disk at this moment.
    let crashed = tempfile::tempdir().unwrap();
    copy_dir(dir.path(), crashed.path());

    // Folding the copied log gives the same seats, queues and waiting
    // send, message for message.
    let folded = read_model(crashed.path()).unwrap();
    assert_eq!(picture(&folded), before);

    // A kernel started on it carries on from there.
    let second_desk = Desk::default();
    let recovered = Kernel::recover(
        &KernelConfig::new(crashed.path()),
        components,
        desk_registry(&second_desk),
    )
    .unwrap();
    let _second_guard = AnswerOnDrop(second_desk.clone());
    // The call that was out is made again; nothing else has moved.
    assert!(second_desk.wait_asked("d1"));
    assert_eq!(live_picture(&recovered), before);

    for name in ["d1", "d2", "d3", "d4"] {
        assert!(second_desk.wait_asked(name));
        second_desk.answer(name);
    }
    assert!(recovered.wait_idle(PATIENCE));
    // Everything was reviewed once, in order.
    assert_eq!(
        strings(noted(&recovered, "reviewer", "reviewed")),
        ["d1", "d2", "d3", "d4"]
    );
    assert_eq!(second_desk.asked(), ["d1", "d2", "d3", "d4"]);
    for run in &runs {
        assert_eq!(recovered.run_status(run), Some(RunStatus::Succeeded));
    }
    // Nothing was delivered twice: every message is the input of at
    // most one activation.
    let mut handled = BTreeMap::new();
    for record in recovered.log().unwrap() {
        if let RuntimeRecordV1::ActivationCommitted(commit) = record {
            *handled
                .entry(commit.input_message_id.to_string())
                .or_insert(0) += 1;
        }
    }
    assert!(handled.values().all(|times| *times == 1), "{handled:?}");
    // 4 briefs, 4 drafts and 4 results.
    assert_eq!(handled.len(), 12);
    assert_eq!(recovered.dead_letters().len(), 0);
}

fn given_up(kernel: &Kernel) -> Vec<u64> {
    kernel
        .log()
        .unwrap()
        .into_iter()
        .filter_map(|record| match record {
            RuntimeRecordV1::SendGivenUp { waited_ms, .. } => Some(waited_ms),
            _ => None,
        })
        .collect()
}

#[test]
fn time_with_no_process_running_does_not_count_toward_a_waiting_send() {
    let desk = Desk::default();
    let components = bench();
    let dir = tempfile::tempdir().unwrap();
    // The reviewer takes one draft and has no room for another to wait.
    let kernel = Kernel::create(
        &KernelConfig::new(dir.path()),
        components.clone(),
        desk_registry(&desk),
        bench_floor(&components, (1, 100), (1, 0)),
    )
    .unwrap();
    let _guard = AnswerOnDrop(desk.clone());
    kernel
        .send("builder", "brief", json!({ "name": "d1" }))
        .unwrap();
    assert!(desk.wait_asked("d1"));
    // This draft may wait 600 ms for room.
    kernel
        .send("builder", "brief", json!({ "name": "d2", "wait_ms": 600 }))
        .unwrap();
    assert!(eventually(|| live_picture(&kernel).waiting.len() == 1));

    let crashed = tempfile::tempdir().unwrap();
    copy_dir(dir.path(), crashed.path());
    // Down for longer than the whole wait.
    std::thread::sleep(Duration::from_millis(800));

    let second_desk = Desk::default();
    let recovered = Kernel::recover(
        &KernelConfig::new(crashed.path()),
        components,
        desk_registry(&second_desk),
    )
    .unwrap();
    let _second_guard = AnswerOnDrop(second_desk.clone());
    // The restart is in the log, with how long the store was down.
    let resumed: Vec<(u64, u64)> = recovered
        .log()
        .unwrap()
        .into_iter()
        .filter_map(|record| match record {
            RuntimeRecordV1::Resumed {
                stopped_at_ms,
                resumed_at_ms,
            } => Some((stopped_at_ms, resumed_at_ms)),
            _ => None,
        })
        .collect();
    assert_eq!(resumed.len(), 1);
    assert!(resumed[0].1 - resumed[0].0 >= 800, "{resumed:?}");

    // The send has not been given up, though more than 600 ms have
    // passed on the clock since it began to wait.
    std::thread::sleep(Duration::from_millis(200));
    assert_eq!(live_picture(&recovered).waiting.len(), 1);
    assert_eq!(given_up(&recovered), Vec::<u64>::new());

    // It is given up once it has waited 600 ms with a process running.
    assert!(eventually(|| given_up(&recovered).len() == 1));
    let waited = given_up(&recovered)[0];
    assert!((600..1_200).contains(&waited), "waited {waited} ms");
}

#[test]
fn a_call_cut_off_by_a_crash_is_made_again_and_timed_from_then() {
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
    let _guard = AnswerOnDrop(desk.clone());
    // The review may take 500 ms, and the desk never answers.
    let run = kernel
        .send(
            "reviewer",
            "draft",
            json!({ "name": "d1", "deadline_ms": 500 }),
        )
        .unwrap();
    assert!(desk.wait_asked("d1"));
    let crashed = tempfile::tempdir().unwrap();
    copy_dir(dir.path(), crashed.path());
    // Down for longer than the deadline.
    std::thread::sleep(Duration::from_millis(700));

    let second_desk = Desk::default();
    let recovered = Kernel::recover(
        &KernelConfig::new(crashed.path()),
        components,
        desk_registry(&second_desk),
    )
    .unwrap();
    let _second_guard = AnswerOnDrop(second_desk.clone());
    // The call is made again, not written off for the time spent down.
    assert!(second_desk.wait_asked("d1"));
    assert!(recovered.wait_until(PATIENCE, |model| {
        model.run_status(&run) == Some(RunStatus::Succeeded)
    }));
    let mut dispatched = Vec::new();
    let mut completed = Vec::new();
    for record in recovered.log().unwrap() {
        match record {
            RuntimeRecordV1::EffectDispatched {
                dispatched_at_ms, ..
            } => dispatched.push(dispatched_at_ms),
            RuntimeRecordV1::EffectCompleted {
                outcome,
                completed_at_ms,
                ..
            } => completed.push((outcome, completed_at_ms)),
            _ => {}
        }
    }
    assert_eq!(
        dispatched.len(),
        2,
        "one dispatch before the crash and one after"
    );
    assert_eq!(completed.len(), 1);
    assert!(matches!(&completed[0].0, EffectOutcome::Failed { code, .. } if code == TIMED_OUT));
    // It was given its full time from the second dispatch.
    assert!(completed[0].1 - dispatched[1] >= 500);
}
