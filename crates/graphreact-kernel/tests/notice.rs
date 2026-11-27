//! The funder notice: a node is told when a queue it funds has stayed
//! full for the time it set.

mod support;

use std::path::Path;
use std::time::Duration;

use graphreact_kernel::{
    ActivationCtx, Branch, BranchPlan, Changeset, Components, Contract, EdgeSpec, EffectRequest,
    HandlerError, Incoming, Kernel, KernelConfig, Structure, Submission, FLOW,
};
use graphreact_persistence::{
    DeadLetterCause, EffectAdapterRegistry, MessageId, RunId, RunStatus, RuntimeRecordV1,
};
use serde_json::{json, Value};
use support::{
    copy_dir, desk_registry, eventually, noted, office, office_floor, AnswerOnDrop, Desk, PATIENCE,
};

/// An office whose reviewer has one seat and room for one to wait, and
/// whose lead has the seats and queue limit given.
fn start_at(root: &Path, lead: (u32, u32)) -> (Kernel, Desk, AnswerOnDrop) {
    let desk = Desk::default();
    let components = office();
    let kernel = Kernel::create(
        &KernelConfig::new(root),
        components.clone(),
        desk_registry(&desk),
        office_floor(&components, (5, lead.0, lead.1), (1, 1)),
    )
    .unwrap();
    let guard = AnswerOnDrop(desk.clone());
    (kernel, desk, guard)
}

fn start(lead: (u32, u32)) -> (tempfile::TempDir, Kernel, Desk, AnswerOnDrop) {
    let dir = tempfile::tempdir().unwrap();
    let (kernel, desk, guard) = start_at(dir.path(), lead);
    (dir, kernel, desk, guard)
}

fn watch(kernel: &Kernel, after_ms: u64) -> RunId {
    let run = kernel
        .send(
            "lead",
            "watch",
            json!({ "queue": "reviewer", "after_ms": after_ms }),
        )
        .unwrap();
    assert!(kernel.wait_until(PATIENCE, |model| {
        model.run_status(&run) == Some(RunStatus::Succeeded)
    }));
    run
}

fn draft(kernel: &Kernel, name: &str) -> RunId {
    kernel
        .send("reviewer", "draft", json!({ "name": name }))
        .unwrap()
}

fn notices(kernel: &Kernel) -> Vec<Value> {
    noted(kernel, "lead", "notices")
}

fn noticed_records(kernel: &Kernel) -> Vec<(graphreact_persistence::DurableMessage, String, u64)> {
    kernel
        .log()
        .unwrap()
        .into_iter()
        .filter_map(|record| match record {
            RuntimeRecordV1::QueueFullNoticed {
                message,
                queue,
                full_for_ms,
                ..
            } => Some((message, queue, full_for_ms)),
            _ => None,
        })
        .collect()
}

#[test]
fn a_node_is_told_when_a_queue_it_funds_has_stayed_full_for_the_time_it_set() {
    let (_dir, kernel, desk, _guard) = start((1, 100));
    let asking = watch(&kernel, 80);
    // The ask stands though the activation that made it is long done
    // and its seat free.
    let mut seats = usize::MAX;
    kernel.wait_until(Duration::ZERO, |model| {
        seats = model.seats("lead").len();
        true
    });
    assert_eq!(seats, 0);

    // One draft in hand and one waiting: the reviewer is full.
    let first = draft(&kernel, "d1");
    let second = draft(&kernel, "d2");
    assert!(desk.wait_asked("d1"));
    assert!(eventually(|| notices(&kernel).len() == 1));
    let told = notices(&kernel).remove(0);
    assert_eq!(told["queue"], "reviewer");
    assert!(told["full_for_ms"].as_u64().unwrap() >= 80);

    // The notice is one record, which starts a run of its own.
    let records = noticed_records(&kernel);
    assert_eq!(records.len(), 1);
    let (message, queue, full_for_ms) = &records[0];
    assert_eq!((message.from.as_str(), message.to.as_str()), (FLOW, "lead"));
    assert_eq!(message.message_type, "queue.full");
    assert_eq!(queue, "reviewer");
    assert!(*full_for_ms >= 80);
    assert!(![&asking, &first, &second].contains(&&message.run_id));
    assert!(kernel.wait_until(PATIENCE, |model| {
        model.run_status(&message.run_id) == Some(RunStatus::Succeeded)
    }));
    assert_eq!(kernel.run_steps(&message.run_id).unwrap().cap, 10_000);

    // One notice for one spell of fullness, however long it lasts.
    std::thread::sleep(Duration::from_millis(250));
    assert_eq!(notices(&kernel).len(), 1);

    // The queue gets room, and fills again: a new spell, a new notice.
    desk.answer("d1");
    assert!(desk.wait_asked("d2"));
    draft(&kernel, "d3");
    assert!(eventually(|| notices(&kernel).len() == 2));
    desk.answer_everyone();
    assert!(kernel.wait_idle(PATIENCE));
}

#[test]
fn a_queue_that_does_not_stay_full_long_enough_raises_nothing() {
    let (_dir, kernel, desk, _guard) = start((1, 100));
    watch(&kernel, 400);
    draft(&kernel, "d1");
    draft(&kernel, "d2");
    assert!(desk.wait_asked("d1"));
    std::thread::sleep(Duration::from_millis(100));
    // Room again after a tenth of a second.
    desk.answer("d1");
    assert!(desk.wait_asked("d2"));
    std::thread::sleep(Duration::from_millis(500));
    assert_eq!(notices(&kernel), Vec::<Value>::new());
    assert_eq!(noticed_records(&kernel).len(), 0);
}

#[test]
fn a_node_is_told_only_of_queues_it_funds_and_only_by_a_type_it_takes() {
    let (_dir, kernel, _desk, _guard) = start((1, 100));
    // The lead does not fund the builder.
    let run = kernel
        .send(
            "lead",
            "watch",
            json!({ "queue": "builder", "after_ms": 10 }),
        )
        .unwrap();
    assert!(kernel.wait_until(PATIENCE, |model| {
        model.run_status(&run) == Some(RunStatus::Succeeded)
    }));
    // And it does not accept this type.
    let run = kernel
        .send(
            "lead",
            "watch",
            json!({ "queue": "reviewer", "after_ms": 10, "as": "alarm" }),
        )
        .unwrap();
    assert!(kernel.wait_until(PATIENCE, |model| {
        model.run_status(&run) == Some(RunStatus::Succeeded)
    }));
    let refused: Vec<String> = noted(&kernel, "lead", "refused")
        .iter()
        .map(|reason| reason.as_str().unwrap().to_owned())
        .collect();
    assert_eq!(refused.len(), 2);
    assert!(refused[0].contains("does not fund `builder`"));
    assert!(refused[1].contains("does not accept `alarm`"));
    let mut watches = usize::MAX;
    kernel.wait_until(Duration::ZERO, |model| {
        watches = model.watches().len();
        true
    });
    assert_eq!(watches, 0);
}

#[test]
fn the_ask_lasts_until_it_is_withdrawn_or_the_node_stops_funding_the_queue() {
    // Withdrawn.
    let (_dir, kernel, desk, _guard) = start((1, 100));
    watch(&kernel, 60);
    let stop = kernel.send("lead", "stop", Value::Null).unwrap();
    assert!(kernel.wait_until(PATIENCE, |model| {
        model.run_status(&stop) == Some(RunStatus::Succeeded)
    }));
    draft(&kernel, "d1");
    draft(&kernel, "d2");
    assert!(desk.wait_asked("d1"));
    std::thread::sleep(Duration::from_millis(250));
    assert_eq!(notices(&kernel), Vec::<Value>::new());

    // No longer the funder: the host takes the reviewer over.
    let (_dir, kernel, desk, _guard) = start((1, 100));
    watch(&kernel, 60);
    kernel
        .door()
        .submit(Submission::new(
            Changeset::new().change_funder("reviewer", None),
            "test",
            "the host funds the reviewer now",
        ))
        .unwrap();
    draft(&kernel, "d1");
    draft(&kernel, "d2");
    assert!(desk.wait_asked("d1"));
    std::thread::sleep(Duration::from_millis(250));
    assert_eq!(notices(&kernel), Vec::<Value>::new());
    let mut watches = usize::MAX;
    kernel.wait_until(Duration::ZERO, |model| {
        watches = model.watches().len();
        true
    });
    assert_eq!(watches, 0);
}

#[test]
fn a_notice_waits_for_room_at_the_node_it_is_for() {
    // The lead has one seat and no room to wait.
    let (_dir, kernel, desk, _guard) = start((1, 0));
    watch(&kernel, 60);
    // The lead's one seat is taken until the desk answers.
    kernel
        .send("lead", "busy", json!({ "name": "lead-busy" }))
        .unwrap();
    assert!(desk.wait_asked("lead-busy"));
    draft(&kernel, "d1");
    draft(&kernel, "d2");
    assert!(desk.wait_asked("d1"));
    // Well past the time it set, and nothing: the lead is full.
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(noticed_records(&kernel).len(), 0);

    // The lead gets room. The reviewer is still full, so it is told.
    desk.answer("lead-busy");
    assert!(eventually(|| notices(&kernel).len() == 1));
    assert!(noticed_records(&kernel)[0].2 >= 300);
}

/// How long the slow reviewer takes over an answer. See the test.
static SLOW_MS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

fn slow_office() -> Components {
    office().with(
        "SlowReviewer",
        Contract::new()
            .accepts(["draft", "reviewed", "review.failed"])
            .accepts_external(["draft"]),
        |ctx: &mut ActivationCtx<'_>, message: &Incoming| -> Result<(), HandlerError> {
            if message.message_type == "draft" {
                ctx.effect(EffectRequest {
                    key: "review".into(),
                    adapter: "desk".into(),
                    operation: "review".into(),
                    input: json!({ "name": message.payload["name"] }),
                    result_type: "reviewed".into(),
                    error_type: "review.failed".into(),
                })?;
            } else {
                let slow = SLOW_MS.load(std::sync::atomic::Ordering::SeqCst);
                std::thread::sleep(Duration::from_millis(slow));
            }
            Ok(())
        },
    )
}

#[test]
fn a_recorded_notice_is_sent_again_and_the_clock_raises_none_while_following() {
    let dir = tempfile::tempdir().unwrap();
    let (parent_root, branch_root) = (dir.path().join("parent"), dir.path().join("branch"));
    let (quiet_root, quiet_branch) = (dir.path().join("quiet"), dir.path().join("quiet-branch"));

    // First: a recording with a notice in it, replayed with no change.
    let (parent, desk, _guard) = start_at(&parent_root, (1, 100));
    let mut runs = vec![watch(&parent, 60)];
    runs.push(draft(&parent, "d1"));
    runs.push(draft(&parent, "d2"));
    assert!(desk.wait_asked("d1"));
    assert!(eventually(|| notices(&parent).len() == 1));
    let notice_run = noticed_records(&parent)[0].0.run_id.clone();
    assert!(parent.wait_until(PATIENCE, |model| {
        model.run_status(&notice_run) == Some(RunStatus::Succeeded)
    }));
    desk.answer_everyone();
    assert!(parent.wait_idle(PATIENCE));
    parent.shutdown();
    // The notice's run is chosen with the rest, in the order they began.
    runs.push(notice_run);
    Branch::create(
        &parent_root,
        &branch_root,
        &BranchPlan::new("no change", runs),
    )
    .unwrap();
    let branch_desk = Desk::default();
    branch_desk.answer_everyone();
    let branch = Branch::open(
        &KernelConfig::new(&branch_root),
        &parent_root,
        office(),
        desk_registry(&branch_desk),
        EffectAdapterRegistry::default(),
    )
    .unwrap();
    branch.replay().unwrap();
    assert!(branch.wait_idle(PATIENCE));
    let followed = branch.followed().unwrap();
    assert!(followed.reproduced(), "{followed}");
    // The lead was told once, by the recorded notice, with its recorded
    // id.
    assert_eq!(notices(&branch).len(), 1);
    assert_eq!(noticed_records(&branch).len(), 1);
    branch.shutdown();

    // Second: a recording with no notice, because the queue was full
    // for less than the 300 ms the lead set.
    let desk = Desk::default();
    let components = slow_office();
    let floor = Structure::new()
        .with_node(components.node("lead", "Lead").unwrap().with_budget(5))
        .with_node(
            components
                .node("reviewer", "SlowReviewer")
                .unwrap()
                .funded_by("lead")
                .with_queue_limit(1),
        )
        .with_node(components.node("builder", "Builder").unwrap())
        .with_edge(EdgeSpec::new("builder", "reviewer", "review").carrying(["draft"]));
    let quiet = Kernel::create(
        &KernelConfig::new(&quiet_root),
        components.clone(),
        desk_registry(&desk),
        floor,
    )
    .unwrap();
    let _quiet_guard = AnswerOnDrop(desk.clone());
    let mut runs = vec![watch(&quiet, 300)];
    runs.push(draft(&quiet, "d1"));
    runs.push(draft(&quiet, "d2"));
    assert!(desk.wait_asked("d1"));
    desk.answer_everyone();
    assert!(quiet.wait_idle(PATIENCE));
    assert_eq!(noticed_records(&quiet).len(), 0);
    quiet.shutdown();

    // On the branch the reviewer takes 700 ms over the first answer, so
    // its queue is full for far longer than 300 ms. By the clock the
    // lead would be told. The recording has no notice, and while it is
    // followed the clock raises none.
    Branch::create(&quiet_root, &quiet_branch, &BranchPlan::new("slow", runs)).unwrap();
    let branch_desk = Desk::default();
    branch_desk.answer_everyone();
    let branch = Branch::open(
        &KernelConfig::new(&quiet_branch),
        &quiet_root,
        components,
        desk_registry(&branch_desk),
        EffectAdapterRegistry::default(),
    )
    .unwrap();
    SLOW_MS.store(700, std::sync::atomic::Ordering::SeqCst);
    branch.replay().unwrap();
    assert!(branch.wait_idle(PATIENCE));
    SLOW_MS.store(0, std::sync::atomic::Ordering::SeqCst);
    assert!(branch.followed().unwrap().reproduced());
    assert_eq!(noticed_records(&branch).len(), 0);
    assert_eq!(notices(&branch), Vec::<Value>::new());
}

#[test]
fn time_with_no_process_running_does_not_count_toward_how_long_a_queue_has_been_full() {
    let dir = tempfile::tempdir().unwrap();
    let (root, crashed_root) = (dir.path().join("first"), dir.path().join("crashed"));
    let (kernel, desk, _guard) = start_at(&root, (1, 100));
    // The lead is to be told when the reviewer's queue has been full
    // for a second.
    watch(&kernel, 1_000);
    draft(&kernel, "d1");
    draft(&kernel, "d2");
    assert!(desk.wait_asked("d1"));
    // The reviewer is full, and that is being timed.
    let mut since_ms = None;
    assert!(eventually(|| {
        kernel.wait_until(Duration::ZERO, |model| {
            since_ms = model.full_since("reviewer").map(|since| since.since_ms);
            true
        });
        since_ms.is_some()
    }));
    let since_ms = since_ms.unwrap();

    // The crash: the store as it is on disk at this moment. Then down
    // for longer than the whole second.
    copy_dir(&root, &crashed_root);
    std::thread::sleep(Duration::from_millis(1_200));
    let second_desk = Desk::default();
    let recovered = Kernel::recover(
        &KernelConfig::new(&crashed_root),
        office(),
        desk_registry(&second_desk),
    )
    .unwrap();
    let _second_guard = AnswerOnDrop(second_desk.clone());

    // The restart is in the log, with how long the store was down. No
    // send was waiting: a watched queue being full is reason enough.
    let resumed: Vec<(u64, u64)> = recovered
        .log()
        .unwrap()
        .into_iter()
        .filter_map(|record| match record {
            RuntimeRecordV1::Resumed {
                stopped_at_ms,
                resumed_at_ms,
            } => Some((stopped_at_ms, resumed_at_ms)),
            _ => None,
        })
        .collect();
    assert_eq!(resumed.len(), 1);
    let down_ms = resumed[0].1 - resumed[0].0;
    assert!(down_ms >= 1_200, "{resumed:?}");

    // The reviewer's call is made again and not answered, so its queue
    // stays full, and in the end the lead is told.
    assert!(second_desk.wait_asked("d1"));
    assert!(eventually(|| notices(&recovered).len() == 1));
    let (message, queue, full_for_ms) = noticed_records(&recovered).remove(0);
    assert_eq!(queue, "reviewer");
    // By the clock, the queue had been full for the second and for all
    // the time down as well before the lead was told. Had time down
    // counted, the lead would have been told the moment the store was
    // opened again.
    let by_the_clock = message.created_at_ms - since_ms;
    assert!(
        by_the_clock >= 1_000 + down_ms,
        "told {by_the_clock} ms after the queue filled, having been down {down_ms} ms"
    );
    // And the notice says how long the queue was full with a process
    // running, which leaves the time down out.
    assert!(full_for_ms >= 1_000);
    assert!(
        full_for_ms + down_ms <= by_the_clock,
        "said {full_for_ms} ms, down {down_ms} ms, {by_the_clock} ms by the clock"
    );
}

fn dead_letters_of(kernel: &Kernel) -> Vec<(MessageId, DeadLetterCause)> {
    kernel
        .log()
        .unwrap()
        .into_iter()
        .filter_map(|record| match record {
            RuntimeRecordV1::MessageDeadLettered {
                message_id, cause, ..
            } => Some((message_id, cause)),
            _ => None,
        })
        .collect()
}

#[test]
fn a_recorded_notice_for_a_node_that_is_full_on_the_branch_is_dead_lettered_and_does_not_count() {
    let dir = tempfile::tempdir().unwrap();
    let (parent_root, branch_root) = (dir.path().join("parent"), dir.path().join("branch"));

    // The recording. The lead's one seat is taken when the notice
    // comes, and the notice waits in the lead's queue for it. Nothing
    // at the desk is answered: the recording ends with the lead's call,
    // the reviewer's call and the notice all still out.
    let (parent, desk, _guard) = start_at(&parent_root, (1, 100));
    let mut runs = vec![watch(&parent, 60)];
    runs.push(
        parent
            .send("lead", "busy", json!({ "name": "lead-busy" }))
            .unwrap(),
    );
    assert!(desk.wait_asked("lead-busy"));
    runs.push(draft(&parent, "d1"));
    runs.push(draft(&parent, "d2"));
    assert!(desk.wait_asked("d1"));
    assert!(eventually(|| noticed_records(&parent).len() == 1));
    let notice = noticed_records(&parent).remove(0).0;
    assert_eq!(
        notices(&parent),
        Vec::<Value>::new(),
        "written, and waiting for the lead's seat"
    );
    parent.shutdown();
    runs.push(notice.run_id.clone());

    // On the branch the lead has no room for anything to wait. The
    // recording has no answer for either call, so both are made here,
    // at a stand-in desk the test sits behind.
    let plan_for = BranchPlan::new("no room at the lead", runs.clone())
        .with_changeset(Changeset::new().set_queue_limit("lead", 0));
    Branch::create(&parent_root, &branch_root, &plan_for).unwrap();
    let branch_desk = Desk::default();
    let branch = std::sync::Arc::new(
        Branch::open(
            &KernelConfig::new(&branch_root),
            &parent_root,
            office(),
            desk_registry(&Desk::default()),
            desk_registry(&branch_desk),
        )
        .unwrap(),
    );
    let _branch_guard = AnswerOnDrop(branch_desk.clone());
    // The replay waits for its runs, so it is run aside.
    let replaying = {
        let branch = std::sync::Arc::clone(&branch);
        std::thread::spawn(move || branch.replay().is_ok())
    };
    assert!(branch_desk.wait_asked("lead-busy"));
    assert!(branch_desk.wait_asked("d1"));

    // The notice is sent again in its turn, the same message as was
    // recorded. Here it finds the lead full: its seat taken, and no
    // room to wait. A replay records it all the same and then
    // dead-letters it, so that its run is seen, and seen to have failed.
    assert!(eventually(|| dead_letters_of(&branch).len() == 1));
    let again = noticed_records(&branch);
    assert_eq!(again.len(), 1);
    assert_eq!(again[0].0.id, notice.id);
    assert_eq!(
        dead_letters_of(&branch),
        [(notice.id.clone(), DeadLetterCause::Full)]
    );
    assert_eq!(branch.run_status(&notice.run_id), Some(RunStatus::Failed));
    assert_eq!(notices(&branch), Vec::<Value>::new());
    // The replay stopped following there, and says so.
    let followed = branch.followed().unwrap();
    assert!(!followed.reproduced());
    assert!(matches!(
        followed.difference.unwrap().found,
        Some(RuntimeRecordV1::MessageDeadLettered {
            cause: DeadLetterCause::Full,
            ..
        })
    ));

    // That notice does not count as the one for this spell of fullness:
    // the lead was never able to take it. The lead is still full, so
    // nothing more comes yet, though the reviewer's queue has been full
    // far longer than the 60 ms the lead set.
    std::thread::sleep(Duration::from_millis(250));
    assert_eq!(noticed_records(&branch).len(), 1);

    // The lead gets room. The reviewer's queue is still full, so now
    // the lead is told, by a notice of the clock's own: a new message,
    // in a run the recording does not have.
    branch_desk.answer("lead-busy");
    assert!(eventually(|| notices(&branch).len() == 1));
    let raised = noticed_records(&branch);
    assert_eq!(raised.len(), 2);
    let (message, queue, full_for_ms) = &raised[1];
    assert_ne!(message.id, notice.id);
    assert!(!runs.contains(&message.run_id));
    assert_eq!(queue, "reviewer");
    assert!(*full_for_ms >= 250, "full for {full_for_ms} ms");
    assert_eq!(notices(&branch)[0]["queue"], "reviewer");
    // One for the spell: no third comes.
    std::thread::sleep(Duration::from_millis(150));
    assert_eq!(noticed_records(&branch).len(), 2);

    // The rest of the replay ends as it should.
    branch_desk.answer_everyone();
    assert!(replaying.join().unwrap(), "the replay came to its end");
    assert!(branch.wait_idle(PATIENCE));
    for run in &runs[..4] {
        assert_eq!(branch.run_status(run), Some(RunStatus::Succeeded));
    }
    assert_eq!(
        branch.run_status(&message.run_id),
        Some(RunStatus::Succeeded)
    );
    assert_eq!(dead_letters_of(&branch).len(), 1);
}

#[test]
fn a_notice_whose_handler_failed_still_counts_as_the_notice_for_its_spell() {
    let (_dir, kernel, desk, _guard) = start((1, 100));
    // This lead fails on every notice it is given.
    let asking = kernel
        .send(
            "lead",
            "watch",
            json!({ "queue": "reviewer", "after_ms": 60, "fail": true }),
        )
        .unwrap();
    assert!(kernel.wait_until(PATIENCE, |model| {
        model.run_status(&asking) == Some(RunStatus::Succeeded)
    }));
    draft(&kernel, "d1");
    draft(&kernel, "d2");
    assert!(desk.wait_asked("d1"));

    // The lead is told, its handler fails, and the notice is a dead
    // letter.
    assert!(eventually(|| dead_letters_of(&kernel).len() == 1));
    let notice = noticed_records(&kernel).remove(0).0;
    assert_eq!(
        dead_letters_of(&kernel),
        [(notice.id.clone(), DeadLetterCause::HandlerFailed)]
    );
    // The lead was handed that notice, so it is the one for this spell.
    // Were it not to count, another would be raised at once and fail
    // the same way, and so on for as long as the queue stayed full.
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(noticed_records(&kernel).len(), 1);
    assert_eq!(dead_letters_of(&kernel).len(), 1);
    assert_eq!(notices(&kernel), Vec::<Value>::new());
}

fn full_since(kernel: &Kernel, queue: &str) -> Option<u64> {
    let mut since = None;
    kernel.wait_until(Duration::ZERO, |model| {
        since = model.full_since(queue).map(|full| full.since_ms);
        true
    });
    since
}

#[test]
fn a_queue_at_its_limit_behind_a_node_the_host_paused_is_not_a_full_queue_and_nobody_is_told() {
    let (_dir, kernel, desk, _guard) = start((1, 100));
    watch(&kernel, 150);
    // The reviewer is paused before anything arrives. One draft takes
    // its seat and one its queue, and it takes no more. That is the
    // pause's doing, and it is not full.
    kernel.pause_node("reviewer").unwrap();
    draft(&kernel, "d1");
    draft(&kernel, "d2");
    assert!(matches!(
        kernel.send("reviewer", "draft", json!({ "name": "d3" })),
        Err(graphreact_kernel::SendError::Paused(_))
    ));
    // Well past the time the lead set, nobody has been told, and the
    // queue is not being timed.
    std::thread::sleep(Duration::from_millis(500));
    assert_eq!(noticed_records(&kernel).len(), 0);
    assert_eq!(full_since(&kernel, "reviewer"), None);

    // Resumed, the reviewer works. The first draft goes to the desk
    // and stays there, so the queue is at its limit still, and now it
    // is full. The spell is counted from the resume, not from when the
    // queue filled.
    let resumed = std::time::Instant::now();
    kernel.resume_node("reviewer").unwrap();
    assert!(desk.wait_asked("d1"));
    assert!(eventually(|| notices(&kernel).len() == 1));
    assert!(resumed.elapsed() >= Duration::from_millis(150));
    let told = notices(&kernel).remove(0);
    let full_for = told["full_for_ms"].as_u64().unwrap();
    assert!(
        (150..450).contains(&full_for),
        "told it had been full for {full_for} ms"
    );
    desk.answer_everyone();
    assert!(kernel.wait_idle(PATIENCE));
}

#[test]
fn draining_a_node_ends_its_queues_spell_of_fullness_and_resuming_it_begins_another() {
    let (_dir, kernel, desk, _guard) = start((1, 100));
    watch(&kernel, 200);
    // One draft at the desk and one waiting: the reviewer is full, and
    // the queue is being timed.
    draft(&kernel, "d1");
    draft(&kernel, "d2");
    assert!(desk.wait_asked("d1"));
    assert!(full_since(&kernel, "reviewer").is_some());
    // The host drains it before the lead's time is up. A draining node
    // is not full: the spell ends there, and nobody is told of it.
    kernel.drain_node("reviewer").unwrap();
    assert_eq!(full_since(&kernel, "reviewer"), None);
    assert!(matches!(
        kernel.send("reviewer", "draft", json!({ "name": "d3" })),
        Err(graphreact_kernel::SendError::Draining(_))
    ));
    std::thread::sleep(Duration::from_millis(600));
    assert_eq!(noticed_records(&kernel).len(), 0);

    // Resumed with its seat and its queue still taken, it is full, in a
    // spell that begins at the resume. The lead is told of that one.
    kernel.resume_node("reviewer").unwrap();
    assert!(full_since(&kernel, "reviewer").is_some());
    assert!(eventually(|| notices(&kernel).len() == 1));
    let full_for = notices(&kernel).remove(0)["full_for_ms"].as_u64().unwrap();
    assert!(
        (200..500).contains(&full_for),
        "told it had been full for {full_for} ms"
    );
    assert_eq!(noticed_records(&kernel).len(), 1);
    desk.answer_everyone();
    assert!(kernel.wait_idle(PATIENCE));
}

#[test]
fn a_notice_waits_while_the_node_it_is_for_is_draining_and_is_sent_when_that_node_is_resumed() {
    let (_dir, kernel, desk, _guard) = start((1, 100));
    watch(&kernel, 80);
    // The lead is draining: it takes in nothing new, a notice included.
    kernel.drain_node("lead").unwrap();
    draft(&kernel, "d1");
    draft(&kernel, "d2");
    assert!(desk.wait_asked("d1"));
    std::thread::sleep(Duration::from_millis(400));
    assert_eq!(noticed_records(&kernel).len(), 0);
    // The reviewer's queue has been full all the while, and is still
    // being timed. When the lead is resumed it is told, and of how long.
    assert!(full_since(&kernel, "reviewer").is_some());
    kernel.resume_node("lead").unwrap();
    assert!(eventually(|| notices(&kernel).len() == 1));
    assert!(notices(&kernel)[0]["full_for_ms"].as_u64().unwrap() >= 400);
    desk.answer_everyone();
    assert!(kernel.wait_idle(PATIENCE));
}
