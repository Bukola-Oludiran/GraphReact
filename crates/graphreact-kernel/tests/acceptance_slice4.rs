//! The ten acceptance tests for capacity and flow, as given on 19
//! November. Each is one test here, numbered as in docs/kernel/README.md.

mod support;

use std::collections::BTreeMap;
use std::path::Path;
use std::time::Duration;

use graphreact_kernel::{
    flow_view, normalised, read_model, ActivationCtx, Branch, BranchPlan, ChangeError, Changeset,
    Components, Contract, EdgeSpec, HandlerError, IfFull, Incoming, Kernel, KernelConfig, Model,
    PlanError, SendError, Standing, Structure, Submission, ValidationError,
};
use graphreact_persistence::{
    BudgetEntryKind, EffectAdapterRegistry, EffectOutcome, Party, RunId, RunStatus,
    RuntimeRecordV1, StoreReader, SEND_UNDELIVERED, TIMED_OUT,
};
use serde_json::{json, Value};
use support::{
    bench, bench_floor, copy_dir, desk_registry, eventually, everything_in, names, note, noted,
    office, office_floor, AnswerOnDrop, Desk, Gate, OpenOnDrop, PATIENCE,
};

struct Bench {
    dir: tempfile::TempDir,
    kernel: Kernel,
    desk: Desk,
    _guard: AnswerOnDrop,
}

fn start(builder: (u32, u32), reviewer: (u32, u32)) -> Bench {
    let dir = tempfile::tempdir().unwrap();
    let (kernel, desk, guard) = start_at(dir.path(), builder, reviewer);
    Bench {
        dir,
        kernel,
        desk,
        _guard: guard,
    }
}

fn start_at(
    root: &Path,
    builder: (u32, u32),
    reviewer: (u32, u32),
) -> (Kernel, Desk, AnswerOnDrop) {
    let desk = Desk::default();
    let components = bench();
    let kernel = Kernel::create(
        &KernelConfig::new(root),
        components.clone(),
        desk_registry(&desk),
        bench_floor(&components, builder, reviewer),
    )
    .unwrap();
    let guard = AnswerOnDrop(desk.clone());
    (kernel, desk, guard)
}

fn brief(kernel: &Kernel, name: &str) -> RunId {
    kernel
        .send("builder", "brief", json!({ "name": name }))
        .unwrap()
}

fn strings(values: Vec<Value>) -> Vec<String> {
    values
        .iter()
        .map(|value| value.as_str().unwrap_or_default().to_owned())
        .collect()
}

fn records_of(root: &Path) -> Vec<RuntimeRecordV1> {
    StoreReader::open(root).unwrap().read_log().unwrap().records
}

fn with_model<T>(kernel: &Kernel, read: impl FnOnce(&Model) -> T) -> T {
    let mut read = Some(read);
    let mut out = None;
    kernel.wait_until(Duration::ZERO, |model| {
        if let Some(read) = read.take() {
            out = Some(read(model));
        }
        true
    });
    out.unwrap()
}

fn waiting_to_leave(kernel: &Kernel) -> Vec<String> {
    with_model(kernel, |model| {
        names(model.waiting_sends().map(|sent| sent.message.clone()))
    })
}

fn queue_of(kernel: &Kernel, node: &str) -> Vec<String> {
    with_model(kernel, |model| names(model.queue(node).cloned()))
}

/// How many times each message was the input of an activation.
fn times_handled(records: &[RuntimeRecordV1]) -> BTreeMap<String, usize> {
    let mut handled = BTreeMap::new();
    for record in records {
        if let RuntimeRecordV1::ActivationCommitted(commit) = record {
            *handled
                .entry(commit.input_message_id.to_string())
                .or_insert(0) += 1;
        }
    }
    handled
}

// ---------------------------------------------------------------------
// 1. A reviewer with two seats given five drafts never has more than two
//    in hand, and the waits are recorded.
// ---------------------------------------------------------------------
#[test]
fn test_1_a_reviewer_with_two_seats_never_has_more_than_two_in_hand() {
    let bench = start((1, 100), (2, 100));
    let (kernel, desk) = (&bench.kernel, &bench.desk);
    let runs: Vec<RunId> = ["d1", "d2", "d3", "d4", "d5"]
        .iter()
        .map(|name| {
            kernel
                .send("reviewer", "draft", json!({ "name": name }))
                .unwrap()
        })
        .collect();
    assert!(desk.wait_asked("d1") && desk.wait_asked("d2"));
    std::thread::sleep(Duration::from_millis(30));
    for name in ["d1", "d2", "d3", "d4", "d5"] {
        assert!(desk.wait_asked(name));
        desk.answer(name);
    }
    assert!(kernel.wait_idle(PATIENCE));
    assert_eq!(noted(kernel, "reviewer", "reviewed").len(), 5);

    // Fold the log one record at a time: after no record does the
    // reviewer have more than two in hand, and it does reach two.
    let components = support::bench();
    let mut model = Model::genesis(bench_floor(&components, (1, 100), (2, 100)));
    let mut most = 0;
    for record in kernel.log().unwrap() {
        model.apply(&record).unwrap();
        most = most.max(model.seats("reviewer").len());
        assert!(model.seats("reviewer").len() <= 2);
    }
    assert_eq!(most, 2);

    // The waits are in the log: when each draft arrived, got a seat and
    // gave it up. The first two were seated as they arrived. The third
    // waited for one of them to finish.
    let passage = |run: &RunId| {
        model
            .passages()
            .values()
            .find(|passage| passage.run_id == *run)
            .unwrap()
            .clone()
    };
    for run in &runs[..2] {
        assert_eq!(passage(run).seated_at_ms, passage(run).arrived_at_ms);
    }
    let third = passage(&runs[2]);
    assert!(third.seated_at_ms.unwrap() >= third.arrived_at_ms.unwrap() + 30);
    for run in &runs {
        let passage = passage(run);
        assert!(passage.freed_at_ms.unwrap() >= passage.seated_at_ms.unwrap());
    }
    let view = flow_view(bench.dir.path()).unwrap();
    assert!(view.nodes["reviewer"].longest_wait_ms.unwrap() >= 30);
}

// ---------------------------------------------------------------------
// 2. A node with a full queue still receives the results of its own
//    effects.
// ---------------------------------------------------------------------
#[test]
fn test_2_a_node_with_a_full_queue_still_receives_its_own_results() {
    // One seat, room for one to wait.
    let bench = start((1, 100), (1, 1));
    let (kernel, desk) = (&bench.kernel, &bench.desk);
    let draft = |name: &str| kernel.send("reviewer", "draft", json!({ "name": name }));
    draft("d1").unwrap();
    draft("d2").unwrap();
    assert!(desk.wait_asked("d1"));
    assert!(with_model(kernel, |model| model.is_full("reviewer")));
    assert!(matches!(draft("d3"), Err(SendError::Full(_))));

    // The result of d1's call is delivered and handled all the same.
    desk.answer("d1");
    assert!(eventually(|| strings(noted(
        kernel, "reviewer", "reviewed"
    )) == ["d1"]));
    assert!(desk.wait_asked("d2"));
    desk.answer("d2");
    assert!(kernel.wait_idle(PATIENCE));
    assert_eq!(strings(noted(kernel, "reviewer", "reviewed")), ["d1", "d2"]);
}

// ---------------------------------------------------------------------
// 3. A full reviewer makes the builder's sends wait, the builder fills,
//    and the host's send is refused as full. When a seat frees, work
//    resumes in order with nothing lost or repeated.
// ---------------------------------------------------------------------
#[test]
fn test_3_back_pressure_reaches_the_host_and_work_resumes_in_order() {
    // Each node has one seat and room for one to wait.
    let bench = start((1, 1), (1, 1));
    let (kernel, desk) = (&bench.kernel, &bench.desk);
    // Each brief is sent once the one before has got as far as it
    // will. The builder has room for two, and four sent at once would
    // have the host refused before the test means it to be.
    brief(kernel, "d1");
    assert!(desk.wait_asked("d1"));
    brief(kernel, "d2");
    assert!(eventually(|| queue_of(kernel, "reviewer") == ["d2"]));
    // The reviewer is full: d1 in hand, d2 queued. So the builder's
    // send of d3 waits, the builder keeps its seat for it, and d4 fills
    // the builder's queue.
    brief(kernel, "d3");
    assert!(eventually(|| waiting_to_leave(kernel) == ["d3"]));
    brief(kernel, "d4");
    assert_eq!(queue_of(kernel, "reviewer"), ["d2"]);
    assert_eq!(queue_of(kernel, "builder"), ["d4"]);
    assert!(with_model(kernel, |model| model.is_full("builder")));

    // The host is refused, and nothing is written.
    let records = kernel.log().unwrap().len();
    match kernel.send("builder", "brief", json!({ "name": "d5" })) {
        Err(SendError::Full(node)) => assert_eq!(node, "builder"),
        other => panic!("expected the send to be refused as full, got {other:?}"),
    }
    assert_eq!(kernel.log().unwrap().len(), records);

    // A seat frees at the reviewer, and everything moves up one.
    desk.answer("d1");
    assert!(desk.wait_asked("d2"));
    assert!(eventually(|| waiting_to_leave(kernel) == ["d4"]));
    assert_eq!(queue_of(kernel, "reviewer"), ["d3"]);
    // The builder has room again, and the host's send is taken.
    brief(kernel, "d5");
    for name in ["d2", "d3", "d4", "d5"] {
        assert!(desk.wait_asked(name));
        desk.answer(name);
    }
    assert!(kernel.wait_idle(PATIENCE));

    // In order, nothing lost, nothing repeated.
    assert_eq!(desk.asked(), ["d1", "d2", "d3", "d4", "d5"]);
    assert_eq!(
        strings(noted(kernel, "reviewer", "reviewed")),
        ["d1", "d2", "d3", "d4", "d5"]
    );
    assert_eq!(kernel.dead_letters().len(), 0);
    assert_eq!(noted(kernel, "builder", "undelivered"), Vec::<Value>::new());
    let handled = times_handled(&kernel.log().unwrap());
    assert_eq!(handled.len(), 15, "five briefs, five drafts, five results");
    assert!(handled.values().all(|times| *times == 1));
}

// ---------------------------------------------------------------------
// 4. Builder and reviewer, both full and each waiting on the other: the
//    deadline passes, the send is given up and recorded, the sender is
//    told, work moves.
// ---------------------------------------------------------------------
#[test]
fn test_4_two_full_nodes_waiting_on_each_other_are_parted_by_the_deadline() {
    // Each sends the other a draft for every brief it is given, and each
    // has one seat and no room to wait.
    let gate = Gate::default();
    let at_gate = gate.clone();
    let components = Components::new().with(
        "Passer",
        Contract::new()
            .accepts_external(["brief"])
            .accepts(["draft", SEND_UNDELIVERED])
            .emits(["draft"]),
        move |ctx: &mut ActivationCtx<'_>, message: &Incoming| -> Result<(), HandlerError> {
            match message.message_type.as_str() {
                "brief" => {
                    // Both are inside their handlers before either sends.
                    at_gate.pass();
                    let wait = Duration::from_millis(message.payload["wait_ms"].as_u64().unwrap());
                    ctx.emit_with("draft", message.payload.clone(), IfFull::WaitFor(wait))?;
                }
                "draft" => note(ctx, "received", message.payload["name"].clone()),
                _ => note(ctx, "undelivered", message.payload.clone()),
            }
            Ok(())
        },
    );
    let passer = |id: &str| components.node(id, "Passer").unwrap().with_queue_limit(0);
    let structure = Structure::new()
        .with_node(passer("builder"))
        .with_node(passer("reviewer"))
        .with_edge(EdgeSpec::new("builder", "reviewer", "review").carrying(["draft"]))
        .with_edge(EdgeSpec::new("reviewer", "builder", "rework").carrying(["draft"]));
    let dir = tempfile::tempdir().unwrap();
    let kernel = Kernel::create(
        &KernelConfig::new(dir.path()),
        components,
        EffectAdapterRegistry::default(),
        structure,
    )
    .unwrap();
    let _open = OpenOnDrop(vec![gate.clone()]);

    // The builder's draft may wait 150 ms, the reviewer's a minute.
    let from_builder = kernel
        .send(
            "builder",
            "brief",
            json!({ "name": "to-reviewer", "wait_ms": 150 }),
        )
        .unwrap();
    let from_reviewer = kernel
        .send(
            "reviewer",
            "brief",
            json!({ "name": "to-builder", "wait_ms": 60_000 }),
        )
        .unwrap();
    assert!(gate.wait_entered(2));
    gate.open();
    // Both full, each with a send waiting on the other.
    assert!(eventually(|| waiting_to_leave(&kernel).len() == 2));
    assert!(with_model(&kernel, |model| {
        model.is_full("builder") && model.is_full("reviewer")
    }));

    // The builder's deadline passes. Its send is given up and recorded,
    // and it is told.
    assert!(eventually(|| noted(&kernel, "builder", "undelivered")
        .len()
        == 1));
    let told = noted(&kernel, "builder", "undelivered").remove(0);
    assert_eq!(told["why"], "deadline");
    assert_eq!(told["payload"]["name"], "to-reviewer");
    let given_up: Vec<_> = kernel
        .log()
        .unwrap()
        .into_iter()
        .filter_map(|record| match record {
            RuntimeRecordV1::SendGivenUp {
                run_id,
                from,
                to,
                waited_ms,
                told,
                ..
            } => Some((run_id, from, to, waited_ms, told.is_some())),
            _ => None,
        })
        .collect();
    assert_eq!(given_up.len(), 1);
    assert_eq!(given_up[0].0, from_builder);
    assert_eq!(
        (given_up[0].1.as_str(), given_up[0].2.as_str()),
        ("builder", "reviewer")
    );
    assert!(given_up[0].3 >= 150);
    assert!(given_up[0].4);

    // Work moves: the builder's seat is free, so the reviewer's draft
    // gets in and is handled, and the reviewer's seat is freed in turn.
    assert!(kernel.wait_idle(PATIENCE));
    assert_eq!(
        strings(noted(&kernel, "builder", "received")),
        ["to-builder"]
    );
    assert_eq!(
        noted(&kernel, "reviewer", "undelivered"),
        Vec::<Value>::new()
    );
    assert_eq!(waiting_to_leave(&kernel), Vec::<String>::new());
    for node in ["builder", "reviewer"] {
        assert!(with_model(&kernel, |model| model.seats(node).is_empty()));
    }
    assert_eq!(kernel.run_status(&from_builder), Some(RunStatus::Succeeded));
    assert_eq!(
        kernel.run_status(&from_reviewer),
        Some(RunStatus::Succeeded)
    );
}

// ---------------------------------------------------------------------
// 5. Raising seats through the door makes a new version charged to the
//    funder; a funder that cannot pay is refused.
// ---------------------------------------------------------------------
#[test]
fn test_5_raising_seats_is_a_new_version_charged_to_the_funder() {
    let desk = Desk::default();
    let components = office();
    let dir = tempfile::tempdir().unwrap();
    // The lead has a budget of 3 and has paid 1 for its reviewer.
    let kernel = Kernel::create(
        &KernelConfig::new(dir.path()),
        components.clone(),
        desk_registry(&desk),
        office_floor(&components, (3, 1, 100), (1, 1)),
    )
    .unwrap();
    assert_eq!(kernel.balance("lead"), Some(2));
    let submit = |seats| {
        kernel.door().submit(Submission::new(
            Changeset::new().set_capacity("reviewer", seats),
            "acceptance",
            "more seats",
        ))
    };

    let receipt = submit(3).unwrap();
    assert_eq!(receipt.version, 2);
    assert_eq!(kernel.structure().nodes["reviewer"].capacity, 3);
    assert_eq!(
        kernel.balance("lead"),
        Some(0),
        "two seats cost the lead two units"
    );
    let change = kernel
        .log()
        .unwrap()
        .into_iter()
        .find_map(|record| match record {
            RuntimeRecordV1::StructureChanged(change) => Some(*change),
            _ => None,
        })
        .unwrap();
    assert_eq!(change.charges.len(), 1);
    assert_eq!(change.charges[0].account, Party::Node("lead".into()));
    assert_eq!(change.charges[0].delta, -2);
    assert_eq!(change.charges[0].kind, BudgetEntryKind::CapacityChanged);

    // One more seat is one more unit than the lead has.
    let records = kernel.log().unwrap().len();
    let Err(ChangeError::Rejected(errors)) = submit(4) else {
        panic!("expected the raise to be rejected");
    };
    assert_eq!(
        errors,
        vec![PlanError::Invalid(ValidationError::CannotPay {
            node: "lead".into(),
            short_by: 1
        })]
    );
    assert_eq!(kernel.version(), 2);
    assert_eq!(kernel.log().unwrap().len(), records);
    assert_eq!(kernel.structure().nodes["reviewer"].capacity, 3);
}

// ---------------------------------------------------------------------
// 6. An effect that never returns is settled as timed out, its seat is
//    freed, and its run ends.
// ---------------------------------------------------------------------
#[test]
fn test_6_an_effect_that_never_returns_is_timed_out_and_its_run_ends() {
    let bench = start((1, 100), (1, 100));
    let (kernel, desk) = (&bench.kernel, &bench.desk);
    // The desk never answers. The review may take 80 ms.
    let run = kernel
        .send(
            "reviewer",
            "draft",
            json!({ "name": "d1", "deadline_ms": 80 }),
        )
        .unwrap();
    assert!(desk.wait_asked("d1"));
    assert!(with_model(kernel, |model| model.seats("reviewer").len() == 1));

    assert!(kernel.wait_until(PATIENCE, |model| {
        model.run_status(&run) == Some(RunStatus::Succeeded)
    }));
    let completed: Vec<EffectOutcome> = kernel
        .log()
        .unwrap()
        .into_iter()
        .filter_map(|record| match record {
            RuntimeRecordV1::EffectCompleted { outcome, .. } => Some(outcome),
            _ => None,
        })
        .collect();
    assert_eq!(completed.len(), 1);
    assert!(matches!(&completed[0], EffectOutcome::Failed { code, .. } if code == TIMED_OUT));
    assert_eq!(noted(kernel, "reviewer", "failed")[0]["kind"], TIMED_OUT);
    assert!(with_model(kernel, |model| model
        .seats("reviewer")
        .is_empty()));
    assert_eq!(
        desk.asked(),
        ["d1"],
        "the call is still out; nobody answered it"
    );
}

// ---------------------------------------------------------------------
// 7. A kill with mail queued, seats held and sends waiting recovers
//    exactly, and nothing is delivered twice.
// ---------------------------------------------------------------------
#[test]
fn test_7_a_kill_with_mail_queued_seats_held_and_sends_waiting_recovers_exactly() {
    let bench = start((1, 100), (1, 1));
    let (kernel, desk) = (&bench.kernel, &bench.desk);
    let runs: Vec<RunId> = ["d1", "d2", "d3", "d4"]
        .iter()
        .map(|name| brief(kernel, name))
        .collect();
    assert!(desk.wait_asked("d1"));
    assert!(eventually(|| waiting_to_leave(kernel) == ["d3"]));
    assert!(eventually(
        || !kernel.is_running("builder") && !kernel.is_running("reviewer")
    ));
    // Where everything is, by message id.
    let picture = |model: &Model| {
        let mut places: Vec<(String, String, String)> = model
            .undelivered_mail()
            .map(|message| {
                let (node, place) = model.place_of(&message.id).unwrap();
                (
                    message.id.to_string(),
                    node.to_owned(),
                    format!("{place:?}"),
                )
            })
            .collect();
        places.sort();
        let seats: Vec<(String, String, u32)> = ["builder", "reviewer"]
            .iter()
            .flat_map(|node| {
                model
                    .seats(node)
                    .iter()
                    .map(|seat| ((*node).to_owned(), seat.item.to_string(), seat.outstanding))
            })
            .collect();
        (places, seats)
    };
    let before = with_model(kernel, picture);
    assert_eq!(
        before.0.len(),
        3,
        "a draft queued, a draft waiting to leave, a brief queued"
    );
    assert_eq!(before.1.len(), 2, "a seat taken at each node");

    // The kill: the store as it is on disk now.
    let killed = tempfile::tempdir().unwrap();
    copy_dir(bench.dir.path(), killed.path());
    assert_eq!(picture(&read_model(killed.path()).unwrap()), before);

    let second_desk = Desk::default();
    let recovered = Kernel::recover(
        &KernelConfig::new(killed.path()),
        support::bench(),
        desk_registry(&second_desk),
    )
    .unwrap();
    let _second_guard = AnswerOnDrop(second_desk.clone());
    assert!(second_desk.wait_asked("d1"));
    assert_eq!(with_model(&recovered, picture), before);
    for name in ["d1", "d2", "d3", "d4"] {
        assert!(second_desk.wait_asked(name));
        second_desk.answer(name);
    }
    assert!(recovered.wait_idle(PATIENCE));
    assert_eq!(
        strings(noted(&recovered, "reviewer", "reviewed")),
        ["d1", "d2", "d3", "d4"]
    );
    for run in &runs {
        assert_eq!(recovered.run_status(run), Some(RunStatus::Succeeded));
    }
    let handled = times_handled(&recovered.log().unwrap());
    assert_eq!(handled.len(), 12);
    assert!(
        handled.values().all(|times| *times == 1),
        "nothing was delivered twice"
    );
    assert_eq!(recovered.dead_letters().len(), 0);
}

// ---------------------------------------------------------------------
// 8. The views match a staged situation and leave the store byte for
//    byte unchanged.
// ---------------------------------------------------------------------
#[test]
fn test_8_the_views_match_a_staged_situation_and_change_nothing() {
    let bench = start((1, 5), (2, 1));
    let (kernel, desk) = (&bench.kernel, &bench.desk);
    let runs: Vec<RunId> = ["d1", "d2", "d3", "d4", "d5"]
        .iter()
        .map(|name| brief(kernel, name))
        .collect();
    assert!(desk.wait_asked("d1") && desk.wait_asked("d2"));
    assert!(eventually(|| waiting_to_leave(kernel) == ["d4"]));
    assert!(eventually(
        || !kernel.is_running("builder") && !kernel.is_running("reviewer")
    ));

    let before = everything_in(bench.dir.path());
    let view = flow_view(bench.dir.path()).unwrap();
    assert_eq!(everything_in(bench.dir.path()), before);

    let reviewer = &view.nodes["reviewer"];
    assert_eq!((reviewer.seats_in_use, reviewer.capacity), (2, 2));
    assert_eq!((reviewer.queue_depth, reviewer.queue_limit), (1, 1));
    let builder = &view.nodes["builder"];
    assert_eq!((builder.seats_in_use, builder.capacity), (1, 1));
    assert_eq!((builder.queue_depth, builder.queue_limit), (1, 5));
    assert_eq!(builder.sends_waiting, 1);
    let standing = |run: &RunId| -> Vec<(String, Standing)> {
        view.runs[run]
            .iter()
            .map(|message| (message.at.clone(), message.standing))
            .collect()
    };
    assert_eq!(
        standing(&runs[0]),
        [("reviewer".to_owned(), Standing::InHand)]
    );
    assert_eq!(
        standing(&runs[2]),
        [("reviewer".to_owned(), Standing::Queued)]
    );
    assert_eq!(
        standing(&runs[3]),
        [
            ("builder".to_owned(), Standing::InHand),
            ("builder".to_owned(), Standing::WaitingToBeSent)
        ]
    );
    assert_eq!(
        standing(&runs[4]),
        [("builder".to_owned(), Standing::Queued)]
    );
    assert!(view
        .runs
        .values()
        .flatten()
        .all(|message| message.since_ms > 0));
}

// ---------------------------------------------------------------------
// 9. A recorded run with queues and waiting sends replays to identical
//    records.
// ---------------------------------------------------------------------
#[test]
fn test_9_a_recorded_run_with_queues_and_waiting_sends_replays_to_identical_records() {
    let dir = tempfile::tempdir().unwrap();
    let (parent_root, branch_root) = (dir.path().join("parent"), dir.path().join("branch"));
    let (parent, desk, _guard) = start_at(&parent_root, (1, 100), (1, 1));
    let mut runs: Vec<RunId> = ["d1", "d2", "d3", "d4"]
        .iter()
        .map(|name| brief(&parent, name))
        .collect();
    // A fifth draft that may wait only 60 ms, and is given up.
    runs.push(
        parent
            .send("builder", "brief", json!({ "name": "d5", "wait_ms": 60 }))
            .unwrap(),
    );
    assert!(desk.wait_asked("d1"));
    assert!(eventually(|| waiting_to_leave(&parent) == ["d3"]));
    desk.answer("d1");
    assert!(eventually(|| waiting_to_leave(&parent) == ["d4"]));
    desk.answer("d2");
    assert!(eventually(|| noted(&parent, "builder", "undelivered")
        .len()
        == 1));
    desk.answer("d3");
    desk.answer("d4");
    assert!(parent.wait_idle(PATIENCE));
    parent.shutdown();

    let plan_for = BranchPlan::new("no change", runs).with_wait(Duration::from_secs(4));
    Branch::create(&parent_root, &branch_root, &plan_for).unwrap();
    let branch_desk = Desk::default();
    branch_desk.answer_everyone();
    let branch = Branch::open(
        &KernelConfig::new(&branch_root),
        &parent_root,
        bench(),
        desk_registry(&branch_desk),
        EffectAdapterRegistry::default(),
    )
    .unwrap();
    branch.replay().unwrap();
    assert!(branch.wait_idle(PATIENCE));
    let followed = branch.followed().unwrap();
    assert!(followed.reproduced(), "{followed}");
    branch.shutdown();

    let parent_records = records_of(&parent_root);
    let branch_records = records_of(&branch_root);
    let origin = read_model(&branch_root).unwrap().origin().unwrap().clone();
    let position = usize::try_from(origin.position).unwrap();
    let recorded: Vec<_> = parent_records[position..].iter().map(normalised).collect();
    let replayed: Vec<_> = branch_records[position + 1..]
        .iter()
        .map(normalised)
        .collect();
    assert_eq!(replayed, recorded);
    // The recording did have a send that waited and one given up.
    assert!(recorded
        .iter()
        .any(|record| matches!(record, RuntimeRecordV1::SendGivenUp { .. })));
    assert_eq!(branch_desk.asked(), Vec::<String>::new());
}

// ---------------------------------------------------------------------
// 10. A lead told its reviewer is full asks for a second reviewer, pays
//     for it, and the backlog falls.
// ---------------------------------------------------------------------
#[test]
fn test_10_a_lead_told_its_reviewer_is_full_pays_for_a_second_and_the_backlog_falls() {
    let desk = Desk::default();
    let components = office();
    let dir = tempfile::tempdir().unwrap();
    // The lead has a budget of 5 and has paid 1 for its reviewer, which
    // has one seat and room for one to wait.
    let kernel = Kernel::create(
        &KernelConfig::new(dir.path()),
        components.clone(),
        desk_registry(&desk),
        office_floor(&components, (5, 1, 100), (1, 1)),
    )
    .unwrap();
    let _guard = AnswerOnDrop(desk.clone());
    assert_eq!(kernel.balance("lead"), Some(4));
    // The lead asks to be told when the reviewer has been full for
    // 100 ms, and means to grow when it is.
    let asked = kernel
        .send(
            "lead",
            "watch",
            json!({ "queue": "reviewer", "after_ms": 100, "grow": true }),
        )
        .unwrap();
    assert!(kernel.wait_until(PATIENCE, |model| {
        model.run_status(&asked) == Some(RunStatus::Succeeded)
    }));

    // Five briefs. The reviewer takes one and queues one. The router
    // cannot place the third, and the last two wait behind it.
    for name in ["r1", "r2", "r3", "r4", "r5"] {
        kernel
            .send("router", "brief", json!({ "name": name }))
            .unwrap();
    }
    assert!(desk.wait_asked("r1"));
    let backlog = || {
        flow_view(dir.path())
            .unwrap()
            .runs
            .values()
            .flatten()
            .count()
    };
    assert!(eventually(|| waiting_to_leave(&kernel) == ["r3"]));
    // r1 in hand and r2 queued at the reviewer; r3's undelivered word in
    // hand at the router with its draft waiting to leave; r4 and r5
    // queued at the router.
    let before = backlog();
    assert!(before >= 5, "backlog {before}");

    // The lead is told, asks for a second reviewer and pays for it.
    assert!(eventually(|| kernel
        .structure()
        .nodes
        .contains_key("reviewer-2")));
    assert_eq!(noted(&kernel, "lead", "notices").len(), 1);
    assert_eq!(noted(&kernel, "lead", "notices")[0]["queue"], "reviewer");
    assert!(eventually(
        || strings(noted(&kernel, "lead", "outcomes")) == ["grown"]
    ));
    assert_eq!(
        kernel.structure().nodes["reviewer-2"].funder.as_deref(),
        Some("lead")
    );
    assert_eq!(
        kernel.balance("lead"),
        Some(3),
        "the second reviewer cost the lead a unit"
    );
    let change = kernel
        .log()
        .unwrap()
        .into_iter()
        .find_map(|record| match record {
            RuntimeRecordV1::StructureChanged(change) => Some(*change),
            _ => None,
        })
        .unwrap();
    assert_eq!(change.requested_by, Party::Node("lead".into()));
    assert_eq!(change.charges[0].account, Party::Node("lead".into()));
    assert_eq!(change.charges[0].kind, BudgetEntryKind::NodeCreated);

    // The backlog falls: the drafts the first reviewer had no room for
    // go to the second, and are reviewed there while the first is still
    // on its first draft.
    for name in ["r3", "r4", "r5"] {
        assert!(desk.wait_asked(name));
        desk.answer(name);
    }
    assert!(eventually(|| {
        strings(noted(&kernel, "reviewer-2", "reviewed")) == ["r3", "r4", "r5"]
    }));
    assert_eq!(
        strings(noted(&kernel, "router", "overflowed")),
        ["r3", "r4", "r5"]
    );
    assert!(eventually(|| backlog() == 2));
    let after = backlog();
    assert!(after < before, "backlog fell from {before} to {after}");
    // What is left is the first reviewer's own: one in hand, one queued.
    let view = flow_view(dir.path()).unwrap();
    assert_eq!(view.nodes["reviewer"].seats_in_use, 1);
    assert_eq!(view.nodes["reviewer"].queue_depth, 1);
    assert_eq!(view.nodes["router"].queue_depth, 0);
    assert_eq!(view.nodes["router"].sends_waiting, 0);
    desk.answer_everyone();
    assert!(kernel.wait_idle(PATIENCE));
    assert_eq!(
        strings(noted(&kernel, "reviewer", "reviewed")),
        ["r1", "r2"]
    );
}
