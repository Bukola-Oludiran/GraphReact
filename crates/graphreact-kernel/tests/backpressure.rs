//! Back-pressure: a send to a full node waits and holds its sender's
//! seat, goes in when there is room, and is given up at its deadline.

mod support;

use std::time::Duration;

use graphreact_kernel::{
    read_model, ActivationCtx, Changeset, Contract, EdgeSpec, HandlerError, IfFull, Incoming,
    Kernel, KernelConfig, Model, Place, SendDenied, SendError, Structure, Submission,
    UndeliveredWhy,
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

/// The change records of a log, in order.
fn changes(kernel: &Kernel) -> Vec<graphreact_persistence::StructureChange> {
    kernel
        .log()
        .unwrap()
        .into_iter()
        .filter_map(|record| match record {
            RuntimeRecordV1::StructureChanged(change) => Some(*change),
            _ => None,
        })
        .collect()
}

fn undelivered_of(model: &Model) -> Vec<(String, UndeliveredWhy, bool)> {
    model
        .undelivered()
        .iter()
        .map(|lost| {
            (
                lost.message.payload["name"]
                    .as_str()
                    .unwrap_or_default()
                    .to_owned(),
                lost.why,
                lost.told,
            )
        })
        .collect()
}

#[test]
fn the_sender_of_a_send_waiting_for_a_node_that_is_removed_is_told_as_for_a_send_given_up() {
    // The reviewer has one seat and room for one draft to wait.
    let bench = start((1, 100), (1, 1));
    let (kernel, desk) = (&bench.kernel, &bench.desk);
    let in_hand = named(kernel, "d1");
    assert!(desk.wait_asked("d1"));
    let queued = named(kernel, "d2");
    assert!(eventually(|| queue_of(kernel, "reviewer") == ["d2"]));
    let run = named(kernel, "d3");
    assert!(eventually(|| waiting_to_leave(kernel) == ["d3"]));
    assert_eq!(seats_of(kernel, "builder"), 1);

    let receipt = kernel
        .door()
        .submit(Submission::new(
            Changeset::new().remove_node("reviewer"),
            "test",
            "take the reviewer out",
        ))
        .unwrap();
    // The draft in the reviewer's queue is lost with the reviewer. The
    // one that never got in is not: its sender is told. Dropping the
    // queued draft made no room for it at a node that was going.
    assert_eq!(receipt.dead_lettered.len(), 1);
    assert_eq!(receipt.undelivered.len(), 1);
    assert_eq!(waiting_to_leave(kernel), Vec::<String>::new());

    // The builder is told as it is of a send given up: by the same type,
    // from the same place, with the draft itself and why.
    assert!(eventually(
        || noted(kernel, "builder", "undelivered").len() == 1
    ));
    let told = noted(kernel, "builder", "undelivered").remove(0);
    assert_eq!(told["why"], "target_removed");
    assert_eq!(told["to"], "reviewer");
    assert_eq!(told["message_type"], "draft");
    assert_eq!(told["payload"]["name"], "d3");
    assert_eq!(told["message_id"], receipt.undelivered[0].as_str());
    // Its seat is freed once it has handled the word, and its run is
    // none the worse. The run whose draft was queued has failed.
    assert!(eventually(|| seats_of(kernel, "builder") == 0));
    assert!(kernel.wait_until(PATIENCE, |model| model.run_status(&run)
        == Some(RunStatus::Succeeded)));
    assert_eq!(kernel.run_status(&queued), Some(RunStatus::Failed));

    // It is all by the one change record, which lists both drafts by id
    // and alike. Nothing was given up, and the word is in no record.
    let change = changes(kernel).remove(0);
    assert_eq!(change.dead_lettered.len(), 2);
    assert!(change.dead_lettered.contains(&receipt.dead_lettered[0]));
    assert!(change.dead_lettered.contains(&receipt.undelivered[0]));
    let log = kernel.log().unwrap();
    assert!(!log
        .iter()
        .any(|record| matches!(record, RuntimeRecordV1::SendGivenUp { .. })));
    let handled = log
        .iter()
        .find_map(|record| match record {
            RuntimeRecordV1::ActivationCommitted(commit)
                if commit.run_id == run
                    && commit
                        .state_writes
                        .iter()
                        .any(|write| write.key == "undelivered") =>
            {
                Some(commit.input_message_id.clone())
            }
            _ => None,
        })
        .unwrap();
    let bodies_in_the_log = serde_json::to_string(
        &log.iter()
            .filter_map(|record| match record {
                RuntimeRecordV1::ActivationCommitted(commit) => Some(
                    commit
                        .emitted_messages
                        .iter()
                        .map(|message| message.id.to_string())
                        .collect::<Vec<_>>(),
                ),
                _ => None,
            })
            .collect::<Vec<_>>(),
    )
    .unwrap();
    assert!(!bodies_in_the_log.contains(handled.as_str()));

    let live = {
        let mut seen = Vec::new();
        kernel.wait_until(Duration::ZERO, |model| {
            seen = undelivered_of(model);
            true
        });
        seen
    };
    assert_eq!(
        live,
        [("d3".to_owned(), UndeliveredWhy::TargetRemoved, true)]
    );
    // The reviewer's call is still out at the desk. Its answer is for a
    // node that is gone. That and the queued draft are the dead letters.
    desk.answer_everyone();
    assert!(kernel.wait_idle(PATIENCE));
    let dead = kernel.dead_letters();
    assert_eq!(dead.len(), 2);
    assert_eq!(dead[0].message_id, receipt.dead_lettered[0]);
    assert_eq!(dead[0].run_id, queued);
    assert_eq!(dead[1].run_id, in_hand);
    assert_eq!(kernel.run_status(&in_hand), Some(RunStatus::Failed));

    // Read from the log alone, the store says the same: the word to the
    // builder is worked out again from the change record.
    let folded = read_model(bench._dir.path()).unwrap();
    assert_eq!(undelivered_of(&folded), live);
    assert_eq!(folded.run_status(&run), Some(RunStatus::Succeeded));
    assert_eq!(folded.dead_letters(), dead.as_slice());
    assert_eq!(
        folded.node_state("builder").get("undelivered"),
        Some(&json!([told]))
    );
    assert!(folded.seats("builder").is_empty());
}

#[test]
fn a_sender_that_cannot_be_told_loses_its_waiting_send_when_the_target_is_removed() {
    // The kernel's deadline is far off: nothing here is given up.
    let bench = deaf_bench(Duration::from_secs(600));
    let (kernel, desk) = (&bench.kernel, &bench.desk);
    named(kernel, "d1");
    assert!(desk.wait_asked("d1"));
    let run = named(kernel, "d2");
    assert!(eventually(|| waiting_to_leave(kernel) == ["d2"]));

    let receipt = kernel
        .door()
        .submit(Submission::new(
            Changeset::new().remove_node("reviewer"),
            "test",
            "take the reviewer out",
        ))
        .unwrap();
    // The builder's contract takes no word of an undelivered send, so
    // the draft is lost with the reviewer's other mail.
    assert_eq!(receipt.undelivered, Vec::new());
    assert_eq!(receipt.dead_lettered.len(), 1);
    assert!(kernel.wait_until(PATIENCE, |model| model.run_status(&run)
        == Some(RunStatus::Failed)));
    assert!(eventually(|| seats_of(kernel, "builder") == 0));
    let dead = kernel.dead_letters();
    let lost: Vec<_> = dead.iter().filter(|letter| letter.run_id == run).collect();
    assert_eq!(lost.len(), 1);
    assert!(lost[0].reason.contains("node removed in version 2"));
    let mut undelivered = Vec::new();
    kernel.wait_until(Duration::ZERO, |model| {
        undelivered = undelivered_of(model);
        true
    });
    assert_eq!(
        undelivered,
        [("d2".to_owned(), UndeliveredWhy::TargetRemoved, false)]
    );
    desk.answer_everyone();
    assert!(kernel.wait_idle(PATIENCE));
}

#[test]
fn a_node_put_in_the_senders_place_by_the_same_change_is_not_told() {
    let bench = start((1, 100), (1, 0));
    let (kernel, desk) = (&bench.kernel, &bench.desk);
    named(kernel, "d1");
    assert!(desk.wait_asked("d1"));
    let run = named(kernel, "d2");
    assert!(eventually(|| waiting_to_leave(kernel) == ["d2"]));

    // One change takes the reviewer out and puts a new builder in the
    // old one's place, under the same id.
    let components = support::bench();
    let receipt = kernel
        .door()
        .submit(Submission::new(
            Changeset::new()
                .remove_node("reviewer")
                .remove_node("builder")
                .add_node(components.node("builder", "Builder").unwrap()),
            "test",
            "a new builder and no reviewer",
        ))
        .unwrap();
    // The new builder takes such word, but it sent nothing. The draft
    // is lost, and its run has failed.
    assert_eq!(receipt.undelivered, Vec::new());
    assert!(kernel.wait_until(PATIENCE, |model| model.run_status(&run)
        == Some(RunStatus::Failed)));
    desk.answer_everyone();
    assert!(kernel.wait_idle(PATIENCE));
    assert_eq!(
        noted(kernel, "builder", "undelivered"),
        Vec::<Value>::new(),
        "the new builder was told nothing"
    );
    assert_eq!(kernel.mailbox_len("builder"), 0);
    let mut undelivered = Vec::new();
    kernel.wait_until(Duration::ZERO, |model| {
        undelivered = undelivered_of(model);
        true
    });
    assert_eq!(
        undelivered,
        [("d2".to_owned(), UndeliveredWhy::TargetRemoved, false)]
    );
}

fn remove_the_builder(kernel: &Kernel) {
    let receipt = kernel
        .door()
        .submit(Submission::new(
            Changeset::new().remove_node("builder"),
            "test",
            "take the builder out",
        ))
        .unwrap();
    // The builder had no mail of its own: its brief was handled, and
    // what it has out is a send.
    assert_eq!(receipt.dead_lettered, Vec::new());
    assert_eq!(receipt.undelivered, Vec::new());
}

/// The sends waiting to leave, with whether each still has a seat kept
/// for it at its sender.
fn waiting_with_seats(kernel: &Kernel) -> Vec<(String, bool)> {
    let mut waiting = Vec::new();
    kernel.wait_until(Duration::ZERO, |model| {
        waiting = model
            .waiting_sends()
            .map(|sent| {
                (
                    sent.message.payload["name"]
                        .as_str()
                        .unwrap_or_default()
                        .to_owned(),
                    sent.item.is_some(),
                )
            })
            .collect();
        true
    });
    waiting
}

fn given_up_records(kernel: &Kernel) -> Vec<(bool, RunStatus)> {
    kernel
        .log()
        .unwrap()
        .into_iter()
        .filter_map(|record| match record {
            RuntimeRecordV1::SendGivenUp {
                told,
                resulting_status,
                ..
            } => Some((told.is_some(), resulting_status)),
            _ => None,
        })
        .collect()
}

#[test]
fn a_send_whose_sender_is_removed_goes_on_waiting_and_gets_in_when_there_is_room() {
    let bench = start((1, 100), (1, 0));
    let (kernel, desk) = (&bench.kernel, &bench.desk);
    named(kernel, "d1");
    assert!(desk.wait_asked("d1"));
    let run = named(kernel, "d2");
    assert!(eventually(|| waiting_to_leave(kernel) == ["d2"]));
    assert_eq!(waiting_with_seats(kernel), [("d2".to_owned(), true)]);

    remove_the_builder(kernel);
    // The draft is in the log and on its way. It goes on waiting, with
    // no seat behind it any more, and its run is not over.
    assert_eq!(waiting_with_seats(kernel), [("d2".to_owned(), false)]);
    assert!(!kernel.structure().nodes.contains_key("builder"));
    assert_eq!(kernel.run_status(&run), Some(RunStatus::Running));

    // The reviewer finishes, and the draft gets in, though its sender
    // and the edge it came along are gone.
    desk.answer("d1");
    assert!(desk.wait_asked("d2"));
    assert_eq!(waiting_to_leave(kernel), Vec::<String>::new());
    desk.answer("d2");
    assert!(kernel.wait_until(PATIENCE, |model| model.run_status(&run)
        == Some(RunStatus::Succeeded)));
    assert_eq!(strings(noted(kernel, "reviewer", "reviewed")), ["d1", "d2"]);
    assert!(kernel.wait_idle(PATIENCE));
    assert_eq!(kernel.dead_letters().len(), 0);
    // The same from the log alone.
    let folded = read_model(bench._dir.path()).unwrap();
    assert_eq!(folded.run_status(&run), Some(RunStatus::Succeeded));
    assert!(!folded.has_waiting_sends());
}

#[test]
fn a_send_given_up_after_its_sender_was_removed_has_nobody_to_tell_and_its_run_fails() {
    let bench = start((1, 100), (1, 0));
    let (kernel, desk) = (&bench.kernel, &bench.desk);
    named(kernel, "d1");
    assert!(desk.wait_asked("d1"));
    // This draft may wait a second, which is long enough for the
    // builder to be removed first. Had it been given up before that,
    // the builder would have been told.
    let run = brief(kernel, json!({ "name": "d2", "wait_ms": 1_000 })).unwrap();
    assert!(eventually(|| waiting_to_leave(kernel) == ["d2"]));
    remove_the_builder(kernel);

    // The deadline passes with the reviewer still busy.
    assert!(eventually(|| given_up_records(kernel).len() == 1));
    assert_eq!(given_up_records(kernel), [(false, RunStatus::Failed)]);
    assert_eq!(kernel.run_status(&run), Some(RunStatus::Failed));
    let dead = kernel.dead_letters();
    assert_eq!(dead.len(), 1);
    assert_eq!(dead[0].run_id, run);
    assert!(dead[0].reason.contains("could not be told"));
    desk.answer_everyone();
    assert!(kernel.wait_idle(PATIENCE));
    assert_eq!(desk.asked(), ["d1"], "the draft was never delivered");
}

#[test]
fn a_node_that_has_taken_a_gone_senders_id_is_not_told_its_send_was_given_up() {
    let bench = start((1, 100), (1, 0));
    let (kernel, desk) = (&bench.kernel, &bench.desk);
    named(kernel, "d1");
    assert!(desk.wait_asked("d1"));
    let run = brief(kernel, json!({ "name": "d2", "wait_ms": 1_200 })).unwrap();
    assert!(eventually(|| waiting_to_leave(kernel) == ["d2"]));
    remove_the_builder(kernel);
    // Another builder is put in under the same id. It takes word of
    // undelivered sends, as the first did.
    let components = support::bench();
    kernel
        .door()
        .submit(Submission::new(
            Changeset::new()
                .add_node(components.node("builder", "Builder").unwrap())
                .add_edge(EdgeSpec::new("builder", "reviewer", "review").carrying(["draft"])),
            "test",
            "a new builder under the old id",
        ))
        .unwrap();
    assert_eq!(waiting_with_seats(kernel), [("d2".to_owned(), false)]);

    // The send is given up. The new builder did not send it, and is
    // told nothing.
    assert!(eventually(|| given_up_records(kernel).len() == 1));
    assert_eq!(given_up_records(kernel), [(false, RunStatus::Failed)]);
    assert_eq!(kernel.run_status(&run), Some(RunStatus::Failed));
    desk.answer_everyone();
    assert!(kernel.wait_idle(PATIENCE));
    assert_eq!(noted(kernel, "builder", "undelivered"), Vec::<Value>::new());
    assert_eq!(noted(kernel, "builder", "sent"), Vec::<Value>::new());
}
