//! Back-pressure: a send to a full node waits and holds its sender's
//! seat, goes in when there is room, and is given up at its deadline.

mod support;

use std::time::Duration;

use graphreact_kernel::{
    ActivationCtx, Changeset, Contract, EdgeSpec, HandlerError, IfFull, Incoming, Kernel,
    KernelConfig, Place, SendDenied, SendError, Structure, Submission,
};
use graphreact_persistence::{RunId, RunStatus, RuntimeRecordV1, WhenFull, SEND_UNDELIVERED};
use serde_json::{json, Value};
use support::{
    bench, bench_floor, desk_registry, eventually, names, note, noted, AnswerOnDrop, Desk, PATIENCE,
};

struct Bench {
    _dir: tempfile::TempDir,
    kernel: Kernel,
    desk: Desk,
    _guard: AnswerOnDrop,
}

/// A bench with the seats and queue limit given for each node.
fn start_with(
    config: impl FnOnce(KernelConfig) -> KernelConfig,
    builder: (u32, u32),
    reviewer: (u32, u32),
) -> Bench {
    let desk = Desk::default();
    let components = bench();
    let dir = tempfile::tempdir().unwrap();
    let kernel = Kernel::create(
        &config(KernelConfig::new(dir.path())),
        components.clone(),
        desk_registry(&desk),
        bench_floor(&components, builder, reviewer),
    )
    .unwrap();
    Bench {
        _guard: AnswerOnDrop(desk.clone()),
        _dir: dir,
        kernel,
        desk,
    }
}

fn start(builder: (u32, u32), reviewer: (u32, u32)) -> Bench {
    start_with(|config| config, builder, reviewer)
}

fn brief(kernel: &Kernel, payload: Value) -> Result<RunId, SendError> {
    kernel.send("builder", "brief", payload)
}

fn named(kernel: &Kernel, name: &str) -> RunId {
    brief(kernel, json!({ "name": name })).unwrap()
}

/// The names of the drafts waiting to get into the reviewer's queue.
fn waiting_to_leave(kernel: &Kernel) -> Vec<String> {
    let mut waiting = Vec::new();
    kernel.wait_until(Duration::ZERO, |model| {
        waiting = names(model.waiting_sends().map(|sent| sent.message.clone()));
        true
    });
    waiting
}

fn queue_of(kernel: &Kernel, node: &str) -> Vec<String> {
    let mut queue = Vec::new();
    kernel.wait_until(Duration::ZERO, |model| {
        queue = names(model.queue(node).cloned());
        true
    });
    queue
}

fn seats_of(kernel: &Kernel, node: &str) -> usize {
    let mut seats = 0;
    kernel.wait_until(Duration::ZERO, |model| {
        seats = model.seats(node).len();
        true
    });
    seats
}

fn strings(values: Vec<Value>) -> Vec<String> {
    values
        .iter()
        .map(|value| value.as_str().unwrap_or_default().to_owned())
        .collect()
}

#[test]
fn a_send_to_a_full_node_waits_and_its_sender_keeps_its_seat_until_it_goes_through() {
    // The reviewer has one seat and room for one to wait.
    let bench = start((1, 100), (1, 1));
    let (kernel, desk) = (&bench.kernel, &bench.desk);
    for name in ["d1", "d2", "d3", "d4"] {
        named(kernel, name);
    }
    assert!(desk.wait_asked("d1"));
    // d1 is in the reviewer's hand and d2 in its queue. d3 has nowhere
    // to go: it waits to leave, and the builder keeps the seat it was
    // working on d3 in. So the fourth brief waits for the builder.
    assert!(eventually(|| waiting_to_leave(kernel) == ["d3"]));
    assert_eq!(queue_of(kernel, "reviewer"), ["d2"]);
    assert_eq!(seats_of(kernel, "builder"), 1);
    assert_eq!(queue_of(kernel, "builder"), ["d4"]);
    assert!(
        !kernel.is_running("builder"),
        "the builder's handler returned long ago"
    );
    assert_eq!(
        strings(noted(kernel, "builder", "sent")),
        ["d1", "d2", "d3"]
    );
    let mut place = None;
    kernel.wait_until(Duration::ZERO, |model| {
        let waiting = model.waiting_sends().next().unwrap();
        place = model
            .place_of(&waiting.message.id)
            .map(|(node, place)| (node.to_owned(), place));
        true
    });
    assert_eq!(place, Some(("reviewer".to_owned(), Place::WaitingToLeave)));

    // The reviewer finishes d1. d2 takes the seat, d3 takes its place in
    // the queue, the builder's seat is freed, and it takes up d4, whose
    // draft waits in turn.
    desk.answer("d1");
    assert!(desk.wait_asked("d2"));
    assert!(eventually(|| waiting_to_leave(kernel) == ["d4"]));
    assert_eq!(queue_of(kernel, "reviewer"), ["d3"]);
    assert_eq!(queue_of(kernel, "builder"), Vec::<String>::new());

    desk.answer_everyone();
    assert!(kernel.wait_idle(PATIENCE));
    // Everything arrived, once, in the order it was sent.
    assert_eq!(desk.asked(), ["d1", "d2", "d3", "d4"]);
    assert_eq!(
        strings(noted(kernel, "reviewer", "reviewed")),
        ["d1", "d2", "d3", "d4"]
    );
    assert_eq!(noted(kernel, "builder", "undelivered"), Vec::<Value>::new());
    assert_eq!(seats_of(kernel, "builder"), 0);
}

#[test]
fn a_send_past_its_deadline_is_given_up_recorded_and_the_sender_told() {
    // No room to wait at the reviewer: it takes a draft only into a seat.
    let bench = start((1, 100), (1, 0));
    let (kernel, desk) = (&bench.kernel, &bench.desk);
    named(kernel, "d1");
    assert!(desk.wait_asked("d1"));
    let run = brief(kernel, json!({ "name": "d2", "wait_ms": 80 })).unwrap();
    assert!(eventually(|| waiting_to_leave(kernel) == ["d2"]));
    assert_eq!(seats_of(kernel, "builder"), 1);

    // The deadline passes with the reviewer still busy.
    assert!(eventually(|| waiting_to_leave(kernel).is_empty()));
    assert!(eventually(
        || noted(kernel, "builder", "undelivered").len() == 1
    ));
    let told = noted(kernel, "builder", "undelivered").remove(0);
    assert_eq!(told["why"], "deadline");
    assert_eq!(told["to"], "reviewer");
    assert_eq!(told["message_type"], "draft");
    assert_eq!(told["payload"]["name"], "d2");
    assert!(
        eventually(|| seats_of(kernel, "builder") == 0),
        "the builder's seat is freed"
    );

    // The record says how long it waited and carries the word sent back.
    let given_up: Vec<_> = kernel
        .log()
        .unwrap()
        .into_iter()
        .filter_map(|record| match record {
            RuntimeRecordV1::SendGivenUp {
                message_id,
                from,
                to,
                waited_ms,
                told,
                ..
            } => Some((message_id, from, to, waited_ms, told)),
            _ => None,
        })
        .collect();
    assert_eq!(given_up.len(), 1);
    let (message_id, from, to, waited_ms, told_message) = &given_up[0];
    assert_eq!((from.as_str(), to.as_str()), ("builder", "reviewer"));
    assert!(*waited_ms >= 80, "waited {waited_ms} ms");
    assert_eq!(told["message_id"], message_id.as_str());
    let told_message = told_message.as_ref().unwrap();
    assert_eq!(told_message.message_type, SEND_UNDELIVERED);
    assert_eq!(told_message.from, graphreact_kernel::FLOW);

    // The sender was told, so the run is none the worse. The draft was
    // never delivered.
    assert!(kernel.wait_until(PATIENCE, |model| model.run_status(&run)
        == Some(RunStatus::Succeeded)));
    desk.answer_everyone();
    assert!(kernel.wait_idle(PATIENCE));
    assert_eq!(desk.asked(), ["d1"]);
    let mut undelivered = Vec::new();
    kernel.wait_until(Duration::ZERO, |model| {
        undelivered = model.undelivered().to_vec();
        true
    });
    assert_eq!(undelivered.len(), 1);
    assert!(undelivered[0].told);
}

#[test]
fn refuse_at_once_is_decided_when_the_activation_commits_and_listed_in_it() {
    let bench = start((1, 100), (1, 0));
    let (kernel, desk) = (&bench.kernel, &bench.desk);
    named(kernel, "d1");
    assert!(desk.wait_asked("d1"));
    let run = brief(kernel, json!({ "name": "d2", "if_full": "refuse" })).unwrap();

    assert!(eventually(
        || noted(kernel, "builder", "undelivered").len() == 1
    ));
    let told = noted(kernel, "builder", "undelivered").remove(0);
    assert_eq!(told["why"], "refused_full");
    assert_eq!(told["payload"]["name"], "d2");
    assert_eq!(
        waiting_to_leave(kernel),
        Vec::<String>::new(),
        "it never waited"
    );
    assert!(kernel.wait_until(PATIENCE, |model| model.run_status(&run)
        == Some(RunStatus::Succeeded)));

    // The refusal is in the commit of the activation that sent it: no
    // message was emitted, and nothing was given up later.
    let log = kernel.log().unwrap();
    let commit = log
        .iter()
        .find_map(|record| match record {
            RuntimeRecordV1::ActivationCommitted(commit)
                if commit.run_id == run && !commit.flow.undelivered.is_empty() =>
            {
                Some(commit.clone())
            }
            _ => None,
        })
        .unwrap();
    assert!(commit.emitted_messages.is_empty());
    assert_eq!(commit.flow.undelivered.len(), 1);
    assert_eq!(commit.flow.undelivered[0].message.payload["name"], "d2");
    assert!(commit.flow.undelivered[0].told.is_some());
    assert!(!log
        .iter()
        .any(|record| matches!(record, RuntimeRecordV1::SendGivenUp { .. })));

    // With room, the same kind of send goes straight in, marked as one
    // that would not have waited.
    desk.answer("d1");
    assert!(kernel.wait_idle(PATIENCE));
    let run = brief(kernel, json!({ "name": "d3", "if_full": "refuse" })).unwrap();
    assert!(desk.wait_asked("d3"));
    let sent = kernel
        .log()
        .unwrap()
        .into_iter()
        .find_map(|record| match record {
            RuntimeRecordV1::ActivationCommitted(commit)
                if commit.run_id == run && !commit.emitted_messages.is_empty() =>
            {
                Some(commit)
            }
            _ => None,
        })
        .unwrap();
    assert_eq!(sent.flow.send_terms, vec![WhenFull::Refuse]);
    assert!(sent.flow.undelivered.is_empty());
}

/// A sender whose contract does not take word of an undelivered send.
fn deaf_bench(deadline: Duration) -> Bench {
    let desk = Desk::default();
    let components = bench().with(
        "Deaf",
        Contract::new().accepts_external(["brief"]).emits(["draft"]),
        |ctx: &mut ActivationCtx<'_>, message: &Incoming| -> Result<(), HandlerError> {
            if message.payload["if_full"] == "refuse" {
                let refused = ctx.emit_with("draft", message.payload.clone(), IfFull::Refuse);
                note(
                    ctx,
                    "errors",
                    json!(matches!(refused, Err(SendDenied::CannotBeTold { .. }))),
                );
            } else {
                ctx.emit("draft", message.payload.clone())?;
            }
            Ok(())
        },
    );
    let structure = Structure::new()
        .with_node(components.node("builder", "Deaf").unwrap())
        .with_node(
            components
                .node("reviewer", "Reviewer")
                .unwrap()
                .with_queue_limit(0),
        )
        .with_edge(EdgeSpec::new("builder", "reviewer", "review").carrying(["draft"]));
    let dir = tempfile::tempdir().unwrap();
    let kernel = Kernel::create(
        &KernelConfig::new(dir.path()).with_send_deadline(deadline),
        components,
        desk_registry(&desk),
        structure,
    )
    .unwrap();
    Bench {
        _guard: AnswerOnDrop(desk.clone()),
        _dir: dir,
        kernel,
        desk,
    }
}

#[test]
fn a_node_that_cannot_be_told_cannot_ask_to_be_refused_and_its_lost_send_fails_the_run() {
    // The kernel's own deadline, set short, applies to a plain send.
    let bench = deaf_bench(Duration::from_millis(60));
    let (kernel, desk) = (&bench.kernel, &bench.desk);
    named(kernel, "d1");
    assert!(desk.wait_asked("d1"));

    // Asking to be refused at once is an error to the handler: there
    // would be no way to tell it.
    brief(kernel, json!({ "name": "d2", "if_full": "refuse" })).unwrap();
    assert!(eventually(
        || noted(kernel, "builder", "errors") == [json!(true)]
    ));

    // A plain send waits, and the deadline recorded with it is the
    // kernel's.
    let run = named(kernel, "d3");
    assert!(eventually(|| waiting_to_leave(kernel) == ["d3"]));
    let terms = kernel
        .log()
        .unwrap()
        .into_iter()
        .find_map(|record| match record {
            RuntimeRecordV1::ActivationCommitted(commit) if commit.run_id == run => {
                Some(commit.flow.send_terms)
            }
            _ => None,
        })
        .unwrap();
    assert_eq!(terms, vec![WhenFull::Wait { for_ms: 60 }]);

    // It is given up with nobody to tell: the message is lost like a
    // dead letter, and the run has failed.
    assert!(kernel.wait_until(PATIENCE, |model| model.run_status(&run)
        == Some(RunStatus::Failed)));
    let told = kernel
        .log()
        .unwrap()
        .into_iter()
        .find_map(|record| match record {
            RuntimeRecordV1::SendGivenUp {
                told,
                resulting_status,
                ..
            } => Some((told, resulting_status)),
            _ => None,
        });
    assert_eq!(told, Some((None, RunStatus::Failed)));
    let dead = kernel.dead_letters();
    assert_eq!(dead.len(), 1);
    assert_eq!(dead[0].run_id, run);
    assert!(dead[0].reason.contains("could not be told"));
    assert!(eventually(|| seats_of(kernel, "builder") == 0));
    desk.answer_everyone();
    assert!(kernel.wait_idle(PATIENCE));
}

#[test]
fn a_send_waiting_for_a_node_that_is_removed_is_dead_lettered_and_its_sender_freed() {
    let bench = start((1, 100), (1, 0));
    let (kernel, desk) = (&bench.kernel, &bench.desk);
    named(kernel, "d1");
    assert!(desk.wait_asked("d1"));
    let run = named(kernel, "d2");
    assert!(eventually(|| waiting_to_leave(kernel) == ["d2"]));
    assert_eq!(seats_of(kernel, "builder"), 1);

    let receipt = kernel
        .door()
        .submit(Submission::new(
            Changeset::new().remove_node("reviewer"),
            "test",
            "take the reviewer out",
        ))
        .unwrap();
    // The draft that never got in is listed in the change record.
    assert_eq!(receipt.dead_lettered.len(), 1);
    assert_eq!(waiting_to_leave(kernel), Vec::<String>::new());
    assert_eq!(seats_of(kernel, "builder"), 0);
    assert!(kernel.wait_until(PATIENCE, |model| model.run_status(&run)
        == Some(RunStatus::Failed)));
    desk.answer_everyone();
    assert!(kernel.wait_idle(PATIENCE));
}
