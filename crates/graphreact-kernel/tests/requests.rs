//! Node change requests: an output of an activation, submitted by the
//! kernel after the commit, with the outcome returned as a message.

mod support;

use std::time::Duration;

use graphreact_kernel::{
    ActivationCtx, ChangeAsk, Changeset, Components, Contract, HandlerError, Incoming, Kernel,
    KernelConfig, NodeSpec, Structure, DOOR,
};
use graphreact_persistence::{
    BudgetEntryKind, EffectAdapterRegistry, Party, RefusalKind, RunStatus, RuntimeRecordV1,
};
use serde_json::{json, Value};
use support::{bump, counter, Gate, PATIENCE};

fn helper_contract() -> Contract {
    Contract::new().accepts_external(["tick"])
}

/// A helper as a request would describe it. No funder: the kernel sets it.
fn helper(id: &str, budget: u64) -> NodeSpec {
    NodeSpec {
        capacity: graphreact_kernel::DEFAULT_CAPACITY,
        queue_limit: graphreact_kernel::DEFAULT_QUEUE_LIMIT,
        schedules: std::collections::BTreeMap::new(),
        id: id.to_owned(),
        component: "Helper".to_owned(),
        version: "1".into(),
        judge: false,
        contract: helper_contract(),
        props: json!({}),
        funder: None,
        budget,
    }
}

/// What the organiser asks for, chosen by the message it is sent.
fn changeset_for(plan: &Value) -> Changeset {
    match plan["do"].as_str().unwrap_or_default() {
        "add" => Changeset::new().add_node(helper(
            plan["id"].as_str().unwrap_or("helper"),
            plan["budget"].as_u64().unwrap_or(0),
        )),
        "add-charged-to-bystander" => {
            Changeset::new().add_node(helper("helper", 0).funded_by("bystander"))
        }
        "remove" => Changeset::new().remove_node(plan["id"].as_str().unwrap_or_default()),
        other => panic!("unknown plan `{other}`"),
    }
}

fn components(helper_gate: Gate) -> Components {
    Components::new()
        .with(
            "Organiser",
            Contract::new()
                .accepts_external(["plan"])
                .accepts(["change_committed", "change_refused"]),
            |ctx: &mut ActivationCtx<'_>, message: &Incoming| -> Result<(), HandlerError> {
                match message.message_type.as_str() {
                    "plan" => {
                        let id = ctx.request_change(ChangeAsk {
                            changeset: changeset_for(&message.payload),
                            reason: "the organiser's plan".into(),
                            committed_type: "change_committed".into(),
                            refused_type: "change_refused".into(),
                        })?;
                        ctx.set_state("asked", json!(id.as_str()));
                    }
                    "change_committed" => {
                        assert_eq!(message.from, DOOR);
                        ctx.set_state("committed", message.payload.clone());
                    }
                    "change_refused" => {
                        assert_eq!(message.from, DOOR);
                        ctx.set_state("refused", message.payload.clone());
                    }
                    other => return Err(format!("unexpected `{other}`").into()),
                }
                Ok(())
            },
        )
        .with(
            "Helper",
            helper_contract(),
            move |ctx: &mut ActivationCtx<'_>, _: &Incoming| -> Result<(), HandlerError> {
                helper_gate.pass();
                bump(ctx, "ticks");
                Ok(())
            },
        )
        .with(
            "Mute",
            Contract::new().accepts_external(["plan"]),
            |ctx: &mut ActivationCtx<'_>, message: &Incoming| -> Result<(), HandlerError> {
                // It accepts neither outcome type, so it cannot ask.
                let asked = ctx.request_change(ChangeAsk {
                    changeset: changeset_for(&message.payload),
                    reason: "cannot hear the answer".into(),
                    committed_type: "change_committed".into(),
                    refused_type: "change_refused".into(),
                });
                ctx.set_state("refused_up_front", json!(asked.is_err()));
                Ok(())
            },
        )
}

struct World {
    _dir: tempfile::TempDir,
    kernel: Kernel,
    gate: Gate,
}

/// An organiser with the given budget, and a bystander the host funds.
fn world(organiser_budget: u64, config: impl FnOnce(KernelConfig) -> KernelConfig) -> World {
    let gate = Gate::default();
    let components = components(gate.clone());
    let structure = Structure::new()
        .with_node(
            components
                .node("organiser", "Organiser")
                .unwrap()
                .with_budget(organiser_budget),
        )
        .with_node(components.node("bystander", "Helper").unwrap())
        .with_node(components.node("mute", "Mute").unwrap().with_budget(5));
    let dir = tempfile::tempdir().unwrap();
    let kernel = Kernel::create(
        &config(KernelConfig::new(dir.path())),
        components,
        EffectAdapterRegistry::default(),
        structure,
    )
    .unwrap();
    World {
        _dir: dir,
        kernel,
        gate,
    }
}

fn count(kernel: &Kernel, wanted: fn(&RuntimeRecordV1) -> bool) -> usize {
    kernel
        .log()
        .unwrap()
        .iter()
        .filter(|record| wanted(record))
        .count()
}

#[test]
fn a_node_asks_for_a_node_pays_for_it_and_is_told_when_it_is_there() {
    let world = world(3, |config| config);
    let kernel = &world.kernel;
    world.gate.open();

    let run = kernel
        .send("organiser", "plan", json!({"do": "add", "budget": 1}))
        .unwrap();
    assert!(kernel.wait_idle(PATIENCE));

    // The helper exists, funded by the node that asked, which paid a unit
    // and the helper's budget.
    assert_eq!(kernel.version(), 2);
    let structure = kernel.structure();
    assert_eq!(
        structure.nodes["helper"].funder.as_deref(),
        Some("organiser")
    );
    assert_eq!(kernel.balance("organiser"), Some(1));
    assert_eq!(kernel.balance("helper"), Some(1));

    // The organiser was told, on a system route, in the same run.
    let asked = kernel.state("organiser", "asked").unwrap();
    let committed = kernel.state("organiser", "committed").unwrap();
    assert_eq!(committed["request"], asked);
    assert_eq!(committed["version"], json!(2));
    assert_eq!(committed["digest"], json!(kernel.digest().hex()));
    assert_eq!(kernel.run_status(&run), Some(RunStatus::Succeeded));

    // In the log: the request in the activation's commit; then one change
    // record that names who asked, why, and what it cost, and carries the
    // message that tells the node; then the activation that handled it.
    let log = kernel.log().unwrap();
    assert_eq!(log.len(), 4, "{log:#?}");
    let RuntimeRecordV1::ActivationCommitted(asking) = &log[1] else {
        panic!("the second record should be the organiser's activation");
    };
    assert_eq!(asking.change_requests.len(), 1);
    assert_eq!(json!(asking.change_requests[0].id.as_str()), asked);
    assert_eq!(
        asking.resulting_status,
        RunStatus::Waiting,
        "the run is not over while the request is unsettled"
    );
    let RuntimeRecordV1::StructureChanged(change) = &log[2] else {
        panic!("the third record should be the change");
    };
    assert_eq!(change.requested_by, Party::Node("organiser".into()));
    let cause = change.cause.as_ref().unwrap();
    assert_eq!(cause.request_id, asking.change_requests[0].id);
    assert_eq!(cause.input_message_id, asking.input_message_id);
    assert_eq!(cause.run_id, run);
    assert_eq!(change.reason, "the organiser's plan");
    assert_eq!(change.charges.len(), 1);
    assert_eq!(change.charges[0].account, Party::Node("organiser".into()));
    assert_eq!(change.charges[0].delta, -2);
    assert_eq!(change.charges[0].kind, BudgetEntryKind::NodeCreated);
    let outcome = change.outcome_message.as_ref().unwrap();
    assert_eq!(
        (outcome.from.as_str(), outcome.to.as_str()),
        (DOOR, "organiser")
    );
    let RuntimeRecordV1::ActivationCommitted(told) = &log[3] else {
        panic!("the fourth record should be the organiser hearing the outcome");
    };
    assert_eq!(told.input_message_id, outcome.id);
    assert_eq!(told.resulting_status, RunStatus::Succeeded);

    // The new node does nothing until a message arrives, then works.
    assert_eq!(counter(kernel, "helper", "ticks"), 0);
    kernel.send("helper", "tick", Value::Null).unwrap();
    assert!(kernel.wait_idle(PATIENCE));
    assert_eq!(counter(kernel, "helper", "ticks"), 1);
}

#[test]
fn the_payer_is_set_by_the_kernel_not_by_the_request() {
    let world = world(3, |config| config);
    let kernel = &world.kernel;
    kernel
        .send(
            "organiser",
            "plan",
            json!({"do": "add-charged-to-bystander"}),
        )
        .unwrap();
    assert!(kernel.wait_idle(PATIENCE));

    // The request named the bystander as funder. The organiser asked, so
    // the organiser funds it and pays.
    assert_eq!(
        kernel.structure().nodes["helper"].funder.as_deref(),
        Some("organiser")
    );
    assert_eq!(kernel.balance("organiser"), Some(2));
    assert_eq!(kernel.balance("bystander"), Some(0));
}

#[test]
fn a_request_without_authority_is_refused_recorded_and_the_node_is_told() {
    let world = world(3, |config| config);
    let kernel = &world.kernel;
    let run = kernel
        .send(
            "organiser",
            "plan",
            json!({"do": "remove", "id": "bystander"}),
        )
        .unwrap();
    assert!(kernel.wait_idle(PATIENCE));

    assert_eq!(kernel.version(), 1, "nothing changed");
    assert!(kernel.structure().nodes.contains_key("bystander"));

    let refused = kernel.state("organiser", "refused").unwrap();
    assert_eq!(
        refused["request"],
        kernel.state("organiser", "asked").unwrap()
    );
    assert_eq!(refused["kind"], json!("no_authority"));
    assert!(
        refused["detail"]
            .as_str()
            .unwrap()
            .contains("has no authority over `bystander`"),
        "{refused}"
    );
    // A refusal is an answer, not a failure: the run ends well.
    assert_eq!(kernel.run_status(&run), Some(RunStatus::Succeeded));
    assert!(kernel.dead_letters().is_empty());

    let log = kernel.log().unwrap();
    let Some(RuntimeRecordV1::ChangeRefused {
        node_id,
        kind,
        run_id,
        outcome_message,
        ..
    }) = log
        .iter()
        .find(|record| matches!(record, RuntimeRecordV1::ChangeRefused { .. }))
    else {
        panic!("a refusal should be in the log: {log:#?}");
    };
    assert_eq!(node_id, "organiser");
    assert_eq!(*kind, RefusalKind::NoAuthority);
    assert_eq!(*run_id, run);
    assert!(outcome_message.is_some());
    assert_eq!(
        count(kernel, |record| matches!(
            record,
            RuntimeRecordV1::StructureChanged(_)
        )),
        0
    );
}

#[test]
fn a_request_the_node_cannot_pay_for_is_refused() {
    let world = world(1, |config| config);
    let kernel = &world.kernel;
    // A helper with a budget of 1 costs 2. The organiser has 1.
    kernel
        .send("organiser", "plan", json!({"do": "add", "budget": 1}))
        .unwrap();
    assert!(kernel.wait_idle(PATIENCE));
    assert_eq!(kernel.version(), 1);
    assert_eq!(kernel.balance("organiser"), Some(1), "nothing was charged");
    let refused = kernel.state("organiser", "refused").unwrap();
    assert_eq!(refused["kind"], json!("cannot_pay"));
    assert!(refused["detail"].as_str().unwrap().contains("short by 1"));

    // One it can afford goes through.
    kernel
        .send("organiser", "plan", json!({"do": "add", "budget": 0}))
        .unwrap();
    assert!(kernel.wait_idle(PATIENCE));
    assert_eq!(kernel.version(), 2);
    assert_eq!(kernel.balance("organiser"), Some(0));
}

#[test]
fn a_node_that_could_not_be_told_the_outcome_cannot_ask() {
    let world = world(3, |config| config);
    let kernel = &world.kernel;
    kernel.send("mute", "plan", json!({"do": "add"})).unwrap();
    assert!(kernel.wait_idle(PATIENCE));
    assert_eq!(kernel.state("mute", "refused_up_front"), Some(json!(true)));
    assert_eq!(kernel.version(), 1);
    assert_eq!(
        count(kernel, |record| matches!(
            record,
            RuntimeRecordV1::ChangeRefused { .. }
        )),
        0,
        "nothing was asked, so nothing was refused"
    );
}

#[test]
fn a_node_can_remove_itself_and_there_is_nobody_left_to_tell() {
    let world = world(3, |config| config);
    let kernel = &world.kernel;
    let run = kernel
        .send(
            "organiser",
            "plan",
            json!({"do": "remove", "id": "organiser"}),
        )
        .unwrap();
    assert!(kernel.wait_idle(PATIENCE));

    assert_eq!(kernel.version(), 2);
    assert!(!kernel.structure().nodes.contains_key("organiser"));
    assert!(kernel.dead_letters().is_empty());
    assert_eq!(kernel.run_status(&run), Some(RunStatus::Succeeded));
    let log = kernel.log().unwrap();
    let Some(RuntimeRecordV1::StructureChanged(change)) = log.last() else {
        panic!("the last record should be the change");
    };
    assert_eq!(change.requested_by, Party::Node("organiser".into()));
    assert!(change.outcome_message.is_none());
}

#[test]
fn a_request_that_times_out_at_the_door_is_refused_and_can_be_made_again() {
    let world = world(3, |config| {
        config.with_door_wait_timeout(Duration::from_millis(150))
    });
    let kernel = &world.kernel;

    // First a helper of the organiser's own. The gate is shut, so once it
    // has mail it will be busy.
    kernel
        .send("organiser", "plan", json!({"do": "add"}))
        .unwrap();
    assert!(kernel.wait_until(PATIENCE, |model| model.version() == 2));
    kernel.send("helper", "tick", Value::Null).unwrap();
    assert!(world.gate.wait_entered(1));

    // Removing it has to wait for its activation, and gives up.
    kernel
        .send("organiser", "plan", json!({"do": "remove", "id": "helper"}))
        .unwrap();
    assert!(kernel.wait_until(PATIENCE, |model| {
        model
            .node_state("organiser")
            .get("refused")
            .is_some_and(|refused| refused["kind"] == json!("door_timeout"))
    }));
    assert_eq!(kernel.version(), 2);
    assert!(kernel.structure().nodes.contains_key("helper"));

    // Once the helper is free the same request goes through.
    world.gate.open();
    assert!(kernel.wait_idle(PATIENCE));
    kernel
        .send("organiser", "plan", json!({"do": "remove", "id": "helper"}))
        .unwrap();
    assert!(kernel.wait_idle(PATIENCE));
    assert_eq!(kernel.version(), 3);
    assert!(!kernel.structure().nodes.contains_key("helper"));
    assert_eq!(kernel.balance("organiser"), Some(3), "its unit came back");
}
