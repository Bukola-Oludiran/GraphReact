//! Stale requests. A node's request is refused as stale if anything it
//! touches was changed by a structural change committed after the node
//! asked.

mod support;

use graphreact_kernel::{
    ActivationCtx, ChangeAsk, Changeset, Components, Consent, Contract, EdgeSpec, HandlerError,
    Incoming, Kernel, KernelConfig, NodeSpec, Structure, Submission,
};
use graphreact_persistence::{EffectAdapterRegistry, RefusalKind, RunStatus, RuntimeRecordV1};
use serde_json::{json, Value};
use support::{bump, counter, Gate, PATIENCE};

fn drafts(source: &str, target: &str, kind: &str) -> EdgeSpec {
    EdgeSpec::new(source, target, kind).carrying(["draft"])
}

fn reviewer_contract() -> Contract {
    Contract::new().requires(["draft"]).emits(["draft"])
}

/// A reviewer of the lead's own, beside the existing one: fed by the
/// builder and feeding the shipper.
fn hire(lead: &str) -> Changeset {
    let id = format!("reviewer-of-{lead}");
    Changeset::new()
        .add_node(NodeSpec {
            capacity: graphreact_kernel::DEFAULT_CAPACITY,
            queue_limit: graphreact_kernel::DEFAULT_QUEUE_LIMIT,
            schedules: std::collections::BTreeMap::new(),
            id: id.clone(),
            component: "Reviewer".into(),
            version: "1".into(),
            judge: false,
            contract: reviewer_contract(),
            props: json!({}),
            funder: None,
            budget: 0,
        })
        .add_edge(drafts("builder", &id, "review"))
        .add_edge(drafts(&id, "shipper", "handoff"))
}

/// An assistant of the lead's own, connected to nothing.
fn hire_assistant(lead: &str) -> Changeset {
    Changeset::new().add_node(NodeSpec {
        capacity: graphreact_kernel::DEFAULT_CAPACITY,
        queue_limit: graphreact_kernel::DEFAULT_QUEUE_LIMIT,
        schedules: std::collections::BTreeMap::new(),
        id: format!("assistant-of-{lead}"),
        component: "Assistant".into(),
        version: "1".into(),
        judge: false,
        contract: Contract::new(),
        props: json!({}),
        funder: None,
        budget: 0,
    })
}

fn components(shipper_gate: Gate) -> Components {
    Components::new()
        .with(
            "Builder",
            // The builder lets anyone take its drafts.
            Contract::new()
                .accepts_external(["brief"])
                .emits(["draft"])
                .consent_to_emit("draft", Consent::accept_any()),
            |ctx: &mut ActivationCtx<'_>, _: &Incoming| -> Result<(), HandlerError> {
                ctx.emit("draft", Value::Null)?;
                Ok(())
            },
        )
        .with(
            "Reviewer",
            reviewer_contract(),
            |ctx: &mut ActivationCtx<'_>, _: &Incoming| -> Result<(), HandlerError> {
                ctx.emit("draft", Value::Null)?;
                Ok(())
            },
        )
        .with(
            "Shipper",
            Contract::new()
                .requires(["draft"])
                .consent_to_accept("draft", Consent::accept_from(["Reviewer"])),
            move |ctx: &mut ActivationCtx<'_>, _: &Incoming| -> Result<(), HandlerError> {
                shipper_gate.pass();
                bump(ctx, "shipped");
                Ok(())
            },
        )
        .with(
            "Lead",
            Contract::new()
                .accepts_external(["hire", "hire-assistant"])
                .accepts(["change_committed", "change_refused"]),
            |ctx: &mut ActivationCtx<'_>, message: &Incoming| -> Result<(), HandlerError> {
                let lead = ctx.node_id().to_owned();
                let ask = |changeset: Changeset| ChangeAsk {
                    changeset,
                    reason: "more hands".into(),
                    committed_type: "change_committed".into(),
                    refused_type: "change_refused".into(),
                };
                match message.message_type.as_str() {
                    "hire" => {
                        bump(ctx, "asked");
                        ctx.request_change(ask(hire(&lead)))?;
                    }
                    "hire-assistant" => {
                        ctx.request_change(ask(hire_assistant(&lead)))?;
                    }
                    "change_refused" => {
                        let mut heard = ctx
                            .state("refusals")
                            .and_then(|value| value.as_array().cloned())
                            .unwrap_or_default();
                        heard.push(message.payload["kind"].clone());
                        ctx.set_state("refusals", Value::Array(heard));
                        // Told its request was stale, it asks again.
                        if message.payload["kind"] == json!("stale") {
                            bump(ctx, "asked");
                            ctx.request_change(ask(hire(&lead)))?;
                        }
                    }
                    "change_committed" => {
                        ctx.set_state("committed", message.payload.clone());
                    }
                    other => return Err(format!("unexpected `{other}`").into()),
                }
                Ok(())
            },
        )
        .with(
            "Assistant",
            Contract::new(),
            |_: &mut ActivationCtx<'_>, _: &Incoming| -> Result<(), HandlerError> { Ok(()) },
        )
        .with(
            "Planner",
            Contract::new()
                .accepts_external(["plan", "write"])
                .accepts(["change_committed", "change_refused"])
                .emits(["note"]),
            |ctx: &mut ActivationCtx<'_>, message: &Incoming| -> Result<(), HandlerError> {
                let ask = |changeset: Changeset| ChangeAsk {
                    changeset,
                    reason: "somewhere to keep notes".into(),
                    committed_type: "change_committed".into(),
                    refused_type: "change_refused".into(),
                };
                let record = |ctx: &mut ActivationCtx<'_>, key: &str, value: Value| {
                    let mut list = ctx
                        .state(key)
                        .and_then(|value| value.as_array().cloned())
                        .unwrap_or_default();
                    list.push(value);
                    ctx.set_state(key, Value::Array(list));
                };
                match message.message_type.as_str() {
                    // In one activation: a notebook, and then an edge to
                    // it, as two requests. The second builds on the first.
                    "plan" => {
                        ctx.request_change(ask(Changeset::new().add_node(NodeSpec {
                            capacity: graphreact_kernel::DEFAULT_CAPACITY,
                            queue_limit: graphreact_kernel::DEFAULT_QUEUE_LIMIT,
                            schedules: std::collections::BTreeMap::new(),
                            id: "notebook".into(),
                            component: "Notebook".into(),
                            version: "1".into(),
                            judge: false,
                            contract: Contract::new().accepts(["note"]),
                            props: json!({}),
                            funder: None,
                            budget: 0,
                        })))?;
                        ctx.request_change(ask(Changeset::new().add_edge(
                            EdgeSpec::new("planner", "notebook", "notes").carrying(["note"]),
                        )))?;
                    }
                    "write" => {
                        ctx.emit("note", Value::Null)?;
                    }
                    "change_committed" => {
                        record(ctx, "committed", message.payload["version"].clone());
                    }
                    "change_refused" => {
                        record(ctx, "refusals", message.payload["kind"].clone());
                    }
                    other => return Err(format!("unexpected `{other}`").into()),
                }
                Ok(())
            },
        )
        .with(
            "Notebook",
            Contract::new().accepts(["note"]),
            |ctx: &mut ActivationCtx<'_>, _: &Incoming| -> Result<(), HandlerError> {
                bump(ctx, "notes");
                Ok(())
            },
        )
}

/// builder -> reviewer -> shipper, three leads with a unit each, and a
/// planner with a unit and nowhere yet to send its notes.
fn start(gate: Gate) -> (tempfile::TempDir, Kernel) {
    let components = components(gate);
    let lead = |id: &str| components.node(id, "Lead").unwrap().with_budget(1);
    let structure = Structure::new()
        .with_node(components.node("builder", "Builder").unwrap())
        .with_node(components.node("reviewer", "Reviewer").unwrap())
        .with_node(components.node("shipper", "Shipper").unwrap())
        .with_node(lead("lead-a"))
        .with_node(lead("lead-b"))
        .with_node(lead("lead-c"))
        .with_node(
            components
                .node("planner", "Planner")
                .unwrap()
                .with_budget(1),
        )
        .with_edge(drafts("builder", "reviewer", "review"))
        .with_edge(drafts("reviewer", "shipper", "handoff"));
    let dir = tempfile::tempdir().unwrap();
    let kernel = Kernel::create(
        &KernelConfig::new(dir.path()),
        components,
        EffectAdapterRegistry::default(),
        structure,
    )
    .unwrap();
    (dir, kernel)
}

fn refusals(kernel: &Kernel) -> Vec<(String, RefusalKind, String)> {
    kernel
        .log()
        .unwrap()
        .into_iter()
        .filter_map(|record| match record {
            RuntimeRecordV1::ChangeRefused {
                node_id,
                kind,
                detail,
                ..
            } => Some((node_id, kind, detail)),
            _ => None,
        })
        .collect()
}

#[test]
fn of_two_requests_from_the_same_version_the_second_is_stale_and_succeeds_when_asked_again() {
    let gate = Gate::default();
    let (_dir, kernel) = start(gate.clone());

    // A draft reaches the shipper, which stays inside its handler. Every
    // change that touches the shipper now has to wait at the door.
    kernel.send("builder", "brief", Value::Null).unwrap();
    assert!(gate.wait_entered(1));

    // Two leads each ask for a reviewer beside the existing one, and a
    // third asks for something that touches nobody else. All three
    // activations commit under version 1, while the first waits at the door.
    let run_a = kernel.send("lead-a", "hire", Value::Null).unwrap();
    assert!(kernel.wait_until(PATIENCE, |model| model.pending_requests().len() == 1));
    let run_b = kernel.send("lead-b", "hire", Value::Null).unwrap();
    assert!(kernel.wait_until(PATIENCE, |model| model.pending_requests().len() == 2));
    kernel
        .send("lead-c", "hire-assistant", Value::Null)
        .unwrap();
    assert!(kernel.wait_until(PATIENCE, |model| model.pending_requests().len() == 3));
    assert_eq!(kernel.version(), 1);
    assert!(kernel.wait_until(PATIENCE, |model| {
        model
            .pending_requests()
            .iter()
            .all(|pending| pending.asked_under == 1)
    }));

    gate.open();
    assert!(kernel.wait_idle(PATIENCE));

    // The first succeeded: version 2.
    let structure = kernel.structure();
    assert!(structure.nodes.contains_key("reviewer-of-lead-a"));
    assert_eq!(
        kernel.state("lead-a", "committed").unwrap()["version"],
        json!(2)
    );
    assert_eq!(kernel.state("lead-a", "refusals"), None);

    // The second was refused as stale, with a typed reason, and was told.
    let refused = refusals(&kernel);
    assert_eq!(refused.len(), 1, "{refused:#?}");
    let (node, kind, detail) = &refused[0];
    assert_eq!(node, "lead-b");
    assert_eq!(*kind, RefusalKind::Stale);
    assert_eq!(
        detail,
        "the request was made under version 1, and version 2 has since changed node `builder`, which it touches; ask again"
    );
    assert_eq!(
        kernel.state("lead-b", "refusals"),
        Some(json!(["stale"])),
        "the node heard the outcome like any other refusal"
    );

    // The third touched nothing the first change did. It was not stale,
    // though it too was asked under version 1 and submitted under version 2.
    assert!(structure.nodes.contains_key("assistant-of-lead-c"));
    assert_eq!(
        kernel.state("lead-c", "committed").unwrap()["version"],
        json!(3)
    );

    // Having heard, the second asked again, under the version it then
    // saw, and succeeded.
    assert_eq!(counter(&kernel, "lead-b", "asked"), 2);
    assert!(structure.nodes.contains_key("reviewer-of-lead-b"));
    assert_eq!(
        kernel.state("lead-b", "committed").unwrap()["version"],
        json!(4)
    );
    assert_eq!(kernel.version(), 4);
    assert_eq!(kernel.balance("lead-a"), Some(0));
    assert_eq!(
        kernel.balance("lead-b"),
        Some(0),
        "charged once, for the one that went through"
    );
    // A refusal is an answer, not a failure.
    assert_eq!(kernel.run_status(&run_a), Some(RunStatus::Succeeded));
    assert_eq!(kernel.run_status(&run_b), Some(RunStatus::Succeeded));

    // All three reviewers now pass drafts to the shipper.
    let before = counter(&kernel, "shipper", "shipped");
    kernel.send("builder", "brief", Value::Null).unwrap();
    assert!(kernel.wait_idle(PATIENCE));
    assert_eq!(counter(&kernel, "shipper", "shipped"), before + 3);
}

#[test]
fn a_request_is_not_stale_when_what_changed_is_unrelated() {
    let gate = Gate::default();
    gate.open();
    let (_dir, kernel) = start(gate);

    // The host adds an unrelated node. Version 2.
    let spare = NodeSpec {
        capacity: graphreact_kernel::DEFAULT_CAPACITY,
        queue_limit: graphreact_kernel::DEFAULT_QUEUE_LIMIT,
        schedules: std::collections::BTreeMap::new(),
        id: "spare".into(),
        component: "Assistant".into(),
        version: "1".into(),
        judge: false,
        contract: Contract::new(),
        props: json!({}),
        funder: None,
        budget: 0,
    };
    kernel
        .door()
        .submit(Submission::new(
            Changeset::new().add_node(spare),
            "test",
            "unrelated",
        ))
        .unwrap();

    // A lead asks afterwards. Its request was made under version 2, and
    // nothing has changed since.
    kernel.send("lead-a", "hire", Value::Null).unwrap();
    assert!(kernel.wait_idle(PATIENCE));
    assert_eq!(kernel.version(), 3);
    assert!(refusals(&kernel).is_empty());
    assert!(kernel.structure().nodes.contains_key("reviewer-of-lead-a"));
}

#[test]
fn a_request_is_not_made_stale_by_an_earlier_request_from_the_same_activation() {
    let gate = Gate::default();
    gate.open();
    let (_dir, kernel) = start(gate);

    // One handler, one activation, two requests: a node, and an edge to it.
    let run = kernel.send("planner", "plan", Value::Null).unwrap();
    assert!(kernel.wait_idle(PATIENCE));

    // Both succeeded, in the order they were asked, as two versions.
    assert!(refusals(&kernel).is_empty(), "{:#?}", refusals(&kernel));
    assert_eq!(kernel.version(), 3);
    assert_eq!(
        kernel.state("planner", "committed"),
        Some(json!([2, 3])),
        "the planner heard both outcomes"
    );
    assert_eq!(kernel.state("planner", "refusals"), None);
    let structure = kernel.structure();
    assert_eq!(
        structure.nodes["notebook"].funder.as_deref(),
        Some("planner")
    );
    assert!(structure
        .find_edge("planner", "notebook", "notes")
        .is_some());
    assert_eq!(kernel.balance("planner"), Some(0));
    assert_eq!(kernel.run_status(&run), Some(RunStatus::Succeeded));

    // In the log: one activation carrying both requests, and two changes
    // that both name that activation as their cause. The second was made
    // after the first had already touched the notebook.
    let log = kernel.log().unwrap();
    let asking = log
        .iter()
        .find_map(|record| match record {
            RuntimeRecordV1::ActivationCommitted(commit) if commit.change_requests.len() == 2 => {
                Some(commit)
            }
            _ => None,
        })
        .expect("one activation should carry both requests");
    let changes: Vec<_> = log
        .iter()
        .filter_map(|record| match record {
            RuntimeRecordV1::StructureChanged(change) => Some(change),
            _ => None,
        })
        .collect();
    assert_eq!(changes.len(), 2);
    for (change, request) in changes.iter().zip(&asking.change_requests) {
        let cause = change.cause.as_ref().unwrap();
        assert_eq!(cause.input_message_id, asking.input_message_id);
        assert_eq!(cause.request_id, request.id);
    }

    // The edge works.
    kernel.send("planner", "write", Value::Null).unwrap();
    assert!(kernel.wait_idle(PATIENCE));
    assert_eq!(counter(&kernel, "notebook", "notes"), 1);
}
