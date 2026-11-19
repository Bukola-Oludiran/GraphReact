//! Mailboxes, workers, activations, edges and effects.

mod support;

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;

use graphreact_kernel::{
    ActivationCtx, Components, Contract, EdgeSpec, EffectRequest, EmitDenied, HandlerError,
    Incoming, Kernel, KernelConfig, SendError, Structure, DEFAULT_HOP_LIMIT, INGRESS,
};
use graphreact_persistence::{EffectAdapterRegistry, RunStatus, RuntimeRecordV1};
use serde_json::{json, Value};
use support::{bump, counter, registry, Gate, RecordingAdapter, PATIENCE};

type Ctx<'a, 'b> = &'a mut ActivationCtx<'b>;

fn start(components: Components, structure: Structure) -> (tempfile::TempDir, Kernel) {
    start_with(components, structure, EffectAdapterRegistry::default())
}

fn start_with(
    components: Components,
    structure: Structure,
    adapters: EffectAdapterRegistry,
) -> (tempfile::TempDir, Kernel) {
    let dir = tempfile::tempdir().unwrap();
    let kernel = Kernel::create(
        &KernelConfig::new(dir.path()).with_workers(4),
        components,
        adapters,
        structure,
    )
    .unwrap();
    (dir, kernel)
}

fn counting(key: &'static str) -> impl Fn(Ctx<'_, '_>, &Incoming) -> Result<(), HandlerError> {
    move |ctx, _| {
        bump(ctx, key);
        Ok(())
    }
}

#[test]
fn a_slow_node_does_not_block_the_others() {
    let gate = Gate::default();
    let slow_gate = gate.clone();
    let components = Components::new()
        .with(
            "Slow",
            Contract::new().accepts_external(["go"]),
            move |ctx: Ctx<'_, '_>, _: &Incoming| -> Result<(), HandlerError> {
                slow_gate.pass();
                bump(ctx, "done");
                Ok(())
            },
        )
        .with(
            "Ticker",
            Contract::new().accepts_external(["tick"]),
            counting("ticks"),
        );
    let structure = Structure::new()
        .with_node(components.node("slow", "Slow").unwrap())
        .with_node(components.node("ticker", "Ticker").unwrap());
    let (_dir, kernel) = start(components, structure);

    kernel.send("slow", "go", Value::Null).unwrap();
    kernel.send("slow", "go", Value::Null).unwrap();
    assert!(gate.wait_entered(1), "slow node should start");

    for _ in 0..50 {
        kernel.send("ticker", "tick", Value::Null).unwrap();
    }
    assert!(
        kernel.wait_until(PATIENCE, |model| {
            model.node_state("ticker").get("ticks") == Some(&json!(50))
        }),
        "the ticker should finish all its work while the slow node is still busy"
    );
    assert!(kernel.is_running("slow"));
    assert_eq!(counter(&kernel, "slow", "done"), 0);
    // Only the slow node's own mail waits behind it.
    assert_eq!(kernel.mailbox_len("slow"), 2);
    assert_eq!(gate.entered(), 1);

    gate.open();
    assert!(kernel.wait_idle(PATIENCE));
    assert_eq!(counter(&kernel, "slow", "done"), 2);
}

#[test]
fn a_node_runs_one_activation_at_a_time_while_nodes_run_in_parallel() {
    let inside = Arc::new(AtomicUsize::new(0));
    let most_inside = Arc::new(AtomicUsize::new(0));
    let (now, most) = (Arc::clone(&inside), Arc::clone(&most_inside));
    let gate = Gate::default();
    let meeting = gate.clone();
    let components = Components::new()
        .with(
            "Careful",
            Contract::new().accepts_external(["go"]),
            move |ctx: Ctx<'_, '_>, _: &Incoming| -> Result<(), HandlerError> {
                most.fetch_max(now.fetch_add(1, Ordering::SeqCst) + 1, Ordering::SeqCst);
                std::thread::sleep(Duration::from_millis(2));
                bump(ctx, "count");
                now.fetch_sub(1, Ordering::SeqCst);
                Ok(())
            },
        )
        .with(
            "Other",
            Contract::new().accepts_external(["go"]),
            move |ctx: Ctx<'_, '_>, _: &Incoming| -> Result<(), HandlerError> {
                meeting.pass();
                bump(ctx, "count");
                Ok(())
            },
        );
    let structure = Structure::new()
        .with_node(components.node("careful", "Careful").unwrap())
        .with_node(components.node("other-1", "Other").unwrap())
        .with_node(components.node("other-2", "Other").unwrap());
    let (_dir, kernel) = start(components, structure);

    // Two messages each, so a node that ran two activations at once would
    // put more than two handlers at the gate.
    for _ in 0..2 {
        kernel.send("other-1", "go", Value::Null).unwrap();
        kernel.send("other-2", "go", Value::Null).unwrap();
    }
    assert!(
        gate.wait_entered(2),
        "two different nodes should be inside their handlers at the same moment"
    );
    for _ in 0..30 {
        kernel.send("careful", "go", Value::Null).unwrap();
    }
    assert!(kernel.wait_until(PATIENCE, |model| {
        model.node_state("careful").get("count") == Some(&json!(30))
    }));
    assert_eq!(most_inside.load(Ordering::SeqCst), 1);
    assert_eq!(gate.entered(), 2, "each node is in one activation, not two");

    gate.open();
    assert!(kernel.wait_idle(PATIENCE));
    assert_eq!(counter(&kernel, "other-1", "count"), 2);
    assert_eq!(counter(&kernel, "other-2", "count"), 2);
}

fn relay_components() -> Components {
    Components::new()
        .with(
            "Builder",
            Contract::new().accepts_external(["brief"]).emits(["draft"]),
            |ctx: Ctx<'_, '_>, message: &Incoming| -> Result<(), HandlerError> {
                ctx.emit("draft", message.payload.clone())?;
                Ok(())
            },
        )
        .with(
            "Shipper",
            Contract::new().requires(["draft"]),
            counting("shipped"),
        )
}

fn relay(components: &Components) -> Structure {
    Structure::new()
        .with_node(components.node("builder", "Builder").unwrap())
        .with_node(components.node("shipper", "Shipper").unwrap())
        .with_edge(EdgeSpec::new("builder", "shipper", "handoff").carrying(["draft"]))
}

#[test]
fn an_emitted_message_is_durable_by_the_activation_commit_alone() {
    let components = relay_components();
    let structure = relay(&components);
    let (_dir, kernel) = start(components, structure);

    let run = kernel.send("builder", "brief", json!({"n": 1})).unwrap();
    assert!(kernel.wait_idle(PATIENCE));
    assert_eq!(counter(&kernel, "shipper", "shipped"), 1);

    let log = kernel.log().unwrap();
    assert_eq!(
        log.len(),
        3,
        "one outside message and two activations: {log:#?}"
    );
    let RuntimeRecordV1::RunStarted { message: brief, .. } = &log[0] else {
        panic!("first record should be the outside message");
    };
    assert_eq!(brief.from, INGRESS);
    assert_eq!(brief.run_id, run);
    let RuntimeRecordV1::ActivationCommitted(first) = &log[1] else {
        panic!("second record should be the builder's activation");
    };
    let RuntimeRecordV1::ActivationCommitted(second) = &log[2] else {
        panic!("third record should be the shipper's activation");
    };
    assert_eq!(first.input_message_id, brief.id);
    assert_eq!(first.emitted_messages.len(), 1);
    let draft = &first.emitted_messages[0];
    assert_eq!(
        (draft.from.as_str(), draft.to.as_str()),
        ("builder", "shipper")
    );
    assert!(!draft.direct);
    assert_eq!(draft.run_id, run);
    assert_eq!(draft.correlation_id.as_str(), run.as_str());
    // No record sits between the commit that emitted the draft and the
    // commit that consumed it: the first commit is what delivered it.
    assert_eq!(second.input_message_id, draft.id);

    // The run ends at the record that leaves it nothing to do.
    assert_eq!(first.resulting_status, RunStatus::Running);
    assert_eq!(second.resulting_status, RunStatus::Succeeded);
    assert_eq!(kernel.run_status(&run), Some(RunStatus::Succeeded));
}

#[test]
fn a_blocked_emit_fails_in_the_handler_and_is_recorded_in_the_commit() {
    let components = Components::new()
        .with(
            "Rogue",
            Contract::new()
                .accepts_external(["go"])
                .emits(["draft", "memo"]),
            |ctx: Ctx<'_, '_>, _: &Incoming| -> Result<(), HandlerError> {
                // No edge to the vault, though the vault would accept a draft.
                let no_edge = ctx.emit_to("vault", "draft", Value::Null);
                // A type this node never declared.
                let undeclared = ctx.emit("secret", Value::Null);
                // A type both ends share, on an edge that does not list it.
                let not_carried = ctx.emit_to("shipper", "memo", Value::Null);
                assert!(matches!(no_edge, Err(EmitDenied::NoEdge { .. })));
                assert!(matches!(undeclared, Err(EmitDenied::NotDeclared { .. })));
                assert!(matches!(not_carried, Err(EmitDenied::NotCarried { .. })));
                // The legal emit still goes through.
                assert_eq!(ctx.emit("draft", Value::Null)?, 1);
                Ok(())
            },
        )
        .with(
            "Shipper",
            Contract::new().requires(["draft"]).accepts(["memo"]),
            counting("got"),
        )
        .with("Vault", Contract::new().accepts(["draft"]), counting("got"));
    let structure = Structure::new()
        .with_node(components.node("rogue", "Rogue").unwrap())
        .with_node(components.node("shipper", "Shipper").unwrap())
        .with_node(components.node("vault", "Vault").unwrap())
        .with_edge(EdgeSpec::new("rogue", "shipper", "handoff").carrying(["draft"]));
    let (_dir, kernel) = start(components, structure);

    let run = kernel.send("rogue", "go", Value::Null).unwrap();
    assert!(kernel.wait_idle(PATIENCE));
    assert_eq!(counter(&kernel, "shipper", "got"), 1);
    assert_eq!(
        counter(&kernel, "vault", "got"),
        0,
        "nothing reaches the vault"
    );
    assert!(kernel.dead_letters().is_empty());
    assert_eq!(kernel.run_status(&run), Some(RunStatus::Succeeded));

    let log = kernel.log().unwrap();
    let commits: Vec<_> = log
        .iter()
        .filter_map(|record| match record {
            RuntimeRecordV1::ActivationCommitted(commit) => Some(commit),
            _ => None,
        })
        .collect();
    let blocked = &commits[0].blocked_emits;
    assert_eq!(blocked.len(), 3, "{blocked:#?}");
    assert_eq!(blocked[0].to.as_deref(), Some("vault"));
    assert_eq!(blocked[0].reason, "no edge from `rogue` to `vault`");
    assert_eq!(blocked[1].to, None);
    assert_eq!(blocked[1].message_type, "secret");
    assert_eq!(
        blocked[2].reason,
        "no edge from `rogue` to `shipper` carries `memo`"
    );
    assert!(blocked.iter().all(|entry| entry.from == "rogue"));
    assert_eq!(commits[0].emitted_messages.len(), 1);
    assert!(commits[1].blocked_emits.is_empty());
    // The blocked emits are inside the commit, not records of their own.
    assert_eq!(log.len(), 3);
}

#[test]
fn a_failed_handler_commits_nothing_and_its_input_is_dead_lettered() {
    let components = Components::new().with(
        "Fragile",
        Contract::new().accepts_external(["go"]),
        |ctx: Ctx<'_, '_>, message: &Incoming| -> Result<(), HandlerError> {
            bump(ctx, "attempts");
            if message.payload["fail"] == json!(true) {
                return Err("refused".into());
            }
            assert!(message.payload["panic"] != json!(true), "boom");
            bump(ctx, "done");
            Ok(())
        },
    );
    let structure = Structure::new().with_node(components.node("fragile", "Fragile").unwrap());
    let (_dir, kernel) = start(components, structure);

    let failed = kernel.send("fragile", "go", json!({"fail": true})).unwrap();
    let panicked = kernel
        .send("fragile", "go", json!({"panic": true}))
        .unwrap();
    let fine = kernel.send("fragile", "go", json!({})).unwrap();
    assert!(kernel.wait_idle(PATIENCE));

    assert_eq!(kernel.run_status(&failed), Some(RunStatus::Failed));
    assert_eq!(kernel.run_status(&panicked), Some(RunStatus::Failed));
    assert_eq!(kernel.run_status(&fine), Some(RunStatus::Succeeded));
    // Only the activation that succeeded left any state behind.
    assert_eq!(counter(&kernel, "fragile", "attempts"), 1);
    assert_eq!(counter(&kernel, "fragile", "done"), 1);

    let dead = kernel.dead_letters();
    assert_eq!(dead.len(), 2);
    assert_eq!(dead[0].reason, "handler failed: refused");
    assert!(
        dead[1].reason.starts_with("handler failed:"),
        "{}",
        dead[1].reason
    );
    assert!(dead[1].reason.contains("boom"), "{}", dead[1].reason);
    let records = kernel.log().unwrap();
    assert_eq!(
        records
            .iter()
            .filter(|record| matches!(
                record,
                RuntimeRecordV1::MessageDeadLettered {
                    resulting_status: RunStatus::Failed,
                    ..
                }
            ))
            .count(),
        2
    );
    assert_eq!(
        kernel.fault(),
        None,
        "a failing handler does not stop the kernel"
    );
}

#[test]
fn effects_run_at_the_same_time_and_their_results_come_back_as_messages() {
    let adapter = Arc::new(RecordingAdapter::with_delay(Duration::from_millis(300)));
    let components = Components::new().with(
        "Builder",
        Contract::new()
            .accepts_external(["brief"])
            .accepts(["built", "build_failed"]),
        |ctx: Ctx<'_, '_>, message: &Incoming| -> Result<(), HandlerError> {
            if message.message_type == "brief" {
                let request = EffectRequest {
                    key: "compile".into(),
                    adapter: "tool".into(),
                    operation: "compile".into(),
                    input: message.payload.clone(),
                    result_type: "built".into(),
                    error_type: "build_failed".into(),
                };
                ctx.effect(request.clone())?;
                assert!(
                    ctx.effect(request).is_err(),
                    "a key is used once per activation"
                );
                bump(ctx, "asked");
            } else {
                assert_eq!(message.from, "__effect__");
                assert_eq!(message.payload["built"]["n"], json!(7));
                bump(ctx, "built");
            }
            Ok(())
        },
    );
    let structure = Structure::new()
        .with_node(components.node("builder-1", "Builder").unwrap())
        .with_node(components.node("builder-2", "Builder").unwrap());
    let (_dir, kernel) = start_with(components, structure, registry(adapter.clone()));

    let one = kernel.send("builder-1", "brief", json!({"n": 7})).unwrap();
    let two = kernel.send("builder-2", "brief", json!({"n": 7})).unwrap();

    // Both nodes have asked and are free again while the work is under way.
    assert!(kernel.wait_until(PATIENCE, |model| {
        model.run_status(&one) == Some(RunStatus::WaitingEffect)
            && model.run_status(&two) == Some(RunStatus::WaitingEffect)
    }));
    assert!(!kernel.is_running("builder-1"));
    assert_eq!(counter(&kernel, "builder-1", "built"), 0);

    assert!(kernel.wait_idle(PATIENCE));
    assert_eq!(
        adapter.most_in_flight.load(Ordering::SeqCst),
        2,
        "the two effects should overlap"
    );
    assert_eq!(adapter.call_count(), 2);
    assert_eq!(counter(&kernel, "builder-1", "built"), 1);
    assert_eq!(counter(&kernel, "builder-2", "built"), 1);
    assert_eq!(kernel.run_status(&one), Some(RunStatus::Succeeded));

    // Dispatch is recorded before the call and completion after it.
    let log = kernel.log().unwrap();
    let position = |wanted: fn(&RuntimeRecordV1) -> bool| log.iter().position(wanted).unwrap();
    assert!(
        position(|record| matches!(record, RuntimeRecordV1::EffectDispatched { .. }))
            < position(|record| matches!(record, RuntimeRecordV1::EffectCompleted { .. }))
    );
}

#[test]
fn an_effect_whose_result_the_node_could_not_receive_is_refused_up_front() {
    let components = Components::new().with(
        "Deaf",
        Contract::new().accepts_external(["go"]),
        |ctx: Ctx<'_, '_>, _: &Incoming| -> Result<(), HandlerError> {
            let request = |adapter: &str| EffectRequest {
                key: "call".into(),
                adapter: adapter.into(),
                operation: "compile".into(),
                input: Value::Null,
                result_type: "built".into(),
                error_type: "build_failed".into(),
            };
            assert!(
                ctx.effect(request("tool")).is_err(),
                "result type is not accepted"
            );
            assert!(
                ctx.effect(request("missing")).is_err(),
                "adapter is not registered"
            );
            bump(ctx, "done");
            Ok(())
        },
    );
    let adapter = Arc::new(RecordingAdapter::default());
    let structure = Structure::new().with_node(components.node("deaf", "Deaf").unwrap());
    let (_dir, kernel) = start_with(components, structure, registry(adapter.clone()));
    kernel.send("deaf", "go", Value::Null).unwrap();
    assert!(kernel.wait_idle(PATIENCE));
    assert_eq!(counter(&kernel, "deaf", "done"), 1);
    assert_eq!(adapter.call_count(), 0);
}

#[test]
fn mail_from_outside_is_refused_unless_the_node_opts_in() {
    let components = relay_components();
    let structure = relay(&components);
    let (_dir, kernel) = start(components, structure);

    assert!(matches!(
        kernel.send("ghost", "brief", Value::Null),
        Err(SendError::UnknownNode(_))
    ));
    // The shipper accepts drafts, but only over an edge.
    assert!(matches!(
        kernel.send("shipper", "draft", Value::Null),
        Err(SendError::NotAcceptedFromOutside { .. })
    ));
    assert!(kernel.wait_idle(PATIENCE));
    assert!(
        kernel.log().unwrap().is_empty(),
        "a refused message leaves no record"
    );
    assert_eq!(counter(&kernel, "shipper", "shipped"), 0);
}

#[test]
fn a_message_loop_stops_at_the_hop_limit() {
    let bounce = |ctx: Ctx<'_, '_>, _: &Incoming| -> Result<(), HandlerError> {
        bump(ctx, "hits");
        // Past the hop limit the emit is blocked; the handler carries on.
        let _ = ctx.emit("ball", Value::Null);
        Ok(())
    };
    let components = Components::new()
        .with(
            "Ping",
            Contract::new()
                .accepts_external(["ball"])
                .requires(["ball"])
                .emits(["ball"]),
            bounce,
        )
        .with(
            "Pong",
            Contract::new().requires(["ball"]).emits(["ball"]),
            bounce,
        );
    let structure = Structure::new()
        .with_node(components.node("ping", "Ping").unwrap())
        .with_node(components.node("pong", "Pong").unwrap())
        .with_edge(EdgeSpec::new("ping", "pong", "rally").carrying(["ball"]))
        .with_edge(EdgeSpec::new("pong", "ping", "rally").carrying(["ball"]));
    let (_dir, kernel) = start(components, structure);

    let run = kernel.send("ping", "ball", Value::Null).unwrap();
    assert!(kernel.wait_idle(PATIENCE));
    let hits = counter(&kernel, "ping", "hits") + counter(&kernel, "pong", "hits");
    assert_eq!(hits, u64::from(DEFAULT_HOP_LIMIT) + 1);
    assert_eq!(kernel.run_status(&run), Some(RunStatus::Succeeded));
    let log = kernel.log().unwrap();
    let Some(RuntimeRecordV1::ActivationCommitted(last)) = log.last() else {
        panic!("the last record should be an activation");
    };
    assert_eq!(last.blocked_emits[0].reason, "hop limit reached");
}

#[test]
fn a_structure_that_cannot_run_is_refused_at_creation() {
    let components = relay_components();
    let dir = tempfile::tempdir().unwrap();
    let config = KernelConfig::new(dir.path());

    // No edge: the builder's draft has nowhere to go.
    let stranded = Structure::new()
        .with_node(components.node("builder", "Builder").unwrap())
        .with_node(components.node("shipper", "Shipper").unwrap());
    assert!(Kernel::create(
        &config,
        components.clone(),
        EffectAdapterRegistry::default(),
        stranded
    )
    .is_err());

    // A node whose component is not registered.
    let mut unknown = relay(&components);
    unknown.nodes.get_mut("shipper").unwrap().component = "Courier".into();
    assert!(Kernel::create(
        &config,
        components.clone(),
        EffectAdapterRegistry::default(),
        unknown
    )
    .is_err());

    // A first structure in which a funder cannot pay for what it funds.
    let mut unaffordable = relay(&components);
    unaffordable.nodes.get_mut("shipper").unwrap().funder = Some("builder".into());
    let refused = Kernel::create(
        &config,
        components.clone(),
        EffectAdapterRegistry::default(),
        unaffordable.clone(),
    );
    let Err(error) = refused else {
        panic!("an unaffordable first structure should be refused");
    };
    assert!(
        error.to_string().contains("cannot pay"),
        "unexpected error: {error}"
    );
    // The same structure with one unit of budget for the builder is fine.
    unaffordable.nodes.get_mut("builder").unwrap().budget = 1;
    let funded_dir = tempfile::tempdir().unwrap();
    let funded = Kernel::create(
        &KernelConfig::new(funded_dir.path()),
        components.clone(),
        EffectAdapterRegistry::default(),
        unaffordable,
    )
    .unwrap();
    assert_eq!(funded.structure().balance("builder"), Some(0));
    funded.shutdown();

    // A second kernel may not be created over an existing store.
    let structure = relay(&components);
    let kernel = Kernel::create(
        &config,
        components.clone(),
        EffectAdapterRegistry::default(),
        structure.clone(),
    )
    .unwrap();
    kernel.shutdown();
    assert!(Kernel::create(
        &config,
        components,
        EffectAdapterRegistry::default(),
        structure
    )
    .is_err());
}
