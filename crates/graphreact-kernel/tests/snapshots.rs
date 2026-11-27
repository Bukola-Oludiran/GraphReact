//! Snapshots: the kernel's whole model at a place in the log, written
//! beside the log by a reader, and what start-up does with them.

mod support;

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use graphreact_kernel::snapshot::load;
use graphreact_kernel::{
    list_snapshots, read_model, write_snapshot, Changeset, Components, Kernel, KernelConfig,
    KernelError, Model, Structure, Submission,
};
use graphreact_persistence::{
    EffectAdapterRegistry, Measure, RunId, RunStatus, RuntimeRecordV1, ScoreSubject, StoreReader,
};
use serde_json::{json, Value};
use support::{
    copy_dir, crew_floor, crew_with, eventually, everything_in, last_segment, noted, with_caller,
    Desk, Flaky, Gate, PATIENCE,
};

/// Ten years, in milliseconds.
const TEN_YEARS_MS: u64 = 10 * 365 * 24 * 60 * 60 * 1_000;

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

fn create(root: &Path) -> Kernel {
    Kernel::create(&KernelConfig::new(root), components(), registry(), floor()).unwrap()
}

fn recover(root: &Path) -> Kernel {
    Kernel::recover(&KernelConfig::new(root), components(), registry()).unwrap()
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
fn settled(kernel: &Kernel) -> usize {
    let mut records = kernel.log().unwrap().len();
    loop {
        std::thread::sleep(Duration::from_millis(300));
        let now = kernel.log().unwrap().len();
        if now == records {
            return records;
        }
        records = now;
    }
}

/// Fill a store with something of everything the model keeps: a timer
/// armed and its seat taken, mail queued behind it, a send waiting to
/// leave, a call between attempts, a paused node with a message, a
/// change to the structure with what it cost, a score, and set-aside
/// messages.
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
    // The worker's one seat is taken by a job with a timer ten years
    // off, two more wait in its queue, and a job the feeder sends waits
    // to leave the feeder.
    job(kernel, json!({ "name": "napper", "nap_ms": TEN_YEARS_MS }));
    assert!(eventually(|| noted(kernel, "worker", "done").len() == 2));
    job(kernel, json!({ "name": "queued-1" }));
    job(kernel, json!({ "name": "queued-2" }));
    kernel
        .send("feeder", "feed", json!({ "name": "waiting" }))
        .unwrap();
    assert!(kernel.wait_until(PATIENCE, |model| model.waiting_sends().count() == 1));
    // A call whose first attempt failed, with the next ten years off.
    kernel
        .send(
            "caller",
            "call",
            json!({ "name": "r", "fail": 1, "attempts": 3, "wait_ms": TEN_YEARS_MS }),
        )
        .unwrap();
    assert!(eventually(|| kernel.log().unwrap().iter().any(|record| {
        matches!(record, RuntimeRecordV1::EffectAttemptFailed { .. })
    })));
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
    // The caller's one seat is taken, so this waits in its queue.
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

/// The store read from its first record, whatever snapshots it has: a
/// copy of it with the snapshots taken out.
fn folded_from_the_first_record(root: &Path) -> Model {
    let dir = tempfile::tempdir().unwrap();
    copy_dir(root, dir.path());
    let snapshots = dir.path().join("snapshots");
    if snapshots.exists() {
        std::fs::remove_dir_all(&snapshots).unwrap();
    }
    let loaded = load(&StoreReader::open(dir.path()).unwrap()).unwrap();
    assert_eq!(loaded.began_from, None);
    loaded.model
}

fn records_in(root: &Path) -> u64 {
    StoreReader::open(root)
        .unwrap()
        .read_log()
        .unwrap()
        .next_sequence()
}

#[test]
fn a_store_read_from_a_snapshot_and_what_follows_is_the_store_read_from_its_first_record() {
    let dir = tempfile::tempdir().unwrap();
    let kernel = create(dir.path());
    fill(&kernel);
    settled(&kernel);
    let taken = kernel.snapshot().unwrap();
    assert_eq!(taken.position, records_in(dir.path()));
    assert_eq!(
        taken.began_from, None,
        "there was no snapshot to begin from"
    );
    assert_eq!(taken.records_applied, taken.position);
    assert!(taken.model_bytes > 0 && taken.file_bytes > taken.model_bytes);
    assert_eq!(
        std::fs::metadata(&taken.path).unwrap().len(),
        taken.file_bytes
    );
    more(&kernel);
    settled(&kernel);
    kernel.shutdown();
    let total = records_in(dir.path());
    assert!(total > taken.position, "records were written after it");

    // Read as a kernel reads it on starting: from the snapshot, and the
    // records after it. It is the same model as the whole log gives,
    // field for field.
    let loaded = load(&StoreReader::open(dir.path()).unwrap()).unwrap();
    assert_eq!(loaded.began_from, Some(taken.position));
    assert_eq!(loaded.records_applied, total - taken.position);
    assert_eq!(loaded.position, total);
    assert_eq!(loaded.passed_over, Vec::new());
    let whole = folded_from_the_first_record(dir.path());
    assert!(loaded.model == whole, "the two readings differ");
    // And it is not a model with nothing in it: there is mail queued,
    // seats are taken, a send waits to leave, a timer is armed, a call
    // waits between attempts, and budget has been spent.
    let model = &loaded.model;
    assert_eq!(model.queue("worker").count(), 2);
    assert_eq!(model.seats("worker").len(), 1);
    assert_eq!(model.seats("caller").len(), 1);
    assert_eq!(model.waiting_sends().count(), 1);
    assert_eq!(model.pending_effects().len(), 2);
    assert!(model
        .pending_effects()
        .values()
        .any(|pending| pending.due_at_ms.is_some() && pending.dispatched));
    assert!(model
        .pending_effects()
        .values()
        .any(|pending| pending.retry_at_ms.is_some() && pending.attempt == 2));
    assert_eq!(model.version(), 2);
    assert_eq!(model.balance("lead"), Some(4));
    assert_eq!(model.dead_letters().len(), 3);
    assert_eq!(model.scores().len(), 1);
    assert_eq!(
        model.host_hold("lead"),
        graphreact_kernel::HostHold::Draining
    );
    // `read_model` reads it the same way.
    assert!(read_model(dir.path()).unwrap() == whole);

    // A kernel started on it begins from the snapshot, and says so.
    let kernel = recover(dir.path());
    let started = kernel.started().unwrap();
    assert_eq!(started.from_snapshot, Some(taken.position));
    assert_eq!(started.records_applied, total - taken.position);
    assert_eq!(kernel.fault(), None);
    // It goes on from there: the feeder's send is still waiting, and
    // gets in when the worker's queue has room.
    assert!(kernel.wait_until(Duration::ZERO, |model| model.waiting_sends().count() == 1));
    kernel.shutdown();

    // A second snapshot begins from the first, and reads only what came
    // after it.
    let second = write_snapshot(dir.path()).unwrap();
    assert_eq!(second.began_from, Some(taken.position));
    assert!(second.position > total, "the restart wrote a record");
    assert_eq!(second.records_applied, second.position - taken.position);
    let positions: Vec<u64> = list_snapshots(dir.path())
        .unwrap()
        .iter()
        .map(|snapshot| snapshot.position)
        .collect();
    assert_eq!(positions, [taken.position, second.position]);
    let loaded = load(&StoreReader::open(dir.path()).unwrap()).unwrap();
    assert_eq!(
        (loaded.began_from, loaded.records_applied),
        (Some(second.position), 0)
    );
    assert!(loaded.model == folded_from_the_first_record(dir.path()));
}

#[test]
fn taking_a_snapshot_adds_one_file_to_the_store_and_changes_nothing_else() {
    let dir = tempfile::tempdir().unwrap();
    let kernel = create(dir.path());
    fill(&kernel);
    settled(&kernel);
    kernel.shutdown();
    let before = everything_in(dir.path());

    // By a reader: no kernel is running, and none is needed.
    let taken = write_snapshot(dir.path()).unwrap();
    let after = everything_in(dir.path());
    let added: Vec<&PathBuf> = after
        .keys()
        .filter(|path| !before.contains_key(*path))
        .collect();
    assert_eq!(added, [&taken.path]);
    assert!(taken.path.starts_with(dir.path().join("snapshots")));
    for (path, bytes) in &before {
        assert_eq!(after.get(path), Some(bytes), "{} changed", path.display());
    }
    // No file of another name is left beside it.
    let beside: Vec<PathBuf> = std::fs::read_dir(dir.path().join("snapshots"))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect();
    assert_eq!(beside, std::slice::from_ref(&taken.path));

    // Taken again with nothing new in the log, it is the same snapshot
    // at the same place: one file still.
    let again = write_snapshot(dir.path()).unwrap();
    assert_eq!((again.position, &again.path), (taken.position, &taken.path));
    assert_eq!(again.began_from, Some(taken.position));
    assert_eq!(list_snapshots(dir.path()).unwrap().len(), 1);

    // A store that was only ever copied has no lock file and may have no
    // snapshot directory. A snapshot of it makes the directory and the
    // file, and still no lock.
    let copy = tempfile::tempdir().unwrap();
    for part in ["segments", "bundles"] {
        copy_dir(&dir.path().join(part), &copy.path().join(part));
    }
    let taken = write_snapshot(copy.path()).unwrap();
    assert!(taken.path.exists());
    assert!(!copy.path().join("writer.lock").exists());
    assert!(read_model(copy.path()).unwrap() == read_model(dir.path()).unwrap());
}

#[test]
fn a_snapshot_taken_while_the_kernel_runs_does_not_hold_it_up() {
    let dir = tempfile::tempdir().unwrap();
    let kernel = create(dir.path());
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
    std::thread::scope(|scope| {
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
        // Snapshots, one after another, until one is seen to have been
        // taken while the kernel wrote: a record whose stamp falls
        // strictly inside the time the snapshot took. The kernel stamps
        // a record under its lock, so a snapshot that held the kernel up
        // would have no such record.
        let mut during = None;
        let mut taken = Vec::new();
        for _ in 0..400 {
            let began = now_ms();
            let snapshot = kernel.snapshot().unwrap();
            let finished = now_ms();
            taken.push(snapshot.clone());
            let log = StoreReader::open(dir.path()).unwrap().read_log().unwrap();
            let stamped_inside = log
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
            if stamped_inside > 0 {
                during = Some((snapshot, stamped_inside));
                break;
            }
        }
        stop.store(true, Ordering::SeqCst);
        let jobs = working.join().unwrap();
        let (snapshot, stamped_inside) =
            during.expect("no snapshot was taken while the kernel wrote a record");
        assert!(stamped_inside > 0 && jobs > 0);
        // The log went on past where that snapshot stands.
        assert!(records_in(dir.path()) > snapshot.position);
        // Every snapshot taken along the way is whole, and each later
        // one begins from an earlier one.
        assert!(taken.len() >= 2 || taken[0].began_from.is_none());
        for later in &taken[1..] {
            assert!(later.began_from.is_some());
        }
    });
    assert_eq!(kernel.fault(), None);
    kernel.shutdown();
    // Whatever the newest snapshot is, the store read from it is the
    // store read from its first record.
    let loaded = load(&StoreReader::open(dir.path()).unwrap()).unwrap();
    assert!(loaded.began_from.is_some());
    assert_eq!(loaded.passed_over, Vec::new());
    assert!(loaded.model == folded_from_the_first_record(dir.path()));
}

#[test]
fn a_snapshot_that_cannot_be_used_is_passed_over_for_an_older_one_and_then_for_the_whole_log() {
    let dir = tempfile::tempdir().unwrap();
    let kernel = create(dir.path());
    fill(&kernel);
    settled(&kernel);
    let first = kernel.snapshot().unwrap();
    more(&kernel);
    settled(&kernel);
    let second = kernel.snapshot().unwrap();
    let after = kernel
        .send("stranger", "resume", json!({ "node": "nobody" }))
        .unwrap();
    assert_eq!(ended(&kernel, &after), Some(RunStatus::Succeeded));
    settled(&kernel);
    kernel.shutdown();
    let whole = folded_from_the_first_record(dir.path());
    let read = || load(&StoreReader::open(dir.path()).unwrap()).unwrap();
    assert_eq!(read().began_from, Some(second.position));

    // The newer one is cut short, as a write that was cut off under its
    // final name would leave it. The older one is used.
    let bytes = std::fs::read(&second.path).unwrap();
    std::fs::write(&second.path, &bytes[..bytes.len() / 2]).unwrap();
    let loaded = read();
    assert_eq!(loaded.began_from, Some(first.position));
    assert_eq!(loaded.passed_over.len(), 1);
    assert_eq!(loaded.passed_over[0].0, second.position);
    assert!(
        loaded.passed_over[0].1.contains("cut short"),
        "{:?}",
        loaded.passed_over
    );
    assert!(loaded.model == whole);

    // The older one is spoiled too. The log is read from its first
    // record, and both are named as passed over, newest first.
    let mut spoiled = std::fs::read(&first.path).unwrap();
    let middle = spoiled.len() / 2;
    spoiled[middle] ^= 0xff;
    std::fs::write(&first.path, &spoiled).unwrap();
    let loaded = read();
    assert_eq!(loaded.began_from, None);
    let passed: Vec<u64> = loaded
        .passed_over
        .iter()
        .map(|(position, _)| *position)
        .collect();
    assert_eq!(passed, [second.position, first.position]);
    assert!(
        loaded.passed_over[1].1.contains("checksum"),
        "{:?}",
        loaded.passed_over
    );
    assert!(loaded.model == whole);

    // A kernel starts all the same, and says what it passed over.
    let kernel = recover(dir.path());
    let started = kernel.started().unwrap();
    assert_eq!(started.from_snapshot, None);
    assert_eq!(started.passed_over.len(), 2);
    assert_eq!(kernel.fault(), None);
    // A new snapshot is taken past the two bad ones, and is used.
    let third = kernel.snapshot().unwrap();
    kernel.shutdown();
    let loaded = read();
    assert_eq!(loaded.began_from, Some(third.position));
    assert_eq!(loaded.passed_over, Vec::new());

    // Files in the snapshot directory that are not the kernel's
    // snapshots are not looked at: one a writer was cut off in the
    // middle of, under its other name, and anything else.
    let snapshots = dir.path().join("snapshots");
    std::fs::write(
        snapshots.join("kernel-00000000000000000099.tmp-abc"),
        b"half",
    )
    .unwrap();
    std::fs::write(snapshots.join("notes.txt"), b"mine").unwrap();
    assert_eq!(list_snapshots(dir.path()).unwrap().len(), 3);
    assert_eq!(read().began_from, Some(third.position));
}

#[test]
fn a_snapshot_taken_after_a_record_the_log_then_lost_is_not_used() {
    let dir = tempfile::tempdir().unwrap();
    let kernel = create(dir.path());
    let first = job(&kernel, json!({ "name": "a" }));
    assert_eq!(ended(&kernel, &first), Some(RunStatus::Succeeded));
    let second = job(&kernel, json!({ "name": "b" }));
    assert_eq!(ended(&kernel, &second), Some(RunStatus::Succeeded));
    kernel.shutdown();
    let taken = write_snapshot(dir.path()).unwrap();
    assert_eq!(taken.position, 4);

    // The log loses its last record, as a machine that goes down before
    // the record reached the disk loses it: the snapshot read it, and
    // the disk never had it.
    let log = StoreReader::open(dir.path()).unwrap().read_log().unwrap();
    let kept = log.prefix_bytes(3).unwrap().len();
    let segment = last_segment(dir.path());
    let bytes = std::fs::read(&segment).unwrap();
    std::fs::write(&segment, &bytes[..kept]).unwrap();

    // The store now ends before the snapshot does. The snapshot is
    // passed over, and the store read from its first record.
    let loaded = load(&StoreReader::open(dir.path()).unwrap()).unwrap();
    assert_eq!(loaded.began_from, None);
    assert_eq!(loaded.position, 3);
    assert_eq!(loaded.passed_over.len(), 1);
    assert!(
        loaded.passed_over[0]
            .1
            .contains("is not the record it was taken after"),
        "{:?}",
        loaded.passed_over
    );

    // A kernel starts, finishes the job whose last record was lost, and
    // goes on. The log is now longer than the snapshot again, with
    // other records where the snapshot's last ones were.
    let kernel = recover(dir.path());
    assert_eq!(kernel.started().unwrap().from_snapshot, None);
    assert_eq!(ended(&kernel, &second), Some(RunStatus::Succeeded));
    let third = job(&kernel, json!({ "name": "c" }));
    assert_eq!(ended(&kernel, &third), Some(RunStatus::Succeeded));
    kernel.shutdown();
    assert!(records_in(dir.path()) > taken.position);
    // The snapshot is still not used: the record it was taken after is
    // not the record the log has at that place.
    let loaded = load(&StoreReader::open(dir.path()).unwrap()).unwrap();
    assert_eq!(loaded.began_from, None);
    assert_eq!(loaded.passed_over.len(), 1);
    assert_eq!(
        noted_in(&loaded.model, "done"),
        [json!("a"), json!("b"), json!("c")]
    );
    assert!(loaded.model == folded_from_the_first_record(dir.path()));
}

fn noted_in(model: &Model, key: &str) -> Vec<Value> {
    model
        .node_state("worker")
        .get(key)
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default()
}

#[test]
fn a_snapshot_of_a_store_with_a_record_cut_short_at_its_end_holds_the_whole_records() {
    let dir = tempfile::tempdir().unwrap();
    let kernel = create(dir.path());
    let run = job(&kernel, json!({ "name": "a" }));
    assert_eq!(ended(&kernel, &run), Some(RunStatus::Succeeded));
    kernel.shutdown();
    // What a crash in the middle of a write leaves.
    let segment = last_segment(dir.path());
    let mut bytes = std::fs::read(&segment).unwrap();
    bytes.extend_from_slice(b"GRXLOG01 and then the power went");
    std::fs::write(&segment, &bytes).unwrap();

    let taken = write_snapshot(dir.path()).unwrap();
    assert_eq!(taken.position, 2);
    // The reader cut nothing off.
    assert_eq!(std::fs::read(&segment).unwrap(), bytes);
    // A kernel then opens the store, cuts the torn record off, and
    // starts from the snapshot.
    let kernel = recover(dir.path());
    assert_eq!(kernel.started().unwrap().from_snapshot, Some(2));
    let next = job(&kernel, json!({ "name": "b" }));
    assert_eq!(ended(&kernel, &next), Some(RunStatus::Succeeded));
    assert_eq!(noted(&kernel, "worker", "done"), [json!("a"), json!("b")]);
}

#[test]
fn a_store_with_the_old_runtimes_kind_of_snapshot_is_still_refused() {
    let dir = tempfile::tempdir().unwrap();
    let kernel = create(dir.path());
    kernel.shutdown();
    // The old runtime's pointer file is what says a store has one.
    std::fs::write(dir.path().join("snapshot.current"), "0\nold.grxsnap\n").unwrap();
    assert!(matches!(
        read_model(dir.path()),
        Err(KernelError::SnapshotUnsupported)
    ));
    assert!(matches!(
        write_snapshot(dir.path()),
        Err(KernelError::SnapshotUnsupported)
    ));
    assert!(matches!(
        Kernel::recover(&KernelConfig::new(dir.path()), components(), registry()),
        Err(KernelError::SnapshotUnsupported)
    ));
}

#[test]
fn a_snapshot_taken_further_on_than_the_log_now_reaches_is_passed_over_for_one_it_does_reach() {
    let dir = tempfile::tempdir().unwrap();
    let kernel = create(dir.path());
    let first = job(&kernel, json!({ "name": "a" }));
    assert_eq!(ended(&kernel, &first), Some(RunStatus::Succeeded));
    let early = kernel.snapshot().unwrap();
    for name in ["b", "c"] {
        let run = job(&kernel, json!({ "name": name }));
        assert_eq!(ended(&kernel, &run), Some(RunStatus::Succeeded));
    }
    kernel.shutdown();
    let late = write_snapshot(dir.path()).unwrap();
    assert!(late.position >= early.position + 4);

    // The log loses all but one of the records after the early
    // snapshot. It now ends well short of the record the late snapshot
    // was taken after.
    let kept_records = early.position + 1;
    let log = StoreReader::open(dir.path()).unwrap().read_log().unwrap();
    let kept = log
        .prefix_bytes(usize::try_from(kept_records).unwrap())
        .unwrap()
        .len();
    let segment = last_segment(dir.path());
    let bytes = std::fs::read(&segment).unwrap();
    std::fs::write(&segment, &bytes[..kept]).unwrap();

    // The late snapshot is passed over, and the reason says how far the
    // log goes now. The early one is used, with the one record after it.
    let loaded = load(&StoreReader::open(dir.path()).unwrap()).unwrap();
    assert_eq!(loaded.began_from, Some(early.position));
    assert_eq!((loaded.position, loaded.records_applied), (kept_records, 1));
    assert_eq!(
        loaded.passed_over,
        [(
            late.position,
            format!(
                "the log holds {kept_records} records now, and it was taken after record {}",
                late.position - 1
            )
        )]
    );
    assert!(loaded.model == folded_from_the_first_record(dir.path()));

    // A kernel starts from the early one, and says what it passed over.
    let kernel = recover(dir.path());
    let started = kernel.started().unwrap();
    assert_eq!(started.from_snapshot, Some(early.position));
    assert_eq!(started.passed_over.len(), 1);
    assert_eq!(kernel.fault(), None);
    kernel.shutdown();
}

#[test]
fn a_store_started_from_a_snapshot_must_still_hold_the_structure_its_log_arrives_at() {
    let dir = tempfile::tempdir().unwrap();
    let kernel = create(dir.path());
    kernel
        .door()
        .submit(Submission::new(
            Changeset::new().set_queue_limit("worker", 9),
            "test",
            "more room",
        ))
        .unwrap();
    let current = kernel.digest();
    let run = job(&kernel, json!({ "name": "a" }));
    assert_eq!(ended(&kernel, &run), Some(RunStatus::Succeeded));
    kernel.shutdown();
    let taken = write_snapshot(dir.path()).unwrap();
    let read = || load(&StoreReader::open(dir.path()).unwrap());
    assert_eq!(read().unwrap().began_from, Some(taken.position));

    // The stored structure of the version the store is at goes missing.
    // The snapshot holds that structure, and is not taken in its place:
    // a store that starts from a snapshot is checked as one that starts
    // from its first record is.
    std::fs::remove_file(
        dir.path()
            .join("bundles")
            .join(format!("{}.grxbundle", current.hex())),
    )
    .unwrap();
    assert!(matches!(
        read(),
        Err(KernelError::LineageBroken { version: 2 })
    ));
    assert!(matches!(
        Kernel::recover(&KernelConfig::new(dir.path()), components(), registry()),
        Err(KernelError::LineageBroken { version: 2 })
    ));
    // Nor is another snapshot taken of it.
    assert!(matches!(
        write_snapshot(dir.path()),
        Err(KernelError::LineageBroken { version: 2 })
    ));
    assert_eq!(list_snapshots(dir.path()).unwrap().len(), 1);
}

#[cfg(unix)]
#[test]
fn a_snapshot_is_moved_into_place_whole_and_never_written_into_where_one_stands() {
    use std::os::unix::fs::MetadataExt;

    let dir = tempfile::tempdir().unwrap();
    let kernel = create(dir.path());
    for name in ["a", "b", "c", "d", "e", "f"] {
        let run = job(&kernel, json!({ "name": name }));
        assert_eq!(ended(&kernel, &run), Some(RunStatus::Succeeded));
    }
    kernel.shutdown();
    let first = write_snapshot(dir.path()).unwrap();
    // Something has the file open: a reader part-way through it. A
    // second name for the same file stands for that reader here.
    let held = dir.path().join("held");
    std::fs::hard_link(&first.path, &held).unwrap();
    let before = std::fs::read(&held).unwrap();
    let file_at = |path: &Path| std::fs::metadata(path).unwrap().ino();
    assert_eq!(file_at(&first.path), file_at(&held));

    // A snapshot is taken again at the same place in the log, so under
    // the same name. The name now leads to another file, written
    // somewhere else and moved into place. The file that stood there
    // was not written into: whoever has it still has all of it.
    let again = write_snapshot(dir.path()).unwrap();
    assert_eq!(again.path, first.path);
    assert_ne!(file_at(&again.path), file_at(&held));
    assert_eq!(std::fs::read(&held).unwrap(), before);
    // The new file holds the same model, and is as long. It need not be
    // the same bytes: the model's tables are written in whatever order
    // they come.
    assert_eq!(
        (again.position, again.model_bytes, again.file_bytes),
        (first.position, first.model_bytes, first.file_bytes)
    );
    let loaded = load(&StoreReader::open(dir.path()).unwrap()).unwrap();
    assert_eq!(loaded.began_from, Some(again.position));
    assert!(loaded.model == folded_from_the_first_record(dir.path()));
    // And nothing of another name is left beside it.
    let beside: Vec<PathBuf> = std::fs::read_dir(dir.path().join("snapshots"))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect();
    assert_eq!(beside, [again.path]);
}
