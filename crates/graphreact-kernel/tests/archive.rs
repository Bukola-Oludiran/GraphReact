//! Archiving: segments of the log that the store can start without are
//! moved aside, never deleted, and what was in them stays readable.

mod support;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use graphreact_kernel::{
    compare, flow_view, read_model, run_participants, Branch, BranchError, BranchPlan, Kernel,
    KernelConfig, KernelError, ResendError, StorePlace,
};
use graphreact_persistence::{
    DurableEffectAdapter, EffectAdapterRegistry, PersistenceError, RunId, RunStatus,
    RuntimeRecordV1, StoreReader,
};
use serde_json::{json, Value};
use support::{
    add_editor, crew, crew_floor, desk_registry, models, noted, studio, studio_floor, Desk,
    FakeModel, PATIENCE,
};

/// A store whose log begins a new segment at every commit, so that a
/// handful of runs makes many segments.
fn config(root: &Path) -> KernelConfig {
    KernelConfig::new(root).with_segment_target(1)
}

fn studio_kernel(root: &Path) -> Kernel {
    let components = studio();
    Kernel::create(
        &config(root),
        components.clone(),
        models(Arc::new(FakeModel::default())),
        studio_floor(&components),
    )
    .unwrap()
}

fn studio_again(config: &KernelConfig) -> Result<Kernel, KernelError> {
    Kernel::recover(config, studio(), models(Arc::new(FakeModel::default())))
}

fn ended(kernel: &Kernel, run: &RunId) -> Option<RunStatus> {
    assert!(kernel.wait_until(PATIENCE, |model| {
        model.run_status(run).is_some_and(RunStatus::is_terminal)
    }));
    kernel.run_status(run)
}

/// A run through the studio: written, published, and scored by the
/// critic.
fn brief(kernel: &Kernel, topic: &str) -> RunId {
    let run = kernel
        .send("writer", "brief", json!({ "topic": topic }))
        .unwrap();
    assert_eq!(ended(kernel, &run), Some(RunStatus::Succeeded));
    run
}

/// Every segment file under a directory of a store, by name, with its
/// bytes.
fn segments_in(dir: &Path) -> BTreeMap<String, Vec<u8>> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return BTreeMap::new();
    };
    entries
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "grxlog"))
        .map(|path| {
            (
                path.file_name().unwrap().to_string_lossy().into_owned(),
                std::fs::read(&path).unwrap(),
            )
        })
        .collect()
}

fn live(root: &Path) -> BTreeMap<String, Vec<u8>> {
    segments_in(&root.join("segments"))
}

fn archived(root: &Path) -> BTreeMap<String, Vec<u8>> {
    segments_in(&root.join("archive"))
}

/// The sequence of the first record in a segment, from its name.
fn first_of(name: &str) -> u64 {
    name.trim_end_matches(".grxlog").parse().unwrap()
}

/// Move a store's archive directory somewhere else, as a host does that
/// wants the space.
fn move_archive_away(root: &Path, elsewhere: &Path) -> PathBuf {
    let away = elsewhere.join("old-segments");
    std::fs::rename(root.join("archive"), &away).unwrap();
    away
}

#[test]
fn segments_are_archived_only_behind_a_snapshot_that_reads_back_and_nothing_is_deleted() {
    let dir = tempfile::tempdir().unwrap();
    let kernel = studio_kernel(dir.path());
    for topic in ["a", "b", "c"] {
        brief(&kernel, topic);
    }
    assert!(live(dir.path()).len() > 15, "one segment to a commit");

    // With no snapshot, nothing is archived: the store could not start
    // without the segments that would go.
    match kernel.archive() {
        Err(KernelError::NoSnapshot(passed_over)) => assert_eq!(passed_over, Vec::new()),
        other => panic!("expected nothing to be archived, got {other:?}"),
    }
    assert_eq!(archived(dir.path()).len(), 0);
    assert!(!dir.path().join("archive").exists());

    let first = kernel.snapshot().unwrap();
    brief(&kernel, "d");
    let second = kernel.snapshot().unwrap();
    brief(&kernel, "e");
    let before = live(dir.path());

    // The newer snapshot is cut short. It cannot be read back, so it
    // stands in for nothing: only what the older one stands in for goes.
    let whole = std::fs::read(&second.path).unwrap();
    std::fs::write(&second.path, &whole[..whole.len() - 3]).unwrap();
    let report = kernel.archive().unwrap();
    assert_eq!(report.snapshot_position, first.position);
    assert_eq!(report.passed_over.len(), 1);
    assert_eq!(report.passed_over[0].0, second.position);
    // Every segment whose records all come before the record the
    // snapshot was taken after is moved, and no other. That record's own
    // segment stays: the snapshot is checked against it whenever it is
    // used.
    let kept_from = first.position - 1;
    let moved = archived(dir.path());
    assert_eq!(moved.len() as u64, kept_from);
    assert_eq!(moved.len(), report.moved.len());
    assert!(moved.keys().all(|name| first_of(name) < kept_from));
    assert!(live(dir.path())
        .keys()
        .all(|name| first_of(name) >= kept_from));
    // Moved, not deleted or changed: every segment there was is in one
    // place or the other, byte for byte.
    let mut after = live(dir.path());
    after.extend(moved);
    assert_eq!(after, before);

    // The newer snapshot is made whole again. Now it reads back, and
    // what it stands in for goes too.
    std::fs::write(&second.path, &whole).unwrap();
    let report = kernel.archive().unwrap();
    assert_eq!(report.snapshot_position, second.position);
    assert_eq!(report.passed_over, Vec::new());
    assert_eq!(archived(dir.path()).len() as u64, second.position - 1);
    // Asked again, there is nothing more to move.
    assert_eq!(kernel.archive().unwrap().moved, Vec::new());

    // The last segment is the one being written to, and is never moved,
    // though a snapshot stands in for every record in it. Here it is
    // also the one that holds the record the snapshot was taken after.
    let third = kernel.snapshot().unwrap();
    assert_eq!(third.position, before.len() as u64);
    kernel.archive().unwrap();
    assert_eq!(live(dir.path()).len(), 1);
    let mut after = live(dir.path());
    after.extend(archived(dir.path()));
    assert_eq!(after, before);

    // The kernel goes on, and with the archive where it was put the
    // whole log still reads.
    let run = brief(&kernel, "f");
    assert_eq!(kernel.run_status(&run), Some(RunStatus::Succeeded));
    assert!(kernel.log().unwrap().len() > before.len());
    assert_eq!(kernel.fault(), None);
}

#[test]
fn a_kernel_starts_with_its_old_segments_archived_and_taken_away() {
    let dir = tempfile::tempdir().unwrap();
    let elsewhere = tempfile::tempdir().unwrap();
    let kernel = studio_kernel(dir.path());
    let early = brief(&kernel, "a");
    brief(&kernel, "b");
    let taken = kernel.snapshot().unwrap();
    let later = brief(&kernel, "c");
    let report = kernel.archive().unwrap();
    assert_eq!(report.moved.len() as u64, taken.position - 1);
    kernel.shutdown();
    let with_everything = read_model(dir.path()).unwrap();
    let records = StoreReader::open(dir.path())
        .unwrap()
        .read_log()
        .unwrap()
        .next_sequence();

    // The host takes the archive away. What the store needs to start is
    // still in it: the snapshot, and the segments after it.
    let away = move_archive_away(dir.path(), elsewhere.path());
    let read = StoreReader::open(dir.path()).unwrap().read_log().unwrap();
    assert_eq!(read.first_sequence, taken.position - 1);
    assert!(read_model(dir.path()).unwrap() == with_everything);
    assert_eq!(
        flow_view(dir.path()).unwrap(),
        graphreact_kernel::FlowView::of(&with_everything)
    );
    // Comparing reads a store the same way, so it still can.
    assert_eq!(compare([dir.path()]).unwrap().groups.len(), 1);

    let kernel = studio_again(&config(dir.path())).unwrap();
    let started = kernel.started().unwrap();
    assert_eq!(started.from_snapshot, Some(taken.position));
    assert_eq!(started.records_applied, records - taken.position);
    for run in [&early, &later] {
        assert_eq!(kernel.run_status(run), Some(RunStatus::Succeeded));
    }
    assert_eq!(kernel.scores().len(), 3);
    // It goes on working.
    brief(&kernel, "d");
    assert_eq!(kernel.fault(), None);
    // The whole log cannot be read here, and the error says which
    // records are not to be found.
    assert!(matches!(
        kernel.log(),
        Err(KernelError::Persistence(PersistenceError::MissingRecords { from: 0, before }))
            if before == taken.position - 1
    ));
    kernel.shutdown();

    // If the snapshot is then lost as well, the store cannot start, and
    // the error says what is missing and what was passed over.
    let whole = std::fs::read(&taken.path).unwrap();
    std::fs::write(&taken.path, &whole[..whole.len() / 2]).unwrap();
    let refused = studio_again(&config(dir.path())).err().unwrap();
    match &refused {
        KernelError::LogIncomplete {
            first_available,
            passed_over,
        } => {
            assert_eq!(*first_available, taken.position - 1);
            assert_eq!(passed_over.len(), 1);
            assert_eq!(passed_over[0].0, taken.position);
        }
        other => panic!("expected the log to be incomplete, got {other:?}"),
    }
    let said = refused.to_string();
    assert!(
        said.contains(&format!("records before {}", taken.position - 1)),
        "{said}"
    );
    assert!(said.contains("was passed over"), "{said}");
    assert!(matches!(
        read_model(dir.path()),
        Err(KernelError::LogIncomplete { .. })
    ));

    // Told where the archive went, it starts from the first record.
    let kernel = studio_again(&config(dir.path()).with_archive(&away)).unwrap();
    let started = kernel.started().unwrap();
    assert_eq!(started.from_snapshot, None);
    assert_eq!(started.passed_over.len(), 1);
    assert_eq!(kernel.scores().len(), 4);
    assert!(kernel.log().unwrap().len() as u64 > records);
    // So does a reader.
    let place = StorePlace::new(dir.path()).with_archive(&away);
    assert_eq!(read_model(place).unwrap().scores().len(), 4);
}

#[test]
fn a_kernel_told_where_its_archive_went_archives_again_and_all_of_the_log_is_still_found() {
    let dir = tempfile::tempdir().unwrap();
    let elsewhere = tempfile::tempdir().unwrap();
    let kernel = studio_kernel(dir.path());
    let early = brief(&kernel, "a");
    kernel.snapshot().unwrap();
    brief(&kernel, "b");
    assert!(!kernel.archive().unwrap().moved.is_empty());
    kernel.shutdown();

    // The host takes the archive away, and tells the kernel where.
    let away = move_archive_away(dir.path(), elsewhere.path());
    let taken_away = segments_in(&away);
    let told = config(dir.path()).with_archive(&away);
    let kernel = studio_again(&told).unwrap();
    brief(&kernel, "c");
    let second = kernel.snapshot().unwrap();
    brief(&kernel, "d");

    // It archives again. The segments go into the store's own archive
    // directory, as they did before: a move within the store, so each
    // is whole in one place or the other. The place the host took the
    // first lot to is not written to.
    let report = kernel.archive().unwrap();
    assert_eq!(report.snapshot_position, second.position);
    assert!(!report.moved.is_empty());
    assert!(report
        .moved
        .iter()
        .all(|segment| segment.path.starts_with(dir.path().join("archive"))));
    assert_eq!(archived(dir.path()).len(), report.moved.len());
    assert_eq!(segments_in(&away), taken_away);

    // The log is in three places now: where the host took the first
    // lot, the store's own archive, and its live segments. A kernel
    // told of the first reads all of it.
    let records = kernel.log().unwrap().len() as u64;
    kernel.shutdown();
    // So does a reader told the same, and nothing is read twice.
    let reader = StoreReader::open(dir.path()).unwrap().with_archive(&away);
    let read = reader.read_log().unwrap();
    assert_eq!((read.first_sequence, read.next_sequence()), (0, records));
    let found = reader.segments().unwrap();
    assert_eq!(
        found.len(),
        taken_away.len() + archived(dir.path()).len() + live(dir.path()).len()
    );
    assert_eq!(found.len() as u64, records);
    // And what needs the whole log has it: a run from before the first
    // archiving has its participants worked out.
    let place = StorePlace::new(dir.path()).with_archive(&away);
    assert!(run_participants(place.clone(), &early).unwrap().is_some());

    // One not told finds what is in the store, and says where that
    // begins.
    let untold = StoreReader::open(dir.path()).unwrap().read_log().unwrap();
    assert_eq!(
        untold.first_sequence,
        first_of(archived(dir.path()).keys().next().unwrap())
    );
    assert!(matches!(
        run_participants(dir.path(), &early),
        Err(KernelError::LogIncomplete { .. })
    ));

    // The kernel starts again, from the second snapshot.
    let kernel = studio_again(&told).unwrap();
    assert_eq!(
        kernel.started().unwrap().from_snapshot,
        Some(second.position)
    );
    assert_eq!(kernel.fault(), None);
    kernel.shutdown();
}

#[test]
fn a_set_aside_messages_body_is_read_from_the_archive_and_cannot_be_sent_again_without_it() {
    let dir = tempfile::tempdir().unwrap();
    let elsewhere = tempfile::tempdir().unwrap();
    let desk = Desk::default();
    desk.answer_everyone();
    // Failures are not to suspend the worker here.
    let config = |root: &Path| config(root).with_suspend_after(100);
    let start = |config: &KernelConfig, first: bool| {
        if first {
            Kernel::create(config, crew(), desk_registry(&desk), crew_floor(5, None)).unwrap()
        } else {
            Kernel::recover(config, crew(), desk_registry(&desk)).unwrap()
        }
    };
    let job = |kernel: &Kernel, said: Value, status: RunStatus| {
        let run = kernel.send("worker", "job", said).unwrap();
        assert_eq!(ended(kernel, &run), Some(status));
    };
    let resent = |kernel: &Kernel| {
        kernel
            .log()
            .unwrap()
            .iter()
            .filter(|record| matches!(record, RuntimeRecordV1::MessageResent { .. }))
            .count()
    };
    let kernel = start(&config(dir.path()), true);
    // A job the worker fails is set aside, early in the log.
    job(
        &kernel,
        json!({ "name": "bad", "bad": true }),
        RunStatus::Failed,
    );
    let old = kernel.dead_letters().remove(0).message_id;
    for name in ["a", "b", "c"] {
        job(&kernel, json!({ "name": name }), RunStatus::Succeeded);
    }
    kernel.snapshot().unwrap();
    assert!(!kernel.archive().unwrap().moved.is_empty());

    // The body is in an archived segment now. With the archive where it
    // was put, it is read from there, and the message sent again.
    let again = kernel.resend(&old).unwrap();
    assert_eq!(ended(&kernel, &again), Some(RunStatus::Failed));
    assert_eq!(resent(&kernel), 1);
    kernel.shutdown();

    // The archive is taken away, and the kernel not told where.
    let away = move_archive_away(dir.path(), elsewhere.path());
    let kernel = start(&config(dir.path()), false);
    let before = StoreReader::open(dir.path()).unwrap().read_log().unwrap();
    match kernel.resend(&old) {
        Err(ResendError::BodyUnreadable { message, detail }) => {
            assert_eq!(message, old);
            assert!(
                detail.contains(
                    "in no segment of the store and in no archive this kernel was told of"
                ),
                "{detail}"
            );
        }
        other => panic!("expected the body to be unreadable, got {other:?}"),
    }
    // Nothing was written.
    let after = StoreReader::open(dir.path()).unwrap().read_log().unwrap();
    assert_eq!(after.next_sequence(), before.next_sequence());
    // A message set aside since, whose body is in a segment the store
    // still has, is sent again as ever.
    job(
        &kernel,
        json!({ "name": "bad again", "bad": true }),
        RunStatus::Failed,
    );
    let recent = kernel.dead_letters().last().unwrap().message_id.clone();
    let run = kernel.resend(&recent).unwrap();
    assert_eq!(ended(&kernel, &run), Some(RunStatus::Failed));
    kernel.shutdown();

    // Told where the archive went, the kernel reads the old body there.
    let kernel = start(&config(dir.path()).with_archive(&away), false);
    let run = kernel.resend(&old).unwrap();
    assert_eq!(ended(&kernel, &run), Some(RunStatus::Failed));
    assert_eq!(resent(&kernel), 3);
    assert_eq!(noted(&kernel, "worker", "done").len(), 3);
}

#[test]
fn a_branch_is_made_and_replayed_from_an_archived_point_and_a_judged_runs_participants_are_worked_out(
) {
    let dir = tempfile::tempdir().unwrap();
    let elsewhere = tempfile::tempdir().unwrap();
    let parent_root = dir.path().join("parent");
    let parent = studio_kernel(&parent_root);
    let judged = brief(&parent, "a");
    brief(&parent, "b");
    brief(&parent, "c");
    let genesis = parent.digest();
    parent.snapshot().unwrap();
    // Everything of the first run is archived.
    let report = parent.archive().unwrap();
    assert!(report.moved.len() > 14);
    parent.shutdown();
    let adapters = || -> EffectAdapterRegistry {
        let model: Arc<dyn DurableEffectAdapter> = Arc::new(FakeModel::default());
        models(model)
    };
    let replay = |parent: StorePlace, root: &Path, plan_for: &BranchPlan| {
        Branch::create(parent.clone(), root, plan_for)?;
        let branch = Branch::open(
            &KernelConfig::new(root),
            parent,
            studio(),
            adapters(),
            EffectAdapterRegistry::default(),
        )?;
        branch
            .replay()
            .map_err(|error| BranchError::ParentMismatch(error.to_string()))?;
        Ok::<Kernel, BranchError>(branch)
    };
    let who = |place: StorePlace| {
        run_participants(place, &judged)
            .unwrap()
            .unwrap()
            .into_iter()
            .map(|part| {
                (
                    part.node_id,
                    part.component,
                    part.judge,
                    part.activations,
                    part.effect_dispatches,
                    part.digests,
                )
            })
            .collect::<Vec<_>>()
    };
    let expected = vec![
        (
            "writer".to_owned(),
            "Writer".to_owned(),
            false,
            2,
            1,
            vec![genesis],
        ),
        (
            "publisher".to_owned(),
            "Publisher".to_owned(),
            false,
            1,
            0,
            vec![genesis],
        ),
        (
            "critic".to_owned(),
            "Critic".to_owned(),
            true,
            1,
            0,
            vec![genesis],
        ),
    ];

    // With the archive where archiving put it, a branch is made for the
    // first run, from records that are all archived, and replayed under
    // a change. And who took part in that run, which the critic judged,
    // is worked out from the same records.
    let branch = replay(
        StorePlace::new(&parent_root),
        &dir.path().join("with-an-editor"),
        &BranchPlan::new("an editor", [judged.clone()]).with_changeset(add_editor(&studio())),
    )
    .unwrap();
    assert_eq!(branch.run_status(&judged), Some(RunStatus::Succeeded));
    assert_eq!(noted(&branch, "editor", "reviewed"), Vec::<Value>::new());
    assert_eq!(support::counter(&branch, "editor", "reviewed"), 1);
    // The branch was taken before the run, so it has only its own
    // score of it.
    assert_eq!(branch.scores().len(), 1);
    branch.shutdown();
    assert_eq!(who(StorePlace::new(&parent_root)), expected);
    assert_eq!(run_participants(&parent_root, &RunId::new()).unwrap(), None);

    // The archive is taken away. Neither can be done without it, and
    // the error says which records are missing.
    let away = move_archive_away(&parent_root, elsewhere.path());
    let refused = replay(
        StorePlace::new(&parent_root),
        &dir.path().join("refused"),
        &BranchPlan::new("no change", [judged.clone()]),
    );
    assert!(
        matches!(
            &refused.as_ref().err(),
            Some(BranchError::Kernel(KernelError::LogIncomplete { first_available, .. }))
                if *first_available > 0
        ),
        "{:?}",
        refused.err()
    );
    assert!(!dir.path().join("refused").exists());
    assert!(matches!(
        run_participants(&parent_root, &judged),
        Err(KernelError::LogIncomplete { .. })
    ));
    // Nor can the branch made before be opened against a parent whose
    // records it copied are no longer to be found.
    let reopened = Branch::open(
        &KernelConfig::new(dir.path().join("with-an-editor")),
        &parent_root,
        studio(),
        adapters(),
        EffectAdapterRegistry::default(),
    );
    assert!(matches!(
        reopened.err(),
        Some(BranchError::Kernel(KernelError::LogIncomplete { .. }))
    ));

    // Told where the archive went, both can.
    let place = StorePlace::new(&parent_root).with_archive(&away);
    let same_root = dir.path().join("no-change");
    let branch = replay(
        place.clone(),
        &same_root,
        &BranchPlan::new("no change", [judged.clone()]),
    )
    .unwrap();
    let followed = branch.followed().unwrap();
    assert!(followed.reproduced(), "{followed}");
    branch.shutdown();
    assert!(Branch::check_reproduction(place.clone(), &same_root)
        .unwrap()
        .reproduced());
    assert_eq!(who(place.clone()), expected);
    // And the comparison reads the parent from its snapshot, with or
    // without the archive.
    let compared = compare([
        StorePlace::new(&parent_root),
        StorePlace::new(&same_root),
        StorePlace::new(dir.path().join("with-an-editor")),
    ])
    .unwrap();
    assert_eq!(compared.groups.len(), 3);
}
