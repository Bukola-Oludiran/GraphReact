//! Schedules: part of the structure, sending a message to a node at a
//! fixed interval, each firing a message from outside with a run of its
//! own.
//!
//! The shortest interval a schedule may have is a second, so these
//! tests take a few seconds each.

mod support;

use std::path::Path;
use std::time::Duration;

use graphreact_kernel::{
    ActivationCtx, Branch, BranchPlan, Changeset, Components, Contract, EffectRequest,
    HandlerError, Incoming, Kernel, KernelConfig, ScheduleSpec, Structure, Submission, INGRESS,
};
use graphreact_persistence::{
    BudgetEntryKind, DurableMessage, EffectAdapterRegistry, RunStatus, RuntimeRecordV1,
};
use serde_json::{json, Value};
use support::{desk_registry, eventually, note, noted, AnswerOnDrop, Desk, PATIENCE};

/// A node that notes each tick it is sent. Told it is busy, it asks the
/// desk something, which keeps a seat taken until the desk answers.
fn tickers() -> Components {
    Components::new().with(
        "Ticker",
        Contract::new()
            .accepts_external(["tick", "busy"])
            .accepts(["answered", "unanswered"]),
        |ctx: &mut ActivationCtx<'_>, message: &Incoming| -> Result<(), HandlerError> {
            match message.message_type.as_str() {
                "tick" => note(ctx, "ticks", message.payload.clone()),
                "busy" => {
                    ctx.effect(EffectRequest {
                        key: "busy".into(),
                        adapter: "desk".into(),
                        operation: "busy".into(),
                        input: json!({ "name": message.payload["name"] }),
                        result_type: "answered".into(),
                        error_type: "unanswered".into(),
                    })?;
                }
                _ => {}
            }
            Ok(())
        },
    )
}

fn every_second(payload: Value) -> ScheduleSpec {
    ScheduleSpec::every(Duration::from_secs(1), "tick", payload)
}

/// top, with a budget, funds a ticker.
fn floor(
    budget: u64,
    ticker: impl FnOnce(graphreact_kernel::NodeSpec) -> graphreact_kernel::NodeSpec,
) -> Structure {
    let components = tickers();
    Structure::new()
        .with_node(
            components
                .node("top", "Ticker")
                .unwrap()
                .with_budget(budget),
        )
        .with_node(ticker(
            components
                .node("ticker", "Ticker")
                .unwrap()
                .funded_by("top"),
        ))
}

fn start_at(root: &Path, desk: &Desk, structure: Structure) -> Kernel {
    Kernel::create(
        &KernelConfig::new(root),
        tickers(),
        desk_registry(desk),
        structure,
    )
    .unwrap()
}

/// One firing, as its record has it.
#[derive(Debug, Clone)]
struct Firing {
    message: DurableMessage,
    step_cap: u64,
    schedule: String,
    slot: u64,
    covers: u64,
}

fn firings_in(log: &[RuntimeRecordV1]) -> Vec<Firing> {
    log.iter()
        .filter_map(|record| match record {
            RuntimeRecordV1::ScheduleFired {
                message,
                step_cap,
                schedule,
                slot,
                covers,
            } => Some(Firing {
                message: message.clone(),
                step_cap: *step_cap,
                schedule: schedule.clone(),
                slot: *slot,
                covers: *covers,
            }),
            _ => None,
        })
        .collect()
}

fn firings(kernel: &Kernel) -> Vec<Firing> {
    firings_in(&kernel.log().unwrap())
}

fn ticks(kernel: &Kernel) -> Vec<Value> {
    noted(kernel, "ticker", "ticks")
}

fn submit(kernel: &Kernel, changeset: Changeset) -> u64 {
    kernel
        .door()
        .submit(Submission::new(changeset, "test", "a schedule"))
        .unwrap()
        .version
}

/// The stamp of the change that made a version.
fn changed_at(kernel: &Kernel, version: u64) -> u64 {
    kernel
        .log()
        .unwrap()
        .into_iter()
        .find_map(|record| match record {
            RuntimeRecordV1::StructureChanged(change) if change.version == version => {
                Some(change.committed_at_ms)
            }
            _ => None,
        })
        .unwrap()
}

#[test]
fn a_schedule_fires_each_interval_and_each_firing_is_a_message_from_outside_with_its_own_run() {
    let dir = tempfile::tempdir().unwrap();
    let desk = Desk::default();
    let beat = json!({ "beat": true });
    let kernel = start_at(
        dir.path(),
        &desk,
        floor(5, |ticker| {
            ticker.with_schedule("beat", every_second(beat.clone()))
        }),
    );
    // A schedule of the first structure counts its slots from the
    // kernel's first start on the store, which is the store's first
    // record.
    let started = match kernel.log().unwrap().first() {
        Some(RuntimeRecordV1::Resumed {
            stopped_at_ms,
            resumed_at_ms,
        }) => {
            assert_eq!(stopped_at_ms, resumed_at_ms, "it was not down before");
            *resumed_at_ms
        }
        other => panic!("expected the start to be recorded first, got {other:?}"),
    };

    assert!(eventually(|| firings(&kernel).len() >= 3));
    let fired = firings(&kernel);
    let mut runs = Vec::new();
    for (index, firing) in fired.iter().take(3).enumerate() {
        let slot = index as u64 + 1;
        // One firing for each slot, in turn, no sooner than its slot.
        assert_eq!((firing.slot, firing.covers), (slot, 1));
        assert_eq!(firing.schedule, "beat");
        assert!(
            firing.message.created_at_ms >= started + slot * 1_000,
            "slot {slot} fired {} ms after the start",
            firing.message.created_at_ms - started
        );
        // It is a message from outside: of the schedule's type, with
        // its payload, and a cap on its run like any other.
        assert_eq!(
            (firing.message.from.as_str(), firing.message.to.as_str()),
            (INGRESS, "ticker")
        );
        assert_eq!(firing.message.message_type, "tick");
        assert_eq!(firing.message.payload, beat);
        assert_eq!(firing.step_cap, graphreact_kernel::DEFAULT_STEP_CAP);
        runs.push(firing.message.run_id.clone());
    }
    // Each has a run of its own, and each run ends.
    assert!(runs[0] != runs[1] && runs[1] != runs[2] && runs[0] != runs[2]);
    for run in &runs {
        assert!(kernel.wait_until(PATIENCE, |model| {
            model.run_status(run) == Some(RunStatus::Succeeded)
        }));
    }
    assert!(ticks(&kernel).len() >= 3);
    assert_eq!(ticks(&kernel)[0], beat);
}

#[test]
fn adding_changing_and_removing_a_schedule_go_through_the_door_and_each_is_a_new_version() {
    let dir = tempfile::tempdir().unwrap();
    let desk = Desk::default();
    // top has 5 and has paid 1 for the ticker's seat.
    let kernel = start_at(dir.path(), &desk, floor(5, |ticker| ticker));
    assert_eq!(kernel.balance("top"), Some(4));
    let first_digest = kernel.digest();
    std::thread::sleep(Duration::from_millis(1_200));
    assert_eq!(firings(&kernel).len(), 0, "there is no schedule yet");

    // Adding one is a change like any other: a new version, a new
    // digest, and a unit charged to the node's funder.
    let version = submit(
        &kernel,
        Changeset::new().set_schedule("ticker", "beat", every_second(json!({ "n": 1 }))),
    );
    assert_eq!(version, 2);
    assert_ne!(kernel.digest(), first_digest);
    assert_eq!(kernel.balance("top"), Some(3));
    let charge = kernel
        .log()
        .unwrap()
        .into_iter()
        .find_map(|record| match record {
            RuntimeRecordV1::StructureChanged(change) => Some(change.charges.clone()),
            _ => None,
        })
        .unwrap();
    assert_eq!(charge.len(), 1);
    assert_eq!(
        (charge[0].delta, charge[0].kind),
        (-1, BudgetEntryKind::ScheduleChanged)
    );
    // Its slots are counted from that change.
    let added = changed_at(&kernel, 2);
    assert!(eventually(|| firings(&kernel).len() == 1));
    let first = firings(&kernel).remove(0);
    assert_eq!((first.slot, first.covers), (1, 1));
    assert_eq!(first.message.payload, json!({ "n": 1 }));
    assert!(first.message.created_at_ms >= added + 1_000);

    // Changing it is another version, costs nothing, and its slots are
    // counted afresh from the change.
    let version = submit(
        &kernel,
        Changeset::new().set_schedule("ticker", "beat", every_second(json!({ "n": 2 }))),
    );
    assert_eq!(version, 3);
    assert_eq!(kernel.balance("top"), Some(3));
    let changed = changed_at(&kernel, 3);
    assert!(eventually(|| firings(&kernel)
        .iter()
        .any(|firing| firing.message.payload == json!({ "n": 2 }))));
    let after_change: Vec<Firing> = firings(&kernel)
        .into_iter()
        .filter(|firing| firing.message.payload == json!({ "n": 2 }))
        .collect();
    assert_eq!(
        after_change[0].slot, 1,
        "the first slot of the changed schedule"
    );
    assert!(after_change[0].message.created_at_ms >= changed + 1_000);

    // Removing it is a third, and the unit comes back.
    let version = submit(&kernel, Changeset::new().remove_schedule("ticker", "beat"));
    assert_eq!(version, 4);
    assert_eq!(kernel.balance("top"), Some(4));
    assert_eq!(kernel.digest(), first_digest, "the structure it began with");
    let count = firings(&kernel).len();
    std::thread::sleep(Duration::from_millis(1_400));
    assert_eq!(firings(&kernel).len(), count, "it fires no more");

    // A schedule goes when its node goes, and its unit with the node's.
    submit(
        &kernel,
        Changeset::new().set_schedule("ticker", "beat", every_second(json!({ "n": 3 }))),
    );
    assert_eq!(kernel.balance("top"), Some(3));
    submit(&kernel, Changeset::new().remove_node("ticker"));
    assert_eq!(kernel.balance("top"), Some(5));
    let count = firings(&kernel).len();
    std::thread::sleep(Duration::from_millis(1_400));
    assert_eq!(firings(&kernel).len(), count);

    // A node that is added with a schedule has it from then: its slots
    // are counted from the change that added the node.
    let version = submit(
        &kernel,
        Changeset::new().add_node(
            tickers()
                .node("second", "Ticker")
                .unwrap()
                .with_schedule("beat", every_second(json!({ "n": 4 }))),
        ),
    );
    let added = changed_at(&kernel, version);
    assert!(eventually(|| firings(&kernel)
        .iter()
        .any(|firing| firing.message.to == "second")));
    let first = firings(&kernel)
        .into_iter()
        .find(|firing| firing.message.to == "second")
        .unwrap();
    assert_eq!((first.slot, first.covers), (1, 1));
    assert!(first.message.created_at_ms >= added + 1_000);
    submit(&kernel, Changeset::new().remove_node("second"));

    // The log reads back to the same balances and no schedule.
    let balances = kernel.balances();
    kernel.shutdown();
    let model = graphreact_kernel::read_model(dir.path()).unwrap();
    assert_eq!(*model.balances(), balances);
    assert!(model.schedule_states().is_empty());
}

#[test]
fn a_firing_for_a_full_node_waits_for_room_and_stands_for_the_slots_that_passed() {
    let dir = tempfile::tempdir().unwrap();
    let desk = Desk::default();
    // The ticker has one seat and no room for anything to wait.
    let kernel = start_at(
        dir.path(),
        &desk,
        floor(5, |ticker| {
            ticker
                .with_queue_limit(0)
                .with_schedule("beat", every_second(json!({})))
        }),
    );
    let _guard = AnswerOnDrop(desk.clone());
    // Its seat is taken until the desk answers.
    kernel
        .send("ticker", "busy", json!({ "name": "busy" }))
        .unwrap();
    assert!(desk.wait_asked("busy"));

    // Two slots and more pass. The host would be refused as full; a
    // schedule has nobody to refuse, and nothing is written.
    std::thread::sleep(Duration::from_millis(2_300));
    assert_eq!(firings(&kernel).len(), 0);

    // The node gets room, and one firing goes in for every slot that
    // came due while it had none.
    desk.answer("busy");
    assert!(eventually(|| !firings(&kernel).is_empty()));
    let first = firings(&kernel).remove(0);
    assert!(first.slot >= 2, "slot {}", first.slot);
    assert_eq!(first.covers, first.slot, "it stands for all of them");
    assert!(eventually(|| ticks(&kernel).len() == 1));

    // The next slot is one firing again.
    assert!(eventually(|| firings(&kernel).len() >= 2));
    let next = firings(&kernel).remove(1);
    assert_eq!((next.slot, next.covers), (first.slot + 1, 1));
}

#[test]
fn no_schedule_fires_on_a_branch_and_a_recorded_firing_is_sent_again_as_it_was() {
    let dir = tempfile::tempdir().unwrap();
    let (parent_root, branch_root) = (dir.path().join("parent"), dir.path().join("branch"));
    let desk = Desk::default();
    let parent = start_at(
        &parent_root,
        &desk,
        floor(5, |ticker| {
            ticker.with_schedule("beat", every_second(json!({ "beat": true })))
        }),
    );
    // The recording: the schedule's first firing and its run.
    assert!(eventually(|| !firings(&parent).is_empty()));
    let recorded = firings(&parent).remove(0);
    let run = recorded.message.run_id.clone();
    assert!(parent.wait_until(PATIENCE, |model| {
        model.run_status(&run) == Some(RunStatus::Succeeded)
    }));
    parent.shutdown();

    Branch::create(
        &parent_root,
        &branch_root,
        &BranchPlan::new("no change", [run.clone()]),
    )
    .unwrap();
    let branch = Branch::open(
        &KernelConfig::new(&branch_root),
        &parent_root,
        tickers(),
        desk_registry(&Desk::default()),
        EffectAdapterRegistry::default(),
    )
    .unwrap();
    branch.replay().unwrap();
    // The recorded firing is sent again: the same message, for the same
    // slot. The replay matches the recording record for record.
    let again = firings(&branch);
    assert_eq!(again.len(), 1);
    assert_eq!(again[0].message.id, recorded.message.id);
    assert_eq!(
        (again[0].slot, again[0].covers),
        (recorded.slot, recorded.covers)
    );
    assert!(branch.followed().unwrap().reproduced());
    assert_eq!(ticks(&branch).len(), 1);

    // The branch has the schedule in its structure, and the clock runs.
    // Nothing more fires: on a branch no schedule fires by the clock.
    assert!(branch.structure().nodes["ticker"]
        .schedules
        .contains_key("beat"));
    std::thread::sleep(Duration::from_millis(2_300));
    assert_eq!(firings(&branch).len(), 1);
    assert_eq!(ticks(&branch).len(), 1);
}

#[test]
fn a_recorded_firing_sent_again_to_a_node_that_is_full_on_the_branch_is_recorded_and_dead_lettered()
{
    use graphreact_persistence::DeadLetterCause;
    let dir = tempfile::tempdir().unwrap();
    let (parent_root, branch_root) = (dir.path().join("parent"), dir.path().join("branch"));
    let desk = Desk::default();
    // One seat, and room for one more to wait.
    let parent = start_at(
        &parent_root,
        &desk,
        floor(5, |ticker| {
            ticker
                .with_queue_limit(1)
                .with_schedule("beat", every_second(json!({ "beat": true })))
        }),
    );
    let _guard = AnswerOnDrop(desk.clone());
    // The recording: the seat is taken when the first slot comes due,
    // so the firing waits in the queue until the desk answers.
    let busy = parent
        .send("ticker", "busy", json!({ "name": "busy" }))
        .unwrap();
    assert!(desk.wait_asked("busy"));
    assert!(eventually(|| !firings(&parent).is_empty()));
    let recorded = firings(&parent).remove(0);
    let fired = recorded.message.run_id.clone();
    assert_eq!(parent.run_status(&busy), Some(RunStatus::Waiting));
    desk.answer("busy");
    for run in [&busy, &fired] {
        assert!(parent.wait_until(PATIENCE, |model| {
            model.run_status(run) == Some(RunStatus::Succeeded)
        }));
    }
    parent.shutdown();

    // The change under test leaves the ticker no room for anything to
    // wait. When the firing is sent again its seat is taken, as it was,
    // and now it has nowhere to go.
    Branch::create(
        &parent_root,
        &branch_root,
        &BranchPlan::new("no room to wait", [busy.clone(), fired.clone()])
            .with_changeset(Changeset::new().set_queue_limit("ticker", 0)),
    )
    .unwrap();
    let branch = Branch::open(
        &KernelConfig::new(&branch_root),
        &parent_root,
        tickers(),
        desk_registry(&Desk::default()),
        EffectAdapterRegistry::default(),
    )
    .unwrap();
    branch.replay().unwrap();

    // It is sent all the same, as the firing it was: the same message,
    // for the same slot. The very next record sets it aside as full.
    let log = branch.log().unwrap();
    let at = log
        .iter()
        .position(|record| matches!(record, RuntimeRecordV1::ScheduleFired { .. }))
        .unwrap();
    let again = firings_in(&log);
    assert_eq!(again.len(), 1);
    assert_eq!(again[0].message.id, recorded.message.id);
    assert_eq!(
        (again[0].slot, again[0].covers),
        (recorded.slot, recorded.covers)
    );
    assert!(matches!(
        &log[at + 1],
        RuntimeRecordV1::MessageDeadLettered { message_id, cause: DeadLetterCause::Full, .. }
            if *message_id == recorded.message.id
    ));
    // So its run is seen here, and seen to have failed. The run that
    // had the seat ends as it did.
    assert_eq!(branch.run_status(&fired), Some(RunStatus::Failed));
    assert_eq!(branch.run_status(&busy), Some(RunStatus::Succeeded));
    assert_eq!(ticks(&branch), Vec::<Value>::new());
    // That is where the replay left its recording.
    let followed = branch.followed().unwrap();
    assert!(!followed.reproduced());
    assert!(matches!(
        followed.difference.unwrap().found,
        Some(RuntimeRecordV1::MessageDeadLettered { .. })
    ));
    // The slot counts as fired, and nothing fires by the clock here.
    std::thread::sleep(Duration::from_millis(1_300));
    assert_eq!(firings(&branch).len(), 1);
    branch.shutdown();
    let model = graphreact_kernel::read_model(&branch_root).unwrap();
    let state = model.schedule_states()[&("ticker".to_owned(), "beat".to_owned())];
    assert_eq!(state.last_slot, recorded.slot);
}

#[test]
fn a_schedule_changed_while_its_firing_waits_for_room_counts_afresh_and_the_slots_that_waited_are_dropped(
) {
    let dir = tempfile::tempdir().unwrap();
    let desk = Desk::default();
    // The ticker has one seat and no room for anything to wait.
    let kernel = start_at(
        dir.path(),
        &desk,
        floor(5, |ticker| {
            ticker
                .with_queue_limit(0)
                .with_schedule("beat", every_second(json!({ "n": 1 })))
        }),
    );
    let _guard = AnswerOnDrop(desk.clone());
    let busy = kernel
        .send("ticker", "busy", json!({ "name": "busy" }))
        .unwrap();
    assert!(desk.wait_asked("busy"));
    // Two slots and more come due with the node full. A firing waits
    // for room, and nothing is written.
    std::thread::sleep(Duration::from_millis(2_300));
    assert_eq!(firings(&kernel).len(), 0);

    // The schedule is changed while it waits: another payload, every
    // two seconds. Then the node gets room.
    let version = submit(
        &kernel,
        Changeset::new().set_schedule(
            "ticker",
            "beat",
            ScheduleSpec::every(Duration::from_secs(2), "tick", json!({ "n": 2 })),
        ),
    );
    let changed = changed_at(&kernel, version);
    desk.answer("busy");
    assert!(kernel.wait_until(PATIENCE, |model| {
        model.run_status(&busy) == Some(RunStatus::Succeeded)
    }));

    // The slots that had waited were the old schedule's, and go with
    // it: nothing fires for them when room comes. The first firing
    // there ever is, is the changed schedule's first slot, no sooner
    // than its interval after the change, and stands for that slot only.
    assert!(eventually(|| !firings(&kernel).is_empty()));
    let first = firings(&kernel).remove(0);
    assert_eq!(first.message.payload, json!({ "n": 2 }));
    assert_eq!((first.slot, first.covers), (1, 1));
    assert!(
        first.message.created_at_ms >= changed + 2_000,
        "it fired {} ms after the change",
        first.message.created_at_ms.saturating_sub(changed)
    );
    assert!(eventually(|| ticks(&kernel) == [json!({ "n": 2 })]));
}

#[test]
fn a_firing_waits_while_its_node_is_draining_and_one_firing_stands_for_the_slots_that_passed() {
    let dir = tempfile::tempdir().unwrap();
    let desk = Desk::default();
    let _guard = AnswerOnDrop(desk.clone());
    let kernel = start_at(
        dir.path(),
        &desk,
        floor(5, |ticker| {
            ticker.with_schedule("beat", every_second(json!({ "n": 1 })))
        }),
    );
    assert!(eventually(|| firings(&kernel).len() == 1));
    // Draining, the ticker takes in nothing new, and a firing is new
    // work. It waits for room, as it does at a node that is full.
    kernel.drain_node("ticker").unwrap();
    std::thread::sleep(Duration::from_millis(2_400));
    assert_eq!(firings(&kernel).len(), 1);
    assert_eq!(noted(&kernel, "ticker", "ticks").len(), 1);
    // Resumed, it is sent one firing, for the latest slot, which stands
    // for every slot that came due meanwhile.
    kernel.resume_node("ticker").unwrap();
    assert!(eventually(|| firings(&kernel).len() == 2));
    let fired = firings(&kernel).remove(1);
    assert!(fired.covers >= 2, "it covers {} slot(s)", fired.covers);
    assert_eq!(fired.slot, 1 + fired.covers);
    assert!(eventually(|| noted(&kernel, "ticker", "ticks").len() == 2));
}
