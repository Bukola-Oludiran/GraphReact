//! Changing a node's component version: the node keeps its id, its
//! state, its mail and its seats, and the new version's code handles
//! everything from its next activation.

mod support;

use std::sync::{Arc, Mutex};
use std::time::Duration;

use graphreact_kernel::{
    read_model, Branch, BranchPlan, ChangeDoor, ChangeError, Changeset, Components, EdgeSpec,
    HostHold, Kernel, KernelConfig, Model, NodeState, Op, PlanError, SendError, Structure,
    Submission, ValidationError,
};
use graphreact_persistence::{
    EffectAdapterRegistry, RefusalKind, RunId, RunStatus, RuntimeRecordV1, StructureChange,
};
use serde_json::{json, Value};
use support::tellers::{first_contract, floor, n_to_total, second_contract, tellers};
use support::{
    counter, desk_registry, eventually, noted, AnswerOnDrop, Desk, Gate, OpenOnDrop, PATIENCE,
};

struct Rig {
    // The guard comes first: see the note in `tests/controls.rs`.
    _answer: AnswerOnDrop,
    kernel: Kernel,
    dir: tempfile::TempDir,
    desk: Desk,
}

fn rig_with(components: Components, structure: Structure) -> Rig {
    let dir = tempfile::tempdir().unwrap();
    let desk = Desk::default();
    let kernel = Kernel::create(
        &KernelConfig::new(dir.path()),
        components,
        desk_registry(&desk),
        structure,
    )
    .unwrap();
    Rig {
        _answer: AnswerOnDrop(desk.clone()),
        kernel,
        dir,
        desk,
    }
}

fn rig() -> Rig {
    rig_with(tellers(), floor(false))
}

fn count(kernel: &Kernel, said: Value) -> RunId {
    kernel.send("teller", "count", said).unwrap()
}

fn ended(kernel: &Kernel, run: &RunId) -> Option<RunStatus> {
    assert!(kernel.wait_until(PATIENCE, |model| {
        model.run_status(run).is_some_and(RunStatus::is_terminal)
    }));
    kernel.run_status(run)
}

fn seen(kernel: &Kernel) -> Vec<Value> {
    noted(kernel, "teller", "seen")
}

fn to_version(version: &str) -> Changeset {
    tellers().change_to("teller", "Teller", version).unwrap()
}

fn submit(
    kernel: &Kernel,
    changeset: Changeset,
) -> Result<graphreact_kernel::ChangeReceipt, ChangeError> {
    kernel
        .door()
        .submit(Submission::new(changeset, "test", "another version"))
}

/// The change records in a log.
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

/// One count done, two in hand with a question at the desk, and one in
/// the queue: a teller with state, mail, seats, and answers to come.
fn busy(kernel: &Kernel, desk: &Desk) -> [RunId; 3] {
    let done = count(kernel, json!({ "name": "a" }));
    assert_eq!(ended(kernel, &done), Some(RunStatus::Succeeded));
    let first = count(kernel, json!({ "name": "b", "ask": true }));
    let second = count(kernel, json!({ "name": "c", "ask": true }));
    assert!(desk.wait_asked("b") && desk.wait_asked("c"));
    let queued = count(kernel, json!({ "name": "d" }));
    assert!(kernel.wait_until(PATIENCE, |model| model.queue("teller").count() == 1));
    [first, second, queued]
}

#[test]
fn a_change_of_version_keeps_state_mail_and_seats_and_the_new_code_handles_what_comes_next() {
    let Rig {
        kernel, dir, desk, ..
    } = &rig_with(
        tellers().with_converter("Teller", "1", "2", n_to_total),
        floor(false),
    );
    let [first, second, queued] = busy(kernel, desk);
    let meter_before = kernel.meter("teller").unwrap();
    assert_eq!(counter(kernel, "teller", "n"), 3);

    let receipt = submit(kernel, to_version("2")).unwrap();
    assert_eq!(receipt.version, 2);
    assert_eq!(receipt.converted, ["teller"]);
    assert_eq!(receipt.dead_lettered, Vec::new());
    // The node is the same node, at another version.
    let node = kernel.structure().nodes["teller"].clone();
    assert_eq!(
        (node.component.as_str(), node.version.as_str()),
        ("Teller", "2")
    );
    assert_eq!(node.contract, second_contract());
    assert_eq!((node.capacity, node.queue_limit), (2, 5));
    // Its state was kept, and passed through the converter: the count
    // is under its new name, and the rest is as it was.
    assert_eq!(kernel.state("teller", "n"), None);
    assert_eq!(counter(kernel, "teller", "total"), 3);
    assert_eq!(kernel.state("teller", "converted"), Some(json!(true)));
    assert_eq!(seen(kernel), [json!("v1:a"), json!("v1:b"), json!("v1:c")]);
    // Its mail and its seats were kept: two items in hand, each with a
    // question still at the desk, and one count in the queue.
    let (seats, queue, effects) = {
        let mut found = (0, 0, 0);
        kernel.wait_until(Duration::ZERO, |model| {
            found = (
                model.seats("teller").len(),
                model.queue("teller").count(),
                model.pending_effects().len(),
            );
            true
        });
        found
    };
    assert_eq!((seats, queue, effects), (2, 1, 2));
    for run in [&first, &second, &queued] {
        assert!(!kernel.run_status(run).unwrap().is_terminal());
    }
    // It cost nothing, and the record carries the state that resulted.
    let change = changes(kernel).remove(0);
    assert_eq!(change.charges, Vec::new());
    assert_eq!(change.replaced_state.len(), 1);
    assert_eq!(change.replaced_state[0].node_id, "teller");
    assert_eq!(change.replaced_state[0].state["total"], json!(3));
    assert_eq!(change.replaced_state[0].state.get("n"), None);
    assert_eq!(kernel.balance("boss"), Some(5));

    // The answer to a question the old version asked is handled by the
    // new one. That frees a seat, and the count that was queued is
    // handled by the new one too, and counted under the new name.
    desk.answer("b");
    assert_eq!(ended(kernel, &first), Some(RunStatus::Succeeded));
    assert_eq!(ended(kernel, &queued), Some(RunStatus::Succeeded));
    desk.answer("c");
    assert_eq!(ended(kernel, &second), Some(RunStatus::Succeeded));
    assert_eq!(
        seen(kernel),
        [
            json!("v1:a"),
            json!("v1:b"),
            json!("v1:c"),
            json!("v2:told:b"),
            json!("v2:d"),
            json!("v2:told:c")
        ]
    );
    assert_eq!(counter(kernel, "teller", "total"), 4);
    // It is one node throughout: its meter went on counting.
    let meter = kernel.meter("teller").unwrap();
    assert_eq!(meter.activations, meter_before.activations + 3);
    assert_eq!(kernel.retired_meters(), Vec::new());
    // What version 2 no longer takes from outside is refused now.
    assert!(matches!(
        kernel.send("teller", "legacy", json!({ "name": "l" })),
        Err(SendError::NotAcceptedFromOutside { .. })
    ));
    assert_eq!(kernel.fault(), None);

    // Read from the log, the state is the converted state. Nothing
    // that reads the log calls a converter: a kernel started with none
    // registered comes to the same.
    let model = read_model(dir.path()).unwrap();
    assert_eq!(model.node_state("teller")["total"], json!(4));
    assert_eq!(model.version(), 2);
}

#[test]
fn a_kernel_restarted_without_the_converter_has_the_converted_state_from_the_record() {
    let dir = tempfile::tempdir().unwrap();
    let desk = Desk::default();
    desk.answer_everyone();
    let kernel = Kernel::create(
        &KernelConfig::new(dir.path()),
        tellers().with_converter("Teller", "1", "2", n_to_total),
        desk_registry(&desk),
        floor(false),
    )
    .unwrap();
    let run = count(&kernel, json!({ "name": "a" }));
    assert_eq!(ended(&kernel, &run), Some(RunStatus::Succeeded));
    submit(&kernel, to_version("2")).unwrap();
    kernel.shutdown();

    let kernel = Kernel::recover(
        &KernelConfig::new(dir.path()),
        tellers(),
        desk_registry(&desk),
    )
    .unwrap();
    assert_eq!(counter(&kernel, "teller", "total"), 1);
    assert_eq!(kernel.state("teller", "n"), None);
    let run = count(&kernel, json!({ "name": "b" }));
    assert_eq!(ended(&kernel, &run), Some(RunStatus::Succeeded));
    assert_eq!(seen(&kernel), [json!("v1:a"), json!("v2:b")]);
    assert_eq!(counter(&kernel, "teller", "total"), 2);
}

#[test]
fn with_no_converter_the_state_passes_as_it_is_and_taking_the_change_back_is_a_change_the_other_way(
) {
    // A converter is registered from 2 back to 1, and none from 1 to 2.
    let back = |mut state: NodeState| -> Result<NodeState, String> {
        let total = state.remove("total").unwrap_or(json!(0));
        let before = state.get("n").and_then(Value::as_u64).unwrap_or(0);
        state.insert("n".into(), json!(before + total.as_u64().unwrap_or(0)));
        Ok(state)
    };
    let Rig { kernel, .. } = &rig_with(
        tellers().with_converter("Teller", "2", "1", back),
        floor(false),
    );
    let run = count(kernel, json!({ "name": "a" }));
    assert_eq!(ended(kernel, &run), Some(RunStatus::Succeeded));

    // Forward: no converter for this direction. The state is untouched,
    // and the record carries none.
    let receipt = submit(kernel, to_version("2")).unwrap();
    assert_eq!(receipt.converted, Vec::<String>::new());
    assert_eq!(changes(kernel)[0].replaced_state, Vec::new());
    assert_eq!(counter(kernel, "teller", "n"), 1);
    let run = count(kernel, json!({ "name": "b" }));
    assert_eq!(ended(kernel, &run), Some(RunStatus::Succeeded));
    assert_eq!(
        (
            counter(kernel, "teller", "n"),
            counter(kernel, "teller", "total")
        ),
        (1, 1)
    );

    // The change that undoes it is a change of version the other way,
    // kept from when it was made, with the contract the node had.
    let inverse = kernel.history()[1].inverse.clone();
    assert_eq!(
        inverse.ops,
        [Op::ChangeVersion {
            id: "teller".into(),
            version: "1".into(),
            contract: first_contract(),
            judge: false,
        }]
    );
    // Taken back, it goes through the converter for that direction.
    let receipt = kernel
        .door()
        .revert(2, "test", "back to version 1")
        .unwrap();
    assert_eq!((receipt.version, receipt.reverts), (3, Some(2)));
    assert_eq!(receipt.converted, ["teller"]);
    assert_eq!(kernel.structure().nodes["teller"].version, "1");
    assert_eq!(counter(kernel, "teller", "n"), 2);
    assert_eq!(kernel.state("teller", "total"), None);
    let run = count(kernel, json!({ "name": "c" }));
    assert_eq!(ended(kernel, &run), Some(RunStatus::Succeeded));
    assert_eq!(seen(kernel), [json!("v1:a"), json!("v2:b"), json!("v1:c")]);
}

#[test]
fn a_change_of_version_whose_contract_breaks_an_edge_is_refused() {
    let Rig { kernel, .. } = &rig();
    let run = count(kernel, json!({ "name": "a", "tally": true }));
    assert_eq!(ended(kernel, &run), Some(RunStatus::Succeeded));
    let records = kernel.log().unwrap().len();

    // Version 3 sends no tallies, and the teller has an edge to the
    // sink that carries them.
    let refused = submit(kernel, to_version("3")).unwrap_err();
    let ChangeError::Rejected(errors) = &refused else {
        panic!("expected the change to be rejected, got {refused:?}");
    };
    assert!(
        errors.iter().any(|error| matches!(
            error,
            PlanError::Invalid(ValidationError::CarriesNotEmitted {
                source_id, target, message_type, ..
            }) if source_id == "teller" && target == "sink" && message_type == "tally"
        )),
        "{errors:?}"
    );
    // Nothing was changed, and nothing written.
    assert_eq!(kernel.version(), 1);
    assert_eq!(kernel.structure().nodes["teller"].version, "1");
    assert_eq!(kernel.log().unwrap().len(), records);
    // The plan says the same without trying.
    assert!(!kernel.door().plan(&to_version("3")).is_ok());

    // With the edge taken away in the same change, it goes through: the
    // edge goes before the version changes.
    let together = Changeset {
        ops: to_version("3")
            .ops
            .into_iter()
            .chain(
                Changeset::new()
                    .remove_edge(EdgeSpec::new("teller", "sink", "tallies"))
                    .ops,
            )
            .collect(),
    };
    submit(kernel, together).unwrap();
    assert_eq!(kernel.structure().nodes["teller"].version, "3");
    assert!(kernel.structure().edges.is_empty());

    // And the other way about. Version 3 sends no tallies, so the edge
    // cannot be added while the teller is at it.
    let tallies = || EdgeSpec::new("teller", "sink", "tallies").carrying(["tally"]);
    assert!(matches!(
        submit(kernel, Changeset::new().add_edge(tallies())),
        Err(ChangeError::Rejected(_))
    ));
    // Added in the same change that moves the teller to a version that
    // does send them, it goes through: a change is judged on the
    // structure it comes to.
    let back = Changeset {
        ops: Changeset::new()
            .add_edge(tallies())
            .ops
            .into_iter()
            .chain(to_version("2").ops)
            .collect(),
    };
    submit(kernel, back).unwrap();
    assert_eq!(kernel.structure().nodes["teller"].version, "2");
    assert_eq!(kernel.structure().edges.len(), 1);
    let run = count(kernel, json!({ "name": "b", "tally": true }));
    assert_eq!(ended(kernel, &run), Some(RunStatus::Succeeded));
    assert_eq!(noted(kernel, "sink", "tallies"), [json!("a"), json!("b")]);
}

#[test]
fn a_version_that_is_not_registered_or_not_as_the_operation_says_is_refused() {
    let Rig { kernel, .. } = &rig();
    let rejected = |changeset: Changeset| match submit(kernel, changeset) {
        Err(ChangeError::Rejected(errors)) => errors,
        other => panic!("expected the change to be rejected, got {other:?}"),
    };
    // No such version of the component.
    let errors = rejected(Changeset::new().change_version("teller", "9", second_contract(), false));
    assert!(matches!(
        errors.as_slice(),
        [PlanError::UnknownVersion { node, version, .. }] if node == "teller" && version == "9"
    ));
    // The version is registered, with another contract than the one the
    // operation carries.
    let errors = rejected(Changeset::new().change_version("teller", "2", first_contract(), false));
    assert!(
        matches!(errors.as_slice(), [PlanError::ContractMismatch { node, .. }] if node == "teller")
    );
    // Or it says the version is a judge, and it is not.
    let errors = rejected(Changeset::new().change_version("teller", "2", second_contract(), true));
    assert!(errors
        .iter()
        .any(|error| matches!(error, PlanError::JudgeMismatch { node, .. } if node == "teller")));
    // The version it already is, or a node that is not there.
    let errors = rejected(to_version("1"));
    assert!(errors.contains(&PlanError::VersionUnchanged("teller".into())));
    let errors = rejected(tellers().change_to("nobody", "Teller", "2").unwrap());
    assert!(errors.contains(&PlanError::NodeNotFound("nobody".into())));
    assert_eq!(kernel.version(), 1);
    assert_eq!(tellers().change_to("teller", "Teller", "9"), None);
}

#[test]
fn a_node_with_mail_or_answers_the_new_version_does_not_take_is_drained_first() {
    // The converters count how often they are called.
    let called = Arc::new(Mutex::new(Vec::<&str>::new()));
    let counting = |to: &'static str| {
        let called = Arc::clone(&called);
        move |state: NodeState| {
            called.lock().unwrap().push(to);
            Ok(state)
        }
    };
    let components = tellers()
        .with_converter("Teller", "1", "2", counting("2"))
        .with_converter("Teller", "1", "4", counting("4"));
    let Rig { kernel, desk, .. } = &rig_with(components, floor(false));
    let [first, second, queued] = busy(kernel, desk);
    let legacy = kernel
        .send("teller", "legacy", json!({ "name": "l" }))
        .unwrap();
    let records = kernel.log().unwrap().len();

    // Version 4 takes no answer from the desk, and two questions are
    // out. The refusal names them, and says what to do.
    let refused = submit(kernel, to_version("4")).unwrap_err();
    match &refused {
        ChangeError::WouldStrand {
            node,
            version,
            not_accepted,
        } => {
            assert_eq!((node.as_str(), version.as_str()), ("teller", "4"));
            assert!(not_accepted
                .iter()
                .any(|what| what.contains("`told`") && what.contains("`ask`")));
            assert!(not_accepted
                .iter()
                .any(|what| what.contains("`tell.failed`")));
            // And a `legacy` waits in its queue, which 4 does not take.
            assert!(not_accepted.contains(&"a `legacy` in its queue".to_owned()));
            assert_eq!(not_accepted.len(), 3, "{not_accepted:?}");
        }
        other => panic!("expected the change to be refused, got {other:?}"),
    }
    assert!(refused.to_string().contains("Drain the node first"));
    // Version 2 takes the answers, and still no `legacy`.
    assert!(matches!(
        submit(kernel, to_version("2")),
        Err(ChangeError::WouldStrand { not_accepted, .. })
            if not_accepted == ["a `legacy` in its queue"]
    ));
    assert_eq!(kernel.version(), 1);
    assert_eq!(kernel.log().unwrap().len(), records);
    // No state was converted for a change that was going to be refused.
    assert_eq!(*called.lock().unwrap(), Vec::<&str>::new());

    // So the node is drained. It takes in nothing new, and finishes
    // what it has: the answers come, and the queued mail is handled, by
    // the version that takes it.
    kernel.drain_node("teller").unwrap();
    desk.answer("b");
    desk.answer("c");
    for run in [&first, &second, &queued, &legacy] {
        assert_eq!(ended(kernel, run), Some(RunStatus::Succeeded));
    }
    // Empty, it stays closed, and now the change goes through.
    assert!(matches!(
        count_try(kernel, "x"),
        Err(SendError::Draining(_))
    ));
    submit(kernel, to_version("4")).unwrap();
    assert_eq!(kernel.structure().nodes["teller"].version, "4");
    assert_eq!(*called.lock().unwrap(), ["4"]);
    // A change of version is not a resume: the host drained it, and the
    // host resumes it.
    let mut hold = HostHold::Open;
    kernel.wait_until(Duration::ZERO, |model| {
        hold = model.host_hold("teller");
        true
    });
    assert_eq!(hold, HostHold::Draining);
    kernel.resume_node("teller").unwrap();
    let run = count(kernel, json!({ "name": "e" }));
    assert_eq!(ended(kernel, &run), Some(RunStatus::Succeeded));
    assert_eq!(seen(kernel).last(), Some(&json!("v4:e")));
}

fn count_try(kernel: &Kernel, name: &str) -> Result<RunId, SendError> {
    kernel.send("teller", "count", json!({ "name": name }))
}

#[test]
fn a_change_of_version_ends_a_suspension_and_starts_the_count_of_failures_again() {
    let Rig { kernel, .. } = &rig();
    for index in 0..3 {
        let bad = count(
            kernel,
            json!({ "name": format!("bad-{index}"), "bad": true }),
        );
        assert_eq!(ended(kernel, &bad), Some(RunStatus::Failed));
    }
    let suspended = |kernel: &Kernel| {
        let mut found = (false, 0);
        kernel.wait_until(Duration::ZERO, |model| {
            found = (
                model.suspension("teller").is_some(),
                model.failures_in_a_row("teller"),
            );
            true
        });
        found
    };
    assert_eq!(suspended(kernel), (true, 3));
    // Mail goes on arriving, and is not handled.
    let waiting = count(kernel, json!({ "name": "w", "bad": true }));
    std::thread::sleep(Duration::from_millis(150));
    assert_eq!(kernel.run_status(&waiting), Some(RunStatus::Running));

    // The node is moved to a version that does not fail. It is other
    // code under the same id: the suspension is over, the failures are
    // counted afresh, and it starts on the mail it has.
    submit(kernel, to_version("2")).unwrap();
    assert_eq!(suspended(kernel), (false, 0));
    assert_eq!(ended(kernel, &waiting), Some(RunStatus::Succeeded));
    assert_eq!(seen(kernel), [json!("v2:w")]);
}

#[test]
fn the_host_and_whoever_funds_a_node_may_change_its_version_and_the_node_itself_may_not() {
    // The boss funds the teller. A second teller stands beside it, which
    // the host funds.
    let Rig { kernel, .. } = &rig_with(
        tellers().with_converter("Teller", "1", "2", n_to_total),
        floor(true).with_node(tellers().node_at("other", "Teller", "1").unwrap()),
    );
    let outcomes = |kernel: &Kernel| noted(kernel, "boss", "outcomes");
    let refusals = |kernel: &Kernel| -> Vec<(String, RefusalKind)> {
        kernel
            .log()
            .unwrap()
            .into_iter()
            .filter_map(|record| match record {
                RuntimeRecordV1::ChangeRefused { node_id, kind, .. } => Some((node_id, kind)),
                _ => None,
            })
            .collect()
    };
    let run = count(kernel, json!({ "name": "a" }));
    assert_eq!(ended(kernel, &run), Some(RunStatus::Succeeded));
    let balance = kernel.balance("boss");

    // The teller asks to be moved itself. It has authority over itself
    // for other things. Not for this.
    let asked = count(kernel, json!({ "name": "p", "promote": true }));
    assert_eq!(ended(kernel, &asked), Some(RunStatus::Succeeded));
    assert_eq!(
        refusals(kernel),
        [("teller".to_owned(), RefusalKind::NoAuthority)]
    );
    assert_eq!(kernel.version(), 1);
    assert_eq!(seen(kernel).last(), Some(&json!("v1:not.changed")));

    // The boss funds the teller, and asks. That is allowed, costs the
    // boss nothing, and the converter the host registered is used.
    let asked = kernel
        .send("boss", "upgrade", json!({ "node": "teller", "to": "2" }))
        .unwrap();
    assert_eq!(ended(kernel, &asked), Some(RunStatus::Succeeded));
    assert_eq!(kernel.version(), 2);
    assert_eq!(outcomes(kernel).len(), 1);
    let change = changes(kernel).remove(0);
    assert_eq!(change.author, "node boss");
    assert!(change.cause.is_some());
    assert_eq!(change.replaced_state.len(), 1);
    assert_eq!(counter(kernel, "teller", "total"), 2);
    assert_eq!(kernel.balance("boss"), balance, "it cost the boss nothing");

    // The boss has no authority over the other teller, which the host
    // funds.
    let asked = kernel
        .send("boss", "upgrade", json!({ "node": "other", "to": "2" }))
        .unwrap();
    assert_eq!(ended(kernel, &asked), Some(RunStatus::Succeeded));
    assert_eq!(refusals(kernel).len(), 2);
    assert_eq!(
        refusals(kernel)[1],
        ("boss".to_owned(), RefusalKind::NoAuthority)
    );
    assert_eq!(kernel.version(), 2);
    assert_eq!(kernel.structure().nodes["other"].version, "1");
    // The host may move any node.
    submit(kernel, tellers().change_to("other", "Teller", "2").unwrap()).unwrap();
    assert_eq!(kernel.structure().nodes["other"].version, "2");
}

#[test]
fn a_converter_that_fails_or_panics_refuses_the_change_and_cannot_use_the_door() {
    let handle: Arc<Mutex<Option<ChangeDoor>>> = Arc::default();
    let reachable = Arc::clone(&handle);
    let components = tellers()
        .with_converter("Teller", "1", "2", |_| {
            Err("this state cannot be carried over".into())
        })
        .with_converter("Teller", "1", "3", |_| panic!("the converter fell over"))
        // One that was handed a door, and tries it.
        .with_converter("Teller", "1", "4", move |state| {
            let door = reachable
                .lock()
                .unwrap()
                .clone()
                .expect("a door was handed over");
            match door.submit(Submission::new(
                Changeset::new().set_queue_limit("teller", 9),
                "converter",
                "while nobody is looking",
            )) {
                Err(ChangeError::CalledFromHandler) => Err("the door refused the converter".into()),
                other => {
                    let _ = other;
                    Ok(state)
                }
            }
        });
    let Rig { kernel, .. } = &rig_with(components, floor(false));
    *handle.lock().unwrap() = Some(kernel.door());
    let run = count(kernel, json!({ "name": "a" }));
    assert_eq!(ended(kernel, &run), Some(RunStatus::Succeeded));
    let records = kernel.log().unwrap().len();

    let failed = |changeset: Changeset| match submit(kernel, changeset) {
        Err(ChangeError::ConverterFailed {
            node,
            from,
            to,
            detail,
        }) => (node, from, to, detail),
        other => panic!("expected the converter to refuse the change, got {other:?}"),
    };
    let (node, from, to, detail) = failed(to_version("2"));
    assert_eq!(
        (node.as_str(), from.as_str(), to.as_str()),
        ("teller", "1", "2")
    );
    assert_eq!(detail, "this state cannot be carried over");
    // Version 3 sends no tallies, so the edge is taken away with it.
    let third = Changeset {
        ops: to_version("3")
            .ops
            .into_iter()
            .chain(
                Changeset::new()
                    .remove_edge(EdgeSpec::new("teller", "sink", "tallies"))
                    .ops,
            )
            .collect(),
    };
    assert_eq!(failed(third).3, "it panicked");
    // A converter let into the door would wait there for the change it
    // is part of, for ever. So this one is asked from a thread of its
    // own, and the test waits for it only so long.
    let (answered, heard) = std::sync::mpsc::channel();
    let door = kernel.door();
    std::thread::spawn(move || {
        let _ =
            answered.send(door.submit(Submission::new(to_version("4"), "test", "another version")));
    });
    match heard
        .recv_timeout(PATIENCE)
        .expect("the converter was let into the door, and waits there for its own change")
    {
        Err(ChangeError::ConverterFailed { detail, .. }) => {
            assert_eq!(detail, "the door refused the converter");
        }
        other => panic!("expected the converter to refuse the change, got {other:?}"),
    }

    // Nothing was changed by any of them, and nothing written. The
    // teller is not left held: it goes on working.
    assert_eq!(kernel.version(), 1);
    assert_eq!(kernel.log().unwrap().len(), records);
    assert_eq!(kernel.structure().nodes["teller"].queue_limit, 5);
    let run = count(kernel, json!({ "name": "b" }));
    assert_eq!(ended(kernel, &run), Some(RunStatus::Succeeded));
    assert_eq!(counter(kernel, "teller", "n"), 2);
    assert_eq!(kernel.fault(), None);
}

#[test]
fn the_kernel_goes_on_working_while_a_converter_runs_and_what_arrives_meanwhile_is_looked_at() {
    let gate = Gate::default();
    let at_gate = gate.clone();
    let components = tellers().with_converter("Teller", "1", "2", move |state| {
        at_gate.pass();
        n_to_total(state)
    });
    let rig = rig_with(components, floor(false));
    let _open = OpenOnDrop(vec![gate.clone()]);
    let kernel = &rig.kernel;
    let run = count(kernel, json!({ "name": "a" }));
    assert_eq!(ended(kernel, &run), Some(RunStatus::Succeeded));

    std::thread::scope(|scope| {
        let changing = scope.spawn(|| submit(kernel, to_version("2")));
        assert!(gate.wait_entered(1));
        // The converter is running. Every other node works: the boss
        // handles a message from start to finish. That is done from a
        // thread of its own, and waited for only so long: with the
        // kernel locked for the converter it would never come back.
        let (worked, heard) = std::sync::mpsc::channel();
        scope.spawn(move || {
            kernel
                .send("boss", "upgrade", json!({ "node": "sink", "to": "2" }))
                .unwrap();
            let handled = kernel.wait_until(PATIENCE, |model| {
                model
                    .meter("boss")
                    .is_some_and(|meter| meter.activations == 1)
            });
            let _ = worked.send(handled);
        });
        let went_on = heard.recv_timeout(PATIENCE).unwrap_or(false);
        if !went_on {
            // Let the converter finish, so that the test can end.
            gate.open();
        }
        assert!(
            went_on,
            "the kernel did not go on working while the converter ran"
        );
        // The teller is held, and takes mail meanwhile: a `legacy`,
        // which version 1 takes and version 2 does not. It is not
        // handled while the node is held.
        kernel
            .send("teller", "legacy", json!({ "name": "l" }))
            .unwrap();
        std::thread::sleep(Duration::from_millis(100));
        assert_eq!(seen(kernel), [json!("v1:a")]);

        // The converter finishes. The change is looked at again as it
        // commits, and is refused: the node now has something the new
        // version does not accept.
        gate.open();
        let refused = changing.join().unwrap();
        assert!(matches!(
            refused,
            Err(ChangeError::WouldStrand { not_accepted, .. })
                if not_accepted == ["a `legacy` in its hand"]
        ));
    });
    // Nothing was changed. The teller is let go, and handles the mail.
    assert_eq!(kernel.version(), 1);
    assert!(eventually(|| seen(kernel) == [json!("v1:a"), json!("v1:l")]));
    assert_eq!(kernel.state("teller", "total"), None);
    // Asked again with the node empty, it goes through.
    submit(kernel, to_version("2")).unwrap();
    assert_eq!(counter(kernel, "teller", "total"), 2);
}

#[test]
fn the_state_a_converter_was_given_is_the_nodes_state_when_the_change_commits() {
    let gate = Gate::default();
    let at_gate = gate.clone();
    let given: Arc<Mutex<Option<NodeState>>> = Arc::default();
    let handed = Arc::clone(&given);
    let components = tellers().with_converter("Teller", "1", "2", move |state| {
        *handed.lock().unwrap() = Some(state.clone());
        at_gate.pass();
        n_to_total(state)
    });
    let rig = rig_with(components, floor(false));
    let _open = OpenOnDrop(vec![gate.clone()]);
    let (kernel, desk) = (&rig.kernel, &rig.desk);
    // The teller has counted once, and has a second count in hand with
    // a question out at the desk.
    let done = count(kernel, json!({ "name": "a" }));
    assert_eq!(ended(kernel, &done), Some(RunStatus::Succeeded));
    let asked = count(kernel, json!({ "name": "b", "ask": true }));
    assert!(desk.wait_asked("b"));

    let (receipt, waiting, written_meanwhile) = std::thread::scope(|scope| {
        let changing = scope.spawn(|| submit(kernel, to_version("2")));
        assert!(gate.wait_entered(1));
        let records = kernel.log().unwrap().len();
        // The converter has the teller's state and is running. Meanwhile
        // things happen to the teller, each of them a record: a count
        // comes for it from outside, and the answer to its question
        // comes back.
        let waiting = count(kernel, json!({ "name": "c" }));
        desk.answer("b");
        assert!(kernel.wait_until(PATIENCE, |model| model.pending_effects().is_empty()));
        let written_meanwhile = kernel.log().unwrap().len() - records;
        // The teller is held, and handles neither.
        std::thread::sleep(Duration::from_millis(100));
        assert_eq!(seen(kernel), [json!("v1:a"), json!("v1:b")]);
        gate.open();
        (
            changing.join().unwrap().unwrap(),
            waiting,
            written_meanwhile,
        )
    });
    assert_eq!(receipt.converted, ["teller".to_owned()]);
    assert_eq!(written_meanwhile, 2);
    let given = given.lock().unwrap().clone().expect("the converter ran");
    assert_eq!(given["n"], json!(2));

    // The teller's state when the change committed is the state every
    // record before the change record comes to: those written before
    // the converter was called, and those written while it ran. That is
    // the state the converter was given.
    let log = kernel.log().unwrap();
    let at = log
        .iter()
        .position(|record| matches!(record, RuntimeRecordV1::StructureChanged(_)))
        .unwrap();
    let mut before_the_change = Model::genesis(floor(false));
    for record in &log[..at] {
        before_the_change.apply(record).unwrap();
    }
    assert_eq!(before_the_change.node_state("teller"), given);
    // And what the change put in its place is what the converter made
    // of exactly that.
    let RuntimeRecordV1::StructureChanged(change) = &log[at] else {
        unreachable!("the record at that place is the change");
    };
    assert_eq!(
        change.replaced_state[0].state,
        serde_json::to_value(n_to_total(given).unwrap()).unwrap()
    );

    // Let go, the teller handles what came meanwhile as version 2, on
    // top of the converted state.
    assert_eq!(ended(kernel, &asked), Some(RunStatus::Succeeded));
    assert_eq!(ended(kernel, &waiting), Some(RunStatus::Succeeded));
    let mut after: Vec<Value> = seen(kernel)[2..].to_vec();
    after.sort_by_key(ToString::to_string);
    assert_eq!(after, [json!("v2:c"), json!("v2:told:b")]);
    assert_eq!(counter(kernel, "teller", "total"), 3);
    assert_eq!(kernel.fault(), None);
}

#[test]
fn a_change_of_version_under_test_on_a_branch_has_the_new_code_handle_a_reused_answer() {
    let dir = tempfile::tempdir().unwrap();
    let parent_root = dir.path().join("parent");
    let desk = Desk::default();
    desk.answer_everyone();
    let parent = Kernel::create(
        &KernelConfig::new(&parent_root),
        tellers(),
        desk_registry(&desk),
        floor(false),
    )
    .unwrap();
    // The recording: a count that asks the desk, handled by version 1.
    let run = count(&parent, json!({ "name": "a", "ask": true }));
    assert_eq!(ended(&parent, &run), Some(RunStatus::Succeeded));
    assert_eq!(seen(&parent), [json!("v1:a"), json!("v1:told:a")]);
    parent.shutdown();

    // The change under test moves the teller to version 2. Its question
    // is the same question, so the recorded answer is reused, with
    // nothing called, and version 2 handles it.
    let branch_root = dir.path().join("branch");
    Branch::create(
        &parent_root,
        &branch_root,
        &BranchPlan::new("version 2", [run.clone()]).with_changeset(to_version("2")),
    )
    .unwrap();
    let here = Desk::default();
    let branch = Branch::open(
        &KernelConfig::new(&branch_root),
        &parent_root,
        tellers().with_converter("Teller", "1", "2", n_to_total),
        desk_registry(&here),
        EffectAdapterRegistry::default(),
    )
    .unwrap();
    branch.replay().unwrap();
    assert_eq!(branch.run_status(&run), Some(RunStatus::Succeeded));
    assert_eq!(seen(&branch), [json!("v2:a"), json!("v2:told:a")]);
    assert_eq!(here.asked(), Vec::<String>::new());
    assert_eq!(counter(&branch, "teller", "total"), 1);
    assert_eq!(branch.meter("teller").unwrap().reused_calls, 1);
}
