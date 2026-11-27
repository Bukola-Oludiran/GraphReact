//! Acceptance tests for the seventh slice, "Lasting for months": the
//! eight tests of the design, in order.
//!
//! Tests 1, 3 and 8 kill a real process. The test binary runs itself
//! again as a child, the child works until it says it is ready or until
//! the test chooses, and the test kills it outright.
//!
//! Test 5, and the end of test 8, set the clock every kernel in the
//! process reads to the stored sample's own time. The others run
//! kernels by the true time, and keep the clock true while they do: see
//! `support::sample::by_the_true_time`.

mod support;

use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use graphreact_kernel::snapshot::load;
use graphreact_kernel::{
    list_snapshots, read_model, run_participants, Branch, BranchPlan, ChangeError, Changeset,
    Components, Kernel, KernelConfig, KernelError, Model, PlanError, StorePlace, Structure,
    Submission, ValidationError,
};
use graphreact_persistence::{
    migrate_store, store_format, EffectAdapterRegistry, Measure, PersistenceError, RunId,
    RunStatus, RuntimeRecordV1, ScoreSubject, StoreReader, FORMAT_VERSION, MIGRATES_FROM,
};
use serde_json::{json, Value};
use support::sample::{self, at_the_samples_own_time, expected, facts, sample_dir, written_beside};
use support::tellers::{floor as teller_floor, n_to_total, second_contract, tellers};
use support::{
    add_editor, copy_dir, counter, crew_floor, crew_with, desk_registry, eventually, everything_in,
    models, noted, studio, studio_floor, with_caller, AnswerOnDrop, Desk, FakeModel, Flaky, Gate,
    PATIENCE,
};

const MODE_ENV: &str = "GRX_KERNEL_SLICE7_MODE";
const ROOT_ENV: &str = "GRX_KERNEL_SLICE7_ROOT";

/// Ten years, in milliseconds.
const TEN_YEARS_MS: u64 = 10 * 365 * 24 * 60 * 60 * 1_000;

// ---------------------------------------------------------------------
// A crew with a caller, for the tests of snapshots and archiving.
// ---------------------------------------------------------------------

fn components() -> Components {
    let open = Gate::default();
    open.open();
    with_caller(crew_with(&open))
}

fn registry() -> EffectAdapterRegistry {
    let mut registry = EffectAdapterRegistry::default();
    let desk = Desk::default();
    desk.answer_everyone();
    registry.register("desk", Arc::new(desk));
    registry.register("flaky", Arc::new(Flaky::default()));
    registry
}

fn floor() -> Structure {
    crew_floor(2, Some("lead")).with_node(components().node("caller", "Caller").unwrap())
}

/// A store whose log begins a new segment at every commit.
fn config(root: &Path) -> KernelConfig {
    KernelConfig::new(root).with_segment_target(1)
}

fn recover(root: &Path) -> Kernel {
    Kernel::recover(&config(root), components(), registry()).unwrap()
}

fn ended(kernel: &Kernel, run: &RunId) -> Option<RunStatus> {
    assert!(kernel.wait_until(PATIENCE, |model| {
        model.run_status(run).is_some_and(RunStatus::is_terminal)
    }));
    kernel.run_status(run)
}

fn job(kernel: &Kernel, said: Value) -> RunId {
    kernel.send("worker", "job", said).unwrap()
}

/// Wait until the kernel has written nothing for a while.
fn settled(kernel: &Kernel) {
    let records = |kernel: &Kernel| {
        StoreReader::open(&kernel.place().root)
            .unwrap()
            .read_log()
            .unwrap()
            .next_sequence()
    };
    let mut before = records(kernel);
    loop {
        std::thread::sleep(Duration::from_millis(300));
        let now = records(kernel);
        if now == before {
            return;
        }
        before = now;
    }
}

/// Fill a store with something of everything the model keeps: a timer
/// armed and its seat taken, mail queued behind it, a send waiting to
/// leave, a call between attempts, a paused node with a message, a
/// change to the structure, a score, and set-aside messages.
fn fill(kernel: &Kernel) {
    let done = job(kernel, json!({ "name": "done" }));
    assert_eq!(ended(kernel, &done), Some(RunStatus::Succeeded));
    kernel
        .score(
            ScoreSubject::Run(done),
            "test",
            [("good", Measure::YesNo(true))],
        )
        .unwrap();
    for index in 0..2 {
        let bad = job(
            kernel,
            json!({ "name": format!("bad-{index}"), "bad": true }),
        );
        assert_eq!(ended(kernel, &bad), Some(RunStatus::Failed));
    }
    kernel
        .door()
        .submit(Submission::new(
            Changeset::new().set_capacity("feeder", 2),
            "test",
            "fewer seats for the feeder",
        ))
        .unwrap();
    job(kernel, json!({ "name": "napper", "nap_ms": TEN_YEARS_MS }));
    assert!(eventually(|| noted(kernel, "worker", "done").len() == 2));
    job(kernel, json!({ "name": "queued-1" }));
    job(kernel, json!({ "name": "queued-2" }));
    kernel
        .send("feeder", "feed", json!({ "name": "waiting" }))
        .unwrap();
    assert!(kernel.wait_until(PATIENCE, |model| model.waiting_sends().count() == 1));
    kernel
        .send(
            "caller",
            "call",
            json!({ "name": "r", "fail": 1, "attempts": 3, "wait_ms": TEN_YEARS_MS }),
        )
        .unwrap();
    assert!(kernel.wait_until(PATIENCE, |model| {
        model
            .pending_effects()
            .values()
            .any(|pending| pending.retry_at_ms.is_some())
    }));
    kernel.pause_node("stranger").unwrap();
    kernel
        .send("stranger", "resume", json!({ "node": "nobody" }))
        .unwrap();
}

/// A little more, after a snapshot: what start-up has to apply on top.
fn more(kernel: &Kernel) {
    let call = kernel
        .send("caller", "call", json!({ "name": "plain" }))
        .unwrap();
    assert!(kernel.wait_until(PATIENCE, |model| model.queue("caller").count() == 1));
    kernel.cancel_run(&call).unwrap();
    kernel.resume_node("stranger").unwrap();
    assert!(kernel.wait_until(PATIENCE, |model| {
        model
            .mailbox("stranger")
            .is_none_or(std::collections::VecDeque::is_empty)
    }));
    kernel.drain_node("lead").unwrap();
}

/// The store read from its first record, whatever snapshots it has: its
/// segments, its archive and its bundles copied somewhere else, with no
/// snapshot beside them.
fn folded_from_the_first_record(root: &Path) -> Model {
    let dir = tempfile::tempdir().unwrap();
    for part in ["segments", "archive", "bundles"] {
        if root.join(part).exists() {
            copy_dir(&root.join(part), &dir.path().join(part));
        }
    }
    let loaded = load(&StoreReader::open(dir.path()).unwrap()).unwrap();
    assert_eq!(loaded.began_from, None);
    loaded.model
}

/// That a model holds what the first test names: queues, seats, sends
/// that wait, timers and balances, and a call between attempts.
fn holds_what_was_filled(model: &Model) {
    assert_eq!(model.queue("worker").count(), 2);
    assert_eq!(model.seats("worker").len(), 1);
    assert_eq!(model.seats("caller").len(), 1);
    assert_eq!(model.waiting_sends().count(), 1);
    assert!(model
        .pending_effects()
        .values()
        .any(|pending| pending.due_at_ms.is_some() && pending.dispatched));
    assert!(model
        .pending_effects()
        .values()
        .any(|pending| pending.retry_at_ms.is_some() && pending.attempt == 2));
    assert_eq!(model.balance("lead"), Some(4));
    assert_eq!(model.version(), 2);
    assert_eq!(model.scores().len(), 1);
    assert_eq!(model.dead_letters().len(), 3);
}

// ---------------------------------------------------------------------
// The child process.
// ---------------------------------------------------------------------

/// Write a file so that whoever waits for it never reads half of it.
fn put(path: &Path, bytes: &[u8]) {
    let writing = path.with_extension("writing");
    std::fs::write(&writing, bytes).unwrap();
    std::fs::rename(writing, path).unwrap();
}

#[test]
#[ignore = "child process; started by the acceptance tests"]
fn slice7_worker() {
    let (Ok(mode), Ok(root)) = (std::env::var(MODE_ENV), std::env::var(ROOT_ENV)) else {
        return;
    };
    let root = PathBuf::from(root);
    match mode.as_str() {
        "fill" | "archive" => fill_worker(&root, mode == "archive"),
        "snapshots" => snapshot_worker(&root),
        "migrate" => migrate_worker(&root),
        other => panic!("unknown mode `{other}`"),
    }
}

/// Fill a store, take a snapshot, do a little more, and for the third
/// test archive what the snapshot stands in for. Then say so, and wait
/// to be killed.
fn fill_worker(root: &Path, archive: bool) {
    let store = root.join("store");
    let kernel = Kernel::create(&config(&store), components(), registry(), floor()).unwrap();
    fill(&kernel);
    settled(&kernel);
    let taken = kernel.snapshot().unwrap();
    more(&kernel);
    settled(&kernel);
    let archived = if archive {
        kernel.archive().unwrap().moved.len()
    } else {
        0
    };
    let ready = json!({ "snapshot": taken.position, "archived": archived });
    put(
        &root.join("ready.json"),
        &serde_json::to_vec(&ready).unwrap(),
    );
    loop {
        std::thread::park();
    }
}

/// Work and take snapshots, one after another, for as long as the
/// process lives. A file says when a snapshot is being taken, so that
/// the test can aim.
fn snapshot_worker(root: &Path) {
    let store = root.join("store");
    // Segments of a few records each, so that a snapshot reads only
    // the end of the log.
    let config = KernelConfig::new(&store).with_segment_target(4_000);
    let kernel = if store.join("bundles").exists() {
        Kernel::recover(&config, components(), registry()).unwrap()
    } else {
        let kernel = Kernel::create(&config, components(), registry(), floor()).unwrap();
        // A job with a long name, which the worker keeps in its state:
        // a snapshot of this store is some hundreds of kilobytes, and
        // takes a while to write.
        let run = job(&kernel, json!({ "name": "n".repeat(400_000) }));
        assert_eq!(ended(&kernel, &run), Some(RunStatus::Succeeded));
        kernel
    };
    put(&root.join("working"), b"");
    let marker = root.join("snapshotting");
    loop {
        // Work for another node, whose state the big job is no part of.
        let run = kernel
            .send("stranger", "resume", json!({ "node": "nobody" }))
            .unwrap();
        assert_eq!(ended(&kernel, &run), Some(RunStatus::Succeeded));
        std::fs::write(&marker, b"").unwrap();
        kernel.snapshot().unwrap();
        let _ = std::fs::remove_file(&marker);
    }
}

/// Migrate the stored sample, to one new place after another, for as
/// long as the process lives. A file says which is being written.
fn migrate_worker(root: &Path) {
    put(&root.join("working"), b"");
    for round in 0_u64.. {
        let target = root.join(format!("out-{round}"));
        if target.exists() {
            continue;
        }
        // Written whole: the test reads it after the kill.
        put(&root.join("migrating"), round.to_string().as_bytes());
        migrate_store(&sample_dir().join("parent"), &target).unwrap();
    }
}

fn spawn(mode: &str, root: &Path) -> Child {
    let stderr = std::fs::File::create(root.join("child-stderr.log")).unwrap();
    Command::new(std::env::current_exe().unwrap())
        .args(["--ignored", "--exact", "slice7_worker", "--nocapture"])
        .env(MODE_ENV, mode)
        .env(ROOT_ENV, root)
        .stdout(Stdio::null())
        .stderr(stderr)
        .spawn()
        .unwrap()
}

/// Wait for the child to make a file. Fails if the child dies first.
fn wait_for(path: &Path, child: &mut Child, root: &Path) {
    let deadline = Instant::now() + Duration::from_secs(60);
    while !path.exists() {
        if let Some(status) = child.try_wait().unwrap() {
            panic!(
                "the child exited ({status}) before {} appeared:\n{}",
                path.display(),
                std::fs::read_to_string(root.join("child-stderr.log")).unwrap_or_default()
            );
        }
        assert!(
            Instant::now() < deadline,
            "the child never made {}",
            path.display()
        );
        std::thread::sleep(Duration::from_millis(1));
    }
}

fn kill(mut child: Child) {
    child.kill().unwrap();
    let status = child.wait().unwrap();
    assert!(!status.success(), "the child must die by the kill");
}

/// Run a child until it reports ready, then kill it. Returns what it
/// reported.
fn run_and_kill(mode: &str, root: &Path) -> Value {
    let mut child = spawn(mode, root);
    let ready = root.join("ready.json");
    wait_for(&ready, &mut child, root);
    kill(child);
    serde_json::from_str(&std::fs::read_to_string(ready).unwrap()).unwrap()
}

// ---------------------------------------------------------------------
// The eight tests.
// ---------------------------------------------------------------------

#[test]
fn test_1_start_up_from_a_snapshot_and_what_follows_equals_replaying_the_whole_log() {
    let _true_time = sample::by_the_true_time();
    let dir = tempfile::tempdir().unwrap();
    // A process fills a store, takes a snapshot, does more, and is
    // killed.
    let said = run_and_kill("fill", dir.path());
    let store = dir.path().join("store");
    let position = said["snapshot"].as_u64().unwrap();
    let total = StoreReader::open(&store)
        .unwrap()
        .read_log()
        .unwrap()
        .next_sequence();
    assert!(total > position, "records were written after the snapshot");

    // Read as start-up reads it, from the snapshot and what follows, it
    // is the same model as the whole log gives, field for field.
    let loaded = load(&StoreReader::open(&store).unwrap()).unwrap();
    assert_eq!(loaded.began_from, Some(position));
    assert_eq!(loaded.records_applied, total - position);
    assert_eq!(loaded.passed_over, Vec::new());
    let whole = folded_from_the_first_record(&store);
    assert!(loaded.model == whole, "the two readings differ");
    // Queues, seats, waiting sends, timers and balances included: each
    // is there to be compared.
    holds_what_was_filled(&loaded.model);
    holds_what_was_filled(&whole);

    // A kernel started on the store begins from the snapshot, has all
    // of that, and goes on.
    let kernel = recover(&store);
    let started = kernel.started().unwrap();
    assert_eq!(started.from_snapshot, Some(position));
    assert_eq!(started.records_applied, total - position);
    kernel.wait_until(Duration::ZERO, |model| {
        holds_what_was_filled(model);
        true
    });
    let run = kernel
        .send("stranger", "resume", json!({ "node": "nobody" }))
        .unwrap();
    assert_eq!(ended(&kernel, &run), Some(RunStatus::Succeeded));
    assert_eq!(kernel.fault(), None);
}

#[test]
fn test_2_a_snapshot_written_while_the_kernel_runs_does_not_hold_it_up() {
    let _true_time = sample::by_the_true_time();
    let dir = tempfile::tempdir().unwrap();
    let kernel = Kernel::create(
        &KernelConfig::new(dir.path()),
        components(),
        registry(),
        floor(),
    )
    .unwrap();
    let stop = AtomicBool::new(false);
    let now_ms = || {
        u64::try_from(
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_millis(),
        )
        .unwrap()
    };
    let during = std::thread::scope(|scope| {
        // Jobs, one after another, for as long as the test goes on.
        let working = scope.spawn(|| {
            let mut jobs = 0_u64;
            while !stop.load(Ordering::SeqCst) {
                let run = job(&kernel, json!({ "name": jobs }));
                assert_eq!(ended(&kernel, &run), Some(RunStatus::Succeeded));
                jobs += 1;
            }
            jobs
        });
        // Snapshots, until one is seen to have been taken while the
        // kernel wrote: a record stamped strictly inside the time the
        // snapshot took. The kernel stamps a record under its lock, so a
        // snapshot that held the kernel up would have none.
        let mut during = None;
        for _ in 0..400 {
            let began = now_ms();
            let snapshot = kernel.snapshot().unwrap();
            let finished = now_ms();
            let log = StoreReader::open(dir.path()).unwrap().read_log().unwrap();
            let inside = log
                .records
                .iter()
                .filter_map(|record| match record {
                    RuntimeRecordV1::RunStarted { message, .. } => Some(message.created_at_ms),
                    RuntimeRecordV1::ActivationCommitted(commit) => {
                        Some(commit.flow.committed_at_ms)
                    }
                    _ => None,
                })
                .filter(|stamp| *stamp > began && *stamp < finished)
                .count();
            if inside > 0 {
                during = Some((snapshot, inside, log.next_sequence()));
                break;
            }
        }
        stop.store(true, Ordering::SeqCst);
        assert!(working.join().unwrap() > 0);
        during
    });
    let (snapshot, inside, records) =
        during.expect("no snapshot was taken while the kernel wrote a record");
    assert!(inside > 0);
    assert!(records >= snapshot.position);
    assert_eq!(kernel.fault(), None);
    kernel.shutdown();
    // And what was written is a good snapshot: the store read from the
    // newest is the store read from its first record.
    let loaded = load(&StoreReader::open(dir.path()).unwrap()).unwrap();
    assert!(loaded.began_from.is_some());
    assert!(loaded.model == folded_from_the_first_record(dir.path()));
}

#[test]
fn test_3_the_kernel_starts_with_old_segments_archived() {
    let _true_time = sample::by_the_true_time();
    let dir = tempfile::tempdir().unwrap();
    let elsewhere = tempfile::tempdir().unwrap();
    // A process fills a store, takes a snapshot, does more, archives
    // what the snapshot stands in for, and is killed.
    let said = run_and_kill("archive", dir.path());
    let store = dir.path().join("store");
    let position = said["snapshot"].as_u64().unwrap();
    // Every segment before the record the snapshot was taken after.
    assert_eq!(said["archived"].as_u64().unwrap(), position - 1);
    let whole = folded_from_the_first_record(&store);

    // The host takes the archive away. The kernel no longer needs it.
    let away = elsewhere.path().join("old-segments");
    std::fs::rename(store.join("archive"), &away).unwrap();
    let log = StoreReader::open(&store).unwrap().read_log().unwrap();
    assert_eq!(log.first_sequence, position - 1);
    assert!(read_model(&store).unwrap() == whole);

    let kernel = recover(&store);
    assert_eq!(kernel.started().unwrap().from_snapshot, Some(position));
    kernel.wait_until(Duration::ZERO, |model| {
        holds_what_was_filled(model);
        true
    });
    let run = kernel
        .send("stranger", "resume", json!({ "node": "nobody" }))
        .unwrap();
    assert_eq!(ended(&kernel, &run), Some(RunStatus::Succeeded));
    assert_eq!(kernel.fault(), None);
    // What it cannot do without the archive, it says.
    assert!(matches!(
        kernel.log(),
        Err(KernelError::Persistence(PersistenceError::MissingRecords {
            from: 0,
            ..
        }))
    ));
    kernel.shutdown();
    // Nothing was deleted: told where the archive went, the whole log
    // reads from its first record.
    let place = StorePlace::new(&store).with_archive(&away);
    let all = place_log(&place);
    assert_eq!(all.first_sequence, 0);
    assert!(all.next_sequence() > log.next_sequence());
}

fn place_log(place: &StorePlace) -> graphreact_persistence::ReadLog {
    let reader = StoreReader::open(&place.root).unwrap();
    match &place.archive {
        Some(archive) => reader.with_archive(archive),
        None => reader,
    }
    .read_log()
    .unwrap()
}

#[test]
fn test_4_a_branch_is_made_and_replayed_from_an_archived_point_and_a_judged_runs_participants_worked_out(
) {
    let _true_time = sample::by_the_true_time();
    let dir = tempfile::tempdir().unwrap();
    let elsewhere = tempfile::tempdir().unwrap();
    let parent_root = dir.path().join("parent");
    let model = || models(Arc::new(FakeModel::default()));
    let parent = Kernel::create(
        &config(&parent_root),
        studio(),
        model(),
        studio_floor(&studio()),
    )
    .unwrap();
    let brief = |topic: &str| {
        let run = parent
            .send("writer", "brief", json!({ "topic": topic }))
            .unwrap();
        assert_eq!(ended(&parent, &run), Some(RunStatus::Succeeded));
        run
    };
    // The first run is judged by the critic. Two more follow, and then
    // everything of the first is archived and the archive taken away.
    let judged = brief("a");
    brief("b");
    brief("c");
    let genesis = parent.digest();
    assert_eq!(parent.scores().len(), 3);
    parent.snapshot().unwrap();
    assert!(parent.archive().unwrap().moved.len() > 14);
    parent.shutdown();
    let away = elsewhere.path().join("old-segments");
    std::fs::rename(parent_root.join("archive"), &away).unwrap();
    assert!(place_log(&StorePlace::new(&parent_root)).first_sequence > 7);

    // Without the archive neither can be done, and the error says so.
    assert!(matches!(
        Branch::create(
            &parent_root,
            dir.path().join("refused"),
            &BranchPlan::new("no change", [judged.clone()])
        ),
        Err(graphreact_kernel::BranchError::Kernel(
            KernelError::LogIncomplete { .. }
        ))
    ));
    assert!(matches!(
        run_participants(&parent_root, &judged),
        Err(KernelError::LogIncomplete { .. })
    ));

    // Told where the archive is, a branch is made at the archived
    // point, for the judged run, and replayed under a change.
    let place = StorePlace::new(&parent_root).with_archive(&away);
    let replay = |root: &Path, plan_for: &BranchPlan| {
        Branch::create(place.clone(), root, plan_for).unwrap();
        let branch = Branch::open(
            &KernelConfig::new(root),
            place.clone(),
            studio(),
            model(),
            EffectAdapterRegistry::default(),
        )
        .unwrap();
        branch.replay().unwrap();
        branch
    };
    let branch = replay(
        &dir.path().join("with-an-editor"),
        &BranchPlan::new("an editor", [judged.clone()]).with_changeset(add_editor(&studio())),
    );
    assert_eq!(branch.run_status(&judged), Some(RunStatus::Succeeded));
    assert_eq!(counter(&branch, "editor", "reviewed"), 1);
    assert_eq!(branch.scores().len(), 1);
    branch.shutdown();
    // With no change, the replay reproduces what is in the archive.
    let same = dir.path().join("no-change");
    let branch = replay(&same, &BranchPlan::new("no change", [judged.clone()]));
    assert!(branch.followed().unwrap().reproduced());
    branch.shutdown();
    assert!(Branch::check_reproduction(place.clone(), &same)
        .unwrap()
        .reproduced());

    // And who took part in the judged run is worked out from the same
    // records: each node, as the component and version it was, and the
    // structure it ran under.
    let who: Vec<(String, String, bool, u64, u64)> = run_participants(place, &judged)
        .unwrap()
        .unwrap()
        .into_iter()
        .map(|part| {
            assert_eq!(part.digests, [genesis]);
            assert_eq!(part.failed_activations, 0);
            (
                part.node_id,
                part.component,
                part.judge,
                part.activations,
                part.effect_dispatches,
            )
        })
        .collect();
    assert_eq!(
        who,
        [
            ("writer".to_owned(), "Writer".to_owned(), false, 2, 1),
            ("publisher".to_owned(), "Publisher".to_owned(), false, 1, 0),
            ("critic".to_owned(), "Critic".to_owned(), true, 1, 0),
        ]
    );
}

#[test]
fn test_5_a_stored_sample_of_the_previous_format_is_migrated_by_copy_and_starts_in_the_same_state()
{
    let _clock = at_the_samples_own_time();
    let expected = expected();
    assert_eq!(expected["log_format"], json!(MIGRATES_FROM));
    let untouched = everything_in(&sample_dir());

    // The sample, a store and a branch of it in the format before this
    // one, is migrated by copy: both stores, to places of their own.
    let copy = sample::copy_of_the_sample();
    // The original is untouched, byte for byte, and is still in the old
    // format, which this code will not open.
    assert_eq!(everything_in(&sample_dir()), untouched);
    for store in ["parent", "branch"] {
        assert_eq!(
            store_format(&sample_dir().join(store)).unwrap(),
            Some(MIGRATES_FROM)
        );
        assert_eq!(
            store_format(&copy.path().join(store)).unwrap(),
            Some(FORMAT_VERSION)
        );
        // The copy holds the records the sample held, and they come to
        // the state written beside the sample when it was made.
        assert_eq!(
            written_beside(&copy.path().join(store)),
            expected[store],
            "{store}"
        );
    }
    // The branch still fits its parent: the replay it holds reproduces
    // the parent's recording.
    assert!(
        Branch::check_reproduction(copy.path().join("parent"), copy.path().join("branch"))
            .unwrap()
            .reproduced()
    );

    // A kernel starts on the migrated store, in the state the sample
    // was in.
    let parent_root = copy.path().join("parent");
    let kernel = Kernel::recover(
        &KernelConfig::new(&parent_root),
        sample::components(),
        sample::registry(),
    )
    .unwrap();
    assert_eq!(kernel.fault(), None);
    let mut started_as = Value::Null;
    kernel.wait_until(Duration::ZERO, |model| {
        started_as = facts(model);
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
        assert_eq!(
            started_as[part], expected["parent"]["state"][part],
            "{part}"
        );
    }
    // And goes on from it: the worker is resumed, and does the jobs
    // that were queued.
    kernel.resume_node("worker").unwrap();
    assert!(eventually(|| noted(&kernel, "worker", "done").len() == 4));
    assert_eq!(everything_in(&sample_dir()), untouched);
}

#[test]
fn test_6_a_version_change_keeps_state_mail_and_seats_and_the_new_version_takes_over() {
    let _true_time = sample::by_the_true_time();
    let dir = tempfile::tempdir().unwrap();
    let desk = Desk::default();
    let _answer = AnswerOnDrop(desk.clone());
    let kernel = Kernel::create(
        &KernelConfig::new(dir.path()),
        tellers().with_converter("Teller", "1", "2", n_to_total),
        desk_registry(&desk),
        teller_floor(false),
    )
    .unwrap();
    let count = |said: Value| kernel.send("teller", "count", said).unwrap();
    let seen = || noted(&kernel, "teller", "seen");
    // One count done. Two in hand, each with a question at the desk
    // that version 1 asked. One in the queue.
    let done = count(json!({ "name": "a" }));
    assert_eq!(ended(&kernel, &done), Some(RunStatus::Succeeded));
    let asked = count(json!({ "name": "b", "ask": true }));
    let also_asked = count(json!({ "name": "c", "ask": true }));
    assert!(desk.wait_asked("b") && desk.wait_asked("c"));
    let queued = count(json!({ "name": "d" }));
    assert!(kernel.wait_until(PATIENCE, |model| model.queue("teller").count() == 1));

    let receipt = kernel
        .door()
        .submit(Submission::new(
            tellers().change_to("teller", "Teller", "2").unwrap(),
            "test",
            "version 2",
        ))
        .unwrap();
    assert_eq!(
        (receipt.version, receipt.converted.as_slice()),
        (2, &["teller".to_owned()][..])
    );
    let node = kernel.structure().nodes["teller"].clone();
    assert_eq!(
        (node.version.as_str(), &node.contract),
        ("2", &second_contract())
    );

    // State is kept, and the converter was applied to it.
    assert_eq!(kernel.state("teller", "n"), None);
    assert_eq!(counter(&kernel, "teller", "total"), 3);
    assert_eq!(kernel.state("teller", "converted"), Some(json!(true)));
    assert_eq!(seen(), [json!("v1:a"), json!("v1:b"), json!("v1:c")]);
    // Mail and seats are kept.
    kernel.wait_until(Duration::ZERO, |model| {
        assert_eq!(model.seats("teller").len(), 2);
        assert_eq!(model.queue("teller").count(), 1);
        assert_eq!(model.pending_effects().len(), 2);
        true
    });

    // The result of an effect the old version asked for is handled by
    // the new one, and the next activation is the new behaviour.
    desk.answer("b");
    assert_eq!(ended(&kernel, &asked), Some(RunStatus::Succeeded));
    assert_eq!(ended(&kernel, &queued), Some(RunStatus::Succeeded));
    desk.answer("c");
    assert_eq!(ended(&kernel, &also_asked), Some(RunStatus::Succeeded));
    assert_eq!(
        seen()[3..],
        [json!("v2:told:b"), json!("v2:d"), json!("v2:told:c")]
    );
    assert_eq!(counter(&kernel, "teller", "total"), 4);
    kernel.shutdown();
    // Read from the log, with no converter anywhere, it is the same.
    let model = read_model(dir.path()).unwrap();
    assert_eq!(model.node_state("teller")["total"], json!(4));
    assert_eq!(model.structure().nodes["teller"].version, "2");
}

#[test]
fn test_7_a_version_change_whose_contract_breaks_an_existing_edge_is_refused() {
    let _true_time = sample::by_the_true_time();
    let dir = tempfile::tempdir().unwrap();
    let desk = Desk::default();
    let kernel = Kernel::create(
        &KernelConfig::new(dir.path()),
        tellers(),
        desk_registry(&desk),
        teller_floor(false),
    )
    .unwrap();
    let run = kernel
        .send("teller", "count", json!({ "name": "a", "tally": true }))
        .unwrap();
    assert_eq!(ended(&kernel, &run), Some(RunStatus::Succeeded));
    let before = StoreReader::open(dir.path()).unwrap().read_log().unwrap();

    // Version 3 of the teller sends no tallies, and the teller has an
    // edge to the sink that carries them.
    let refused = kernel.door().submit(Submission::new(
        tellers().change_to("teller", "Teller", "3").unwrap(),
        "test",
        "version 3",
    ));
    match refused {
        Err(ChangeError::Rejected(errors)) => assert!(
            errors.iter().any(|error| matches!(
                error,
                PlanError::Invalid(ValidationError::CarriesNotEmitted {
                    source_id, target, message_type, ..
                }) if source_id == "teller" && target == "sink" && message_type == "tally"
            )),
            "{errors:?}"
        ),
        other => panic!("expected the change to be refused, got {other:?}"),
    }
    // Nothing was changed, and nothing written.
    assert_eq!(kernel.version(), 1);
    assert_eq!(kernel.structure().nodes["teller"].version, "1");
    let after = StoreReader::open(dir.path()).unwrap().read_log().unwrap();
    assert_eq!(after.next_sequence(), before.next_sequence());
    // The teller is as it was, and still sends its tallies.
    let run = kernel
        .send("teller", "count", json!({ "name": "b", "tally": true }))
        .unwrap();
    assert_eq!(ended(&kernel, &run), Some(RunStatus::Succeeded));
    assert!(eventually(|| noted(&kernel, "sink", "tallies").len() == 2));
}

/// How many snapshot files a store has that were cut off in the
/// writing: files under the other name a snapshot is written under,
/// which nothing reads.
fn half_written(store: &Path) -> usize {
    let Ok(entries) = std::fs::read_dir(store.join("snapshots")) else {
        return 0;
    };
    entries
        .filter(|entry| {
            entry
                .as_ref()
                .is_ok_and(|entry| entry.file_name().to_string_lossy().contains(".tmp-"))
        })
        .count()
}

/// A step from one number to a next that looks like chance and is the
/// same every time: where the test chooses to kill.
fn next(seed: &mut u64) -> u64 {
    *seed = seed
        .wrapping_mul(6_364_136_223_846_793_005)
        .wrapping_add(1_442_695_040_888_963_407);
    *seed >> 33
}

#[test]
fn test_8_a_kill_during_a_snapshot_write_or_a_migration_leaves_a_usable_store() {
    const KILLS: u64 = 20;
    let mut seed = 7_u64;
    let true_time = sample::by_the_true_time();

    // Twenty times: a child works and takes snapshots in a loop, and
    // is killed at a moment of the test's choosing. A quarter of the
    // kills are aimed at the write itself, by watching for the file a
    // snapshot is written under before it is renamed. A quarter are
    // aimed at a snapshot in the taking, by a file the child puts down
    // while it takes one. After each, the store must start, and what it
    // starts as must equal a replay of its whole log.
    let dir = tempfile::tempdir().unwrap();
    let store = dir.path().join("store");
    let (mut cut_off, mut began_from_a_snapshot) = (0, 0);
    for round in 0..KILLS {
        let _ = std::fs::remove_file(dir.path().join("working"));
        let _ = std::fs::remove_file(dir.path().join("snapshotting"));
        let before = half_written(&store);
        let mut child = spawn("snapshots", dir.path());
        wait_for(&dir.path().join("working"), &mut child, dir.path());
        match round % 4 {
            // Aimed at the write itself: the moment a snapshot file is
            // there under its other name, not yet whole.
            0 => {
                let deadline = Instant::now() + Duration::from_secs(20);
                while half_written(&store) == before && Instant::now() < deadline {
                    std::thread::sleep(Duration::from_micros(100));
                }
            }
            // Aimed at a snapshot in the taking, some milliseconds in.
            2 => {
                wait_for(&dir.path().join("snapshotting"), &mut child, dir.path());
                std::thread::sleep(Duration::from_micros(next(&mut seed) % 25_000));
            }
            // Soon after the child began work.
            1 => std::thread::sleep(Duration::from_micros(next(&mut seed) % 25_000)),
            // Left longer, so that some snapshots are finished and the
            // next round starts from one.
            _ => std::thread::sleep(Duration::from_micros(next(&mut seed) % 400_000)),
        }
        kill(child);

        let loaded = load(&StoreReader::open(&store).unwrap())
            .unwrap_or_else(|error| panic!("kill {round}: the store does not read: {error}"));
        assert!(
            loaded.model == folded_from_the_first_record(&store),
            "kill {round}: the store does not equal a replay of its whole log"
        );
        let kernel = Kernel::recover(&KernelConfig::new(&store), components(), registry())
            .unwrap_or_else(|error| panic!("kill {round}: the store does not start: {error}"));
        if let Some(position) = loaded.began_from {
            assert_eq!(kernel.started().unwrap().from_snapshot, Some(position));
        }
        assert_eq!(kernel.fault(), None);
        kernel.shutdown();
        // A snapshot that was cut off is a file of another name, which
        // nothing reads.
        cut_off = half_written(&store);
        began_from_a_snapshot += usize::from(loaded.began_from.is_some());
    }
    eprintln!(
        "{cut_off} of {KILLS} kills left a snapshot half written; {} snapshots were finished; after {began_from_a_snapshot} kills the store was read from one",
        list_snapshots(&store).unwrap().len()
    );

    // Twenty times: a child migrates the stored sample to one new
    // place after another, and is killed. After each, the sample is
    // untouched, and every place a migration reached holds a whole
    // store, in the state the sample was in. A place it did not reach
    // holds nothing, and the migration there is simply run again.
    let dir = tempfile::tempdir().unwrap();
    let untouched = everything_in(&sample_dir());
    let expected = expected();
    let mut half_built = 0;
    for round in 0..KILLS {
        let _ = std::fs::remove_file(dir.path().join("working"));
        let _ = std::fs::remove_file(dir.path().join("migrating"));
        let mut child = spawn("migrate", dir.path());
        wait_for(&dir.path().join("migrating"), &mut child, dir.path());
        std::thread::sleep(Duration::from_micros(next(&mut seed) % 30_000));
        kill(child);
        assert_eq!(everything_in(&sample_dir()), untouched, "kill {round}");

        let mut reached = Vec::new();
        for entry in std::fs::read_dir(dir.path()).unwrap() {
            let path = entry.unwrap().path();
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            if name.starts_with("out-") {
                reached.push(path);
            } else if name.starts_with(".out-") {
                // Being built beside its place when the kill came.
                half_built += 1;
                std::fs::remove_dir_all(&path).unwrap();
            }
        }
        assert!(!reached.is_empty() || round == 0 || half_built > 0);
        for path in &reached {
            assert_eq!(
                written_beside(path),
                expected["parent"],
                "kill {round}: {} is not the sample",
                path.display()
            );
        }
        // The place that was being written when the kill came: if the
        // migration did not reach it, it is run again, and does.
        let aimed: u64 = std::fs::read_to_string(dir.path().join("migrating"))
            .unwrap()
            .parse()
            .unwrap();
        let target = dir.path().join(format!("out-{aimed}"));
        if !target.exists() {
            migrate_store(&sample_dir().join("parent"), &target).unwrap();
        }
        assert_eq!(written_beside(&target), expected["parent"], "kill {round}");
        // What the earlier rounds reached is finished with.
        for path in reached {
            if path != target {
                std::fs::remove_dir_all(path).unwrap();
            }
        }
    }
    eprintln!("{half_built} of {KILLS} kills came while a store was being built");
    // One of them starts, as test 5 has a migrated store start.
    let last = std::fs::read_dir(dir.path())
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .find(|path| {
            path.file_name()
                .is_some_and(|name| name.to_string_lossy().starts_with("out-"))
        })
        .unwrap();
    drop(true_time);
    let _clock = at_the_samples_own_time();
    let kernel = Kernel::recover(
        &KernelConfig::new(&last),
        sample::components(),
        sample::registry(),
    )
    .unwrap();
    assert_eq!(kernel.fault(), None);
    kernel.shutdown();

    // In addition: a snapshot cut short at every length, under its own
    // name, as no kill can leave it but a failing disk might. Start-up
    // passes over each and reads the log from its first record.
    let dir = tempfile::tempdir().unwrap();
    let kernel = Kernel::create(
        &KernelConfig::new(dir.path()),
        components(),
        registry(),
        floor(),
    )
    .unwrap();
    let run = job(&kernel, json!({ "name": "a" }));
    assert_eq!(ended(&kernel, &run), Some(RunStatus::Succeeded));
    let taken = kernel.snapshot().unwrap();
    let run = job(&kernel, json!({ "name": "b" }));
    assert_eq!(ended(&kernel, &run), Some(RunStatus::Succeeded));
    kernel.shutdown();
    let whole_file = std::fs::read(&taken.path).unwrap();
    let whole = folded_from_the_first_record(dir.path());
    let reader = StoreReader::open(dir.path()).unwrap();
    assert_eq!(load(&reader).unwrap().began_from, Some(taken.position));
    for length in 0..whole_file.len() {
        std::fs::write(&taken.path, &whole_file[..length]).unwrap();
        let loaded = load(&reader).unwrap();
        assert_eq!(
            loaded.began_from, None,
            "a snapshot of {length} bytes was used"
        );
        assert_eq!(loaded.passed_over.len(), 1);
        assert!(loaded.model == whole, "cut short at {length} bytes");
        // A kernel starts on it too. Not at every length: starting one
        // takes a while.
        if length % 499 == 0 {
            let kernel = recover_plain(dir.path());
            assert_eq!(kernel.started().unwrap().from_snapshot, None);
            assert_eq!(noted(&kernel, "worker", "done"), [json!("a"), json!("b")]);
            kernel.shutdown();
        }
    }
    // Whole again, it is used again.
    std::fs::write(&taken.path, &whole_file).unwrap();
    assert_eq!(load(&reader).unwrap().began_from, Some(taken.position));
}

fn recover_plain(root: &Path) -> Kernel {
    Kernel::recover(&KernelConfig::new(root), components(), registry()).unwrap()
}
