//! Acceptance tests for the second slice: budgets, consent, node change
//! requests, the meter and the per-run cap.
//!
//! A. A builder inserts a reviewer between itself and the shipper by its
//!    own request, paying from its budget, with the shipper accepting
//!    drafts by rule.
//! B. The same request from a builder with no budget is refused, a
//!    `ChangeRefused` is in the log, and the builder receives the outcome.
//! C. A shipper that accepts drafts only from the reviewer component
//!    cannot be wired to directly by a builder.
//! D. A node that keeps asking for nodes stops at its budget. Two nodes
//!    sending to each other for ever stop at the cap, and the run ends
//!    stopped-at-cap.
//! E. Removing a node returns its unit and unspent budget. A hand-over
//!    removal followed by its revert leaves every balance exactly as it
//!    started.
//! F. A kill between an activation's commit and the door's submission
//!    neither loses nor repeats the request, and balances and the meter
//!    come back identical from the log.

mod support;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use graphreact_kernel::{
    read_model, ActivationCtx, ChangeAsk, Changeset, Components, Consent, Contract, EdgeSpec,
    HandlerError, Incoming, Kernel, KernelConfig, NodeMeter, NodeSpec, Structure, Submission,
};
use graphreact_persistence::{
    BudgetEntryKind, ConsentGround, EdgeEnd, EffectAdapterRegistry, Party, RefusalKind, RunStatus,
    RuntimeRecordV1, StructureChange,
};
use serde_json::{json, Value};
use support::{bump, counter, shipped, Gate, PATIENCE};

const MODE_ENV: &str = "GRX_KERNEL_SLICE2_MODE";
const ROOT_ENV: &str = "GRX_KERNEL_SLICE2_ROOT";

fn drafts(source: &str, target: &str, kind: &str) -> EdgeSpec {
    EdgeSpec::new(source, target, kind).carrying(["draft"])
}

fn reviewer_contract() -> Contract {
    Contract::new().requires(["draft"]).emits(["draft"])
}

/// A reviewer as the builder's request describes it. The request names
/// no funder; the kernel sets it.
fn reviewer(budget: u64) -> NodeSpec {
    NodeSpec {
        capacity: graphreact_kernel::DEFAULT_CAPACITY,
        queue_limit: graphreact_kernel::DEFAULT_QUEUE_LIMIT,
        schedules: std::collections::BTreeMap::new(),
        id: "reviewer".into(),
        component: "Reviewer".into(),
        version: "1".into(),
        judge: false,
        contract: reviewer_contract(),
        props: json!({}),
        funder: None,
        budget,
    }
}

/// Put a reviewer between the builder and the shipper.
fn insert_reviewer() -> Changeset {
    Changeset::new()
        .add_node(reviewer(0))
        .remove_edge(EdgeSpec::new("builder", "shipper", "handoff"))
        .add_edge(drafts("builder", "reviewer", "review"))
        .add_edge(drafts("reviewer", "shipper", "handoff"))
}

/// The shop. The shipper accepts drafts by rule, and only from a reviewer.
/// The builder acts on what it is sent: it drafts, or it asks for a change
/// and remembers what came of it.
fn shop(shipper_gate: Gate) -> Components {
    Components::new()
        .with(
            "Builder",
            Contract::new()
                .accepts_external(["brief", "reorganise", "wire-direct"])
                .accepts(["change_committed", "change_refused"])
                .emits(["draft"]),
            |ctx: &mut ActivationCtx<'_>, message: &Incoming| -> Result<(), HandlerError> {
                let ask = |changeset: Changeset| ChangeAsk {
                    changeset,
                    reason: "the builder's own idea".into(),
                    committed_type: "change_committed".into(),
                    refused_type: "change_refused".into(),
                };
                match message.message_type.as_str() {
                    "brief" => {
                        ctx.emit("draft", json!({}))?;
                    }
                    "reorganise" => {
                        let id = ctx.request_change(ask(insert_reviewer()))?;
                        ctx.set_state("asked", json!(id.as_str()));
                    }
                    "wire-direct" => {
                        ctx.request_change(ask(
                            Changeset::new().add_edge(drafts("builder", "shipper", "direct"))
                        ))?;
                    }
                    outcome @ ("change_committed" | "change_refused") => {
                        ctx.set_state(
                            "outcome",
                            json!({"type": outcome, "payload": message.payload}),
                        );
                    }
                    other => return Err(format!("unexpected `{other}`").into()),
                }
                Ok(())
            },
        )
        .with(
            "Reviewer",
            reviewer_contract(),
            |ctx: &mut ActivationCtx<'_>, _: &Incoming| -> Result<(), HandlerError> {
                bump(ctx, "reviewed");
                ctx.emit("draft", json!({"reviewed": true}))?;
                Ok(())
            },
        )
        .with(
            "Shipper",
            Contract::new()
                .requires(["draft"])
                .consent_to_accept("draft", Consent::accept_from(["Reviewer"])),
            move |ctx: &mut ActivationCtx<'_>, message: &Incoming| -> Result<(), HandlerError> {
                shipper_gate.pass();
                let mut list = ctx
                    .state("shipped")
                    .and_then(|value| value.as_array().cloned())
                    .unwrap_or_default();
                list.push(json!({
                    "from": message.from,
                    "reviewed": message.payload["reviewed"].as_bool().unwrap_or(false),
                }));
                ctx.set_state("shipped", Value::Array(list));
                Ok(())
            },
        )
}

/// builder -> shipper, wired by the host, with the builder's budget.
fn shop_floor(components: &Components, builder_budget: u64) -> Structure {
    Structure::new()
        .with_node(
            components
                .node("builder", "Builder")
                .unwrap()
                .with_budget(builder_budget),
        )
        .with_node(components.node("shipper", "Shipper").unwrap())
        .with_edge(drafts("builder", "shipper", "handoff"))
}

fn open_shop(builder_budget: u64) -> (tempfile::TempDir, Kernel) {
    let gate = Gate::default();
    gate.open();
    let components = shop(gate);
    let dir = tempfile::tempdir().unwrap();
    let kernel = Kernel::create(
        &KernelConfig::new(dir.path()),
        components.clone(),
        EffectAdapterRegistry::default(),
        shop_floor(&components, builder_budget),
    )
    .unwrap();
    (dir, kernel)
}

fn changes(kernel: &Kernel) -> Vec<StructureChange> {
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

fn send(kernel: &Kernel, node: &str, message_type: &str) {
    kernel.send(node, message_type, Value::Null).unwrap();
    assert!(kernel.wait_idle(PATIENCE), "the kernel should settle");
}

// A.
#[test]
fn a_builder_inserts_a_reviewer_by_its_own_request_and_pays_for_it() {
    let (_dir, kernel) = open_shop(2);
    send(&kernel, "builder", "brief");
    assert_eq!(
        shipped(&kernel),
        vec![json!({"from": "builder", "reviewed": false})]
    );

    send(&kernel, "builder", "reorganise");

    // One new version, asked for by the builder.
    assert_eq!(kernel.version(), 2);
    let structure = kernel.structure();
    assert_eq!(
        structure.nodes["reviewer"].funder.as_deref(),
        Some("builder"),
        "the builder funds the reviewer it asked for"
    );
    assert!(structure
        .find_edge("builder", "shipper", "handoff")
        .is_none());
    assert!(structure
        .find_edge("builder", "reviewer", "review")
        .is_some());
    assert!(structure
        .find_edge("reviewer", "shipper", "handoff")
        .is_some());
    // It paid one unit from its budget of two.
    assert_eq!(kernel.balance("builder"), Some(1));
    assert_eq!(kernel.balance("reviewer"), Some(0));

    let recorded = changes(&kernel);
    assert_eq!(recorded.len(), 1);
    let change = &recorded[0];
    assert_eq!(change.requested_by, Party::Node("builder".into()));
    assert_eq!(change.charges.len(), 1);
    assert_eq!(change.charges[0].account, Party::Node("builder".into()));
    assert_eq!(change.charges[0].delta, -1);
    assert_eq!(change.charges[0].kind, BudgetEntryKind::NodeCreated);
    // Three ends were the builder's to give: its own, and both of the
    // reviewer it funds. The fourth was the shipper's, by its rule.
    let ground = |source: &str, end: EdgeEnd| {
        change
            .edge_grounds
            .iter()
            .find(|ground| ground.source == source && ground.end == end)
            .map(|ground| ground.ground.clone())
    };
    assert_eq!(
        ground("builder", EdgeEnd::Source),
        Some(ConsentGround::Authority)
    );
    assert_eq!(
        ground("builder", EdgeEnd::Target),
        Some(ConsentGround::Authority)
    );
    assert_eq!(
        ground("reviewer", EdgeEnd::Source),
        Some(ConsentGround::Authority)
    );
    assert_eq!(
        ground("reviewer", EdgeEnd::Target),
        Some(ConsentGround::Rule)
    );

    // The builder was told.
    let outcome = kernel.state("builder", "outcome").unwrap();
    assert_eq!(outcome["type"], json!("change_committed"));
    assert_eq!(outcome["payload"]["version"], json!(2));
    assert_eq!(
        outcome["payload"]["request"],
        kernel.state("builder", "asked").unwrap()
    );
    assert!(refusals(&kernel).is_empty());

    // And the next draft goes through the reviewer.
    send(&kernel, "builder", "brief");
    assert_eq!(
        shipped(&kernel),
        vec![
            json!({"from": "builder", "reviewed": false}),
            json!({"from": "reviewer", "reviewed": true}),
        ]
    );
    assert_eq!(counter(&kernel, "reviewer", "reviewed"), 1);
}

// B.
#[test]
fn b_the_same_request_from_a_builder_with_no_budget_is_refused_and_it_is_told() {
    let (_dir, kernel) = open_shop(0);
    let run = kernel.send("builder", "reorganise", Value::Null).unwrap();
    assert!(kernel.wait_idle(PATIENCE));

    assert_eq!(kernel.version(), 1, "nothing changed");
    assert!(!kernel.structure().nodes.contains_key("reviewer"));
    assert_eq!(kernel.balance("builder"), Some(0));
    assert!(changes(&kernel).is_empty());

    // A ChangeRefused is in the log, and says why.
    let refused = refusals(&kernel);
    assert_eq!(refused.len(), 1);
    assert_eq!(refused[0].0, "builder");
    assert_eq!(refused[0].1, RefusalKind::CannotPay);
    assert!(refused[0].2.contains("short by 1"), "{}", refused[0].2);

    // The builder received the outcome.
    let outcome = kernel.state("builder", "outcome").unwrap();
    assert_eq!(outcome["type"], json!("change_refused"));
    assert_eq!(outcome["payload"]["kind"], json!("cannot_pay"));
    assert_eq!(
        outcome["payload"]["request"],
        kernel.state("builder", "asked").unwrap()
    );
    assert_eq!(kernel.run_status(&run), Some(RunStatus::Succeeded));

    // The shop works as before.
    send(&kernel, "builder", "brief");
    assert_eq!(
        shipped(&kernel),
        vec![json!({"from": "builder", "reviewed": false})]
    );
}

// C.
#[test]
fn c_a_builder_cannot_wire_itself_to_a_shipper_that_accepts_drafts_only_from_reviewers() {
    let (_dir, kernel) = open_shop(2);
    // The reviewer may be wired to the shipper: that is the shipper's rule.
    send(&kernel, "builder", "reorganise");
    assert_eq!(kernel.version(), 2);

    // The builder may not, for the very same message type.
    send(&kernel, "builder", "wire-direct");
    assert_eq!(kernel.version(), 2, "nothing changed");
    assert!(kernel
        .structure()
        .find_edge("builder", "shipper", "direct")
        .is_none());
    let refused = refusals(&kernel);
    assert_eq!(refused.len(), 1);
    assert_eq!(refused[0].1, RefusalKind::ConsentRefused);
    assert!(
        refused[0].2.contains(
            "`shipper` consents to accepting `draft` only with component `Reviewer`; `builder` is a `Builder`"
        ),
        "{}",
        refused[0].2
    );
    let outcome = kernel.state("builder", "outcome").unwrap();
    assert_eq!(outcome["type"], json!("change_refused"));
    assert_eq!(outcome["payload"]["kind"], json!("consent_refused"));

    // Drafts still reach the shipper only through the reviewer.
    send(&kernel, "builder", "brief");
    assert_eq!(
        shipped(&kernel),
        vec![json!({"from": "reviewer", "reviewed": true})]
    );
}

// D, first half.
#[test]
fn d_a_node_that_keeps_asking_for_nodes_stops_at_its_budget() {
    let components = Components::new()
        .with(
            "Spawner",
            Contract::new()
                .accepts_external(["grow"])
                .accepts(["change_committed", "change_refused"]),
            |ctx: &mut ActivationCtx<'_>, message: &Incoming| -> Result<(), HandlerError> {
                if message.message_type == "change_refused" {
                    ctx.set_state("stopped_by", message.payload["kind"].clone());
                    return Ok(());
                }
                // Asked to grow, or told the last one is there: ask again.
                let made = bump(ctx, "asked");
                ctx.request_change(ChangeAsk {
                    changeset: Changeset::new().add_node(NodeSpec {
                        capacity: graphreact_kernel::DEFAULT_CAPACITY,
                        queue_limit: graphreact_kernel::DEFAULT_QUEUE_LIMIT,
                        schedules: std::collections::BTreeMap::new(),
                        id: format!("leaf-{made}"),
                        component: "Leaf".into(),
                        version: "1".into(),
                        judge: false,
                        contract: Contract::new(),
                        props: json!({}),
                        funder: None,
                        budget: 0,
                    }),
                    reason: "more".into(),
                    committed_type: "change_committed".into(),
                    refused_type: "change_refused".into(),
                })?;
                Ok(())
            },
        )
        .with(
            "Leaf",
            Contract::new(),
            |_: &mut ActivationCtx<'_>, _: &Incoming| -> Result<(), HandlerError> { Ok(()) },
        );
    let structure = Structure::new().with_node(
        components
            .node("spawner", "Spawner")
            .unwrap()
            .with_budget(3),
    );
    let dir = tempfile::tempdir().unwrap();
    let kernel = Kernel::create(
        &KernelConfig::new(dir.path()),
        components,
        EffectAdapterRegistry::default(),
        structure,
    )
    .unwrap();

    let run = kernel.send("spawner", "grow", Value::Null).unwrap();
    assert!(kernel.wait_idle(PATIENCE));

    // Three units bought three nodes. The fourth was refused.
    let structure = kernel.structure();
    let leaves: Vec<&String> = structure
        .nodes
        .keys()
        .filter(|id| id.starts_with("leaf-"))
        .collect();
    assert_eq!(leaves, vec!["leaf-1", "leaf-2", "leaf-3"]);
    assert!(structure
        .nodes
        .values()
        .filter(|node| node.id != "spawner")
        .all(|node| node.funder.as_deref() == Some("spawner")));
    assert_eq!(kernel.balance("spawner"), Some(0));
    assert_eq!(kernel.version(), 4);
    assert_eq!(counter(&kernel, "spawner", "asked"), 4);
    assert_eq!(
        kernel.state("spawner", "stopped_by"),
        Some(json!("cannot_pay"))
    );
    let refused = refusals(&kernel);
    assert_eq!(refused.len(), 1);
    assert_eq!(refused[0].1, RefusalKind::CannotPay);
    // The budget stopped it, well inside the cap on steps.
    assert_eq!(kernel.run_status(&run), Some(RunStatus::Succeeded));
    assert_eq!(kernel.run_steps(&run).map(|run| run.steps), Some(5));
}

// D, second half.
#[test]
fn d_two_nodes_sending_to_each_other_for_ever_stop_at_the_cap() {
    let rally = |ctx: &mut ActivationCtx<'_>, _: &Incoming| -> Result<(), HandlerError> {
        bump(ctx, "hits");
        ctx.emit("ball", Value::Null)?;
        Ok(())
    };
    let components = Components::new()
        .with(
            "Ping",
            Contract::new()
                .accepts_external(["ball"])
                .requires(["ball"])
                .emits(["ball"]),
            rally,
        )
        .with(
            "Pong",
            Contract::new().requires(["ball"]).emits(["ball"]),
            rally,
        );
    let ball =
        |source: &str, target: &str| EdgeSpec::new(source, target, "rally").carrying(["ball"]);
    let structure = Structure::new()
        .with_node(components.node("ping", "Ping").unwrap())
        .with_node(components.node("pong", "Pong").unwrap())
        .with_edge(ball("ping", "pong"))
        .with_edge(ball("pong", "ping"));
    let dir = tempfile::tempdir().unwrap();
    let kernel = Kernel::create(
        &KernelConfig::new(dir.path()).with_default_step_cap(50),
        components,
        EffectAdapterRegistry::default(),
        structure,
    )
    .unwrap();

    let run = kernel.send("ping", "ball", Value::Null).unwrap();
    assert!(kernel.wait_idle(PATIENCE), "the rally must come to an end");

    assert_eq!(kernel.run_status(&run), Some(RunStatus::StoppedAtCap));
    assert_eq!(
        counter(&kernel, "ping", "hits") + counter(&kernel, "pong", "hits"),
        50
    );
    let log = kernel.log().unwrap();
    let Some(RuntimeRecordV1::RunStopped {
        run_id,
        cap,
        steps,
        dead_lettered,
        ..
    }) = log.last()
    else {
        panic!("the last record should stop the run");
    };
    assert_eq!((run_id, *cap, *steps), (&run, 50, 50));
    assert_eq!(dead_lettered.len(), 1, "the ball that was in the air");
}

/// Nodes that add and remove a leaf of their own when asked.
fn managers() -> Components {
    Components::new().with(
        "Manager",
        Contract::new()
            .accepts_external(["add-leaf", "remove-leaf"])
            .accepts(["change_committed", "change_refused"]),
        |ctx: &mut ActivationCtx<'_>, message: &Incoming| -> Result<(), HandlerError> {
            let leaf = format!("{}-leaf", ctx.node_id());
            let changeset = match message.message_type.as_str() {
                "add-leaf" => Changeset::new().add_node(NodeSpec {
                    capacity: graphreact_kernel::DEFAULT_CAPACITY,
                    queue_limit: graphreact_kernel::DEFAULT_QUEUE_LIMIT,
                    schedules: std::collections::BTreeMap::new(),
                    id: leaf,
                    component: "Manager".into(),
                    version: "1".into(),
                    judge: false,
                    contract: Contract::new()
                        .accepts_external(["add-leaf", "remove-leaf"])
                        .accepts(["change_committed", "change_refused"]),
                    props: json!({}),
                    funder: None,
                    budget: 0,
                }),
                "remove-leaf" => Changeset::new().remove_node(leaf),
                _ => {
                    ctx.set_state("last", json!(message.message_type));
                    return Ok(());
                }
            };
            ctx.request_change(ChangeAsk {
                changeset,
                reason: "a leaf of my own".into(),
                committed_type: "change_committed".into(),
                refused_type: "change_refused".into(),
            })?;
            Ok(())
        },
    )
}

// E.
#[test]
fn e_removal_returns_the_unit_and_unspent_budget_and_a_hand_over_reverts_exactly() {
    let components = managers();
    let manager = |id: &str| components.node(id, "Manager").unwrap();
    // The host funds top. top funds mid, with a budget of 3.
    let structure = Structure::new()
        .with_node(manager("top").with_budget(6))
        .with_node(manager("mid").funded_by("top").with_budget(3));
    let dir = tempfile::tempdir().unwrap();
    let kernel = Kernel::create(
        &KernelConfig::new(dir.path()),
        components.clone(),
        EffectAdapterRegistry::default(),
        structure,
    )
    .unwrap();
    assert_eq!(kernel.balance("top"), Some(2));
    assert_eq!(kernel.balance("mid"), Some(3));

    // mid buys a leaf, then removes it. Its unit comes back.
    send(&kernel, "mid", "add-leaf");
    assert_eq!(kernel.balance("mid"), Some(2));
    assert_eq!(kernel.balance("mid-leaf"), Some(0));
    send(&kernel, "mid", "remove-leaf");
    assert_eq!(kernel.balance("mid"), Some(3), "the leaf's unit came back");
    assert_eq!(kernel.balance("mid-leaf"), None);

    // The host removes mid: mid's unit and its whole unspent budget come
    // back to top, which funded it. Then the host puts it back.
    kernel
        .door()
        .submit(Submission::new(
            Changeset::new().remove_node("mid"),
            "test",
            "remove mid",
        ))
        .unwrap();
    assert_eq!(kernel.balance("top"), Some(6));
    kernel
        .door()
        .revert(kernel.version(), "test", "restore mid")
        .unwrap();
    assert_eq!(kernel.balance("top"), Some(2));
    assert_eq!(kernel.balance("mid"), Some(3));

    // mid buys a leaf again. This is where the hand-over starts from.
    send(&kernel, "mid", "add-leaf");
    let before = kernel.balances();
    let digest_before = kernel.digest();
    assert_eq!(
        before,
        BTreeMap::from([
            ("mid".to_owned(), 2),
            ("mid-leaf".to_owned(), 0),
            ("top".to_owned(), 2),
        ])
    );

    // A hand-over removal: mid goes, and its leaf passes to top.
    let removal = kernel
        .door()
        .submit(Submission::new(
            Changeset::new().remove_node_handing_over("mid"),
            "test",
            "remove mid, keep its leaf",
        ))
        .unwrap();
    assert_eq!(
        kernel.structure().nodes["mid-leaf"].funder.as_deref(),
        Some("top")
    );
    assert_eq!(kernel.balance("mid"), None);
    // top paid mid 1 for the leaf and got back mid's unit and budget, 4.
    assert_eq!(kernel.balance("top"), Some(5));
    assert_eq!(kernel.balance("mid-leaf"), Some(0));

    // Its revert. Every balance is exactly as it started, and so is the
    // structure.
    let reverted = kernel
        .door()
        .revert(removal.version, "test", "bring mid back")
        .unwrap();
    assert_eq!(kernel.balances(), before);
    assert_eq!(reverted.digest, digest_before);
    assert_eq!(
        kernel.structure().nodes["mid-leaf"].funder.as_deref(),
        Some("mid")
    );
    // The balances kept from the log agree with the structure throughout.
    for (id, balance) in kernel.balances() {
        assert_eq!(Some(i128::from(balance)), kernel.structure().balance(&id));
    }
}

fn config(root: &Path) -> KernelConfig {
    // The door must not give up while the first process is being killed.
    KernelConfig::new(root.join("store")).with_door_wait_timeout(Duration::from_secs(600))
}

fn meters_json(meters: &BTreeMap<String, NodeMeter>) -> Value {
    json!(meters
        .iter()
        .map(|(node, meter)| {
            (
                node.clone(),
                json!({
                    "activations": meter.activations,
                    "failed_activations": meter.failed_activations,
                    "effect_dispatches": meter.effect_dispatches,
                    "counters": meter.counters,
                }),
            )
        })
        .collect::<BTreeMap<_, _>>())
}

/// The first process for F. The builder's request is committed with its
/// activation, and the door then waits on a shipper that never finishes,
/// so the process is killed after the commit and before the change.
#[test]
#[ignore = "child process; started by the acceptance test"]
fn slice2_worker() {
    let (Ok(_mode), Ok(root)) = (std::env::var(MODE_ENV), std::env::var(ROOT_ENV)) else {
        return;
    };
    let root = PathBuf::from(root);
    let shipper_gate = Gate::default();
    let components = shop(shipper_gate.clone());
    let kernel = Kernel::create(
        &config(&root),
        components.clone(),
        EffectAdapterRegistry::default(),
        shop_floor(&components, 2),
    )
    .unwrap();

    // A draft reaches the shipper, which is now inside its handler and
    // will stay there.
    kernel.send("builder", "brief", Value::Null).unwrap();
    assert!(shipper_gate.wait_entered(1));

    // The builder asks for the reviewer. Its activation commits, with the
    // request in it. The door holds the shipper and waits.
    kernel.send("builder", "reorganise", Value::Null).unwrap();
    assert!(kernel.wait_until(PATIENCE, |model| model.pending_requests().len() == 1));
    assert!(kernel.wait_until(PATIENCE, |model| {
        model.node_state("builder").contains_key("asked")
    }));
    std::thread::sleep(Duration::from_millis(200));
    assert_eq!(kernel.version(), 1, "the change has not been made");

    let ready = json!({
        "request": kernel.state("builder", "asked").unwrap(),
        "balances": kernel.balances(),
        "meters": meters_json(&kernel.meters()),
        "records": kernel.log().unwrap().len(),
    });
    std::fs::write(root.join("ready.tmp"), ready.to_string()).unwrap();
    std::fs::rename(root.join("ready.tmp"), root.join("ready.json")).unwrap();
    loop {
        std::thread::park();
    }
}

fn run_and_kill(root: &Path) -> Value {
    let stderr = std::fs::File::create(root.join("child-stderr.log")).unwrap();
    let mut child = Command::new(std::env::current_exe().unwrap())
        .args(["--ignored", "--exact", "slice2_worker", "--nocapture"])
        .env(MODE_ENV, "killed-with-a-request-pending")
        .env(ROOT_ENV, root)
        .stdout(Stdio::null())
        .stderr(stderr)
        .spawn()
        .unwrap();
    let deadline = Instant::now() + Duration::from_secs(60);
    let ready = root.join("ready.json");
    while !ready.exists() {
        if let Some(status) = child.try_wait().unwrap() {
            panic!(
                "the first process exited ({status}) before it was ready:\n{}",
                std::fs::read_to_string(root.join("child-stderr.log")).unwrap_or_default()
            );
        }
        assert!(
            Instant::now() < deadline,
            "the first process did not become ready"
        );
        std::thread::sleep(Duration::from_millis(20));
    }
    child.kill().unwrap();
    assert!(!child.wait().unwrap().success());
    serde_json::from_str(&std::fs::read_to_string(ready).unwrap()).unwrap()
}

fn recover(root: &Path) -> Kernel {
    let gate = Gate::default();
    gate.open();
    Kernel::recover(&config(root), shop(gate), EffectAdapterRegistry::default()).unwrap()
}

// F.
#[test]
fn f_a_kill_between_the_commit_and_the_submission_neither_loses_nor_repeats_the_request() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let ready = run_and_kill(root);
    let request = ready["request"].clone();

    // What the log alone says, before anything runs again: the balances
    // and the meter are identical to what the dead process had, and the
    // request is there, unsettled.
    {
        let model = read_model(root.join("store")).unwrap();
        assert_eq!(model.version(), 1);
        assert_eq!(json!(model.balances()), ready["balances"]);
        assert_eq!(meters_json(model.meters()), ready["meters"]);
        assert_eq!(model.pending_requests().len(), 1, "the request is not lost");
        assert_eq!(
            json!(model.pending_requests()[0].request.id.as_str()),
            request
        );
        assert_eq!(model.pending_requests()[0].node_id, "builder");
    }

    // A new process takes the request up and submits it.
    let kernel = recover(root);
    assert!(kernel.wait_idle(PATIENCE));
    assert_eq!(kernel.version(), 2);
    let recorded = changes(&kernel);
    assert_eq!(recorded.len(), 1, "the request was submitted once");
    let cause = recorded[0].cause.as_ref().unwrap();
    assert_eq!(json!(cause.request_id.as_str()), request);
    assert_eq!(recorded[0].requested_by, Party::Node("builder".into()));
    assert!(refusals(&kernel).is_empty());
    assert_eq!(kernel.balance("builder"), Some(1), "charged once");
    let outcome = kernel.state("builder", "outcome").unwrap();
    assert_eq!(outcome["type"], json!("change_committed"));
    assert_eq!(outcome["payload"]["request"], request);
    // The draft the shipper was holding when the process died is handled
    // too. Its activation never committed, so the message was never lost.
    assert_eq!(
        shipped(&kernel),
        vec![json!({"from": "builder", "reviewed": false})]
    );

    // Stop cleanly and look at the log alone again: identical.
    let balances = kernel.balances();
    let meters = kernel.meters();
    let records = kernel.log().unwrap().len();
    kernel.shutdown();
    {
        let model = read_model(root.join("store")).unwrap();
        assert_eq!(model.balances(), &balances);
        assert_eq!(model.meters(), &meters);
        assert!(model.pending_requests().is_empty());
    }

    // A third process finds nothing left to do, and does nothing.
    let again = recover(root);
    assert!(again.wait_idle(PATIENCE));
    assert_eq!(again.version(), 2);
    assert_eq!(changes(&again).len(), 1, "the request is not repeated");
    assert_eq!(again.log().unwrap().len(), records);
    assert_eq!(again.balances(), balances);
    assert_eq!(again.meters(), meters);
}
