//! A component with several versions, for the tests of moving a node
//! from one version of its component to another.

use graphreact_kernel::{
    ActivationCtx, ChangeAsk, Component, Components, Contract, EdgeSpec, EffectRequest,
    HandlerError, Incoming, NodeState, Structure,
};
use serde_json::json;

use super::{bump, note};

/// A teller counts what it is sent and notes each thing it handles,
/// with a mark that says which version of it handled it. A count may
/// have it ask the desk, send a tally on, or ask to be moved to version
/// 2 itself.
pub fn teller(
    version: &str,
    contract: Contract,
    mark: &'static str,
    count_under: &'static str,
    fails_on_bad: bool,
) -> Component {
    Component::new(
        contract,
        move |ctx: &mut ActivationCtx<'_>, message: &Incoming| -> Result<(), HandlerError> {
            let said = &message.payload;
            let name = said["name"].as_str().unwrap_or_default();
            match message.message_type.as_str() {
                "count" | "legacy" => {
                    if fails_on_bad && said["bad"] == true {
                        return Err(String::from("this cannot be counted").into());
                    }
                    bump(ctx, count_under);
                    note(ctx, "seen", json!(format!("{mark}:{name}")));
                    if said["ask"] == true {
                        ctx.effect(EffectRequest {
                            key: "ask".into(),
                            adapter: "desk".into(),
                            operation: "ask".into(),
                            input: json!({ "name": name }),
                            result_type: "told".into(),
                            error_type: "tell.failed".into(),
                        })?;
                    }
                    if said["tally"] == true {
                        ctx.emit("tally", json!({ "name": name }))?;
                    }
                    if said["promote"] == true {
                        ctx.request_change(ChangeAsk {
                            changeset: tellers().change_to("teller", "Teller", "2").unwrap(),
                            reason: "the teller would like to be version 2".into(),
                            committed_type: "changed".into(),
                            refused_type: "not.changed".into(),
                        })?;
                    }
                }
                "told" => note(ctx, "seen", json!(format!("{mark}:told:{name}"))),
                other => note(ctx, "seen", json!(format!("{mark}:{other}"))),
            }
            Ok(())
        },
    )
    .version(version)
}

pub fn answers() -> [&'static str; 4] {
    ["told", "tell.failed", "changed", "not.changed"]
}

/// Version 1 of the teller. It takes `count` and `legacy` from outside.
pub fn first_contract() -> Contract {
    Contract::new()
        .accepts_external(["count", "legacy"])
        .accepts(answers())
        .emits(["tally"])
}

/// Version 2: no `legacy`.
pub fn second_contract() -> Contract {
    Contract::new()
        .accepts_external(["count"])
        .accepts(answers())
        .emits(["tally"])
}

/// Every version of the teller there is, a sink for its tallies, and a
/// boss that asks for a teller to be moved to a version.
///
/// - 1 counts under `n`, and fails on a bad count.
/// - 2 counts under `total`, takes no `legacy`, and does not fail.
/// - 3 is 2, and sends no tallies.
/// - 4 is 2, and takes no answer from the desk.
pub fn tellers() -> Components {
    Components::new()
        .register("Teller", teller("1", first_contract(), "v1", "n", true))
        .register(
            "Teller",
            teller("2", second_contract(), "v2", "total", false),
        )
        .register(
            "Teller",
            teller(
                "3",
                Contract::new()
                    .accepts_external(["count"])
                    .accepts(answers()),
                "v3",
                "total",
                false,
            ),
        )
        .register(
            "Teller",
            teller(
                "4",
                Contract::new()
                    .accepts_external(["count"])
                    .accepts(["changed", "not.changed"])
                    .emits(["tally"]),
                "v4",
                "total",
                false,
            ),
        )
        .with(
            "Sink",
            Contract::new().accepts(["tally"]),
            |ctx: &mut ActivationCtx<'_>, message: &Incoming| -> Result<(), HandlerError> {
                note(ctx, "tallies", message.payload["name"].clone());
                Ok(())
            },
        )
        .with(
            "Boss",
            Contract::new()
                .accepts_external(["upgrade"])
                .accepts(["changed", "not.changed"]),
            |ctx: &mut ActivationCtx<'_>, message: &Incoming| -> Result<(), HandlerError> {
                if message.message_type == "upgrade" {
                    let version = message.payload["to"].as_str().unwrap_or("2");
                    let node = message.payload["node"].as_str().unwrap_or("teller");
                    ctx.request_change(ChangeAsk {
                        changeset: tellers().change_to(node, "Teller", version).unwrap(),
                        reason: format!("move `{node}` to version {version}"),
                        committed_type: "changed".into(),
                        refused_type: "not.changed".into(),
                    })?;
                } else {
                    note(ctx, "outcomes", message.payload.clone());
                }
                Ok(())
            },
        )
}

/// A converter from version 1 to version 2: the count moves from `n` to
/// `total`, and the rest of the state passes as it is.
// A converter may refuse. This one never does.
#[allow(clippy::unnecessary_wraps)]
pub fn n_to_total(mut state: NodeState) -> Result<NodeState, String> {
    let count = state.remove("n").unwrap_or(json!(0));
    state.insert("total".into(), count);
    state.insert("converted".into(), json!(true));
    Ok(state)
}

/// boss funds a teller at version 1, with two seats, which sends
/// tallies to a sink. `funder` is who funds the teller: the boss, or
/// the host.
pub fn floor(funded_by_boss: bool) -> Structure {
    let components = tellers();
    let mut teller = components
        .node_at("teller", "Teller", "1")
        .unwrap()
        .with_capacity(2)
        .with_queue_limit(5);
    if funded_by_boss {
        teller = teller.funded_by("boss");
    }
    Structure::new()
        .with_node(components.node("boss", "Boss").unwrap().with_budget(5))
        .with_node(teller)
        .with_node(components.node("sink", "Sink").unwrap())
        .with_edge(EdgeSpec::new("teller", "sink", "tallies").carrying(["tally"]))
}
