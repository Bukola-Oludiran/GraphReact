//! Holding an item: a node keeps a seat for it, with nothing
//! outstanding, until a later activation releases it.

mod support;

use std::time::Duration;

use graphreact_kernel::{
    read_model, ActivationCtx, Changeset, Components, Contract, EdgeSpec, EffectRequest,
    HandlerError, Incoming, Kernel, KernelConfig, Structure, Submission,
};
use graphreact_persistence::{
    ActivationFlow, DurableMessage, EffectAdapterRegistry, MessageId, RunId, RunStatus,
    RuntimeRecordV1, HOLD_EXPIRED,
};
use serde_json::{json, Value};
use support::{desk_registry, eventually, note, AnswerOnDrop, Desk, Gate, OpenOnDrop, PATIENCE};

/// A node that holds the parts it is given until it is told to let them
/// go. A part may also ask the desk something, and the answer lets that
/// part go.
fn components() -> Components {
    Components::new().with(
        "Pairer",
        Contract::new()
            .accepts_external(["part", "release", "release.unknown", "swap", "blink"])
            .accepts(["answered", "unanswered", HOLD_EXPIRED]),
        |ctx: &mut ActivationCtx<'_>, message: &Incoming| -> Result<(), HandlerError> {
            match message.message_type.as_str() {
                "part" => {
                    // A part may say how long it is to be held, and
                    // how many times it is to be held again after that.
                    match message.payload["hold_ms"].as_u64() {
                        Some(ms) => ctx.hold_for(Duration::from_millis(ms)),
                        None => ctx.hold(),
                    }
                    if let Some(again) = message.payload["again"].as_u64() {
                        ctx.set_state("again", json!(again));
                    }
                    note(ctx, "held", json!(message.id.as_str()));
                    if message.payload["ask"] == true {
                        ctx.effect(EffectRequest {
                            key: "ask".into(),
                            adapter: "desk".into(),
                            operation: "ask".into(),
                            input: json!({ "name": message.payload["name"] }),
                            result_type: "answered".into(),
                            error_type: "unanswered".into(),
                        })?;
                    }
                }
                // The answer to a part's question lets that part go.
                "answered" => {
                    let item = ctx.item().cloned();
                    if let Some(item) = item {
                        ctx.release(item);
                    }
                }
                "release" => {
                    let held = ctx
                        .state("held")
                        .and_then(Value::as_array)
                        .cloned()
                        .unwrap_or_default();
                    for id in held {
                        ctx.release(MessageId::parse(id.as_str().unwrap_or_default())?);
                    }
                    ctx.set_state("held", json!([]));
                }
                // Takes the place of whatever is held: holds itself and
                // lets the rest go, in the one activation.
                "swap" => {
                    let held = ctx
                        .state("held")
                        .and_then(Value::as_array)
                        .cloned()
                        .unwrap_or_default();
                    for id in held {
                        ctx.release(MessageId::parse(id.as_str().unwrap_or_default())?);
                    }
                    ctx.hold();
                    ctx.set_state("held", json!([message.id.as_str()]));
                }
                // Holds itself and lets itself go in the one activation.
                "blink" => {
                    ctx.hold();
                    ctx.release(message.id.clone());
                }
                // A hold ran out. Note it, and hold the item again if a
                // part asked for that.
                HOLD_EXPIRED => {
                    note(ctx, "expired", message.payload.clone());
                    let again = ctx.state("again").and_then(Value::as_u64).unwrap_or(0);
                    if again > 0 {
                        ctx.hold();
                        ctx.set_state("again", json!(again - 1));
                    }
                }
                _ => ctx.release(MessageId::new()),
            }
            Ok(())
        },
    )
}

fn start(seats: u32) -> (tempfile::TempDir, Kernel, Desk, AnswerOnDrop) {
    start_with(seats, graphreact_kernel::DEFAULT_HOLD_DEADLINE)
}

/// A pairer on a kernel whose holds last this long unless a handler
/// says otherwise.
fn start_with(seats: u32, hold: Duration) -> (tempfile::TempDir, Kernel, Desk, AnswerOnDrop) {
    let desk = Desk::default();
    let components = components();
    let structure = Structure::new().with_node(
        components
            .node("pairer", "Pairer")
            .unwrap()
            .with_capacity(seats),
    );
    let dir = tempfile::tempdir().unwrap();
    let kernel = Kernel::create(
        &KernelConfig::new(dir.path()).with_hold_deadline(hold),
        components,
        desk_registry(&desk),
        structure,
    )
    .unwrap();
    let guard = AnswerOnDrop(desk.clone());
    (dir, kernel, desk, guard)
}

fn part(kernel: &Kernel, name: &str) -> RunId {
    kernel
        .send("pairer", "part", json!({ "name": name }))
        .unwrap()
}

/// What the activations of a run said about seats, in log order.
fn flows(kernel: &Kernel, run: &RunId) -> Vec<ActivationFlow> {
    kernel
        .log()
        .unwrap()
        .into_iter()
        .filter_map(|record| match record {
            RuntimeRecordV1::ActivationCommitted(commit) if commit.run_id == *run => {
                Some(commit.flow)
            }
            _ => None,
        })
        .collect()
}

fn held_seats(kernel: &Kernel) -> Vec<bool> {
    let mut held = Vec::new();
    kernel.wait_until(Duration::ZERO, |model| {
        held = model.seats("pairer").iter().map(|seat| seat.held).collect();
        true
    });
    held
}

#[test]
fn a_held_item_keeps_its_seat_and_its_run_open_until_a_later_activation_releases_it() {
    let (_dir, kernel, _desk, _guard) = start(2);
    let first = part(&kernel, "p1");
    assert!(eventually(|| held_seats(&kernel) == [true]));
    assert!(kernel.wait_idle(PATIENCE), "nothing is left to do");
    // The part has been handled and nothing it asked for is out, yet it
    // keeps its seat, and its run has not ended.
    assert_eq!(kernel.run_status(&first), Some(RunStatus::Waiting));
    assert_eq!(kernel.mailbox_len("pairer"), 0);
    let flow = flows(&kernel, &first);
    assert!(flow[0].held);
    assert_eq!(flow[0].refused_hold, None);

    // A later activation of the same node, in another run, lets it go.
    let letting_go = kernel.send("pairer", "release", Value::Null).unwrap();
    assert!(kernel.wait_until(PATIENCE, |model| {
        model.run_status(&first) == Some(RunStatus::Succeeded)
    }));
    assert_eq!(held_seats(&kernel), Vec::<bool>::new());
    assert_eq!(kernel.run_status(&letting_go), Some(RunStatus::Succeeded));
    // It names the held item by the id of the part's message.
    let part_id = kernel
        .log()
        .unwrap()
        .into_iter()
        .find_map(|record| match record {
            RuntimeRecordV1::RunStarted { message, .. } if message.run_id == first => {
                Some(message.id)
            }
            _ => None,
        })
        .unwrap();
    assert_eq!(flows(&kernel, &letting_go)[0].released, vec![part_id]);
}

#[test]
fn a_hold_on_the_last_seat_is_allowed_while_another_item_of_the_node_has_something_out() {
    let (_dir, kernel, desk, _guard) = start(2);
    // The first part is held and has a question out at the desk.
    let asking = kernel
        .send("pairer", "part", json!({ "name": "p1", "ask": true }))
        .unwrap();
    assert!(desk.wait_asked("p1"));
    // The second takes the last seat and asks nothing. Its hold is
    // allowed all the same: the first part's answer will run the node.
    let quiet = part(&kernel, "p2");
    assert!(eventually(|| held_seats(&kernel) == [true, true]));
    assert!(flows(&kernel, &quiet)[0].held);

    // The answer releases the first part. The second is still held, and
    // the node has a seat free to be told to let it go.
    desk.answer("p1");
    assert!(kernel.wait_until(PATIENCE, |model| {
        model.run_status(&asking) == Some(RunStatus::Succeeded)
    }));
    assert_eq!(held_seats(&kernel), [true]);
    kernel.send("pairer", "release", Value::Null).unwrap();
    assert!(kernel.wait_until(PATIENCE, |model| {
        model.run_status(&quiet) == Some(RunStatus::Succeeded)
    }));
}

#[test]
fn a_hold_that_would_take_the_last_free_seat_with_nothing_outstanding_is_refused_and_recorded() {
    // One seat: holding the only item would leave nothing that could
    // ever run the node again.
    let (_dir, kernel, _desk, _guard) = start(1);
    let only = part(&kernel, "p1");
    assert!(kernel.wait_until(PATIENCE, |model| {
        model.run_status(&only) == Some(RunStatus::Succeeded)
    }));
    let flow = flows(&kernel, &only).remove(0);
    assert!(!flow.held);
    assert!(flow.refused_hold.unwrap().contains("last free seat"));
    assert_eq!(
        held_seats(&kernel),
        Vec::<bool>::new(),
        "the seat was freed as usual"
    );
    // The node is not stuck: it takes the next part.
    let next = part(&kernel, "p2");
    assert!(kernel.wait_until(PATIENCE, |model| {
        model.run_status(&next) == Some(RunStatus::Succeeded)
    }));

    // Two seats: the first hold leaves a seat free and is allowed. The
    // second would take that last seat, and is refused.
    let (_dir, kernel, _desk, _guard) = start(2);
    let first = part(&kernel, "p1");
    assert!(eventually(|| held_seats(&kernel) == [true]));
    let second = part(&kernel, "p2");
    assert!(kernel.wait_until(PATIENCE, |model| {
        model.run_status(&second) == Some(RunStatus::Succeeded)
    }));
    assert!(flows(&kernel, &first)[0].held);
    let refused = flows(&kernel, &second).remove(0);
    assert!(!refused.held);
    assert!(refused.refused_hold.is_some());
    assert_eq!(held_seats(&kernel), [true]);
    assert_eq!(kernel.run_status(&first), Some(RunStatus::Waiting));
}

#[test]
fn a_hold_on_the_last_seat_is_allowed_while_something_of_the_node_is_outstanding() {
    // One seat, but the part asks the desk something in the activation
    // that holds it. The answer will run the node again, so the hold
    // cannot strand it.
    let (_dir, kernel, desk, _guard) = start(1);
    let run = kernel
        .send("pairer", "part", json!({ "name": "p1", "ask": true }))
        .unwrap();
    assert!(desk.wait_asked("p1"));
    assert!(eventually(|| held_seats(&kernel) == [true]));
    assert!(flows(&kernel, &run)[0].held);

    // The answer comes, and its handler releases the item it belongs to.
    desk.answer("p1");
    assert!(kernel.wait_until(PATIENCE, |model| {
        model.run_status(&run) == Some(RunStatus::Succeeded)
    }));
    assert_eq!(held_seats(&kernel), Vec::<bool>::new());
    let flow = flows(&kernel, &run);
    assert_eq!(flow.len(), 2);
    assert_eq!(flow[1].released.len(), 1);
}

#[test]
fn releasing_something_that_is_not_held_is_recorded_and_changes_nothing() {
    let (_dir, kernel, _desk, _guard) = start(2);
    let held = part(&kernel, "p1");
    assert!(eventually(|| held_seats(&kernel) == [true]));
    let stray = kernel
        .send("pairer", "release.unknown", Value::Null)
        .unwrap();
    assert!(kernel.wait_until(PATIENCE, |model| {
        model.run_status(&stray) == Some(RunStatus::Succeeded)
    }));
    let flow = flows(&kernel, &stray).remove(0);
    assert_eq!(flow.released, Vec::<MessageId>::new());
    assert_eq!(flow.refused_releases.len(), 1);
    assert_eq!(held_seats(&kernel), [true]);
    assert_eq!(kernel.run_status(&held), Some(RunStatus::Waiting));
}

#[test]
fn a_held_item_does_not_keep_its_run_open_once_its_node_is_removed() {
    let (dir, kernel, _desk, _guard) = start(2);
    let held = part(&kernel, "p1");
    assert!(eventually(|| held_seats(&kernel) == [true]));
    kernel
        .door()
        .submit(Submission::new(
            Changeset::new().remove_node("pairer"),
            "test",
            "take the pairer out",
        ))
        .unwrap();
    assert!(kernel.wait_until(PATIENCE, |model| {
        model.run_status(&held) == Some(RunStatus::Succeeded)
    }));
    // The same from the log alone.
    let model = graphreact_kernel::read_model(dir.path()).unwrap();
    assert_eq!(model.run_status(&held), Some(RunStatus::Succeeded));
    assert!(model.seats("pairer").is_empty());
}

#[test]
fn a_hold_on_the_last_seat_is_allowed_when_the_same_activation_releases_another_item() {
    let (_dir, kernel, _desk, _guard) = start(2);
    let first = part(&kernel, "p1");
    assert!(eventually(|| held_seats(&kernel) == [true]));
    // A second item that only held itself would take the last free seat
    // with nothing outstanding, and be refused. This one lets the first
    // go in the same activation, which leaves a seat free after all.
    let second = kernel
        .send("pairer", "swap", json!({ "name": "p2" }))
        .unwrap();
    assert!(kernel.wait_until(PATIENCE, |model| {
        model.run_status(&first) == Some(RunStatus::Succeeded)
    }));
    let flow = flows(&kernel, &second).remove(0);
    assert!(flow.held);
    assert_eq!(flow.refused_hold, None);
    assert_eq!(flow.released.len(), 1);
    assert_eq!(flow.refused_releases, Vec::<MessageId>::new());
    // One seat is held, by the second item, and its run is open.
    assert_eq!(held_seats(&kernel), [true]);
    assert_eq!(kernel.run_status(&second), Some(RunStatus::Waiting));

    // The node is not stuck: it can be told to let the second go too.
    kernel.send("pairer", "release", Value::Null).unwrap();
    assert!(kernel.wait_until(PATIENCE, |model| {
        model.run_status(&second) == Some(RunStatus::Succeeded)
    }));
    assert_eq!(held_seats(&kernel), Vec::<bool>::new());
}

#[test]
fn a_release_in_the_activation_that_first_holds_an_item_is_refused_and_the_hold_stands() {
    let (_dir, kernel, _desk, _guard) = start(2);
    let run = kernel.send("pairer", "blink", Value::Null).unwrap();
    assert!(eventually(|| held_seats(&kernel) == [true]));
    assert!(kernel.wait_idle(PATIENCE));
    // Only an item the node is holding can be released, and when this
    // activation committed the item was not held yet.
    let flow = flows(&kernel, &run).remove(0);
    assert!(flow.held);
    assert_eq!(flow.released, Vec::<MessageId>::new());
    assert_eq!(flow.refused_releases.len(), 1);
    assert_eq!(kernel.run_status(&run), Some(RunStatus::Waiting));
}

/// A keeper that, told to start, holds the item and sets a ball going
/// round between itself and a wall. The ball takes the run to its cap
/// while the item is held.
fn keeper_and_wall() -> Components {
    Components::new()
        .with(
            "Keeper",
            Contract::new()
                .accepts_external(["start", "part", "release"])
                .accepts(["ball", HOLD_EXPIRED])
                .emits(["ball"]),
            |ctx: &mut ActivationCtx<'_>, message: &Incoming| -> Result<(), HandlerError> {
                match message.message_type.as_str() {
                    "start" => {
                        ctx.hold();
                        note(ctx, "held", json!(message.id.as_str()));
                        ctx.emit("ball", json!({}))?;
                    }
                    "ball" => {
                        ctx.emit("ball", json!({}))?;
                    }
                    "part" => note(ctx, "parts", message.payload["name"].clone()),
                    HOLD_EXPIRED => {}
                    _ => {
                        let held = ctx
                            .state("held")
                            .and_then(Value::as_array)
                            .cloned()
                            .unwrap_or_default();
                        for id in held {
                            ctx.release(MessageId::parse(id.as_str().unwrap_or_default())?);
                        }
                    }
                }
                Ok(())
            },
        )
        .with(
            "Wall",
            Contract::new().accepts(["ball"]).emits(["ball"]),
            |ctx: &mut ActivationCtx<'_>, _: &Incoming| -> Result<(), HandlerError> {
                ctx.emit("ball", json!({}))?;
                Ok(())
            },
        )
}

#[test]
fn a_held_item_of_a_run_stopped_at_its_cap_gives_up_its_seat_and_cannot_be_released_after() {
    let components = keeper_and_wall();
    // Two seats: the held item keeps one, and the ball needs the other.
    let structure = Structure::new()
        .with_node(
            components
                .node("keeper", "Keeper")
                .unwrap()
                .with_capacity(2),
        )
        .with_node(components.node("wall", "Wall").unwrap())
        .with_edge(EdgeSpec::new("keeper", "wall", "serve").carrying(["ball"]))
        .with_edge(EdgeSpec::new("wall", "keeper", "return").carrying(["ball"]));
    let dir = tempfile::tempdir().unwrap();
    let kernel = Kernel::create(
        &KernelConfig::new(dir.path()),
        components,
        graphreact_persistence::EffectAdapterRegistry::default(),
        structure,
    )
    .unwrap();
    let seats = |kernel: &Kernel| {
        let mut seats = Vec::new();
        kernel.wait_until(Duration::ZERO, |model| {
            seats = model
                .seats("keeper")
                .iter()
                .map(|seat| seat.held)
                .collect::<Vec<_>>();
            true
        });
        seats
    };

    // A held item keeps its run open and takes no step. The ball takes
    // the steps, twelve of them, and the run is stopped at its cap.
    let run = kernel
        .send_with_cap("keeper", "start", json!({}), 12)
        .unwrap();
    assert!(kernel.wait_until(PATIENCE, |model| {
        model.run_status(&run) == Some(RunStatus::StoppedAtCap)
    }));
    assert!(
        flows(&kernel, &run)[0].held,
        "the hold was allowed and recorded"
    );
    // The stopped run has nothing in hand: the held item's seat is free.
    assert!(kernel.wait_idle(PATIENCE));
    assert_eq!(seats(&kernel), Vec::<bool>::new());

    // The keeper has both its seats for other work.
    for name in ["p1", "p2"] {
        let part = kernel
            .send("keeper", "part", json!({ "name": name }))
            .unwrap();
        assert!(kernel.wait_until(PATIENCE, |model| {
            model.run_status(&part) == Some(RunStatus::Succeeded)
        }));
    }

    // Told to let the item go, it names an item it no longer holds. That
    // is recorded and changes nothing: the run stays stopped.
    let letting_go = kernel.send("keeper", "release", Value::Null).unwrap();
    assert!(kernel.wait_until(PATIENCE, |model| {
        model.run_status(&letting_go) == Some(RunStatus::Succeeded)
    }));
    let flow = flows(&kernel, &letting_go).remove(0);
    assert_eq!(flow.released, Vec::<MessageId>::new());
    assert_eq!(flow.refused_releases.len(), 1);
    assert_eq!(kernel.run_status(&run), Some(RunStatus::StoppedAtCap));

    // The same from the log alone.
    let model = read_model(dir.path()).unwrap();
    assert!(model.seats("keeper").is_empty());
    assert_eq!(model.run_status(&run), Some(RunStatus::StoppedAtCap));
}

/// Every hold that has run out: the item, how long it had been held, and
/// the word its node was sent.
fn expiries(kernel: &Kernel) -> Vec<(MessageId, u64, DurableMessage)> {
    kernel
        .log()
        .unwrap()
        .into_iter()
        .filter_map(|record| match record {
            RuntimeRecordV1::HoldExpired {
                message_id,
                held_ms,
                told,
                ..
            } => Some((message_id, held_ms, told)),
            _ => None,
        })
        .collect()
}

fn expired(kernel: &Kernel) -> Vec<Value> {
    support::noted(kernel, "pairer", "expired")
}

#[test]
fn a_hold_past_its_deadline_is_released_the_node_is_told_and_the_run_can_end() {
    // On this kernel a hold lasts 150 ms.
    let (dir, kernel, _desk, _guard) = start_with(2, Duration::from_millis(150));
    let run = part(&kernel, "p1");
    assert!(eventually(|| held_seats(&kernel) == [true]));
    // The deadline that applies is in the commit that holds.
    assert_eq!(flows(&kernel, &run)[0].hold_ms, Some(150));
    assert_eq!(kernel.run_status(&run), Some(RunStatus::Waiting));

    // Nothing releases it. The deadline passes, the item is held no
    // longer, and with that the run can end.
    assert!(kernel.wait_until(PATIENCE, |model| {
        model.run_status(&run) == Some(RunStatus::Succeeded)
    }));
    assert_eq!(held_seats(&kernel), Vec::<bool>::new());
    let ran_out = expiries(&kernel);
    assert_eq!(ran_out.len(), 1);
    let (item, held_ms, told) = &ran_out[0];
    assert!(*held_ms >= 150, "held {held_ms} ms");
    // The node is told, by the fixed type, with the item and how long
    // the hold was for.
    assert_eq!(told.message_type, HOLD_EXPIRED);
    assert_eq!(
        (told.from.as_str(), told.to.as_str()),
        (graphreact_kernel::FLOW, "pairer")
    );
    assert_eq!(
        expired(&kernel),
        [json!({ "item": item.as_str(), "after_ms": 150 })]
    );

    // The word is an answer on the item: the item kept its seat until
    // the node had handled the word, and gave it up by that commit.
    let handled_at = kernel
        .log()
        .unwrap()
        .into_iter()
        .find_map(|record| match record {
            RuntimeRecordV1::ActivationCommitted(commit) if commit.input_message_id == told.id => {
                Some(commit.flow.committed_at_ms)
            }
            _ => None,
        })
        .unwrap();
    let model = read_model(dir.path()).unwrap();
    assert_eq!(model.passage(item).unwrap().freed_at_ms, Some(handled_at));

    // A release that comes now names an item that is no longer held.
    let late = kernel.send("pairer", "release", Value::Null).unwrap();
    assert!(kernel.wait_until(PATIENCE, |model| {
        model.run_status(&late) == Some(RunStatus::Succeeded)
    }));
    let flow = flows(&kernel, &late).remove(0);
    assert_eq!(flow.released, Vec::<MessageId>::new());
    assert_eq!(flow.refused_releases, vec![item.clone()]);
    assert_eq!(expiries(&kernel).len(), 1);
}

#[test]
fn a_handler_may_give_a_hold_its_own_deadline() {
    // The kernel's own is ten minutes.
    let (_dir, kernel, _desk, _guard) = start(3);
    let plain = part(&kernel, "p1");
    assert!(eventually(|| held_seats(&kernel) == [true]));
    assert_eq!(flows(&kernel, &plain)[0].hold_ms, Some(600_000));

    // This part asks to be held for 120 ms.
    let brief = kernel
        .send("pairer", "part", json!({ "name": "p2", "hold_ms": 120 }))
        .unwrap();
    assert!(kernel.wait_until(PATIENCE, |model| {
        model.run_status(&brief) == Some(RunStatus::Succeeded)
    }));
    assert_eq!(flows(&kernel, &brief)[0].hold_ms, Some(120));
    let ran_out = expiries(&kernel);
    assert_eq!(ran_out.len(), 1);
    assert!(ran_out[0].1 >= 120);
    assert_eq!(expired(&kernel)[0]["after_ms"], 120);
    // The first is held still.
    assert_eq!(held_seats(&kernel), [true]);
    assert_eq!(kernel.run_status(&plain), Some(RunStatus::Waiting));
}

#[test]
fn a_node_that_could_not_be_told_cannot_hold() {
    // This node's contract does not take word that a hold ran out.
    let components = Components::new().with(
        "Mute",
        Contract::new().accepts_external(["part"]),
        |ctx: &mut ActivationCtx<'_>, _: &Incoming| -> Result<(), HandlerError> {
            ctx.hold();
            Ok(())
        },
    );
    let dir = tempfile::tempdir().unwrap();
    let kernel = Kernel::create(
        &KernelConfig::new(dir.path()),
        components.clone(),
        graphreact_persistence::EffectAdapterRegistry::default(),
        Structure::new().with_node(components.node("mute", "Mute").unwrap().with_capacity(2)),
    )
    .unwrap();
    let run = kernel.send("mute", "part", json!({})).unwrap();
    // The hold is refused when the activation commits, and the commit
    // says why. The item is finished with as usual.
    assert!(kernel.wait_until(PATIENCE, |model| {
        model.run_status(&run) == Some(RunStatus::Succeeded)
    }));
    let flow = flows(&kernel, &run).remove(0);
    assert!(!flow.held);
    assert_eq!(flow.hold_ms, None);
    assert!(flow.refused_hold.unwrap().contains(HOLD_EXPIRED));
    let mut seats = usize::MAX;
    kernel.wait_until(Duration::ZERO, |model| {
        seats = model.seats("mute").len();
        true
    });
    assert_eq!(seats, 0);
}

#[test]
fn an_item_whose_hold_ran_out_can_be_held_again_and_is_told_afresh_each_time() {
    let (_dir, kernel, _desk, _guard) = start_with(2, Duration::from_millis(100));
    // Held, and held once more when the first hold runs out.
    let run = kernel
        .send("pairer", "part", json!({ "name": "p1", "again": 1 }))
        .unwrap();
    assert!(kernel.wait_until(PATIENCE, |model| {
        model.run_status(&run) == Some(RunStatus::Succeeded)
    }));
    let ran_out = expiries(&kernel);
    assert_eq!(ran_out.len(), 2);
    assert_eq!(ran_out[0].0, ran_out[1].0, "the same item both times");
    assert_ne!(ran_out[0].2.id, ran_out[1].2.id, "a new word each time");
    assert_eq!(expired(&kernel).len(), 2);
    // The second hold was asked for in the activation that handled the
    // first word, and ran its own 100 ms from there.
    let holds: Vec<Option<u64>> = flows(&kernel, &run)
        .iter()
        .map(|flow| flow.hold_ms)
        .collect();
    assert_eq!(holds, [Some(100), Some(100), None]);
    assert_eq!(held_seats(&kernel), Vec::<bool>::new());
}

#[test]
fn on_a_replay_a_hold_runs_out_where_it_did_in_the_recording_and_not_by_the_clock() {
    use graphreact_kernel::{Branch, BranchPlan};
    let dir = tempfile::tempdir().unwrap();
    let (parent_root, branch_root) = (dir.path().join("parent"), dir.path().join("branch"));
    let components = components();
    let floor = || {
        Structure::new().with_node(
            components
                .node("pairer", "Pairer")
                .unwrap()
                .with_capacity(2),
        )
    };
    let parent = Kernel::create(
        &KernelConfig::new(&parent_root),
        components.clone(),
        desk_registry(&Desk::default()),
        floor(),
    )
    .unwrap();
    // The recording: a part held for two seconds, whose hold runs out.
    let run = parent
        .send("pairer", "part", json!({ "name": "p1", "hold_ms": 2_000 }))
        .unwrap();
    assert!(parent.wait_until(PATIENCE, |model| {
        model.run_status(&run) == Some(RunStatus::Succeeded)
    }));
    assert_eq!(expiries(&parent).len(), 1);
    parent.shutdown();

    Branch::create(
        &parent_root,
        &branch_root,
        &BranchPlan::new("no change", [run.clone()]),
    )
    .unwrap();
    let branch = Branch::open(
        &KernelConfig::new(&branch_root),
        &parent_root,
        components.clone(),
        desk_registry(&Desk::default()),
        graphreact_persistence::EffectAdapterRegistry::default(),
    )
    .unwrap();
    let began = std::time::Instant::now();
    branch.replay().unwrap();
    let took = began.elapsed();
    // The recording lets the hold run out next, so it runs out next:
    // the replay does not sit out the two seconds.
    assert!(
        took < Duration::from_millis(1_500),
        "the replay took {took:?}"
    );
    let followed = branch.followed().unwrap();
    assert!(followed.reproduced(), "{followed}");
    assert_eq!(expiries(&branch).len(), 1);
    assert_eq!(expired(&branch), expired_in(&parent_root));
}

/// What the pairer in a store that is not running noted of holds that
/// ran out.
fn expired_in(root: &std::path::Path) -> Vec<Value> {
    read_model(root)
        .unwrap()
        .node_state("pairer")
        .get("expired")
        .and_then(|value| value.as_array().cloned())
        .unwrap_or_default()
}

/// The pairer, and a porter that passes a gate before it notes what it
/// was given to carry.
fn pairer_and_porter(gate: Gate) -> Components {
    components().with(
        "Porter",
        Contract::new().accepts_external(["load"]),
        move |ctx: &mut ActivationCtx<'_>, message: &Incoming| -> Result<(), HandlerError> {
            gate.pass();
            note(ctx, "carried", message.payload.clone());
            Ok(())
        },
    )
}

#[test]
fn following_ends_where_the_recording_lets_a_hold_run_out_that_is_not_a_hold_here() {
    use graphreact_kernel::{Branch, BranchPlan};
    let dir = tempfile::tempdir().unwrap();
    let (parent_root, branch_root) = (dir.path().join("parent"), dir.path().join("branch"));
    let floor = |components: &Components| {
        Structure::new()
            .with_node(
                components
                    .node("pairer", "Pairer")
                    .unwrap()
                    .with_capacity(2),
            )
            .with_node(components.node("porter", "Porter").unwrap())
    };
    // The recording: a part is held, a load is carried while it is, and
    // then the hold runs out.
    let open = Gate::default();
    open.open();
    let recorded = pairer_and_porter(open);
    let parent = Kernel::create(
        &KernelConfig::new(&parent_root),
        recorded.clone(),
        desk_registry(&Desk::default()),
        floor(&recorded),
    )
    .unwrap();
    let held = parent
        .send("pairer", "part", json!({ "name": "p1", "hold_ms": 1_500 }))
        .unwrap();
    assert!(eventually(|| held_seats(&parent) == [true]));
    let load = parent.send("porter", "load", json!({})).unwrap();
    for run in [&load, &held] {
        assert!(parent.wait_until(PATIENCE, |model| {
            model.run_status(run) == Some(RunStatus::Succeeded)
        }));
    }
    let ran_out = expiries(&parent);
    assert_eq!(ran_out.len(), 1);
    parent.shutdown();

    Branch::create(
        &parent_root,
        &branch_root,
        &BranchPlan::new("no change", [held.clone(), load.clone()]),
    )
    .unwrap();
    // Here the porter waits at a gate, so the replay stands still
    // between the hold and its running out.
    let gate = Gate::default();
    let branch = Branch::open(
        &KernelConfig::new(&branch_root),
        &parent_root,
        pairer_and_porter(gate.clone()),
        desk_registry(&Desk::default()),
        graphreact_persistence::EffectAdapterRegistry::default(),
    )
    .unwrap();
    let _open = OpenOnDrop(vec![gate.clone()]);
    std::thread::scope(|scope| {
        let replaying = scope.spawn(|| branch.replay());
        assert!(gate.wait_entered(1));
        assert_eq!(held_seats(&branch), [true]);
        // While it does, the host has the pairer let the part go. That
        // is a run of its own, which the recording does not have and the
        // replay does not hold back.
        let release = branch.send("pairer", "release", json!({})).unwrap();
        assert!(branch.wait_until(PATIENCE, |model| {
            model.run_status(&release) == Some(RunStatus::Succeeded)
        }));
        assert_eq!(held_seats(&branch), Vec::<bool>::new());
        assert_eq!(branch.followed().unwrap().difference, None);

        // The porter goes on, as recorded. Next the recording lets the
        // hold run out, and here there is no hold. No record would ever
        // show that, so following ends there, by itself.
        gate.open();
        replaying.join().unwrap().unwrap();
    });
    assert!(eventually(|| branch
        .followed()
        .unwrap()
        .difference
        .is_some()));
    let followed = branch.followed().unwrap();
    let difference = followed.difference.unwrap();
    // The four records before it were matched: each run's message from
    // outside and its one activation.
    assert_eq!((followed.followed, difference.position), (4, 4));
    assert!(matches!(
        &difference.expected,
        Some(RuntimeRecordV1::HoldExpired { message_id, .. }) if *message_id == ran_out[0].0
    ));
    assert_eq!(difference.found, None);
    // No hold ran out here, and the pairer was told of none.
    assert_eq!(expiries(&branch).len(), 0);
    assert_eq!(expired(&branch), Vec::<Value>::new());
    assert_eq!(branch.run_status(&held), Some(RunStatus::Succeeded));
    assert_eq!(branch.fault(), None);
}

#[test]
fn a_hold_that_runs_out_at_a_paused_node_is_recorded_when_it_is_due_and_its_word_waits() {
    let (_dir, kernel, _desk, _guard) = start_with(2, Duration::from_millis(300));
    let run = part(&kernel, "p1");
    assert!(eventually(|| held_seats(&kernel) == [true]));
    kernel.pause_node("pairer").unwrap();
    // The hold runs out on time: that is the clock's doing, not the
    // node's. The item is held no longer. The word waits, since a
    // paused node handles nothing, and the item keeps its seat until
    // the word is handled.
    assert!(eventually(|| expiries(&kernel).len() == 1));
    std::thread::sleep(Duration::from_millis(150));
    assert_eq!(expired(&kernel), Vec::<Value>::new());
    assert_eq!(held_seats(&kernel), [false]);
    assert_eq!(kernel.run_status(&run), Some(RunStatus::Running));
    kernel.resume_node("pairer").unwrap();
    assert!(kernel.wait_until(PATIENCE, |model| {
        model.run_status(&run) == Some(RunStatus::Succeeded)
    }));
    assert_eq!(expired(&kernel).len(), 1);
    assert_eq!(held_seats(&kernel), Vec::<bool>::new());
}

#[test]
fn a_hold_that_runs_out_at_a_suspended_node_is_recorded_when_it_is_due_and_its_word_waits() {
    // No desk is registered here, so a part that asks the desk
    // something fails its handler.
    let components = components();
    let structure = Structure::new().with_node(
        components
            .node("pairer", "Pairer")
            .unwrap()
            .with_capacity(2),
    );
    let dir = tempfile::tempdir().unwrap();
    let kernel = Kernel::create(
        &KernelConfig::new(dir.path()).with_hold_deadline(Duration::from_millis(700)),
        components,
        EffectAdapterRegistry::default(),
        structure,
    )
    .unwrap();
    // One part is held. Three more fail, one after the other, in the
    // other seat, and the third failure suspends the node.
    let run = part(&kernel, "p1");
    assert!(eventually(|| held_seats(&kernel) == [true]));
    for index in 0..3 {
        let bad = kernel
            .send(
                "pairer",
                "part",
                json!({ "name": format!("bad-{index}"), "ask": true }),
            )
            .unwrap();
        assert!(kernel.wait_until(PATIENCE, |model| {
            model.run_status(&bad) == Some(RunStatus::Failed)
        }));
    }
    assert!(kernel.wait_until(Duration::ZERO, |model| model.suspension("pairer").is_some()));
    assert_eq!(expiries(&kernel).len(), 0, "not due yet");

    // The hold runs out when it is due, though its node is suspended,
    // and the word waits.
    assert!(eventually(|| expiries(&kernel).len() == 1));
    std::thread::sleep(Duration::from_millis(150));
    assert_eq!(expired(&kernel), Vec::<Value>::new());
    assert_eq!(kernel.run_status(&run), Some(RunStatus::Running));
    kernel.resume_node("pairer").unwrap();
    assert!(kernel.wait_until(PATIENCE, |model| {
        model.run_status(&run) == Some(RunStatus::Succeeded)
    }));
    assert_eq!(expired(&kernel).len(), 1);
}
