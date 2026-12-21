//! Component versions, judge components, and the rules that go with them.
mod support;

use graphreact_kernel::{
    ActivationCtx, ChangeAsk, ChangeError, Changeset, Component, Components, Contract, EdgeSpec,
    HandlerError, Incoming, Kernel, KernelConfig, KernelError, PlanError, Structure, Submission,
    ValidationError,
};
use graphreact_persistence::{EffectAdapterRegistry, RefusalKind, RuntimeRecordV1};
use serde_json::{json, Value};
use support::{bump, counter, PATIENCE};

fn start(dir: &tempfile::TempDir, components: Components, structure: Structure) -> Kernel {
    Kernel::create(
        &KernelConfig::new(dir.path()),
        components,
        EffectAdapterRegistry::default(),
        structure,
    )
    .unwrap()
}

/// A counter that adds `step` to its count for every tick.
fn counter_adding(step: u64) -> Component {
    Component::new(
        Contract::new().accepts_external(["tick"]),
        move |ctx: &mut ActivationCtx<'_>, _: &Incoming| -> Result<(), HandlerError> {
            let count = ctx.state("count").and_then(Value::as_u64).unwrap_or(0);
            ctx.set_state("count", json!(count + step));
            Ok(())
        },
    )
}

fn counters() -> Components {
    Components::new()
        .register("Counter", counter_adding(1))
        .register("Counter", counter_adding(10).version("2"))
}

#[test]
fn two_versions_of_a_component_run_side_by_side() {
    let dir = tempfile::tempdir().unwrap();
    let components = counters();
    // With two versions registered, a node has to say which it is.
    assert!(components.node("old", "Counter").is_none());
    let old = components.node_at("old", "Counter", "1").unwrap();
    let new = components.node_at("new", "Counter", "2").unwrap();
    assert_eq!((old.version.as_str(), new.version.as_str()), ("1", "2"));

    let kernel = start(
        &dir,
        components,
        Structure::new().with_node(old).with_node(new),
    );
    kernel.send("old", "tick", json!({})).unwrap();
    kernel.send("new", "tick", json!({})).unwrap();
    assert!(kernel.wait_idle(PATIENCE));
    assert_eq!(counter(&kernel, "old", "count"), 1);
    assert_eq!(counter(&kernel, "new", "count"), 10);
}

#[test]
fn a_node_moves_to_another_version_of_its_component_as_a_change() {
    let dir = tempfile::tempdir().unwrap();
    let components = counters();
    let before = Structure::new().with_node(components.node_at("a", "Counter", "1").unwrap());
    let after = Structure::new().with_node(components.node_at("a", "Counter", "2").unwrap());
    assert_ne!(before.digest(), after.digest());

    let kernel = start(&dir, components, before.clone());
    kernel.send("a", "tick", json!({})).unwrap();
    assert!(kernel.wait_idle(PATIENCE));
    assert_eq!(counter(&kernel, "a", "count"), 1);

    let receipt = kernel
        .door()
        .submit(Submission::new(
            Changeset::between(&before, &after),
            "test",
            "version 2 of the counter",
        ))
        .unwrap();
    assert_eq!(receipt.digest, after.digest());
    // Replacing a node starts it empty; then it runs the new code.
    kernel.send("a", "tick", json!({})).unwrap();
    assert!(kernel.wait_idle(PATIENCE));
    assert_eq!(counter(&kernel, "a", "count"), 10);
}

#[test]
fn a_node_must_name_a_registered_version_and_agree_about_being_a_judge() {
    let dir = tempfile::tempdir().unwrap();
    let components = counters();
    let good = components.node_at("a", "Counter", "1").unwrap();

    let mut unknown = good.clone();
    unknown.id = "b".into();
    unknown.version = "3".into();
    let refused = Kernel::create(
        &KernelConfig::new(dir.path().join("unknown")),
        components.clone(),
        EffectAdapterRegistry::default(),
        Structure::new().with_node(unknown.clone()),
    );
    assert!(matches!(
        refused,
        Err(KernelError::InvalidStructure(errors))
            if errors == vec![PlanError::UnknownVersion {
                node: "b".into(),
                component: "Counter".into(),
                version: "3".into(),
            }]
    ));

    let kernel = start(&dir, components, Structure::new().with_node(good.clone()));
    let door = kernel.door();
    let added = door.submit(Submission::new(
        Changeset::new().add_node(unknown),
        "test",
        "a version nobody registered",
    ));
    assert!(matches!(
        added,
        Err(ChangeError::Rejected(errors))
            if errors.contains(&PlanError::UnknownVersion {
                node: "b".into(),
                component: "Counter".into(),
                version: "3".into(),
            })
    ));

    // A node cannot make itself a judge by saying so.
    let mut pretender = good;
    pretender.id = "c".into();
    pretender.judge = true;
    let added = door.submit(Submission::new(
        Changeset::new().add_node(pretender),
        "test",
        "a judge by its own word",
    ));
    assert!(matches!(
        added,
        Err(ChangeError::Rejected(errors))
            if errors.contains(&PlanError::JudgeMismatch {
                node: "c".into(),
                component: "Counter".into(),
            })
    ));
    assert_eq!(kernel.version(), 1);
}

/// A worker that drafts, and two components with the same handler, one a
/// judge and one not: on a draft each asks to cut the edge that brought it.
fn court() -> Components {
    let cut_my_edge = |ctx: &mut ActivationCtx<'_>,
                       message: &Incoming|
     -> Result<(), HandlerError> {
        match message.message_type.as_str() {
            "draft" => {
                let me = ctx.node_id().to_owned();
                ctx.request_change(ChangeAsk {
                    changeset: Changeset::new().remove_edge(EdgeSpec::new("worker", me, "work")),
                    reason: "stop sending me drafts".into(),
                    committed_type: "cut".into(),
                    refused_type: "not_cut".into(),
                })?;
            }
            "cut" => {
                bump(ctx, "cut");
            }
            "not_cut" => {
                bump(ctx, "refused");
                ctx.set_state("kind", message.payload["kind"].clone());
            }
            other => return Err(format!("cannot handle `{other}`").into()),
        }
        Ok(())
    };
    let listens = Contract::new().accepts(["draft", "cut", "not_cut", "verdict"]);
    Components::new()
        .with(
            "Worker",
            Contract::new()
                .accepts_external(["brief"])
                .accepts(["verdict"])
                .emits(["draft"]),
            |ctx: &mut ActivationCtx<'_>, _: &Incoming| -> Result<(), HandlerError> {
                ctx.emit("draft", json!({}))?;
                Ok(())
            },
        )
        .register("Clerk", Component::new(listens.clone(), cut_my_edge))
        .register(
            "Judge",
            Component::new(listens.emits(["verdict"]), cut_my_edge).judge(),
        )
}

fn courtroom(components: &Components) -> Structure {
    Structure::new()
        .with_node(components.node("worker", "Worker").unwrap())
        .with_node(components.node("clerk", "Clerk").unwrap())
        .with_node(components.node("judge", "Judge").unwrap())
        .with_edge(EdgeSpec::new("worker", "clerk", "work").carrying(["draft"]))
        .with_edge(EdgeSpec::new("worker", "judge", "work").carrying(["draft"]))
}

#[test]
fn a_judge_with_an_edge_back_to_a_worker_fails_validation() {
    let dir = tempfile::tempdir().unwrap();
    let components = court();
    assert!(components.node("judge", "Judge").unwrap().judge);
    let feedback = EdgeSpec::new("judge", "worker", "feedback").carrying(["verdict"]);
    let leaks = ValidationError::JudgeFeedsWorker {
        source_id: "judge".into(),
        target: "worker".into(),
        kind: "feedback".into(),
    };

    // As a first structure.
    let refused = Kernel::create(
        &KernelConfig::new(dir.path().join("leaking")),
        components.clone(),
        EffectAdapterRegistry::default(),
        courtroom(&components).with_edge(feedback.clone()),
    );
    assert!(matches!(
        refused,
        Err(KernelError::InvalidStructure(errors))
            if errors == vec![PlanError::Invalid(leaks.clone())]
    ));

    // And as a change, even from the host.
    let kernel = start(&dir, components.clone(), courtroom(&components));
    let added = kernel.door().submit(Submission::new(
        Changeset::new().add_edge(feedback),
        "test",
        "tell the worker how it did",
    ));
    assert!(matches!(
        added,
        Err(ChangeError::Rejected(errors)) if errors == vec![PlanError::Invalid(leaks)]
    ));
    assert_eq!(kernel.version(), 1);
}

#[test]
fn a_judges_request_for_a_structural_change_is_refused_and_recorded() {
    let dir = tempfile::tempdir().unwrap();
    let components = court();
    let kernel = start(&dir, components.clone(), courtroom(&components));
    kernel.send("worker", "brief", json!({})).unwrap();
    assert!(kernel.wait_idle(PATIENCE));

    // The clerk asked for the same thing, about itself, and got it: each
    // end of an edge may remove it. So what stopped the judge was being a
    // judge.
    assert_eq!(counter(&kernel, "clerk", "cut"), 1);
    assert_eq!(counter(&kernel, "judge", "cut"), 0);
    assert_eq!(counter(&kernel, "judge", "refused"), 1);
    assert_eq!(
        kernel.state("judge", "kind"),
        Some(json!("judge_may_not_ask"))
    );
    let structure = kernel.structure();
    assert!(structure.find_edge("worker", "clerk", "work").is_none());
    assert!(structure.find_edge("worker", "judge", "work").is_some());
    assert_eq!(kernel.version(), 2);

    let refusals: Vec<_> = kernel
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
        .collect();
    assert_eq!(refusals.len(), 1);
    assert_eq!(refusals[0].0, "judge");
    assert_eq!(refusals[0].1, RefusalKind::JudgeMayNotAsk);
    assert!(refusals[0].2.contains("a judge may not ask"));
}
