//! The change door: plan, validate, commit, revert, and the regional pause.

mod support;

use std::collections::BTreeSet;
use std::sync::mpsc;
use std::sync::Arc;
use std::time::Duration;

use graphreact_kernel::{
    ActivationCtx, ChangeError, ChangeReceipt, Changeset, Components, Contract, EffectRequest,
    HandlerError, Incoming, Kernel, KernelConfig, PlanError, Structure, Submission,
    ValidationError, ValidationWarning,
};
use graphreact_persistence::{
    ConsentGround, Party, RefusalKind, RunStatus, RuntimeRecordV1, StructureChange,
};
use serde_json::{json, Value};
use support::{
    bump, counter, insert_reviewer, registry, shipped, shop, shop_floor, Gate, RecordingAdapter,
    PATIENCE,
};

struct Shop {
    _dir: tempfile::TempDir,
    kernel: Kernel,
    components: Components,
    builder_gate: Gate,
    reviewer_gate: Gate,
}

fn open_shop() -> Shop {
    let builder_gate = Gate::default();
    let reviewer_gate = Gate::default();
    let components = shop(builder_gate.clone(), reviewer_gate.clone());
    let dir = tempfile::tempdir().unwrap();
    let kernel = Kernel::create(
        &KernelConfig::new(dir.path()),
        components.clone(),
        registry(Arc::new(RecordingAdapter::default())),
        shop_floor(&components),
    )
    .unwrap();
    Shop {
        _dir: dir,
        kernel,
        components,
        builder_gate,
        reviewer_gate,
    }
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

fn brief(kernel: &Kernel) -> graphreact_persistence::RunId {
    kernel.send("builder", "brief", json!({})).unwrap()
}

/// Submit on another thread, the way any caller would, and hand back a
/// channel that yields the outcome.
fn submit_elsewhere(
    kernel: &Kernel,
    submission: Submission,
) -> mpsc::Receiver<Result<ChangeReceipt, ChangeError>> {
    let door = kernel.door();
    let (sender, receiver) = mpsc::channel();
    std::thread::spawn(move || {
        let _ = sender.send(door.submit(submission));
    });
    receiver
}

#[test]
fn a_reviewer_is_added_while_the_builder_is_mid_activation_and_others_keep_working() {
    let shop = open_shop();
    let kernel = &shop.kernel;
    shop.reviewer_gate.open();
    let first_digest = kernel.digest();

    // The builder gets a brief, asks for a build, and is now inside the
    // activation that handles the result.
    let first = brief(kernel);
    assert!(shop.builder_gate.wait_entered(1));
    assert!(kernel.is_running("builder"));

    let pending = submit_elsewhere(
        kernel,
        Submission::new(insert_reviewer(&shop.components), "test", "add a reviewer"),
    );

    // Everything else keeps working while the door waits for the builder.
    for _ in 0..20 {
        kernel.send("ticker", "tick", Value::Null).unwrap();
    }
    assert!(kernel.wait_until(PATIENCE, |model| {
        model.node_state("ticker").get("ticks") == Some(&json!(20))
    }));
    assert!(
        pending.recv_timeout(Duration::from_millis(100)).is_err(),
        "the door must wait for the builder's activation"
    );
    assert_eq!(kernel.version(), 1);
    assert!(changes(kernel).is_empty());

    // A second brief arrives meanwhile. It waits in the builder's mailbox.
    let second = brief(kernel);

    shop.builder_gate.open();
    let receipt = pending.recv_timeout(PATIENCE).unwrap().unwrap();
    assert_eq!(receipt.version, 2);
    assert_eq!(receipt.digest_before, first_digest);
    assert_ne!(receipt.digest, first_digest);
    assert!(receipt.dead_lettered.is_empty());

    assert!(kernel.wait_idle(PATIENCE));
    assert_eq!(kernel.version(), 2);
    assert_eq!(kernel.digest(), receipt.digest);
    // The draft the builder was working on went straight to the shipper
    // under version 1. The next one went through the reviewer.
    assert_eq!(
        shipped(kernel),
        vec![
            json!({"from": "builder", "reviewed": false}),
            json!({"from": "reviewer", "reviewed": true}),
        ]
    );
    assert_eq!(counter(kernel, "reviewer", "reviewed"), 1);
    assert_eq!(kernel.run_status(&first), Some(RunStatus::Succeeded));
    assert_eq!(kernel.run_status(&second), Some(RunStatus::Succeeded));

    // One change, one record. It sits after the commit that emitted the
    // first draft and before any activation of the reviewer.
    let log = kernel.log().unwrap();
    let change_at = log
        .iter()
        .position(|record| matches!(record, RuntimeRecordV1::StructureChanged(_)))
        .unwrap();
    let first_draft_at = log
        .iter()
        .position(|record| {
            matches!(record, RuntimeRecordV1::ActivationCommitted(commit)
                if commit.emitted_messages.iter().any(|message| message.to == "shipper" && message.from == "builder"))
        })
        .unwrap();
    assert!(first_draft_at < change_at);
    let recorded = changes(kernel);
    assert_eq!(recorded.len(), 1);
    assert_eq!(recorded[0].version, 2);
    assert_eq!(recorded[0].author, "test");
    assert_eq!(recorded[0].reason, "add a reviewer");
    assert_eq!(recorded[0].digest_before, first_digest);
    assert_eq!(recorded[0].digest_after, receipt.digest);
    assert_eq!(recorded[0].reverts, None);
    // It says who asked, and on what ground each end of each new edge
    // was allowed. The host asked, so every end is by authority.
    assert_eq!(recorded[0].requested_by, Party::Host);
    assert_eq!(recorded[0].edge_grounds.len(), 4);
    assert!(recorded[0]
        .edge_grounds
        .iter()
        .all(|ground| ground.ground == ConsentGround::Authority));
}

#[test]
fn nothing_runs_when_a_node_is_added() {
    let shop = open_shop();
    let kernel = &shop.kernel;
    shop.builder_gate.open();
    shop.reviewer_gate.open();

    let door = kernel.door();
    let planned = door.plan(&insert_reviewer(&shop.components));
    assert!(planned.is_ok(), "{:?}", planned.errors);
    assert_eq!(
        planned.touched,
        BTreeSet::from(["builder".into(), "reviewer".into(), "shipper".into()])
    );
    assert_eq!(kernel.version(), 1, "planning changes nothing");

    let receipt = door
        .submit(
            Submission::new(insert_reviewer(&shop.components), "test", "add a reviewer")
                .with_base_version(1),
        )
        .unwrap();
    assert_eq!(receipt.version, 2);
    assert_eq!(receipt.digest, planned.target_digest);
    assert!(kernel.wait_idle(PATIENCE));
    assert_eq!(shop.reviewer_gate.entered(), 0);
    assert_eq!(kernel.state("reviewer", "reviewed"), None);
    // Adding the node wrote one record and nothing else.
    assert_eq!(kernel.log().unwrap().len(), 1);

    // Its first act is an ordinary activation caused by an ordinary message.
    brief(kernel);
    assert!(kernel.wait_idle(PATIENCE));
    assert_eq!(shop.reviewer_gate.entered(), 1);
    assert_eq!(
        shipped(kernel),
        vec![json!({"from": "reviewer", "reviewed": true})]
    );
}

#[test]
fn the_door_gives_up_after_its_timeout_and_changes_nothing() {
    let shop = open_shop();
    let kernel = &shop.kernel;
    shop.reviewer_gate.open();

    brief(kernel);
    assert!(shop.builder_gate.wait_entered(1));

    let outcome = kernel.door().submit(
        Submission::new(insert_reviewer(&shop.components), "test", "impatient")
            .with_wait_timeout(Duration::from_millis(150)),
    );
    let Err(ChangeError::Timeout { waiting_on, waited }) = outcome else {
        panic!("expected a timeout, got {outcome:?}");
    };
    assert_eq!(waiting_on, vec!["builder".to_owned()]);
    assert!(waited >= Duration::from_millis(150));
    assert_eq!(kernel.version(), 1);
    assert!(
        changes(kernel).is_empty(),
        "a timed-out change writes nothing"
    );

    // The holds are released: the same nodes carry on under version 1.
    shop.builder_gate.open();
    brief(kernel);
    assert!(kernel.wait_idle(PATIENCE));
    assert_eq!(
        shipped(kernel),
        vec![
            json!({"from": "builder", "reviewed": false}),
            json!({"from": "builder", "reviewed": false}),
        ]
    );

    // And the same change goes through once nothing is in the way.
    let receipt = kernel
        .door()
        .submit(Submission::new(
            insert_reviewer(&shop.components),
            "test",
            "second try",
        ))
        .unwrap();
    assert_eq!(receipt.version, 2);
}

#[test]
fn a_change_that_does_not_validate_is_rejected_and_writes_nothing() {
    let shop = open_shop();
    let kernel = &shop.kernel;
    let door = kernel.door();
    let reviewer = shop.components.node("reviewer", "Reviewer").unwrap();

    // Planned against a version that is not current.
    let stale = door.submit(
        Submission::new(insert_reviewer(&shop.components), "test", "stale").with_base_version(7),
    );
    assert!(matches!(
        stale,
        Err(ChangeError::StaleBase {
            expected: 7,
            current: 1
        })
    ));

    // A reviewer with nothing feeding it and nowhere to send.
    let stranded = door.submit(Submission::new(
        Changeset::new().add_node(reviewer.clone()),
        "test",
        "stranded",
    ));
    let Err(ChangeError::Rejected(errors)) = stranded else {
        panic!("expected a rejection, got {stranded:?}");
    };
    // No source for what it requires is an error. Nowhere for its output
    // to go would only be a warning.
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert!(matches!(
        &errors[0],
        PlanError::Invalid(ValidationError::RequiredInputWithoutSource { node, .. })
            if node == "reviewer"
    ));

    // A component the kernel has no code for.
    let mut auditor = reviewer.clone();
    auditor.id = "auditor".into();
    auditor.component = "Auditor".into();
    auditor.contract = Contract::new();
    let unknown = door.submit(Submission::new(
        Changeset::new().add_node(auditor),
        "test",
        "unknown component",
    ));
    assert!(matches!(
        unknown,
        Err(ChangeError::Rejected(errors))
            if errors == vec![PlanError::UnknownComponent {
                node: "auditor".into(),
                component: "Auditor".into()
            }]
    ));

    // A node that claims a contract its component does not have.
    let mut liar = reviewer;
    liar.contract = Contract::new().accepts_external(["anything"]);
    let mismatch = door.submit(Submission::new(
        Changeset::new().add_node(liar),
        "test",
        "contract mismatch",
    ));
    assert!(matches!(
        mismatch,
        Err(ChangeError::Rejected(errors))
            if errors.contains(&PlanError::ContractMismatch {
                node: "reviewer".into(),
                component: "Reviewer".into()
            })
    ));

    assert!(matches!(
        door.revert(1, "test", "cannot revert the first structure"),
        Err(ChangeError::NotRevertible(1))
    ));
    assert!(matches!(
        door.revert(9, "test", "no such version"),
        Err(ChangeError::NotRevertible(9))
    ));

    assert_eq!(kernel.version(), 1);
    assert!(kernel.log().unwrap().is_empty());
}

#[test]
fn a_revert_is_a_further_version_and_dead_letters_waiting_mail_by_id() {
    let shop = open_shop();
    let kernel = &shop.kernel;
    shop.builder_gate.open();
    let first_structure = kernel.structure();
    let first_digest = kernel.digest();

    kernel
        .door()
        .submit(Submission::new(
            insert_reviewer(&shop.components),
            "test",
            "add a reviewer",
        ))
        .unwrap();

    // Draft A is in the reviewer's hands; draft B waits behind it.
    let run_a = brief(kernel);
    assert!(shop.reviewer_gate.wait_entered(1));
    let run_b = brief(kernel);
    // B is queued for the reviewer's one seat.
    assert!(kernel.wait_until(PATIENCE, |model| {
        model.mail_for("reviewer").count() == 2
    }));

    let door = kernel.door();
    let (sender, pending) = mpsc::channel();
    std::thread::spawn(move || {
        let _ = sender.send(door.revert(2, "test", "take the reviewer out"));
    });
    assert!(
        pending.recv_timeout(Duration::from_millis(100)).is_err(),
        "the revert must wait for the reviewer's activation"
    );
    assert_eq!(kernel.version(), 2);

    shop.reviewer_gate.open();
    let receipt = pending.recv_timeout(PATIENCE).unwrap().unwrap();
    assert_eq!(receipt.version, 3, "a revert is a further version");
    assert_eq!(receipt.reverts, Some(2));
    assert_eq!(
        receipt.digest, first_digest,
        "versions 1 and 3 share a digest"
    );
    assert_eq!(receipt.dead_lettered.len(), 1);

    assert!(kernel.wait_idle(PATIENCE));
    assert_eq!(*kernel.structure(), *first_structure);
    assert_eq!(
        kernel
            .history()
            .iter()
            .map(|entry| (entry.version, entry.reverts))
            .collect::<Vec<_>>(),
        vec![(1, None), (2, None), (3, Some(2))]
    );

    // Draft A finished its review before the change and was shipped.
    assert_eq!(
        shipped(kernel),
        vec![json!({"from": "reviewer", "reviewed": true})]
    );
    assert_eq!(kernel.run_status(&run_a), Some(RunStatus::Succeeded));

    // Draft B was dead-lettered, visibly, and its run failed.
    let dead = kernel.dead_letters();
    assert_eq!(dead.len(), 1);
    assert_eq!(dead[0].message_id, receipt.dead_lettered[0]);
    assert_eq!(dead[0].node_id, "reviewer");
    assert_eq!(dead[0].reason, "node removed in version 3");
    assert_eq!(dead[0].run_id, run_b);
    assert_eq!(kernel.run_status(&run_b), Some(RunStatus::Failed));

    // The record lists the message by id only. Its body is already in the
    // log, in the commit that emitted it, so it can be found and re-sent.
    let recorded = changes(kernel);
    assert_eq!(recorded.len(), 2);
    assert_eq!(recorded[1].dead_lettered, receipt.dead_lettered);
    let log = kernel.log().unwrap();
    let body = log.iter().find_map(|record| match record {
        RuntimeRecordV1::ActivationCommitted(commit) => commit
            .emitted_messages
            .iter()
            .find(|message| message.id == receipt.dead_lettered[0]),
        _ => None,
    });
    assert_eq!(body.map(|message| message.to.as_str()), Some("reviewer"));
    assert!(
        !log.iter()
            .any(|record| matches!(record, RuntimeRecordV1::MessageDeadLettered { .. })),
        "the dead letter is inside the change record, not a record of its own"
    );

    // The reviewer's state went with it, and work flows as it did at first.
    assert_eq!(kernel.state("reviewer", "reviewed"), None);
    brief(kernel);
    assert!(kernel.wait_idle(PATIENCE));
    assert_eq!(
        shipped(kernel).last(),
        Some(&json!({"from": "builder", "reviewed": false}))
    );
}

#[test]
fn an_effect_result_for_a_removed_node_is_dead_lettered_without_holding_up_the_change() {
    let adapter = Arc::new(RecordingAdapter::with_delay(Duration::from_millis(400)));
    let components = Components::new()
        .with(
            "Worker",
            Contract::new()
                .accepts_external(["go"])
                .accepts(["done", "failed"]),
            |ctx: &mut ActivationCtx<'_>, message: &Incoming| -> Result<(), HandlerError> {
                if message.message_type == "go" {
                    ctx.effect(EffectRequest {
                        key: "work".into(),
                        adapter: "tool".into(),
                        operation: "work".into(),
                        input: Value::Null,
                        result_type: "done".into(),
                        error_type: "failed".into(),
                    })?;
                } else {
                    bump(ctx, "done");
                }
                Ok(())
            },
        )
        .with(
            "Keeper",
            Contract::new().accepts_external(["tick"]),
            |ctx: &mut ActivationCtx<'_>, _: &Incoming| -> Result<(), HandlerError> {
                bump(ctx, "ticks");
                Ok(())
            },
        );
    let structure = Structure::new()
        .with_node(components.node("worker", "Worker").unwrap())
        .with_node(components.node("keeper", "Keeper").unwrap());
    let dir = tempfile::tempdir().unwrap();
    let kernel = Kernel::create(
        &KernelConfig::new(dir.path()),
        components,
        registry(adapter.clone()),
        structure,
    )
    .unwrap();

    let run = kernel.send("worker", "go", Value::Null).unwrap();
    // The call is out: asked for, and dispatched. A call that had been
    // asked for and not yet made when its node was removed would not be
    // made at all.
    assert!(kernel.wait_until(PATIENCE, |model| {
        model.run_status(&run) == Some(RunStatus::Waiting)
            && model
                .pending_effects()
                .values()
                .all(|pending| pending.dispatched)
    }));

    // The worker is idle while its effect runs, so the door does not wait.
    let receipt = kernel
        .door()
        .submit(
            Submission::new(
                Changeset::new().remove_node("worker"),
                "test",
                "remove worker",
            )
            .with_wait_timeout(Duration::from_millis(100)),
        )
        .unwrap();
    assert_eq!(receipt.version, 2);
    assert!(receipt.dead_lettered.is_empty());
    assert_eq!(kernel.run_status(&run), Some(RunStatus::Waiting));

    assert!(kernel.wait_idle(PATIENCE));
    assert_eq!(adapter.call_count(), 1);
    let dead = kernel.dead_letters();
    assert_eq!(dead.len(), 1);
    assert_eq!(
        dead[0].reason,
        "node `worker`, which asked for this, was removed in version 2"
    );
    assert_eq!(kernel.run_status(&run), Some(RunStatus::Failed));

    // The result is in the log, then its dead letter.
    let log = kernel.log().unwrap();
    let completed_at = log
        .iter()
        .position(|record| {
            matches!(
                record,
                RuntimeRecordV1::EffectCompleted {
                    result_message: Some(_),
                    ..
                }
            )
        })
        .unwrap();
    assert!(matches!(
        log[completed_at + 1],
        RuntimeRecordV1::MessageDeadLettered { .. }
    ));
}

#[test]
fn a_change_that_leaves_an_emit_without_a_recipient_commits_with_a_warning_and_the_send_is_blocked()
{
    let components = Components::new()
        .with(
            "Talker",
            Contract::new().accepts_external(["go"]).emits(["note"]),
            |ctx: &mut ActivationCtx<'_>, _: &Incoming| -> Result<(), HandlerError> {
                // With nowhere to send, the emit is refused; the handler goes on.
                if ctx.emit("note", Value::Null).is_err() {
                    bump(ctx, "blocked");
                }
                bump(ctx, "spoke");
                Ok(())
            },
        )
        .with(
            "Listener",
            Contract::new().accepts(["note"]),
            |ctx: &mut ActivationCtx<'_>, _: &Incoming| -> Result<(), HandlerError> {
                bump(ctx, "heard");
                Ok(())
            },
        );
    let structure = Structure::new()
        .with_node(components.node("talker", "Talker").unwrap())
        .with_node(components.node("listener", "Listener").unwrap())
        .with_edge(
            graphreact_kernel::EdgeSpec::new("talker", "listener", "chat").carrying(["note"]),
        );
    let dir = tempfile::tempdir().unwrap();
    let kernel = Kernel::create(
        &KernelConfig::new(dir.path()),
        components,
        registry(Arc::new(RecordingAdapter::default())),
        structure,
    )
    .unwrap();

    kernel.send("talker", "go", Value::Null).unwrap();
    assert!(kernel.wait_idle(PATIENCE));
    assert_eq!(counter(&kernel, "listener", "heard"), 1);

    let cut = Changeset::new().remove_edge(graphreact_kernel::EdgeSpec::new(
        "talker", "listener", "chat",
    ));
    let warning = ValidationWarning::EmitWithoutRecipient {
        node: "talker".into(),
        message_type: "note".into(),
    };
    assert_eq!(kernel.door().plan(&cut).warnings, vec![warning.clone()]);
    let receipt = kernel
        .door()
        .submit(Submission::new(cut, "test", "cut the talker off"))
        .unwrap();
    assert_eq!(receipt.version, 2);
    assert_eq!(receipt.warnings, vec![warning]);
    assert_eq!(kernel.structure().warnings().len(), 1);

    // The send is now blocked, and recorded in the activation that tried.
    kernel.send("talker", "go", Value::Null).unwrap();
    assert!(kernel.wait_idle(PATIENCE));
    assert_eq!(counter(&kernel, "talker", "spoke"), 2);
    assert_eq!(counter(&kernel, "talker", "blocked"), 1);
    assert_eq!(counter(&kernel, "listener", "heard"), 1);
    let log = kernel.log().unwrap();
    let Some(RuntimeRecordV1::ActivationCommitted(last)) = log.last() else {
        panic!("the last record should be the talker's activation");
    };
    assert_eq!(last.blocked_emits.len(), 1);
    assert_eq!(
        last.blocked_emits[0].reason,
        "no edge from `talker` carries `note`"
    );
    assert!(kernel.dead_letters().is_empty());
}

#[test]
fn a_new_node_the_host_asks_for_cannot_be_charged_to_another_funder() {
    let gate = Gate::default();
    gate.open();
    let components = shop(gate.clone(), gate);
    let mut structure = shop_floor(&components);
    structure.nodes.get_mut("builder").unwrap().budget = 3;
    let dir = tempfile::tempdir().unwrap();
    let kernel = Kernel::create(
        &KernelConfig::new(dir.path()),
        components.clone(),
        registry(Arc::new(RecordingAdapter::default())),
        structure,
    )
    .unwrap();

    // The structure would be valid: the builder could pay. But a new node
    // is funded by whoever asks for it, and the host is asking.
    let spare = components
        .node("spare", "Ticker")
        .unwrap()
        .funded_by("builder");
    let outcome = kernel.door().submit(Submission::new(
        Changeset::new().add_node(spare.clone()),
        "test",
        "spend the builder's budget",
    ));
    let Err(ChangeError::Refused(refusals)) = outcome else {
        panic!("expected a refusal, got {outcome:?}");
    };
    assert_eq!(refusals.len(), 1);
    assert_eq!(refusals[0].kind, RefusalKind::NoAuthority);
    assert_eq!(kernel.version(), 1);
    assert!(
        kernel.log().unwrap().is_empty(),
        "nothing is written for the host"
    );

    // Funded by the host, it goes through.
    let mut hosted = spare;
    hosted.funder = None;
    let receipt = kernel
        .door()
        .submit(Submission::new(
            Changeset::new().add_node(hosted),
            "test",
            "the host pays",
        ))
        .unwrap();
    assert_eq!(receipt.version, 2);
}

/// A shared slot a careless host could fill with its door after the
/// kernel exists, so that a handler written earlier can reach it.
type LeakedDoor = Arc<std::sync::Mutex<Option<graphreact_kernel::ChangeDoor>>>;

fn spare_node() -> graphreact_kernel::NodeSpec {
    graphreact_kernel::NodeSpec {
        capacity: graphreact_kernel::DEFAULT_CAPACITY,
        queue_limit: graphreact_kernel::DEFAULT_QUEUE_LIMIT,
        schedules: std::collections::BTreeMap::new(),
        id: "spare".into(),
        component: "Quiet".into(),
        version: "1".into(),
        judge: false,
        contract: Contract::new(),
        props: json!({}),
        funder: None,
        budget: 0,
    }
}

/// A kernel with one node whose handler has got hold of the host's door.
fn kernel_with_a_leaked_door(
    use_it: impl Fn(&graphreact_kernel::ChangeDoor, &mut ActivationCtx<'_>) + Send + Sync + 'static,
) -> (tempfile::TempDir, Kernel) {
    let leaked: LeakedDoor = Arc::default();
    let reachable = Arc::clone(&leaked);
    let components = Components::new()
        .with(
            "Meddler",
            Contract::new().accepts_external(["go"]),
            move |ctx: &mut ActivationCtx<'_>, _: &Incoming| -> Result<(), HandlerError> {
                let door = reachable
                    .lock()
                    .unwrap()
                    .clone()
                    .expect("the door was leaked");
                use_it(&door, ctx);
                bump(ctx, "ran");
                Ok(())
            },
        )
        .with(
            "Quiet",
            Contract::new(),
            |_: &mut ActivationCtx<'_>, _: &Incoming| -> Result<(), HandlerError> { Ok(()) },
        );
    let structure = Structure::new().with_node(components.node("meddler", "Meddler").unwrap());
    let dir = tempfile::tempdir().unwrap();
    let kernel = Kernel::create(
        &KernelConfig::new(dir.path()),
        components,
        registry(Arc::new(RecordingAdapter::default())),
        structure,
    )
    .unwrap();
    *leaked.lock().unwrap() = Some(kernel.door());
    (dir, kernel)
}

#[test]
fn the_door_refuses_to_be_used_from_inside_a_handler() {
    let (_dir, kernel) = kernel_with_a_leaked_door(|door, ctx| {
        let submitted = door.submit(Submission::new(
            Changeset::new().add_node(spare_node()),
            "meddler",
            "from inside a handler",
        ));
        let reverted = door.revert(2, "meddler", "from inside a handler");
        ctx.set_state(
            "submit_refused",
            json!(matches!(submitted, Err(ChangeError::CalledFromHandler))),
        );
        ctx.set_state(
            "revert_refused",
            json!(matches!(reverted, Err(ChangeError::CalledFromHandler))),
        );
        if let Err(error) = submitted {
            ctx.set_state("said", json!(error.to_string()));
        }
    });

    kernel.send("meddler", "go", Value::Null).unwrap();
    assert!(kernel.wait_idle(PATIENCE));

    assert_eq!(
        counter(&kernel, "meddler", "ran"),
        1,
        "the handler carried on"
    );
    assert_eq!(kernel.state("meddler", "submit_refused"), Some(json!(true)));
    assert_eq!(kernel.state("meddler", "revert_refused"), Some(json!(true)));
    let said = kernel.state("meddler", "said").unwrap();
    assert!(
        said.as_str()
            .unwrap()
            .contains("called from inside a node's handler"),
        "{said}"
    );
    // Nothing changed and nothing was written for it.
    assert_eq!(kernel.version(), 1);
    assert!(changes(&kernel).is_empty());
    assert_eq!(kernel.fault(), None);

    // The same door, in the host's hands on the host's thread, works. The
    // mark was on the worker's thread, and only while the handler ran.
    let receipt = kernel
        .door()
        .submit(Submission::new(
            Changeset::new().add_node(spare_node()),
            "test",
            "from the host",
        ))
        .unwrap();
    assert_eq!(receipt.version, 2);

    // And a second message finds the guard in place again.
    kernel.send("meddler", "go", Value::Null).unwrap();
    assert!(kernel.wait_idle(PATIENCE));
    assert_eq!(counter(&kernel, "meddler", "ran"), 2);
    assert_eq!(kernel.version(), 2);
}

/// The guard catches accidents. It sees the thread the kernel called the
/// handler on and nothing else, so a handler that starts a thread of its
/// own and uses a leaked door from there is not stopped. This test states
/// that limit; keeping the door out of a handler's reach is the host's job.
#[test]
fn the_guard_does_not_catch_a_handler_that_starts_its_own_thread() {
    let (_dir, kernel) = kernel_with_a_leaked_door(|door, ctx| {
        let door = door.clone();
        let outcome = std::thread::spawn(move || {
            door.submit(Submission::new(
                Changeset::new().add_node(spare_node()),
                "meddler",
                "from a thread the handler started",
            ))
            .map(|receipt| receipt.version)
            .map_err(|error| error.to_string())
        })
        .join()
        .unwrap();
        ctx.set_state("outcome", json!(outcome));
    });

    kernel.send("meddler", "go", Value::Null).unwrap();
    assert!(kernel.wait_idle(PATIENCE));

    // It went through, as the host: unlimited, and unchecked.
    assert_eq!(kernel.state("meddler", "outcome"), Some(json!({"Ok": 2})));
    assert_eq!(kernel.version(), 2);
    assert_eq!(changes(&kernel)[0].requested_by, Party::Host);
}
