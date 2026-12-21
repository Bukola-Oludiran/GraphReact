//! The structure budget, through the door: charges, refunds, cascade,
//! hand-over, moving a node between funders, and reverts.

mod support;

use std::collections::BTreeMap;

use graphreact_kernel::{
    ActivationCtx, ChangeError, Changeset, Components, Contract, HandlerError, Incoming, Kernel,
    KernelConfig, PlanError, Structure, Submission, ValidationError,
};
use graphreact_persistence::{
    BudgetEntryKind, EffectAdapterRegistry, Party, RuntimeRecordV1, StructureChange,
};
use serde_json::Value;
use support::{bump, counter, PATIENCE};

fn components() -> Components {
    Components::new().with(
        "Plain",
        Contract::new().accepts_external(["tick"]),
        |ctx: &mut ActivationCtx<'_>, _: &Incoming| -> Result<(), HandlerError> {
            bump(ctx, "ticks");
            Ok(())
        },
    )
}

/// top funds mid (budget 3) and side (budget 2); mid funds leaf. An
/// outsider with a budget of 1 stands apart. The host funds top and the
/// outsider.
fn tree(components: &Components, top_budget: u64) -> Structure {
    let plain = |id: &str| components.node(id, "Plain").unwrap();
    Structure::new()
        .with_node(plain("top").with_budget(top_budget))
        .with_node(plain("mid").funded_by("top").with_budget(3))
        .with_node(plain("side").funded_by("top").with_budget(2))
        .with_node(plain("leaf").funded_by("mid"))
        .with_node(plain("outsider").with_budget(1))
}

fn start(top_budget: u64) -> (tempfile::TempDir, Kernel, Components) {
    let components = components();
    let dir = tempfile::tempdir().unwrap();
    let kernel = Kernel::create(
        &KernelConfig::new(dir.path()),
        components.clone(),
        EffectAdapterRegistry::default(),
        tree(&components, top_budget),
    )
    .unwrap();
    (dir, kernel, components)
}

fn submit(kernel: &Kernel, changeset: Changeset) -> Result<u64, ChangeError> {
    kernel
        .door()
        .submit(Submission::new(changeset, "test", "budget test"))
        .map(|receipt| receipt.version)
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

fn balances(pairs: &[(&str, u64)]) -> BTreeMap<String, u64> {
    pairs
        .iter()
        .map(|(id, balance)| ((*id).to_owned(), *balance))
        .collect()
}

/// The balances kept from the log agree with what the structure says.
fn log_and_structure_agree(kernel: &Kernel) {
    let structure = kernel.structure();
    for (id, balance) in kernel.balances() {
        assert_eq!(
            Some(i128::from(balance)),
            structure.balance(&id),
            "balance of {id}"
        );
    }
    assert_eq!(kernel.balances().len(), structure.nodes.len());
}

#[test]
fn the_first_structure_declares_funders_and_balances_start_from_it() {
    let (_dir, kernel, _) = start(10);
    assert_eq!(
        kernel.balances(),
        balances(&[
            ("top", 3),
            ("mid", 2),
            ("side", 2),
            ("leaf", 0),
            ("outsider", 1)
        ])
    );
    log_and_structure_agree(&kernel);
    assert_eq!(kernel.balance("ghost"), None);
}

#[test]
fn removing_a_node_returns_its_unit_and_unspent_budget_to_its_funder() {
    let (_dir, kernel, _) = start(10);

    // leaf cost mid one unit. Removing it gives that back.
    submit(&kernel, Changeset::new().remove_node("leaf")).unwrap();
    assert_eq!(kernel.balance("mid"), Some(3));
    assert_eq!(kernel.balance("top"), Some(3));
    assert_eq!(kernel.balance("leaf"), None);
    log_and_structure_agree(&kernel);

    // side cost top a unit and its budget of 2, none of it spent.
    submit(&kernel, Changeset::new().remove_node("side")).unwrap();
    assert_eq!(kernel.balance("top"), Some(6));
    log_and_structure_agree(&kernel);

    // The charge sits inside the change record.
    let recorded = changes(&kernel);
    assert_eq!(recorded[0].charges.len(), 1);
    assert_eq!(recorded[0].charges[0].account, Party::Node("mid".into()));
    assert_eq!(recorded[0].charges[0].delta, 1);
    assert_eq!(recorded[0].charges[0].kind, BudgetEntryKind::NodeRemoved);
    assert_eq!(recorded[1].charges[0].account, Party::Node("top".into()));
    assert_eq!(recorded[1].charges[0].delta, 3);
}

#[test]
fn removal_cascades_to_funded_nodes_and_returns_every_unit() {
    let (_dir, kernel, _) = start(10);
    let door = kernel.door();
    let planned = door.plan(&Changeset::new().remove_node("mid"));
    assert_eq!(
        planned.removed_nodes.iter().collect::<Vec<_>>(),
        vec!["leaf", "mid"],
        "the cascade is listed in the plan"
    );
    assert_eq!(planned.cascaded.len(), 1);

    submit(&kernel, Changeset::new().remove_node("mid")).unwrap();
    assert!(!kernel.structure().nodes.contains_key("leaf"));
    assert!(!kernel.structure().nodes.contains_key("mid"));
    assert_eq!(kernel.balance("top"), Some(7));
    log_and_structure_agree(&kernel);

    let recorded = changes(&kernel);
    assert_eq!(recorded[0].charges.len(), 2, "one return for each node");
}

#[test]
fn a_hand_over_removal_and_its_revert_leave_every_balance_exactly_as_it_started() {
    let (_dir, kernel, _) = start(10);
    let before = kernel.balances();
    let first_digest = kernel.digest();

    // leaf has work behind it; a hand-over must not lose it.
    kernel.send("leaf", "tick", Value::Null).unwrap();
    assert!(kernel.wait_idle(PATIENCE));

    submit(&kernel, Changeset::new().remove_node_handing_over("mid")).unwrap();
    assert_eq!(
        kernel.structure().nodes["leaf"].funder.as_deref(),
        Some("top"),
        "leaf was handed to mid's funder"
    );
    assert_eq!(counter(&kernel, "leaf", "ticks"), 1, "and kept its state");
    // top pays mid 1 for leaf and gets back mid's unit and budget, 4.
    assert_eq!(kernel.balance("top"), Some(6));
    assert_eq!(kernel.balance("leaf"), Some(0));
    assert_eq!(kernel.balance("mid"), None);
    log_and_structure_agree(&kernel);

    let receipt = kernel.door().revert(2, "test", "bring mid back").unwrap();
    assert_eq!(receipt.version, 3);
    assert_eq!(receipt.digest, first_digest);
    assert_eq!(
        kernel.balances(),
        before,
        "every balance is exactly as it started"
    );
    assert_eq!(
        kernel.structure().nodes["leaf"].funder.as_deref(),
        Some("mid")
    );
    assert_eq!(counter(&kernel, "leaf", "ticks"), 1);
    log_and_structure_agree(&kernel);

    // The revert's record says mid was restored, and who paid whom.
    let recorded = changes(&kernel);
    let restore = &recorded[1].charges;
    assert_eq!(restore.len(), 3);
    assert_eq!(restore[0].kind, BudgetEntryKind::NodeRestored);
    assert_eq!(
        (restore[0].account.clone(), restore[0].delta),
        (Party::Node("top".into()), -4)
    );
    assert_eq!(restore[1].kind, BudgetEntryKind::FunderChanged);
    assert_eq!(
        (restore[1].account.clone(), restore[1].delta),
        (Party::Node("mid".into()), -1)
    );
    assert_eq!(
        (restore[2].account.clone(), restore[2].delta),
        (Party::Node("top".into()), 1)
    );
}

#[test]
fn a_revert_is_charged_to_the_recorded_funder_and_refused_if_it_cannot_pay() {
    // top has exactly enough for mid and side.
    let (_dir, kernel, _) = start(7);
    assert_eq!(kernel.balance("top"), Some(0));

    submit(&kernel, Changeset::new().remove_node("side")).unwrap();
    assert_eq!(kernel.balance("top"), Some(3));

    // The host moves the outsider under top. top pays the host what the
    // outsider cost: a unit and its budget of 1.
    submit(
        &kernel,
        Changeset::new().change_funder("outsider", Some("top")),
    )
    .unwrap();
    assert_eq!(kernel.balance("top"), Some(1));
    log_and_structure_agree(&kernel);

    // Bringing side back would cost top 3. It has 1.
    let records_before = kernel.log().unwrap().len();
    let refused = kernel.door().revert(2, "test", "bring side back");
    let Err(ChangeError::Rejected(errors)) = refused else {
        panic!("expected the revert to be rejected, got {refused:?}");
    };
    assert_eq!(
        errors,
        vec![PlanError::Invalid(ValidationError::CannotPay {
            node: "top".into(),
            short_by: 2
        })]
    );
    assert_eq!(kernel.version(), 3);
    assert_eq!(
        kernel.log().unwrap().len(),
        records_before,
        "a change refused to the host writes nothing"
    );

    // Give the budget back and the same revert goes through, charged to top.
    submit(&kernel, Changeset::new().change_funder("outsider", None)).unwrap();
    let receipt = kernel.door().revert(2, "test", "bring side back").unwrap();
    assert_eq!(receipt.version, 5);
    assert_eq!(kernel.balance("top"), Some(0));
    assert_eq!(
        kernel.structure().nodes["side"].funder.as_deref(),
        Some("top")
    );
    log_and_structure_agree(&kernel);
}

#[test]
fn a_node_moved_between_funders_keeps_its_mail_and_state() {
    let (_dir, kernel, _) = start(10);
    kernel.send("side", "tick", Value::Null).unwrap();
    assert!(kernel.wait_idle(PATIENCE));

    let planned = kernel
        .door()
        .plan(&Changeset::new().change_funder("side", None));
    assert!(planned.touched.is_empty(), "a move holds no mailbox");
    submit(&kernel, Changeset::new().change_funder("side", None)).unwrap();

    assert_eq!(kernel.structure().nodes["side"].funder, None);
    assert_eq!(counter(&kernel, "side", "ticks"), 1);
    assert_eq!(kernel.balance("top"), Some(6));
    assert!(kernel.dead_letters().is_empty());
    kernel.send("side", "tick", Value::Null).unwrap();
    assert!(kernel.wait_idle(PATIENCE));
    assert_eq!(counter(&kernel, "side", "ticks"), 2);
}

#[test]
fn balances_come_back_from_the_log_after_a_restart() {
    let (dir, kernel, components) = start(10);
    submit(&kernel, Changeset::new().remove_node_handing_over("mid")).unwrap();
    submit(&kernel, Changeset::new().change_funder("side", None)).unwrap();
    let extra = components.node("extra", "Plain").unwrap().with_budget(4);
    submit(&kernel, Changeset::new().add_node(extra)).unwrap();
    let before = kernel.balances();
    let version = kernel.version();
    kernel.shutdown();

    let recovered = Kernel::recover(
        &KernelConfig::new(dir.path()),
        components,
        EffectAdapterRegistry::default(),
    )
    .unwrap();
    assert_eq!(recovered.version(), version);
    assert_eq!(recovered.balances(), before);
    log_and_structure_agree(&recovered);
}

#[test]
fn more_seats_are_a_new_version_charged_to_the_funder_and_refused_when_it_cannot_pay() {
    // top has 10 and has paid 4 for mid and 3 for side.
    let (dir, kernel, components) = start(10);
    assert_eq!(kernel.balance("top"), Some(3));

    let version = submit(&kernel, Changeset::new().set_capacity("mid", 3)).unwrap();
    assert_eq!(version, 2, "more seats are a new version");
    assert_eq!(kernel.structure().nodes["mid"].capacity, 3);
    assert_eq!(
        kernel.balance("top"),
        Some(1),
        "two seats cost top two units"
    );
    assert_eq!(
        kernel.balance("mid"),
        Some(2),
        "mid's own budget is untouched"
    );
    let change = changes(&kernel).pop().unwrap();
    assert_eq!(change.charges.len(), 1);
    assert_eq!(change.charges[0].account, Party::Node("top".into()));
    assert_eq!(change.charges[0].delta, -2);
    assert_eq!(change.charges[0].kind, BudgetEntryKind::CapacityChanged);

    // Two more would cost top 2. It has 1.
    let records_before = kernel.log().unwrap().len();
    let refused = submit(&kernel, Changeset::new().set_capacity("mid", 5));
    let Err(ChangeError::Rejected(errors)) = refused else {
        panic!("expected the raise to be rejected, got {refused:?}");
    };
    assert_eq!(
        errors,
        vec![PlanError::Invalid(ValidationError::CannotPay {
            node: "top".into(),
            short_by: 1
        })]
    );
    assert_eq!(kernel.version(), 2);
    assert_eq!(kernel.log().unwrap().len(), records_before);

    // Giving a seat up returns its unit, and taking the raise back
    // returns the rest.
    submit(&kernel, Changeset::new().set_capacity("mid", 2)).unwrap();
    assert_eq!(kernel.balance("top"), Some(2));
    kernel
        .door()
        .revert(2, "test", "take the seats back")
        .unwrap();
    assert_eq!(kernel.structure().nodes["mid"].capacity, 1);
    assert_eq!(kernel.balance("top"), Some(3));
    log_and_structure_agree(&kernel);

    // The balances come back from the log.
    let before = kernel.balances();
    kernel.shutdown();
    let recovered = Kernel::recover(
        &KernelConfig::new(dir.path()),
        components,
        EffectAdapterRegistry::default(),
    )
    .unwrap();
    assert_eq!(recovered.balances(), before);
    assert_eq!(recovered.structure().nodes["mid"].capacity, 1);
    log_and_structure_agree(&recovered);
}
