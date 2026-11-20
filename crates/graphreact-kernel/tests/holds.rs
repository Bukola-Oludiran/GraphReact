//! Holding an item: a node keeps a seat for it, with nothing
//! outstanding, until a later activation releases it.

mod support;

use std::time::Duration;

use graphreact_kernel::{
    read_model, ActivationCtx, Changeset, Components, Contract, EdgeSpec, EffectRequest,
    HandlerError, Incoming, Kernel, KernelConfig, Structure, Submission,
};
use graphreact_persistence::{ActivationFlow, MessageId, RunId, RunStatus, RuntimeRecordV1};
use serde_json::{json, Value};
use support::{desk_registry, eventually, note, AnswerOnDrop, Desk, PATIENCE};

/// A node that holds the parts it is given until it is told to let them
/// go. A part may also ask the desk something, and the answer lets that
/// part go.
fn components() -> Components {
    Components::new().with(
        "Pairer",
        Contract::new()
            .accepts_external(["part", "release", "release.unknown", "swap", "blink"])
            .accepts(["answered", "unanswered"]),
        |ctx: &mut ActivationCtx<'_>, message: &Incoming| -> Result<(), HandlerError> {
            match message.message_type.as_str() {
                "part" => {
                    ctx.hold();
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
                _ => ctx.release(MessageId::new()),
            }
            Ok(())
        },
    )
}

fn start(seats: u32) -> (tempfile::TempDir, Kernel, Desk, AnswerOnDrop) {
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
        &KernelConfig::new(dir.path()),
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
                .accepts(["ball"])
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
