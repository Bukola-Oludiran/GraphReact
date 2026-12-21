//! Branching a store, to replay recorded runs against a changed structure.
//!
//! A branch is a new store. It holds the parent's records up to just
//! before the earliest chosen run began, then one record of its origin.
//! When a kernel is opened on it, the branch's changeset is applied through
//! the change door with host authority, and the chosen runs' outside
//! messages are then sent again in their original order.
//!
//! The parent is only ever read, through a
//! [`StoreReader`](graphreact_persistence::StoreReader), so it is never
//! written to and may even have a kernel running on it. Nothing is shared
//! between the two stores: the branch has its own copy of the records and
//! of every bundle those records name.
//!
//! Whatever was unfinished in the parent at the branch point is dropped on
//! the branch by the origin record itself: waiting mail, effects without a
//! result, change requests the door had not settled. Node state is kept as
//! it was. Dropping is part of the same record that makes the store a
//! branch because several records are not written atomically: were the two
//! apart, a crash between them would leave a store that looked like the
//! parent, and the next kernel to start on it would call the parent's
//! unfinished effects again, for real.

use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::time::Duration;

use graphreact_persistence::{
    canonical_json_bytes, BranchOrigin, BranchSettings, DeploymentBundle, DeploymentDigest,
    DeploymentId, EffectAdapterRegistry, LocalConfig, LocalPersistence, PersistenceEngine,
    PersistenceError, RunId, RuntimeRecordV1, StoreReader,
};
use sha2::{Digest, Sha256};

use crate::changeset::{plan, Changeset, Op, PlanError};
use crate::door::{ChangeError, Submission};
use crate::kernel::{
    check_runnable, genesis_of, note_a_replay_found_part_way, unix_time_ms, Components, Kernel,
    KernelConfig, KernelError,
};
use crate::model::{Model, ModelError};
use crate::replay::{
    FollowReport, Recording, RecordingError, ReplayOptions, ReplayState, DEFAULT_REPLAY_WAIT,
};
use crate::snapshot::StorePlace;

/// What to branch for: which runs to replay, under what change, and how.
#[derive(Debug, Clone)]
pub struct BranchPlan {
    /// What the caller calls this test. Replays with the same label are
    /// compared as one group, so repeats of one test share a label.
    pub label: String,
    /// The runs to replay. The branch is taken just before the earliest
    /// of them began.
    pub runs: Vec<RunId>,
    /// The change under test. Empty to replay with no change.
    pub changeset: Changeset,
    /// Whether a call identical to one completed in the recorded run
    /// reuses that result. On unless switched off.
    pub reuse: bool,
    /// Whether to follow the recorded order until the replay first
    /// differs from it. On whenever reuse is on, unless switched off, and
    /// always off when reuse is off.
    pub follow: bool,
    /// How long the replay goes on waiting, with no record written on
    /// the branch, for the runs it is waiting on.
    pub wait: Duration,
}

impl BranchPlan {
    pub fn new(label: impl Into<String>, runs: impl IntoIterator<Item = RunId>) -> Self {
        Self {
            label: label.into(),
            runs: runs.into_iter().collect(),
            changeset: Changeset::new(),
            reuse: true,
            follow: true,
            wait: DEFAULT_REPLAY_WAIT,
        }
    }

    #[must_use]
    pub fn with_changeset(mut self, changeset: Changeset) -> Self {
        self.changeset = changeset;
        self
    }

    /// Make every call afresh: nothing is reused from the recording. The
    /// recorded order is not followed either, because with fresh results
    /// there is no reason for the replay to keep to it.
    #[must_use]
    pub fn without_reuse(mut self) -> Self {
        self.reuse = false;
        self.follow = false;
        self
    }

    /// Reuse recorded results but let the ordinary scheduler choose the
    /// order.
    #[must_use]
    pub fn without_following(mut self) -> Self {
        self.follow = false;
        self
    }

    #[must_use]
    pub fn with_wait(mut self, wait: Duration) -> Self {
        self.wait = wait;
        self
    }
}

#[derive(Debug, thiserror::Error)]
pub enum BranchError {
    #[error("{0} already holds something; a branch needs a place of its own")]
    AlreadyExists(PathBuf),
    #[error("{0} is not a branch: its log has no origin record")]
    NotABranch(PathBuf),
    #[error("the store given as the parent is not the one this branch was taken from: {0}")]
    ParentMismatch(String),
    #[error(
        "the parent is in log format {parent} and this code, and any branch it reads, is in format {branch}: a branch and its parent must be in one format to be replayed; migrate the parent by copy"
    )]
    ParentInAnotherFormat { parent: u16, branch: u16 },
    #[error("the changeset does not fit the structure at the branch point: {}", .0.iter().map(ToString::to_string).collect::<Vec<_>>().join("; "))]
    Rejected(Vec<PlanError>),
    #[error("the branch's changeset was refused by the change door: {0}")]
    Change(#[from] ChangeError),
    #[error(transparent)]
    Recording(#[from] RecordingError),
    #[error(transparent)]
    Kernel(#[from] KernelError),
    #[error(transparent)]
    Model(#[from] ModelError),
    #[error(transparent)]
    Persistence(#[from] PersistenceError),
    #[error("{path}: {source}")]
    Io {
        path: PathBuf,
        source: std::io::Error,
    },
}

/// A reader on a branch's parent. A parent that is in the log format
/// before this one cannot be replayed from, and the error says so.
fn parent_reader(parent: &StorePlace) -> Result<StoreReader, BranchError> {
    match parent.reader() {
        Err(PersistenceError::NeedsMigration {
            found, supported, ..
        }) => Err(BranchError::ParentInAnotherFormat {
            parent: found,
            branch: supported,
        }),
        other => Ok(other?),
    }
}

/// A store's log from its first record, or an error that says which
/// records could not be found.
fn whole_log(reader: &StoreReader) -> Result<graphreact_persistence::ReadLog, BranchError> {
    let log = reader.read_log()?;
    if log.first_sequence != 0 {
        return Err(KernelError::LogIncomplete {
            first_available: log.first_sequence,
            passed_over: Vec::new(),
        }
        .into());
    }
    Ok(log)
}

fn io(path: &Path) -> impl FnOnce(std::io::Error) -> BranchError + '_ {
    move |source| BranchError::Io {
        path: path.to_owned(),
        source,
    }
}

/// The digest of a changeset: the same operations give the same digest,
/// so two branches can be seen to test the same change.
#[must_use]
pub fn changeset_digest(changeset: &Changeset) -> DeploymentDigest {
    DeploymentDigest::of(&canonical_json_bytes(&ops_json(changeset)))
}

fn ops_json(changeset: &Changeset) -> serde_json::Value {
    serde_json::to_value(&changeset.ops).expect("operations are valid JSON")
}

/// Branching: making a branch, and opening a kernel on one.
pub struct Branch;

impl Branch {
    /// Make a branch of the store at `parent`, as a new store at `root`.
    ///
    /// Nothing is run and the parent is not written to. `root` must not
    /// exist yet, or be an empty directory. The branch is built beside it
    /// under another name and moved into place once its origin record is
    /// on disk, so `root` never holds a half-made branch.
    pub fn create(
        parent: impl Into<StorePlace>,
        root: impl AsRef<Path>,
        plan_for: &BranchPlan,
    ) -> Result<BranchOrigin, BranchError> {
        let root = root.as_ref();
        if root.exists() && root.read_dir().map_err(io(root))?.next().is_some() {
            return Err(BranchError::AlreadyExists(root.to_owned()));
        }
        let parent: StorePlace = parent.into();
        let reader = parent_reader(&parent)?;
        if reader.has_snapshot()? {
            return Err(KernelError::SnapshotUnsupported.into());
        }
        // A branch copies the parent's records from the first, so the
        // parent's whole log is read: its archived segments too, where
        // the archive is.
        let log = whole_log(&reader)?;
        let genesis = genesis_of(&reader)?;
        let recording = Recording::of(&genesis, &log.records, &plan_for.runs)?;
        let position = usize::try_from(recording.position()).unwrap_or(usize::MAX);
        let prefix = log.prefix_bytes(position).ok_or_else(|| {
            BranchError::ParentMismatch("the log is shorter than the branch point".into())
        })?;

        // The parent as it stood just before the earliest chosen run.
        let mut model = Model::genesis(genesis);
        for record in &log.records[..position] {
            model.apply(record)?;
        }
        if !plan_for.changeset.ops.is_empty() {
            let planned = plan(model.structure(), model.version(), &plan_for.changeset);
            if !planned.is_ok() {
                return Err(BranchError::Rejected(planned.errors));
            }
        }
        // Everything undelivered: in hand, queued, or waiting to leave.
        let dropped_messages = model
            .undelivered_mail()
            .map(|message| message.id.clone())
            .collect();
        let origin = BranchOrigin {
            parent: reader.deployment_id().clone(),
            position: recording.position(),
            prefix_sha256: Sha256::digest(prefix).into(),
            changeset: ops_json(&plan_for.changeset),
            changeset_digest: changeset_digest(&plan_for.changeset),
            label: plan_for.label.clone(),
            settings: BranchSettings {
                reuse: plan_for.reuse,
                follow: plan_for.reuse && plan_for.follow,
                wait_ms: u64::try_from(plan_for.wait.as_millis()).unwrap_or(u64::MAX),
            },
            chosen: recording.runs().to_vec(),
            dropped_messages,
            dropped_effects: model.pending_effects().keys().cloned().collect(),
            dropped_requests: model
                .pending_requests()
                .iter()
                .map(|pending| pending.request.id.clone())
                .collect(),
            created_at_ms: unix_time_ms(),
        };

        // Build the store beside its final place.
        let name = root
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("branch");
        let building = root.with_file_name(format!(".{name}.building-{}", DeploymentId::new()));
        let built = Self::build(&building, &reader, &model, prefix, &origin);
        if let Err(error) = built {
            let _ = std::fs::remove_dir_all(&building);
            return Err(error);
        }
        if root.exists() {
            std::fs::remove_dir(root).map_err(io(root))?;
        }
        std::fs::rename(&building, root).map_err(io(root))?;
        if let Some(beside) = root.parent() {
            // Make the move itself durable, where the platform allows it.
            if let Ok(directory) = std::fs::File::open(beside) {
                let _ = directory.sync_all();
            }
        }
        Ok(origin)
    }

    /// Write the branch store: the parent's first records byte for byte,
    /// a copy of every bundle they name, and the origin record.
    fn build(
        building: &Path,
        parent: &StoreReader,
        at_branch_point: &Model,
        prefix: &[u8],
        origin: &BranchOrigin,
    ) -> Result<(), BranchError> {
        // The parent's first records, frame for frame, as the branch's
        // first segment. Where the parent's own segments ended is no
        // part of what is copied.
        let segments = building.join("segments");
        std::fs::create_dir_all(&segments).map_err(io(&segments))?;
        let log_path = segments.join(graphreact_persistence::segment_file_name(0));
        let mut log = std::fs::File::create(&log_path).map_err(io(&log_path))?;
        log.write_all(prefix).map_err(io(&log_path))?;
        log.sync_all().map_err(io(&log_path))?;
        drop(log);

        // The copied records carry the parent's first digest in every
        // frame, so that stays the branch's identity too. The deployment
        // id is new: this is a different store.
        let deployment = DeploymentId::new();
        let engine = LocalPersistence::open(LocalConfig::new(
            building,
            deployment.clone(),
            parent.deployment_digest(),
        ))?;
        let mut copied = Vec::new();
        for entry in at_branch_point.history() {
            if copied.contains(&entry.digest) {
                continue;
            }
            let bundle = parent
                .read_bundle(entry.digest)?
                .ok_or(KernelError::LineageBroken {
                    version: entry.version,
                })?;
            // A bundle's digest covers its contents, not whose it is.
            let own = DeploymentBundle {
                deployment_id: deployment.clone(),
                ..bundle
            };
            futures::executor::block_on(engine.put_bundle(&own))?;
            copied.push(entry.digest);
        }
        futures::executor::block_on(
            engine.commit(1, &[RuntimeRecordV1::branch_started(origin.clone())]),
        )?;
        Ok(())
    }

    /// Start a kernel on the branch at `config.root`, ready to replay.
    ///
    /// The parent is read, never written, to get the recording the branch
    /// is to replay. If the branch's changeset has not been applied yet,
    /// it is applied now, through the change door, as the host. Then call
    /// [`Kernel::replay`].
    ///
    /// `stand_ins` are adapters the host supplies for use on this branch
    /// in place of the registered ones of the same name. A call that is
    /// not reused goes to the stand-in if there is one. Otherwise it is
    /// made for real only if the registered adapter says that is safe on
    /// a branch, and if it does not, the node is told the call is not
    /// available here.
    pub fn open(
        config: &KernelConfig,
        parent: impl Into<StorePlace>,
        components: Components,
        adapters: EffectAdapterRegistry,
        stand_ins: EffectAdapterRegistry,
    ) -> Result<Kernel, BranchError> {
        let parent: StorePlace = parent.into();
        let store = config.store(LocalConfig::discover(&config.root)?);
        let fencing = store.fencing_token;
        let engine = LocalPersistence::open(store)?;
        let loaded = crate::snapshot::load(&config.place().reader()?)?;
        let started = crate::kernel::Started::of(&loaded);
        let mut model = loaded.model;
        let Some(origin) = model.origin().cloned() else {
            return Err(BranchError::NotABranch(config.root.clone()));
        };
        let recording = Self::recording_for(&origin, &parent)?;
        check_runnable(model.structure(), &components)?;

        // Following starts from the beginning of the recording. If some
        // of it was replayed here before, there is no beginning to start
        // from, and the ordinary scheduler carries on.
        let begun = origin
            .chosen
            .iter()
            .any(|run| model.run_status(run).is_some());
        // If the replay was begun and is not finished, it was
        // interrupted, and the log is made to say so before anything else
        // is done here.
        note_a_replay_found_part_way(&engine, fencing, &mut model)?;
        let options = ReplayOptions {
            follow: origin.settings.follow && !begun,
            wait: Duration::from_millis(origin.settings.wait_ms),
        };
        let apply_changeset =
            !model.host_changed_since_origin() && origin.changeset != serde_json::json!([]);
        let replay =
            ReplayState::new(recording, &options).on_branch(origin.settings.reuse, stand_ins);
        let kernel = Kernel::start(
            config,
            engine,
            fencing,
            components,
            adapters,
            model,
            Some(replay),
        )?;
        kernel.note_started(started);
        if apply_changeset {
            let ops: Vec<Op> = serde_json::from_value(origin.changeset.clone())
                .map_err(|error| ChangeError::Unreadable(error.to_string()))?;
            kernel.door().submit(Submission::new(
                Changeset { ops },
                "branch",
                format!("the change under test: {}", origin.label),
            ))?;
        }
        Ok(kernel)
    }

    /// Read from the parent the recording a branch is to replay, having
    /// checked that it is the store the branch was taken from.
    fn recording_for(origin: &BranchOrigin, parent: &StorePlace) -> Result<Recording, BranchError> {
        let reader = parent_reader(parent)?;
        if *reader.deployment_id() != origin.parent {
            return Err(BranchError::ParentMismatch(format!(
                "it is store {}, and the branch was taken from store {}",
                reader.deployment_id(),
                origin.parent
            )));
        }
        let log = whole_log(&reader)?;
        let position = usize::try_from(origin.position).unwrap_or(usize::MAX);
        let same_prefix = log
            .prefix_bytes(position)
            .is_some_and(|prefix| <[u8; 32]>::from(Sha256::digest(prefix)) == origin.prefix_sha256);
        if !same_prefix {
            return Err(BranchError::ParentMismatch(
                "its records up to the branch point are not the ones the branch copied".into(),
            ));
        }
        Ok(Recording::of(
            &genesis_of(&reader)?,
            &log.records,
            &origin.chosen,
        )?)
    }

    /// Compare what a branch wrote for its replayed runs with what the
    /// parent recorded for them, by reading the two stores. Nothing runs
    /// and neither store is written to.
    pub fn check_reproduction(
        parent: impl Into<StorePlace>,
        root: impl Into<StorePlace>,
    ) -> Result<FollowReport, BranchError> {
        let (parent, place): (StorePlace, StorePlace) = (parent.into(), root.into());
        let root = place.root.as_path();
        let log = whole_log(&place.reader()?)?;
        let origin = log
            .records
            .iter()
            .rev()
            .find_map(|record| match record {
                RuntimeRecordV1::BranchStarted(origin) => Some(origin),
                _ => None,
            })
            .ok_or_else(|| BranchError::NotABranch(root.to_owned()))?;
        let recording = Self::recording_for(origin, &parent)?;
        Ok(recording.compare(&log.records))
    }
}
