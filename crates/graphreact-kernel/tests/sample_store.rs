//! Stored samples of stores in a log format, and their migration.
//!
//! From the seventh slice on, every change of the log or bundle format
//! ships with a migration, and with a stored sample of the format it
//! replaces to test the migration against.
//!
//! The first sample is of log format 7: two stores written by the
//! kernel as it stood at the end of the sixth slice, a store and a
//! branch of it, kept under `tests/samples/log-format-7` as `parent` and
//! `branch`, with what each held written beside them in `expected.json`.
//! This code no longer reads that format. The tests here migrate the
//! sample by copy and read the copies: they are the tests of the
//! migration from 7 to 8.
//!
//! A sample is never opened where it lies, and is never written again.

mod support;

use std::path::Path;
use std::time::Duration;

use graphreact_kernel::{
    is_timer, read_model, Branch, BranchError, BranchPlan, Changeset, HostHold, Kernel,
    KernelConfig, ScheduleSpec, Submission,
};
use graphreact_persistence::{
    migrate_store, store_format, EffectAdapterRegistry, Judge, Measure, PersistenceError,
    RunStatus, RuntimeRecordV1, ScoreSubject, FORMAT_VERSION, MIGRATES_FROM,
};
use serde_json::{json, Value};
use support::sample::{
    at_the_samples_own_time, components, copy_of_the_sample, expected, facts, floor,
    next_sample_dir, registry, sample_dir, written_beside, TEN_YEARS_MS,
};
use support::{eventually, everything_in, noted, PATIENCE};

fn ended(kernel: &Kernel, run: &graphreact_persistence::RunId) -> Option<RunStatus> {
    assert!(kernel.wait_until(PATIENCE, |model| {
        model.run_status(run).is_some_and(RunStatus::is_terminal)
    }));
    kernel.run_status(run)
}

/// Wait until the kernel has written nothing for a while. A store with a
/// timer armed and a send waiting is never idle, so this is how a test
/// tells that nothing more is on its way.
fn settled(kernel: &Kernel) -> usize {
    let mut records = kernel.log().unwrap().len();
    loop {
        std::thread::sleep(Duration::from_millis(400));
        let now = kernel.log().unwrap().len();
        if now == records {
            return records;
        }
        records = now;
    }
}

/// Copy a store's segments and bundles, and nothing else of it. The
/// lock file and the empty directories a store also has are made again
/// when it is opened.
fn keep(store: &Path, target: &Path) {
    for part in ["segments", "bundles"] {
        std::fs::create_dir_all(target.join(part)).unwrap();
        for entry in std::fs::read_dir(store.join(part)).unwrap() {
            let path = entry.unwrap().path();
            std::fs::copy(&path, target.join(part).join(path.file_name().unwrap())).unwrap();
        }
    }
}

/// Write the sample. This is run by hand, once, when the format is
/// settled:
///
/// ```text
/// GRX_WRITE_SAMPLE=1 cargo test -p graphreact-kernel --test sample_store \
///     -- --ignored --exact write_the_sample
/// ```
///
/// It refuses to write over a sample that is already there.
#[test]
#[ignore = "writes the stored sample of this log format; run by hand, once"]
#[allow(clippy::too_many_lines)]
fn write_the_sample() {
    if std::env::var("GRX_WRITE_SAMPLE").is_err() {
        return;
    }
    let target = next_sample_dir();
    assert!(
        !target.join("expected.json").exists(),
        "{} already holds a sample; a stored sample is written once and then left alone",
        target.display()
    );
    let dir = tempfile::tempdir().unwrap();
    let parent_root = dir.path().join("parent");
    let kernel = Kernel::create(
        &KernelConfig::new(&parent_root),
        components(),
        registry(),
        floor(),
    )
    .unwrap();
    let send = |node: &str, message_type: &str, payload: Value| {
        kernel.send(node, message_type, payload).unwrap()
    };
    let policy = |on_suspension: &str| {
        let run = send("lead", "policy", json!({ "on_suspension": on_suspension }));
        assert_eq!(ended(&kernel, &run), Some(RunStatus::Succeeded));
    };
    let fail_three = || {
        for index in 0..3 {
            let run = send(
                "worker",
                "job",
                json!({ "name": format!("bad-{index}"), "bad": true }),
            );
            assert_eq!(ended(&kernel, &run), Some(RunStatus::Failed));
        }
    };

    // A schedule that has fired once, and a job done.
    assert!(eventually(|| noted(&kernel, "clockwork", "done").len() == 1));
    let good = send("worker", "job", json!({ "name": "done before" }));
    assert_eq!(ended(&kernel, &good), Some(RunStatus::Succeeded));

    // The run the branch is taken for: a call that fails once and then
    // succeeds. Everything before it is what the branch copies.
    let replayed = send(
        "caller",
        "call",
        json!({ "name": "twice", "fail": 1, "attempts": 2, "wait_ms": 20 }),
    );
    assert_eq!(ended(&kernel, &replayed), Some(RunStatus::Succeeded));
    // Two scores of that run: the host's, and a judge node's.
    kernel
        .score(
            ScoreSubject::Run(replayed.clone()),
            "sample",
            [("good", Measure::YesNo(true))],
        )
        .unwrap();
    let marked = send("marker", "mark", json!({ "run": replayed.as_str() }));
    assert_eq!(ended(&kernel, &marked), Some(RunStatus::Succeeded));

    // The schedule is changed, which makes a second version of the
    // structure.
    kernel
        .door()
        .submit(Submission::new(
            Changeset::new().set_schedule(
                "clockwork",
                "beat",
                ScheduleSpec::every(
                    Duration::from_secs(60 * 60),
                    "job",
                    json!({ "name": "beat" }),
                ),
            ),
            "sample",
            "hourly from here on",
        ))
        .unwrap();
    // A change a node asked for, which makes a third: the founder asks
    // for an annex and pays for it. It asks again, and is refused: there
    // is an annex.
    for outcomes in 1..=2 {
        let asked = send("founder", "found", json!({}));
        assert_eq!(ended(&kernel, &asked), Some(RunStatus::Succeeded));
        assert_eq!(noted(&kernel, "founder", "outcomes").len(), outcomes);
    }
    assert_eq!(kernel.version(), 3);

    // A hold that ran out, and a hold that will not for ten years.
    let brief = send("keeper", "part", json!({ "name": "brief", "hold_ms": 200 }));
    assert_eq!(ended(&kernel, &brief), Some(RunStatus::Succeeded));
    send("keeper", "part", json!({ "name": "kept" }));
    assert!(eventually(|| noted(&kernel, "keeper", "kept").len() == 2));

    // A seat taken by an item with a timer that will not fire for ten
    // years, and a job queued behind it.
    send(
        "clockwork",
        "job",
        json!({ "name": "napper", "nap_ms": TEN_YEARS_MS }),
    );
    assert!(eventually(|| noted(&kernel, "clockwork", "done").len() == 2));
    send("clockwork", "job", json!({ "name": "behind the napper" }));

    // A call whose first attempt failed, with the next ten years off.
    send(
        "caller",
        "call",
        json!({ "name": "r", "fail": 1, "attempts": 3, "wait_ms": TEN_YEARS_MS }),
    );
    assert!(eventually(|| kernel
        .log()
        .unwrap()
        .iter()
        .filter(|record| matches!(record, RuntimeRecordV1::EffectAttemptFailed { .. }))
        .count()
        == 2));

    // A suspension with a resume: three failures suspend the worker,
    // its funder is told, and resumes it.
    policy("resume");
    fail_three();
    assert!(kernel.wait_until(PATIENCE, |model| {
        model.suspension("worker").is_none() && model.failures_in_a_row("worker") == 0
    }));
    assert!(eventually(|| noted(&kernel, "lead", "told").len() == 1));
    // And a suspension that stands: three more, and this time the lead
    // is told and does nothing.
    policy("nothing");
    fail_three();
    assert!(eventually(|| noted(&kernel, "lead", "told").len() == 2));
    // One of the set-aside jobs is sent again, and takes the worker's
    // seat. Two more jobs fill its queue, and a job the feeder sends
    // waits to leave the feeder.
    let letter = kernel.dead_letters().remove(0).message_id;
    kernel.resend(&letter).unwrap();
    send("worker", "job", json!({ "name": "queued-1" }));
    send("worker", "job", json!({ "name": "queued-2" }));
    send("feeder", "feed", json!({ "name": "waiting to leave" }));
    assert!(kernel.wait_until(PATIENCE, |model| model.waiting_sends().count() == 1));
    // The feeder is set draining, with that send still in its hand.
    kernel.drain_node("feeder").unwrap();

    // A node the host paused and resumed, and a paused node with a
    // message it has not handled, and a second message whose run was
    // cancelled.
    kernel.pause_node("founder").unwrap();
    kernel.resume_node("founder").unwrap();
    kernel.pause_node("stranger").unwrap();
    send("stranger", "resume", json!({ "node": "nobody" }));
    let dropped = send("stranger", "resume", json!({ "node": "nobody" }));
    kernel.cancel_run(&dropped).unwrap();

    settled(&kernel);
    assert_eq!(kernel.fault(), None);
    kernel.shutdown();

    // A branch of it, taken for the call that failed once: replayed
    // with the caller given more room in its queue, which changes
    // nothing the run does.
    let branch_root = dir.path().join("branch");
    Branch::create(
        &parent_root,
        &branch_root,
        &BranchPlan::new("sample", [replayed.clone()])
            .with_changeset(Changeset::new().set_queue_limit("caller", 7)),
    )
    .unwrap();
    let branch = Branch::open(
        &KernelConfig::new(&branch_root),
        &parent_root,
        components(),
        registry(),
        EffectAdapterRegistry::default(),
    )
    .unwrap();
    branch.replay().unwrap();
    assert!(branch.followed().unwrap().reproduced());
    // The host scores the replayed run on the branch too.
    branch
        .score(
            ScoreSubject::Run(replayed),
            "sample",
            [("good", Measure::YesNo(true))],
        )
        .unwrap();
    settled(&branch);
    assert_eq!(branch.fault(), None);
    branch.shutdown();

    keep(&parent_root, &target.join("parent"));
    keep(&branch_root, &target.join("branch"));
    let expected = json!({
        "log_format": FORMAT_VERSION,
        "parent": written_beside(&target.join("parent")),
        "branch": written_beside(&target.join("branch")),
    });
    std::fs::write(
        target.join("expected.json"),
        serde_json::to_string_pretty(&expected).unwrap() + "\n",
    )
    .unwrap();
}

#[test]
fn the_stored_sample_migrated_by_copy_holds_what_it_held_when_it_was_written() {
    let expected = expected();
    // The sample is in the format before this one, and this code does
    // not read it where it lies.
    assert_eq!(expected["log_format"], json!(MIGRATES_FROM));
    for store in ["parent", "branch"] {
        assert_eq!(
            store_format(&sample_dir().join(store)).unwrap(),
            Some(MIGRATES_FROM)
        );
        assert!(matches!(
            read_model(sample_dir().join(store)),
            Err(graphreact_kernel::KernelError::Persistence(
                graphreact_persistence::PersistenceError::NeedsMigration { found, .. }
            )) if found == MIGRATES_FROM
        ));
    }
    let untouched = everything_in(&sample_dir());

    // Migrated by copy, each store holds the records it held, of the
    // kinds it held, and they come to the state it was in.
    let copy = copy_of_the_sample();
    for store in ["parent", "branch"] {
        assert_eq!(
            store_format(&copy.path().join(store)).unwrap(),
            Some(FORMAT_VERSION)
        );
        assert_eq!(
            written_beside(&copy.path().join(store)),
            expected[store],
            "{store}"
        );
    }
    // Neither migrating nor reading touched the sample itself.
    assert_eq!(everything_in(&sample_dir()), untouched);
}

#[test]
#[allow(clippy::too_many_lines)]
fn the_stored_sample_holds_what_a_sample_of_this_format_is_meant_to_hold() {
    let copy = copy_of_the_sample();
    let model = read_model(copy.path().join("parent")).unwrap();
    // Mail queued, and seats taken.
    assert_eq!(model.queue("worker").count(), 2);
    assert_eq!(model.queue("clockwork").count(), 1);
    assert_eq!(model.seats("worker").len(), 1);
    assert_eq!(model.seats("clockwork").len(), 1);
    assert_eq!(model.seats("caller").len(), 1);
    // A send waiting to leave.
    assert_eq!(model.waiting_sends().count(), 1);
    assert_eq!(model.seats("feeder").len(), 1);
    // A hold: an item that keeps its seat with nothing outstanding. And
    // one that ran out, of which the keeper was told.
    let kept = model.seats("keeper");
    assert_eq!(kept.len(), 1);
    assert!(kept[0].held && kept[0].outstanding == 0);
    assert_eq!(kept[0].hold.unwrap().for_ms, TEN_YEARS_MS);
    assert_eq!(model.node_state("keeper")["ran out"], json!([200]));
    // A timer, armed, and a call between attempts.
    let effects: Vec<_> = model.pending_effects().values().collect();
    assert_eq!(effects.len(), 2);
    let timer = effects
        .iter()
        .find(|pending| is_timer(&pending.intent))
        .unwrap();
    assert!(timer.dispatched && timer.due_at_ms.is_some());
    let call = effects
        .iter()
        .find(|pending| !is_timer(&pending.intent))
        .unwrap();
    assert_eq!((call.attempt, call.dispatched), (2, false));
    assert!(call.retry_at_ms.is_some());
    // A schedule, changed once, that has fired once.
    let schedule = model.schedule_states()[&("clockwork".to_owned(), "beat".to_owned())];
    assert!(schedule.anchor_ms.is_some());
    assert_eq!(
        model.structure().nodes["clockwork"].schedules["beat"].every_ms,
        60 * 60 * 1_000
    );
    // Three versions: the first, the host's change of the schedule, and
    // a change a node asked for, which names the activation that asked.
    assert_eq!(model.version(), 3);
    let asked = &model.history()[2];
    assert_eq!(asked.author, "node founder");
    assert!(asked.asked_in.is_some());
    assert_eq!(
        model.structure().nodes["annex"].funder.as_deref(),
        Some("founder")
    );
    assert_eq!(
        model.node_state("founder")["outcomes"],
        json!(["founded", "not.founded"])
    );
    // Two scores of one run: the host's, and a judge node's.
    let scores = model.scores();
    assert_eq!(scores.len(), 2);
    assert!(matches!(&scores[0].judge, Judge::Host { label } if label == "sample"));
    assert!(matches!(&scores[1].judge, Judge::Node { node_id, .. } if node_id == "marker"));
    assert_eq!(scores[0].subject, scores[1].subject);
    assert_eq!(scores[1].digests.len(), 1);
    // A paused node, a draining node and a suspended node, and a node
    // that was paused and resumed.
    assert_eq!(model.host_hold("stranger"), HostHold::Paused);
    assert_eq!(model.host_hold("feeder"), HostHold::Draining);
    assert_eq!(model.host_hold("founder"), HostHold::Open);
    let suspension = model.suspension("worker").unwrap();
    assert_eq!((suspension.failures, suspension.told), (3, true));
    // A suspension with a resume: the lead was told twice, and resumed
    // the worker the first time.
    assert_eq!(
        model.node_state("lead")["told"].as_array().unwrap().len(),
        2
    );
    // Set-aside messages, one of them sent again, and a cancelled run.
    assert_eq!(model.dead_letters().len(), 7);
    assert_eq!(model.resent(&model.dead_letters()[0].message_id).len(), 1);
    let cancelled = model
        .known_runs()
        .iter()
        .filter(|run| model.run_status(run) == Some(RunStatus::Cancelled))
        .count();
    assert_eq!(cancelled, 1);
    // Balances: the lead began with five, and has paid for the worker's
    // seat, the clockwork's seat and the clockwork's schedule. The
    // founder began with three and has paid for the annex.
    assert_eq!(model.balance("lead"), Some(2));
    assert_eq!(model.balance("stranger"), Some(5));
    assert_eq!(model.balance("founder"), Some(2));
    assert!(!model.is_branch());

    // The branch, with its parent. It holds the parent's records up to
    // the run it was taken for, the record of where it came from, the
    // change under test, and the run replayed.
    let branch = read_model(copy.path().join("branch")).unwrap();
    let origin = branch.origin().unwrap();
    let parent_log = graphreact_persistence::StoreReader::open(copy.path().join("parent")).unwrap();
    assert_eq!(origin.parent, *parent_log.deployment_id());
    assert!(origin.position > 0, "it copied something");
    assert_eq!(origin.chosen.len(), 1);
    assert_eq!(
        scores[0].subject,
        ScoreSubject::Run(origin.chosen[0].clone())
    );
    assert_eq!(
        branch.run_status(&origin.chosen[0]),
        Some(RunStatus::Succeeded)
    );
    assert!(branch.host_changed_since_origin());
    assert_eq!(branch.structure().nodes["caller"].queue_limit, 7);
    assert_eq!(branch.scores().len(), 1, "the host's, on the branch");
    // The replay on the branch reproduced the recording, and reused
    // both of its attempts.
    let check =
        Branch::check_reproduction(copy.path().join("parent"), copy.path().join("branch")).unwrap();
    assert!(check.reproduced(), "{check}");
    assert_eq!(branch.meter("caller").unwrap().reused_calls, 2);

    // Every kind of record the kernel writes that a store can come to
    // hold is in one or the other.
    let expected = expected();
    for kind in [
        "RunStarted",
        "ActivationCommitted",
        "EffectDispatched",
        "EffectCompleted",
        "EffectAttemptFailed",
        "MessageDeadLettered",
        "StructureChanged",
        "ChangeRefused",
        "ScoreRecorded",
        "HoldExpired",
        "ScheduleFired",
        "SuspensionNoticed",
        "NodeControlled",
        "RunCancelled",
        "MessageResent",
    ] {
        assert!(
            expected["parent"]["record_kinds"][kind]
                .as_u64()
                .unwrap_or(0)
                > 0,
            "no `{kind}` record in the parent"
        );
    }
    for kind in ["BranchStarted", "StructureChanged", "ScoreRecorded"] {
        assert!(
            expected["branch"]["record_kinds"][kind]
                .as_u64()
                .unwrap_or(0)
                > 0,
            "no `{kind}` record in the branch"
        );
    }
}

#[test]
fn a_kernel_starts_on_a_copy_of_the_stored_sample_and_goes_on_from_it() {
    let _clock = at_the_samples_own_time();
    let copy = copy_of_the_sample();
    let parent_root = copy.path().join("parent");
    let before = facts(&read_model(&parent_root).unwrap());
    let kernel =
        Kernel::recover(&KernelConfig::new(&parent_root), components(), registry()).unwrap();
    settled(&kernel);
    assert_eq!(kernel.fault(), None);
    // Starting made no call and settled nothing. It wrote one record,
    // that the store was down, because a send and a hold are waiting on
    // deadlines.
    let log = kernel.log().unwrap();
    assert_eq!(json!(log.len() - 1), expected()["parent"]["records"]);
    assert!(matches!(log.last(), Some(RuntimeRecordV1::Resumed { .. })));
    let mut after = Value::Null;
    kernel.wait_until(Duration::ZERO, |model| {
        after = facts(model);
        true
    });
    for part in [
        "version",
        "digest",
        "history",
        "balances",
        "nodes",
        "waiting_sends",
        "pending_effects",
        "dead_letters",
        "runs",
        "schedules",
        "scores",
    ] {
        assert_eq!(after[part], before[part], "{part}");
    }

    // It goes on from there. The worker is resumed: the job that was
    // sent again fails again, and the two that were queued are done,
    // and the feeder's send gets in and is done.
    kernel.resume_node("worker").unwrap();
    assert!(eventually(|| noted(&kernel, "worker", "done")
        == [
            json!("done before"),
            json!("queued-1"),
            json!("queued-2"),
            json!("waiting to leave")
        ]));
    // The stranger is resumed, and handles the message it had.
    kernel.resume_node("stranger").unwrap();
    assert!(kernel.wait_until(PATIENCE, |model| model
        .mailbox("stranger")
        .is_none_or(std::collections::VecDeque::is_empty)));
    assert_eq!(kernel.fault(), None);
    kernel.shutdown();

    // The branch opens against that parent, which has since been
    // written to: the records the branch copied are still the parent's
    // first. Its replay was finished, so there is nothing for it to do.
    let branch_root = copy.path().join("branch");
    let before = facts(&read_model(&branch_root).unwrap());
    let branch = Branch::open(
        &KernelConfig::new(&branch_root),
        &parent_root,
        components(),
        registry(),
        EffectAdapterRegistry::default(),
    )
    .unwrap();
    settled(&branch);
    assert_eq!(branch.fault(), None);
    assert_eq!(
        json!(branch.log().unwrap().len()),
        expected()["branch"]["records"]
    );
    let mut after = Value::Null;
    branch.wait_until(Duration::ZERO, |model| {
        after = facts(model);
        true
    });
    assert_eq!(after, before);
    // A branch can be taken of the branch, for the run it replayed.
    let chosen = read_model(&branch_root)
        .unwrap()
        .origin()
        .unwrap()
        .chosen
        .clone();
    branch.shutdown();
    Branch::create(
        &branch_root,
        copy.path().join("branch-of-branch"),
        &BranchPlan::new("again", chosen),
    )
    .unwrap();
}

#[test]
fn a_branch_and_its_parent_in_different_formats_cannot_be_replayed_and_the_error_says_so() {
    let untouched = everything_in(&sample_dir());
    let (old_parent, old_branch) = (sample_dir().join("parent"), sample_dir().join("branch"));
    let copy = copy_of_the_sample();
    let (new_parent, new_branch) = (copy.path().join("parent"), copy.path().join("branch"));

    // The branch migrated and its parent left as it was. The branch is
    // read, and what it replayed cannot be checked against a parent
    // this code does not read. The error names the two formats and
    // says what to do.
    let is_the_parents_format = |error: &BranchError| {
        matches!(
            error,
            BranchError::ParentInAnotherFormat { parent, branch }
                if (*parent, *branch) == (MIGRATES_FROM, FORMAT_VERSION)
        )
    };
    let refused = Branch::check_reproduction(&old_parent, &new_branch).unwrap_err();
    assert!(is_the_parents_format(&refused), "{refused}");
    let said = refused.to_string();
    assert!(
        said.contains(&format!("the parent is in log format {MIGRATES_FROM}"))
            && said.contains(&format!("is in format {FORMAT_VERSION}"))
            && said.contains("migrate the parent by copy"),
        "{said}"
    );
    // Nor can the branch be opened to run against that parent.
    let refused = Branch::open(
        &KernelConfig::new(&new_branch),
        &old_parent,
        components(),
        registry(),
        EffectAdapterRegistry::default(),
    )
    .err()
    .expect("a branch opened against a parent in another format");
    assert!(is_the_parents_format(&refused), "{refused}");
    // Nor a new branch taken of a parent in the old format, and nothing
    // is made where it would have gone.
    let chosen = read_model(&new_branch)
        .unwrap()
        .origin()
        .unwrap()
        .chosen
        .clone();
    let another = copy.path().join("another");
    let refused =
        Branch::create(&old_parent, &another, &BranchPlan::new("again", chosen)).unwrap_err();
    assert!(is_the_parents_format(&refused), "{refused}");
    assert!(!another.exists());

    // The other way about: the parent migrated, and the branch left as
    // it was. The branch is the store that is not read, and the error
    // names it and its format.
    let refused = Branch::check_reproduction(&new_parent, &old_branch).unwrap_err();
    assert!(
        matches!(
            &refused,
            BranchError::Persistence(PersistenceError::NeedsMigration { root, found, supported })
                if root == &old_branch && (*found, *supported) == (MIGRATES_FROM, FORMAT_VERSION)
        ),
        "{refused}"
    );

    // A branch migrated by itself is a branch of the parent migrated by
    // itself: the hash its origin names is made again from its own
    // records, which are the parent's, so the two fit however they were
    // brought over.
    let apart = tempfile::tempdir().unwrap();
    let (parent_alone, branch_alone) = (apart.path().join("parent"), apart.path().join("branch"));
    migrate_store(&old_parent, &parent_alone).unwrap();
    migrate_store(&old_branch, &branch_alone).unwrap();
    assert!(Branch::check_reproduction(&parent_alone, &branch_alone)
        .unwrap()
        .reproduced());
    assert_eq!(everything_in(&sample_dir()), untouched);
}
