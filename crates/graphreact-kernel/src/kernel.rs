//! The running kernel: a mailbox per node, a pool of workers, and one log.
//!
//! A node runs only as an activation: a worker takes the message at the
//! front of the node's mailbox, calls the node's handler outside any lock,
//! and commits the result as one record. A node has at most one activation
//! at a time; different nodes run at the same time on different workers.
//!
//! One lock guards the model and the scheduling flags. Appending a record
//! and applying it happen under that lock, so the order of records in the
//! log is the order in which they took effect.

use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::PathBuf;
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use graphreact_persistence::{
    ActivationCommit, ActivationFlow, AttemptId, DeadLetterCause, DeploymentDigest, DeploymentId,
    DurableEffectAdapter, DurableMessage, DurableStateWrite, EffectAdapterError,
    EffectAdapterRegistry, EffectId, EffectIntent, EffectOutcome, EffectReport, EffectSource,
    FullAsk, Judge, LocalConfig, LocalPersistence, Measure, MessageId, NodeControl,
    PersistenceEngine, PersistenceError, RefusedScore, ReplayInterruption, ReplayPolicy, RunId,
    RunStatus, RuntimeRecordV1, Score, ScoreRefusal, ScoreSubject, SegmentFile, StoreReader,
    UndeliveredSend, WhenFull, FINAL_FAILURE, HOLD_EXPIRED, NODE_SUSPENDED,
    NOT_AVAILABLE_ON_BRANCH, SEND_UNDELIVERED, TIMED_OUT,
};
use parking_lot::{Condvar, Mutex};

use crate::activation::{
    correlation_for, measures_of, ActivationCtx, ActivationOutput, Defaults, IfFull, Incoming,
    NodeBehavior, ScoreError,
};
use crate::changeset::PlanError;
use crate::door::ChangeDoor;
use crate::model::{
    is_timer, told_of, Applied, DeadLetter, HostHold, ItemRef, Model, ModelError, NoRoom,
    NodeMeter, RefusedScoreEntry, RetiredMeter, RunSteps, UndeliveredWhy, VersionEntry,
};
use crate::replay::{
    run_of, FollowReport, Outside, RecordedResult, Recording, RecordingError, ReplayError,
    ReplayOptions, ReplayReport, ReplayState,
};
use crate::snapshot::{self, SnapshotInfo, StorePlace};
use crate::structure::{
    Contract, Declared, NodeSpec, ScheduleSpec, Structure, StructureError,
    DEFAULT_COMPONENT_VERSION,
};

/// How many steps one outside message may cause, unless the host says
/// otherwise for the kernel or for that message. A step is a committed
/// activation or an effect dispatch.
///
/// The value is a proposal. It is meant to be well clear of honest work
/// and well short of ruin. The largest run sketched in the design, three
/// hundred tasks that each take an activation to start, a model call, an
/// activation to handle the answer and one more to be judged, comes to
/// about 1,500 steps. Ten thousand leaves that several times over. At the
/// other end, a loop that does nothing but send to itself reaches the cap
/// in ten thousand log writes, which is seconds to a couple of minutes,
/// and a run in which half the steps are model calls stops at five
/// thousand calls: costly, but bounded.
pub const DEFAULT_STEP_CAP: u64 = 10_000;

/// How long a send waits for room in a full queue before it is given up,
/// unless the handler that sent it says otherwise.
///
/// A guess until real work has run. It is long because giving up loses
/// the message, and a node working through model calls can take minutes
/// to free one place in its queue. It is longer than the 30 seconds for
/// which the change door can hold a node still, so a send does not give
/// up merely because the door held its target. It is also longer than a
/// replay's wait of five minutes: two nodes waiting on each other on a
/// branch that is not following its recording will see the replay give
/// up before the deadline parts them, unless the branch is given a
/// longer wait or the kernel a shorter deadline.
pub const DEFAULT_SEND_DEADLINE: Duration = Duration::from_secs(600);

/// How long an effect may take when the handler that asked gave no
/// deadline and its adapter declares none. No effect waits for ever.
///
/// Ten minutes is a guess, like the send deadline. An adapter whose work
/// is longer says so itself. Time with no process running does not count.
pub const DEFAULT_EFFECT_DEADLINE: Duration = Duration::from_secs(600);

/// How long a node may hold an item when its handler does not say. Past
/// that the item is held no longer and the node is told. A guess.
pub const DEFAULT_HOLD_DEADLINE: Duration = Duration::from_secs(600);
/// How many times in a row a node's handler may fail before the node is
/// suspended, unless the kernel is set otherwise. A guess: once is bad
/// luck or a bad message, and three with nothing handled in between is
/// a node that is not working.
pub const DEFAULT_SUSPEND_AFTER: u32 = 3;
/// Sender of a message that entered from outside.
pub const INGRESS: &str = "__ingress__";
/// Sender of an effect's result.
pub const EFFECT: &str = "__effect__";
/// Sender of the message that tells a node what became of its change request.
pub const DOOR: &str = "__door__";
/// The sender of what the kernel says about flow: word that a send was
/// not delivered, and notice that a queue has stayed full.
pub const FLOW: &str = "__flow__";
/// The `code` of a failed outcome that stands for "no attempt was made,
/// because the node that asked had been removed". No new attempt is made
/// for an effect once its node is gone, so an effect of such a node that
/// has nothing out is ended with this, in place of the attempt that was
/// next. Nothing was called, so it is no result a replay may reuse. The
/// same word is the `kind` in the message that is set aside.
pub const NODE_REMOVED: &str = "node_removed";
/// The name of the kernel's own clock, which answers timers. It stands
/// where an adapter's name does in a timer's request. No adapter may be
/// registered under it. On a branch a host may supply a stand-in for it.
pub const CLOCK: &str = "__clock__";

thread_local! {
    /// How many handlers this thread is inside. Above nought only while a
    /// worker is calling a node's handler.
    static HANDLER_DEPTH: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

/// Marks this thread as running a handler for as long as it lives. It is
/// dropped when the handler returns or panics, so the mark never outlasts
/// the call.
pub(crate) struct HandlerScope;

impl HandlerScope {
    pub(crate) fn enter() -> Self {
        HANDLER_DEPTH.with(|depth| depth.set(depth.get().saturating_add(1)));
        Self
    }
}

impl Drop for HandlerScope {
    fn drop(&mut self) {
        HANDLER_DEPTH.with(|depth| depth.set(depth.get().saturating_sub(1)));
    }
}

/// Whether the calling thread is running a node's handler right now.
///
/// This is how the change door refuses to be used from inside a handler.
/// It sees only the thread the kernel called the handler on: a handler
/// that starts a thread of its own is not seen.
pub(crate) fn in_handler() -> bool {
    HANDLER_DEPTH.with(|depth| depth.get() > 0)
}

/// How far the kernel's reading of the machine's clock is shifted, in
/// milliseconds. Nought, except in a test that shifts it.
#[cfg(feature = "test-clock")]
static CLOCK_SKEW_MS: std::sync::atomic::AtomicI64 = std::sync::atomic::AtomicI64::new(0);

/// Shift every kernel's reading of the machine's clock in this process,
/// forward or back, by so many milliseconds from the true time.
///
/// This is for tests of what a kernel does when the machine's clock is
/// set forward or back, which a test cannot do to the machine. Nothing
/// else should call it. It exists only with the `test-clock` feature,
/// which is off unless asked for: the kernel's own tests ask for it.
#[cfg(feature = "test-clock")]
#[doc(hidden)]
pub fn skew_clock_for_tests(by_ms: i64) {
    CLOCK_SKEW_MS.store(by_ms, std::sync::atomic::Ordering::SeqCst);
}

pub(crate) fn unix_time_ms() -> u64 {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| u64::try_from(duration.as_millis()).unwrap_or(u64::MAX))
        .unwrap_or_default();
    #[cfg(feature = "test-clock")]
    let now = now.saturating_add_signed(CLOCK_SKEW_MS.load(std::sync::atomic::Ordering::Relaxed));
    now
}

/// A registered component: the contract its nodes have, the code they
/// run, the version of that code, and whether it is a judge.
#[derive(Clone)]
pub struct Component {
    pub version: String,
    pub judge: bool,
    pub contract: Contract,
    pub behavior: Arc<dyn NodeBehavior>,
}

impl Component {
    /// A component at the default version that is not a judge.
    pub fn new(contract: Contract, behavior: impl NodeBehavior) -> Self {
        Self {
            version: DEFAULT_COMPONENT_VERSION.to_owned(),
            judge: false,
            contract,
            behavior: Arc::new(behavior),
        }
    }

    /// Declare the version of this component's code. Change it whenever
    /// the code changes what the component does: the version is in the
    /// structure's digest, so a score can be traced to the code it judged.
    #[must_use]
    pub fn version(mut self, version: impl Into<String>) -> Self {
        self.version = version.into();
        self
    }

    /// Declare this component a judge. Its nodes may score. They may send
    /// only to other judges, and may not ask for structural changes.
    #[must_use]
    pub fn judge(mut self) -> Self {
        self.judge = true;
        self
    }
}

/// What a node's state is, key by key.
pub type NodeState = BTreeMap<String, serde_json::Value>;

/// Turns the state a node kept under one version of its component into
/// the state another version expects. It is given the whole state and
/// gives the whole state back. An error refuses the change of version.
pub type Converter = Arc<dyn Fn(NodeState) -> Result<NodeState, String> + Send + Sync>;

/// The components a kernel can run, by name and version. Several versions
/// of one component can be registered side by side, so that a structure
/// can be replayed with a node moved from one to another.
#[derive(Clone, Default)]
pub struct Components {
    map: BTreeMap<String, BTreeMap<String, Component>>,
    /// Converters for a component's state, by the component and the two
    /// versions: from, and to.
    converters: BTreeMap<(String, String, String), Converter>,
}

impl Components {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Register a component at the default version, not a judge.
    #[must_use]
    pub fn with(
        self,
        name: impl Into<String>,
        contract: Contract,
        behavior: impl NodeBehavior,
    ) -> Self {
        self.register(name, Component::new(contract, behavior))
    }

    /// Register a component under its name and the version it declares.
    #[must_use]
    pub fn register(mut self, name: impl Into<String>, component: Component) -> Self {
        self.map
            .entry(name.into())
            .or_default()
            .insert(component.version.clone(), component);
        self
    }

    #[must_use]
    pub fn get(&self, name: &str, version: &str) -> Option<&Component> {
        self.map.get(name)?.get(version)
    }

    /// Register a converter for the state of a component's nodes, from
    /// one version to another.
    ///
    /// When a node is moved from the first version to the second, the
    /// door calls the converter once, with the node held, and the state
    /// it gives is recorded with the change. A node moved between two
    /// versions with no converter registered for that direction keeps
    /// its state as it is. Taking a change of version back is a change
    /// the other way, and uses the converter for that direction if
    /// there is one.
    ///
    /// A converter is the host's code, and runs inside the door. It is
    /// given the node's state and nothing else, and must not call the
    /// kernel: a call to the door or to a host control from inside it is
    /// refused, as from a handler.
    #[must_use]
    pub fn with_converter(
        mut self,
        component: impl Into<String>,
        from: impl Into<String>,
        to: impl Into<String>,
        convert: impl Fn(NodeState) -> Result<NodeState, String> + Send + Sync + 'static,
    ) -> Self {
        self.converters.insert(
            (component.into(), from.into(), to.into()),
            Arc::new(convert),
        );
        self
    }

    /// The converter registered for a component's state from one
    /// version to another, if there is one.
    pub(crate) fn converter(&self, component: &str, from: &str, to: &str) -> Option<Converter> {
        self.converters
            .get(&(component.to_owned(), from.to_owned(), to.to_owned()))
            .cloned()
    }

    /// The change that moves a node to a registered version of a
    /// component: the version, with the contract it declares and whether
    /// it is a judge. `None` if no such version is registered.
    #[must_use]
    pub fn change_to(
        &self,
        node: impl Into<String>,
        component: &str,
        version: &str,
    ) -> Option<crate::changeset::Changeset> {
        let registered = self.get(component, version)?;
        Some(crate::changeset::Changeset::new().change_version(
            node,
            registered.version.clone(),
            registered.contract.clone(),
            registered.judge,
        ))
    }

    /// The one registered version of a component, if there is exactly one.
    fn only(&self, name: &str) -> Option<&Component> {
        let versions = self.map.get(name)?;
        if versions.len() == 1 {
            versions.values().next()
        } else {
            None
        }
    }

    /// What each component declares, by name, for [`Structure::from_ir`].
    /// Markup cannot name a version, so a component registered at several
    /// versions is left out.
    #[must_use]
    pub fn catalog(&self) -> BTreeMap<String, Declared> {
        self.map
            .keys()
            .filter_map(|name| {
                self.only(name)
                    .map(|component| (name.clone(), Declared::of(component)))
            })
            .collect()
    }

    /// A node of the named component, as the component declares it. For a
    /// component registered at several versions, use [`Self::node_at`].
    #[must_use]
    pub fn node(&self, id: impl Into<String>, component: &str) -> Option<NodeSpec> {
        self.only(component)
            .map(|registered| spec(id.into(), component, registered))
    }

    /// A node of the named component at the named version.
    #[must_use]
    pub fn node_at(
        &self,
        id: impl Into<String>,
        component: &str,
        version: &str,
    ) -> Option<NodeSpec> {
        self.get(component, version)
            .map(|registered| spec(id.into(), component, registered))
    }

    /// Why this node cannot run here, if it cannot.
    pub(crate) fn check(&self, node: &NodeSpec) -> Option<PlanError> {
        let Some(versions) = self.map.get(&node.component) else {
            return Some(PlanError::UnknownComponent {
                node: node.id.clone(),
                component: node.component.clone(),
            });
        };
        match versions.get(&node.version) {
            None => Some(PlanError::UnknownVersion {
                node: node.id.clone(),
                component: node.component.clone(),
                version: node.version.clone(),
            }),
            Some(registered) if registered.contract != node.contract => {
                Some(PlanError::ContractMismatch {
                    node: node.id.clone(),
                    component: node.component.clone(),
                })
            }
            Some(registered) if registered.judge != node.judge => Some(PlanError::JudgeMismatch {
                node: node.id.clone(),
                component: node.component.clone(),
            }),
            Some(_) => None,
        }
    }
}

fn spec(id: String, component: &str, registered: &Component) -> NodeSpec {
    NodeSpec {
        capacity: crate::structure::DEFAULT_CAPACITY,
        queue_limit: crate::structure::DEFAULT_QUEUE_LIMIT,
        schedules: std::collections::BTreeMap::new(),
        id,
        component: component.to_owned(),
        version: registered.version.clone(),
        judge: registered.judge,
        contract: registered.contract.clone(),
        props: serde_json::json!({}),
        funder: None,
        budget: 0,
    }
}

#[derive(Debug, Clone)]
pub struct KernelConfig {
    /// Directory that holds the log and the bundles.
    pub root: PathBuf,
    /// Number of worker threads that run activations.
    pub workers: usize,
    /// How long the change door waits for a touched node's current
    /// activation, unless a submission says otherwise.
    pub door_wait_timeout: Duration,
    /// How many steps one outside message may cause, unless the message
    /// is sent with a cap of its own. See [`DEFAULT_STEP_CAP`].
    pub default_step_cap: u64,
    /// How long a send waits for room in a full queue, unless the handler
    /// that sent it says otherwise. See [`DEFAULT_SEND_DEADLINE`].
    pub default_send_deadline: Duration,
    /// How long an effect may take when neither the handler that asked
    /// nor its adapter says. See [`DEFAULT_EFFECT_DEADLINE`].
    pub default_effect_deadline: Duration,
    /// How long a hold lasts, unless the handler that holds says
    /// otherwise. See [`DEFAULT_HOLD_DEADLINE`].
    pub default_hold_deadline: Duration,
    /// How many times in a row a node's handler may fail before the
    /// node is suspended. See [`DEFAULT_SUSPEND_AFTER`].
    pub suspend_after: u32,
    /// Where the store's archived segments are, if the store's own
    /// `archive` directory was moved away. `None` means they are where
    /// archiving put them.
    pub archive: Option<PathBuf>,
    /// How large a segment of the log may grow before the next record
    /// begins a new one. `None` leaves it to the store's own figure.
    pub segment_target_bytes: Option<u64>,
}

impl KernelConfig {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self {
            root: root.into(),
            workers: 4,
            door_wait_timeout: Duration::from_secs(30),
            default_step_cap: DEFAULT_STEP_CAP,
            default_send_deadline: DEFAULT_SEND_DEADLINE,
            default_effect_deadline: DEFAULT_EFFECT_DEADLINE,
            default_hold_deadline: DEFAULT_HOLD_DEADLINE,
            suspend_after: DEFAULT_SUSPEND_AFTER,
            archive: None,
            segment_target_bytes: None,
        }
    }

    /// Say where archived segments of the store were taken to, if the
    /// host moved them away from the store. That place is read as well
    /// as the store's own archive directory, which is where archiving
    /// goes on putting them.
    #[must_use]
    pub fn with_archive(mut self, dir: impl Into<PathBuf>) -> Self {
        self.archive = Some(dir.into());
        self
    }

    /// Begin a new segment of the log once the current one has reached
    /// this size.
    #[must_use]
    pub fn with_segment_target(mut self, bytes: u64) -> Self {
        self.segment_target_bytes = Some(bytes);
        self
    }

    /// Where the store is, with where its archive is.
    #[must_use]
    pub fn place(&self) -> StorePlace {
        StorePlace {
            root: self.root.clone(),
            archive: self.archive.clone(),
        }
    }

    /// The store's own settings, with what this configuration says of
    /// them.
    pub(crate) fn store(&self, mut local: LocalConfig) -> LocalConfig {
        if let Some(archive) = &self.archive {
            local = local.with_archive(archive);
        }
        if let Some(bytes) = self.segment_target_bytes {
            local = local.with_segment_target(bytes);
        }
        local
    }

    /// Suspend a node when its handler has failed this many times in a
    /// row. Less than one is taken as one.
    #[must_use]
    pub fn with_suspend_after(mut self, failures: u32) -> Self {
        self.suspend_after = failures.max(1);
        self
    }

    #[must_use]
    pub fn with_effect_deadline(mut self, deadline: Duration) -> Self {
        self.default_effect_deadline = deadline;
        self
    }

    #[must_use]
    pub fn with_hold_deadline(mut self, deadline: Duration) -> Self {
        self.default_hold_deadline = deadline;
        self
    }

    #[must_use]
    pub fn with_send_deadline(mut self, deadline: Duration) -> Self {
        self.default_send_deadline = deadline;
        self
    }

    #[must_use]
    pub fn with_default_step_cap(mut self, cap: u64) -> Self {
        self.default_step_cap = cap;
        self
    }

    #[must_use]
    pub fn with_workers(mut self, workers: usize) -> Self {
        self.workers = workers.max(1);
        self
    }

    #[must_use]
    pub fn with_door_wait_timeout(mut self, timeout: Duration) -> Self {
        self.door_wait_timeout = timeout;
        self
    }
}

#[derive(Debug, thiserror::Error)]
pub enum KernelError {
    #[error(transparent)]
    Persistence(#[from] PersistenceError),
    #[error(transparent)]
    Structure(#[from] StructureError),
    #[error(transparent)]
    Model(#[from] ModelError),
    #[error("structure cannot run: {}", .0.iter().map(ToString::to_string).collect::<Vec<_>>().join("; "))]
    InvalidStructure(Vec<PlanError>),
    #[error("`{0}` is the kernel's own clock: no adapter may be registered under that name")]
    ReservedAdapter(String),
    #[error("{0} already holds a store; recover it instead of creating a new one")]
    AlreadyExists(PathBuf),
    #[error("the store has a snapshot of the old runtime's kind, which this kernel does not read")]
    SnapshotUnsupported,
    #[error(
        "the store's log cannot be read from its beginning: its records before {first_available} are in none of its segments and in no archive this was told of, and no snapshot could be used in their place{}",
        passed_over_text(.passed_over)
    )]
    LogIncomplete {
        first_available: u64,
        /// Snapshots that could not be used, newest first, each with why.
        passed_over: Vec<(u64, String)>,
    },
    #[error("the snapshot could not be taken: {0}")]
    Snapshot(String),
    #[error(
        "nothing was archived: the store has no snapshot that reads back, and a segment is archived only once a snapshot taken after it has been read back and checked{}",
        passed_over_text(.0)
    )]
    NoSnapshot(Vec<(u64, String)>),
    #[error("the store has no first bundle")]
    MissingGenesis,
    #[error(
        "the bundle for version {version} is missing from the store or does not match the log"
    )]
    LineageBroken { version: u64 },
    #[error("the kernel stopped after a failure: {0}")]
    Faulted(String),
    #[error("the kernel is shutting down")]
    ShuttingDown,
    #[error("could not start the effect runtime: {0}")]
    Runtime(std::io::Error),
}

/// The snapshots that were passed over, as words for an error.
fn passed_over_text(passed_over: &[(u64, String)]) -> String {
    use std::fmt::Write as _;
    passed_over
        .iter()
        .fold(String::new(), |mut text, (position, why)| {
            let _ = write!(
                text,
                "; the snapshot at record {position} was passed over: {why}"
            );
            text
        })
}

/// What archiving did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArchiveReport {
    /// The snapshot that stands in for what was archived: how many
    /// records it holds.
    pub snapshot_position: u64,
    /// The segments that were moved into the archive, oldest first.
    pub moved: Vec<SegmentFile>,
    /// Snapshots newer than that one that could not be read back, each
    /// with why.
    pub passed_over: Vec<(u64, String)>,
}

#[derive(Debug, thiserror::Error)]
pub enum SendError {
    #[error("no node `{0}`")]
    UnknownNode(String),
    #[error("node `{node}` does not accept `{message_type}` from outside")]
    NotAcceptedFromOutside { node: String, message_type: String },
    #[error("node `{0}` is full: every seat is taken and its queue is at its limit")]
    Full(String),
    #[error("node `{0}` is draining: it takes in nothing new until the host resumes it")]
    Draining(String),
    #[error(
        "node `{0}` is paused and its queue is at its limit: it handles nothing until the host resumes it"
    )]
    Paused(String),
    #[error(
        "node `{0}` is suspended and its queue is at its limit: it handles nothing until it is resumed or replaced"
    )]
    Suspended(String),
    #[error(transparent)]
    Kernel(#[from] KernelError),
}

impl SendError {
    fn no_room(node: &str, why: NoRoom) -> Self {
        let node = node.to_owned();
        match why {
            NoRoom::Full => Self::Full(node),
            NoRoom::Draining => Self::Draining(node),
            NoRoom::Paused => Self::Paused(node),
            NoRoom::Suspended => Self::Suspended(node),
        }
    }
}

/// Why the host could not do something to a node or a run.
#[derive(Debug, thiserror::Error)]
pub enum ControlError {
    #[error("no node `{0}`")]
    UnknownNode(String),
    #[error("node `{node}` is already {state}")]
    Already { node: String, state: &'static str },
    #[error("node `{0}` is not paused, draining or suspended: there is nothing to resume")]
    NotStopped(String),
    #[error("the store knows no run {0}")]
    UnknownRun(RunId),
    #[error("run {run} has already ended, as {status:?}")]
    RunEnded { run: RunId, status: RunStatus },
    #[error(
        "a host control was called from inside a node's handler; pausing, draining, resuming and cancelling are the host's, and a node resumes a node it funds with `ctx.resume_node`"
    )]
    CalledFromHandler,
    #[error(transparent)]
    Kernel(#[from] KernelError),
}

/// Why a set-aside message could not be sent again.
#[derive(Debug, thiserror::Error)]
pub enum ResendError {
    #[error("message {0} is not set aside: the store has no dead letter for it")]
    NotSetAside(MessageId),
    #[error("the body of message {message} could not be read from the log: {detail}")]
    BodyUnreadable { message: MessageId, detail: String },
    #[error("node `{0}`, which the message was for, no longer exists")]
    TargetGone(String),
    #[error("node `{node}` no longer accepts `{message_type}` by the route the message came by")]
    NotAccepted { node: String, message_type: String },
    #[error("node `{0}` is full: every seat is taken and its queue is at its limit")]
    Full(String),
    #[error("node `{0}` is draining: it takes in nothing new until the host resumes it")]
    Draining(String),
    #[error(
        "node `{0}` is paused and its queue is at its limit: it handles nothing until the host resumes it"
    )]
    Paused(String),
    #[error(
        "node `{0}` is suspended and its queue is at its limit: it handles nothing until it is resumed or replaced"
    )]
    Suspended(String),
    #[error(
        "sending a message again was asked for from inside a node's handler; it is the host's"
    )]
    CalledFromHandler,
    #[error(transparent)]
    Kernel(#[from] KernelError),
}

impl ResendError {
    fn no_room(node: &str, why: NoRoom) -> Self {
        let node = node.to_owned();
        match why {
            NoRoom::Full => Self::Full(node),
            NoRoom::Draining => Self::Draining(node),
            NoRoom::Paused => Self::Paused(node),
            NoRoom::Suspended => Self::Suspended(node),
        }
    }
}

pub(crate) struct Inner {
    pub model: Model,
    /// Nodes with an activation in progress.
    pub running: HashSet<String>,
    /// Nodes whose mailboxes the change door is holding.
    pub held: HashSet<String>,
    ready: VecDeque<String>,
    queued: HashSet<String>,
    pub shutdown: bool,
    pub fault: Option<String>,
    /// The replay this kernel is carrying out, if it was started for one.
    pub(crate) replay: Option<ReplayState>,
    /// Calls this process has made and not yet seen back, with when each
    /// was dispatched. An effect's deadline is measured from here, so a
    /// call the process made before it last stopped is not timed: it is
    /// made again, and timed from then.
    in_flight: HashMap<EffectId, InFlight>,
    /// Effects whose next attempt has fallen due and been handed on to
    /// be dispatched, and whose dispatch record is not yet written. The
    /// clock hands each on once.
    retrying: HashSet<EffectId>,
    /// Late counts a branch is carrying over from its recording that
    /// are not yet written. The kernel is not idle while there are any.
    late_counts_to_write: usize,
    /// When this kernel last wrote a record, or when it started if it
    /// has written none. A replay gives up only when nothing has been
    /// written for as long as it may wait.
    last_record_at: Instant,
    /// How this kernel's model was read when it started on a store that
    /// was already there: from which snapshot, and how many records
    /// after it. `None` for a kernel that made its store.
    pub(crate) started: Option<Started>,
}

/// How a kernel's model was read when the kernel started.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Started {
    /// The snapshot the reading began from, by how many records it
    /// holds. `None` if the log was read from its first record.
    pub from_snapshot: Option<u64>,
    /// How many records were read and applied after that.
    pub records_applied: u64,
    /// Snapshots that could not be used, newest first, each with why.
    pub passed_over: Vec<(u64, String)>,
}

impl Inner {
    fn runnable(&self, node: &str) -> bool {
        !self.running.contains(node)
            && !self.held.contains(node)
            && self.model.structure().nodes.contains_key(node)
            // A suspended node takes no more work.
            && self.model.works(node)
            && self
                .model
                .mailbox(node)
                .is_some_and(|mail| !mail.is_empty())
    }

    /// Put a node on the run queue if it has mail and nothing stops it.
    pub fn make_ready(&mut self, node: &str) {
        if !self.queued.contains(node) && self.runnable(node) {
            self.queued.insert(node.to_owned());
            self.ready.push_back(node.to_owned());
        }
    }

    fn following(&self) -> bool {
        self.replay.as_ref().is_some_and(ReplayState::is_following)
    }

    /// If the recording being followed has a next step that cannot be
    /// taken here, stop following and note where. Returns whether it did.
    fn note_stall(&mut self) -> bool {
        let stalled = self
            .replay
            .as_ref()
            .is_some_and(|replay| replay.stalled(&self.model, &self.running));
        if stalled {
            if let Some(replay) = self.replay.as_mut() {
                replay.differed(None);
            }
        }
        stalled
    }

    fn may_note_late(&self, intent: &EffectIntent, attempt: u32) -> bool {
        self.replay
            .as_ref()
            .is_none_or(|replay| replay.may_note_late(intent, attempt))
    }

    /// Whether a run's steps are being held to a recording just now.
    fn follows(&self, run: &RunId) -> bool {
        self.replay
            .as_ref()
            .is_some_and(|replay| replay.follows(run))
    }

    /// Whether the message at the front of a node's mailbox may be
    /// handled now. Always, unless a recording is being followed and it
    /// is not that message's turn.
    fn front_may_start(&self, node: &str) -> bool {
        let Some(replay) = &self.replay else {
            return true;
        };
        self.model
            .mailbox(node)
            .and_then(|mail| mail.front())
            .is_some_and(|front| replay.may_start(front))
    }

    pub(crate) fn may_dispatch(&self, intent: &EffectIntent) -> bool {
        self.replay
            .as_ref()
            .is_none_or(|replay| replay.may_dispatch(intent))
    }

    fn may_complete(&self, intent: &EffectIntent) -> bool {
        self.replay
            .as_ref()
            .is_none_or(|replay| replay.may_complete(intent))
    }

    fn may_submit(&self, pending: &crate::model::PendingRequest) -> bool {
        self.replay
            .as_ref()
            .is_none_or(|replay| replay.may_submit(pending))
    }

    /// The next node to run. While a recording is being followed, that is
    /// the node whose turn the recording says it is, and nobody if that
    /// node is not ready yet.
    fn next_startable(&mut self) -> Option<String> {
        if !self.following() {
            return self.next_ready();
        }
        let position = self
            .ready
            .iter()
            .position(|node| self.runnable(node) && self.front_may_start(node))?;
        let node = self.ready.remove(position)?;
        self.queued.remove(&node);
        Some(node)
    }

    fn next_ready(&mut self) -> Option<String> {
        while let Some(node) = self.ready.pop_front() {
            self.queued.remove(&node);
            // The entry may be stale: the node may have been held, removed
            // or emptied since it was queued.
            if self.runnable(&node) {
                return Some(node);
            }
        }
        None
    }

    fn idle(&self) -> bool {
        self.running.is_empty()
            && self.model.awaited_effects() == 0
            && self.model.pending_requests().is_empty()
            // A send waiting for room will go in or be given up.
            && !self.model.has_waiting_sends()
            && self.late_counts_to_write == 0
            // Mail at a node that is not working stays where it is
            // until someone does something about the node.
            && !self.model.nodes_with_mail().any(|node| {
                self.model.structure().nodes.contains_key(node) && self.model.works(node)
            })
    }

    pub fn check_alive(&self) -> Result<(), KernelError> {
        if let Some(fault) = &self.fault {
            return Err(KernelError::Faulted(fault.clone()));
        }
        if self.shutdown {
            return Err(KernelError::ShuttingDown);
        }
        Ok(())
    }
}

/// A call this process has made and not yet seen back.
#[derive(Debug, Clone, Copy)]
struct InFlight {
    /// Which attempt at its effect the call is.
    attempt: u32,
    dispatched_at_ms: u64,
}

/// How one effect is to be settled. See [`Shared::how_to_settle`].
enum Settle {
    /// Call the registered adapter. `None` if nothing is registered.
    Call(Option<Arc<dyn DurableEffectAdapter>>),
    /// Call the stand-in the host supplied.
    StandIn(Option<Arc<dyn DurableEffectAdapter>>),
    /// Use the result the recording has for this call. Call nothing.
    Reuse(RecordedResult),
    /// Call nothing, and tell the node the call is not available here.
    NotAvailable,
    /// A timer: nothing is called. The kernel's clock answers it when
    /// it is due.
    Clock,
}

impl Settle {
    fn source(&self) -> EffectSource {
        match self {
            Self::Call(_) | Self::Clock => EffectSource::Called,
            Self::StandIn(_) => EffectSource::StandIn,
            Self::Reuse(_) => EffectSource::Reused,
            Self::NotAvailable => EffectSource::NotAvailable,
        }
    }
}

struct Job {
    node: NodeSpec,
    structure: Arc<Structure>,
    input: DurableMessage,
    /// The item at the node this activation is part of, if the node has
    /// a seat for it.
    item: Option<ItemRef>,
    state: BTreeMap<String, serde_json::Value>,
    behavior: Option<Arc<dyn NodeBehavior>>,
}

pub(crate) struct Shared {
    /// Where the store is, and its archive.
    pub place: StorePlace,
    pub engine: Arc<LocalPersistence>,
    pub fencing: u64,
    pub components: Components,
    adapters: EffectAdapterRegistry,
    pub inner: Mutex<Inner>,
    /// Signalled whenever the model or the scheduling flags change.
    pub changed: Condvar,
    /// Serialises structural changes.
    pub door: Mutex<()>,
    pub door_wait_timeout: Duration,
    default_step_cap: u64,
    default_send_deadline_ms: u64,
    defaults: Defaults,
    suspend_after: u32,
    effects: tokio::runtime::Handle,
}

impl Shared {
    /// Append one record and apply it. The caller holds the lock, so the
    /// log order is the order records take effect.
    pub fn commit(
        &self,
        inner: &mut Inner,
        record: RuntimeRecordV1,
    ) -> Result<Applied, KernelError> {
        inner.check_alive()?;
        // Which run the record belongs to has to be read before it is
        // applied: a completion takes its effect out of the model.
        let run = inner.replay.as_ref().and_then(|_| {
            run_of(&record, |effect| {
                inner
                    .model
                    .pending_effects()
                    .get(effect)
                    .map(|pending| pending.intent.run_id.clone())
            })
        });
        let committed = futures::executor::block_on(
            self.engine
                .commit(self.fencing, std::slice::from_ref(&record)),
        );
        let applied = match committed {
            Ok(_) => inner.model.apply(&record).map_err(KernelError::from),
            Err(error) => Err(KernelError::from(error)),
        };
        match applied {
            Ok(applied) => {
                inner.last_record_at = Instant::now();
                // A replay checks each record of a replayed run against
                // the recording, and stops following at the first that
                // differs.
                if let Some(replay) = inner.replay.as_mut() {
                    replay.observe(&record, run.as_ref());
                }
                for node in &applied.delivered_to {
                    inner.make_ready(node);
                }
                self.changed.notify_all();
                Ok(applied)
            }
            Err(error) => {
                // The log and the model can no longer be trusted to agree.
                // Stop rather than continue on a guess.
                tracing::error!(%error, "kernel stopping: a record could not be committed");
                inner.fault = Some(error.to_string());
                inner.shutdown = true;
                self.changed.notify_all();
                Err(error)
            }
        }
    }

    /// Stop a run that has reached its cap, with one record. Its waiting
    /// mail is dead-lettered in that record, by id, including the input of
    /// any activation in progress, whose work is then discarded. Effects
    /// in flight are asked to stop, where their adapter can.
    fn stop_run(self: &Arc<Self>, inner: &mut Inner, run: &RunId) -> Result<(), KernelError> {
        self.end_run(inner, run, false)
    }

    /// End a run with one record: stopped at its cap, or cancelled by
    /// the host. The two differ in the record and in the status the run
    /// ends with, and in nothing else.
    fn end_run(
        self: &Arc<Self>,
        inner: &mut Inner,
        run: &RunId,
        cancelled: bool,
    ) -> Result<(), KernelError> {
        if inner.model.is_stopped(run) {
            return Ok(());
        }
        let Some(progress) = inner.model.run_steps(run) else {
            return Ok(());
        };
        let in_flight = inner.model.effects_in_flight(run);
        let dead_lettered = inner.model.mail_of_run(run);
        let ended = if cancelled {
            RuntimeRecordV1::RunCancelled {
                run_id: run.clone(),
                steps: progress.steps,
                cap: progress.cap,
                dead_lettered,
                cancelled_at_ms: unix_time_ms(),
            }
        } else {
            RuntimeRecordV1::RunStopped {
                run_id: run.clone(),
                cap: progress.cap,
                steps: progress.steps,
                dead_lettered,
                stopped_at_ms: unix_time_ms(),
            }
        };
        self.commit(inner, ended)?;
        for intent in in_flight {
            if let Some(adapter) = self.adapters.get(&intent.adapter) {
                // Best effort. An effect that completes anyway is still
                // recorded, and its result dead-lettered.
                self.effects.spawn(async move {
                    let _ = adapter.cancel(&intent.id).await;
                });
            }
        }
        Ok(())
    }

    fn start_activation(self: &Arc<Self>, inner: &mut Inner) -> Option<Job> {
        let (node_id, input) = loop {
            let node_id = inner.next_startable()?;
            let Some(input) = inner
                .model
                .mailbox(&node_id)
                .and_then(|mail| mail.front())
                .cloned()
            else {
                continue;
            };
            // Mail of a run that has been stopped is never handled.
            if inner.model.is_stopped(&input.run_id) {
                if self.dead_letter_if_undeliverable(inner, &input).is_err() {
                    return None;
                }
                inner.make_ready(&node_id);
                continue;
            }
            // A run takes no step past its cap, and this activation would
            // be one. Stopping the run dead-letters this message with the
            // rest of its mail.
            if inner.model.at_cap(&input.run_id) {
                if self.stop_run(inner, &input.run_id).is_err() {
                    return None;
                }
                inner.make_ready(&node_id);
                continue;
            }
            break (node_id, input);
        };
        let structure = Arc::clone(inner.model.structure());
        let node = structure.nodes.get(&node_id)?.clone();
        let state = inner.model.node_state(&node_id);
        let item = inner.model.item_of(&node_id, &input.id);
        let behavior = self
            .components
            .get(&node.component, &node.version)
            .map(|component| Arc::clone(&component.behavior));
        inner.running.insert(node_id);
        Some(Job {
            node,
            structure,
            input,
            item,
            state,
            behavior,
        })
    }

    fn run_handler(&self, job: &Job) -> Result<ActivationOutput, String> {
        let Some(behavior) = &job.behavior else {
            return Err(format!(
                "component `{}` version `{}` is not registered",
                job.node.component, job.node.version
            ));
        };
        let incoming = Incoming {
            id: job.input.id.clone(),
            run_id: job.input.run_id.clone(),
            from: job.input.from.clone(),
            message_type: job.input.message_type.clone(),
            payload: job.input.payload.clone(),
        };
        // From here until the handler returns or panics, this thread is
        // inside a handler, and the change door will refuse it.
        let _inside = HandlerScope::enter();
        let result = catch_unwind(AssertUnwindSafe(|| {
            let mut ctx = ActivationCtx::new(
                &job.node,
                &job.structure,
                &self.adapters,
                &job.input,
                job.item.as_ref().map(|item| item.item.clone()),
                job.state.clone(),
                self.defaults,
            );
            behavior
                .handle(&mut ctx, &incoming)
                .map(|()| ctx.finish())
                .map_err(|error| error.to_string())
        }));
        match result {
            Ok(outcome) => outcome,
            Err(panic) => Err(panic
                .downcast_ref::<&'static str>()
                .map(|text| (*text).to_owned())
                .or_else(|| panic.downcast_ref::<String>().cloned())
                .unwrap_or_else(|| "handler panicked".to_owned())),
        }
    }

    fn finish_activation(self: &Arc<Self>, job: Job, outcome: Result<ActivationOutput, String>) {
        let mut inner = self.inner.lock();
        let run_id = job.input.run_id.clone();
        // A stopped run commits nothing further. If the run was stopped
        // while this activation ran, its input has already been
        // dead-lettered and the work is discarded. If activations running
        // at the same moment have taken the run's last steps, committing
        // this one would go past the cap: the run is stopped instead.
        let input_still_waiting = inner
            .model
            .mailbox(&job.node.id)
            .and_then(|mail| mail.front())
            .is_some_and(|front| front.id == job.input.id);
        let mut discard = !input_still_waiting;
        if !discard && outcome.is_ok() && inner.model.at_cap(&run_id) {
            // If this fails the kernel has stopped and recorded why.
            let _ = self.stop_run(&mut inner, &run_id);
            discard = true;
        }
        if discard {
            inner.running.remove(&job.node.id);
            inner.make_ready(&job.node.id);
            self.changed.notify_all();
            return;
        }
        let record = match outcome {
            Ok(mut output) => {
                // What each score's subject ran under comes from the log,
                // never from the judge. A subject the log does not know
                // makes the score a refused one.
                let mut scores = Vec::with_capacity(output.scores.len());
                let mut refused_scores = output.refused_scores;
                for mut score in output.scores {
                    if let Some(digests) = inner.model.ran_under(&score.subject) {
                        score.digests = digests;
                        scores.push(score);
                    } else {
                        refused_scores.push(RefusedScore {
                            reason: format!("the store knows no {}", score.subject),
                            subject: score.subject,
                            measures: score.measures,
                            kind: ScoreRefusal::UnknownSubject,
                        });
                    }
                }
                let asked = output.effects.len() + output.change_requests.len();
                let sent = std::mem::take(&mut output.emitted);
                let sends = self.sort_sends(&inner.model, sent, &output.if_full);
                let asks = FlowAsks {
                    hold: output.hold,
                    hold_ms: output.hold_ms,
                    released: std::mem::take(&mut output.released),
                    full_asks: std::mem::take(&mut output.full_asks),
                    cancelled_timers: std::mem::take(&mut output.cancelled_timers),
                    resumed: std::mem::take(&mut output.resumed),
                };
                let flow = self.flow_of(&inner.model, &job, asks, sends.flow, sends.waiting, asked);
                // Messages that went somewhere or wait to, and word of
                // those that were refused, less the input.
                let emitted =
                    i64::try_from(sends.emitted.len() + flow.undelivered.len()).unwrap_or(i64::MAX);
                // A change request is unfinished business for the run,
                // just as an effect is, and so is an item that is held.
                // A hold that was already there, and a release, change
                // nothing for this run that is counted here.
                let newly_held = flow.held
                    && job
                        .item
                        .as_ref()
                        .and_then(|item| inner.model.seat_of(item))
                        .is_some_and(|seat| !seat.held);
                let released_here = flow
                    .released
                    .iter()
                    .filter(|id| {
                        let held = ItemRef {
                            node: job.node.id.clone(),
                            item: (*id).clone(),
                        };
                        inner
                            .model
                            .seat_of(&held)
                            .is_some_and(|seat| seat.run_id == run_id)
                    })
                    .count();
                // A cancelled timer of this run is one thing less it is
                // waiting on.
                let cancelled_here = flow
                    .cancelled_timers
                    .iter()
                    .filter(|id| {
                        inner
                            .model
                            .pending_effects()
                            .get(*id)
                            .is_some_and(|pending| pending.intent.run_id == run_id)
                    })
                    .count();
                let effects = i64::try_from(asked + usize::from(newly_held)).unwrap_or(i64::MAX)
                    - i64::try_from(released_here + cancelled_here).unwrap_or(i64::MAX);
                output.emitted = sends.emitted;
                RuntimeRecordV1::ActivationCommitted(ActivationCommit {
                    flow,
                    resulting_status: inner
                        .model
                        .status_after(&run_id, emitted - 1, effects, None),
                    run_id,
                    attempt_id: job.input.attempt_id.clone(),
                    input_message_id: job.input.id.clone(),
                    state_writes: output
                        .state_writes
                        .into_iter()
                        .map(|(key, value)| DurableStateWrite {
                            node_id: job.node.id.clone(),
                            key,
                            value,
                        })
                        .collect(),
                    emitted_messages: output.emitted,
                    timers_scheduled: Vec::new(),
                    timers_cancelled: Vec::new(),
                    effect_intents: output.effects,
                    artifacts: Vec::new(),
                    blocked_emits: output.blocked,
                    change_requests: output.change_requests,
                    edge_responses: Vec::new(),
                    scores,
                    refused_scores,
                })
            }
            // A failed handler commits nothing it did. Its input is
            // dead-lettered so the failure is visible and the node moves
            // on. It is not tried again. If this is one failure in a row
            // too many, the same record suspends the node.
            Err(reason) => RuntimeRecordV1::MessageDeadLettered {
                resulting_status: inner
                    .model
                    .status_after(&run_id, -1, 0, Some(RunStatus::Failed)),
                message_id: job.input.id.clone(),
                run_id,
                node_id: job.node.id.clone(),
                reason: format!("handler failed: {reason}"),
                dead_lettered_at_ms: unix_time_ms(),
                cause: DeadLetterCause::HandlerFailed,
                suspends_node: inner.model.failures_in_a_row(&job.node.id) + 1
                    >= self.suspend_after,
            },
        };
        let committed = self.commit(&mut inner, record);
        inner.running.remove(&job.node.id);
        inner.make_ready(&job.node.id);
        self.changed.notify_all();
        drop(inner);
        if let Ok(applied) = committed {
            for intent in applied.new_effects {
                self.spawn_effect(intent);
            }
        }
    }

    /// Decide, as an activation commits, what becomes of each message it
    /// sent. A message whose target has room goes in. One whose target is
    /// full waits to leave, unless the handler asked for it to be refused
    /// at once: then it goes nowhere, and the sender is told.
    ///
    /// This is decided here and not in the handler because only here,
    /// under the lock and at this place in the log, is it known whether
    /// a target is full. The model decides the same way when it applies
    /// the record: messages take the room there is in the order they
    /// were sent.
    fn sort_sends(&self, model: &Model, sent: Vec<DurableMessage>, if_full: &[IfFull]) -> Sends {
        let mut taken: HashMap<String, usize> = HashMap::new();
        let mut sends = Sends {
            emitted: Vec::with_capacity(sent.len()),
            flow: ActivationFlow::default(),
            waiting: 0,
        };
        for (index, message) in sent.into_iter().enumerate() {
            let if_full = if_full.get(index).copied().unwrap_or_default();
            // A target that is not there has no seats to be full. The
            // message is dead-lettered once it is in the log.
            let exists = model.structure().nodes.contains_key(&message.to);
            let before = taken.entry(message.to.clone()).or_default();
            let goes_in = !exists || *before < model.room(&message.to);
            if goes_in {
                *before += 1;
            } else if if_full == IfFull::Refuse {
                let told = told_of(&message, UndeliveredWhy::RefusedFull, unix_time_ms());
                sends.flow.undelivered.push(UndeliveredSend {
                    message,
                    told: Some(told),
                });
                continue;
            } else {
                sends.waiting += 1;
            }
            sends.flow.send_terms.push(match if_full {
                IfFull::Wait => WhenFull::Wait {
                    for_ms: self.default_send_deadline_ms,
                },
                IfFull::WaitFor(limit) => WhenFull::Wait {
                    for_ms: u64::try_from(limit.as_millis()).unwrap_or(u64::MAX),
                },
                IfFull::Refuse => WhenFull::Refuse,
            });
            sends.emitted.push(message);
        }
        sends
    }

    /// The rest of what an activation's commit says about flow: its
    /// stamp, a hold and whether it is refused, releases, and asks to be
    /// told of a full queue.
    fn flow_of(
        &self,
        model: &Model,
        job: &Job,
        asks: FlowAsks,
        mut flow: ActivationFlow,
        waiting: usize,
        asked: usize,
    ) -> ActivationFlow {
        flow.committed_at_ms = unix_time_ms();
        flow.full_asks = asks.full_asks;
        // Only a timer of this node that has not fired can be cancelled,
        // and only once. A timer of a node that had this id before, and
        // was removed, went with that node.
        for id in asks.cancelled_timers {
            let cancellable = model.pending_effects().get(&id).is_some_and(|pending| {
                is_timer(&pending.intent) && pending.intent.node_id == job.node.id
            });
            if cancellable && !flow.cancelled_timers.contains(&id) {
                flow.cancelled_timers.push(id);
            } else {
                flow.refused_cancels.push(id);
            }
        }
        // Only a suspended node that this node funds can be resumed by
        // it, and only once.
        for node in asks.resumed {
            let its_to_resume = model.suspension(&node).is_some()
                && model
                    .structure()
                    .nodes
                    .get(&node)
                    .is_some_and(|spec| spec.funder.as_deref() == Some(job.node.id.as_str()));
            if its_to_resume && !flow.resumed.contains(&node) {
                flow.resumed.push(node);
            } else {
                flow.refused_resumes.push(node);
            }
        }
        // Only an item this node is holding can be released.
        for id in &asks.released {
            let held = ItemRef {
                node: job.node.id.clone(),
                item: id.clone(),
            };
            if model.seat_of(&held).is_some_and(|seat| seat.held) {
                flow.released.push(id.clone());
            } else {
                flow.refused_releases.push(id.clone());
            }
        }
        if asks.hold {
            match job
                .item
                .as_ref()
                .and_then(|item| Some((item, model.seat_of(item)?)))
            {
                None => {
                    flow.refused_hold = Some("the node has no seat for this item".to_owned());
                }
                // Every hold runs out, and the node is told when it
                // does. A node that could not be told cannot hold.
                Some(_) if !job.node.contract.accepts.contains(HOLD_EXPIRED) => {
                    flow.refused_hold = Some(format!(
                        "node `{}` does not accept `{HOLD_EXPIRED}`, so it could not be told when the hold ran out",
                        job.node.id
                    ));
                }
                Some((item, seat)) => {
                    // What the item will have outstanding once this
                    // commits: what it had, less this message, plus what
                    // this activation asked for, sends that will wait,
                    // and word of sends that were refused.
                    let after = usize::try_from(seat.outstanding)
                        .unwrap_or(usize::MAX)
                        .saturating_sub(1)
                        + asked
                        + waiting
                        + flow.undelivered.len();
                    // A release in this same activation frees a seat.
                    let frees_another = flow.released.iter().any(|id| {
                        *id != item.item
                            && model
                                .seat_of(&ItemRef {
                                    node: item.node.clone(),
                                    item: id.clone(),
                                })
                                .is_some_and(|other| other.outstanding == 0)
                    });
                    let after = u32::try_from(after).unwrap_or(u32::MAX);
                    if !seat.held && !frees_another && model.hold_would_strand(item, after) {
                        flow.refused_hold = Some(
                            "it would take the node's last free seat while nothing of the node is outstanding, and nothing could then release it"
                                .to_owned(),
                        );
                    } else {
                        flow.held = true;
                        flow.hold_ms = Some(asks.hold_ms.unwrap_or(self.defaults.hold_ms));
                    }
                }
            }
        }
        flow
    }

    /// Let a hold that has lasted as long as it may run out. The item
    /// is held no longer, and the node is told by a message that is an
    /// answer on the item.
    fn expire_hold(
        &self,
        inner: &mut Inner,
        node: &str,
        item: &MessageId,
    ) -> Result<(), KernelError> {
        let Some(seat) = inner
            .model
            .seats(node)
            .iter()
            .find(|seat| seat.item == *item && seat.held)
            .cloned()
        else {
            return Ok(());
        };
        let Some(terms) = seat.hold else {
            return Ok(());
        };
        let now = unix_time_ms();
        // Nothing in the message is read off the clock but its stamp,
        // so a replay that lets the hold run out where the recording
        // did writes the same record.
        let turn = seat.expiries.to_string();
        let told = DurableMessage {
            id: MessageId::derived("hold.expired", &[item.as_str(), &turn]),
            run_id: seat.run_id.clone(),
            attempt_id: AttemptId::derived("hold.expired", &[item.as_str(), &turn]),
            correlation_id: correlation_for(&seat.run_id),
            from: FLOW.to_owned(),
            to: node.to_owned(),
            message_type: HOLD_EXPIRED.to_owned(),
            payload: serde_json::json!({ "item": item.as_str(), "after_ms": terms.for_ms }),
            ttl: 0,
            created_at_ms: now,
            direct: false,
        };
        self.commit(
            inner,
            RuntimeRecordV1::HoldExpired {
                message_id: item.clone(),
                run_id: seat.run_id,
                node_id: node.to_owned(),
                held_ms: terms.held_ms(now, inner.model.downtime_ms()),
                told,
                expired_at_ms: now,
            },
        )?;
        Ok(())
    }

    /// Give up a send that has waited for room as long as it may. The
    /// sender is told, if it is still there and takes such word; if not,
    /// the message is simply lost and its run has failed.
    fn give_up_send(&self, inner: &mut Inner, id: &MessageId) -> Result<(), KernelError> {
        let Some(sent) = inner
            .model
            .waiting_sends()
            .find(|sent| sent.message.id == *id)
            .cloned()
        else {
            return Ok(());
        };
        let now = unix_time_ms();
        let sender_can_be_told = sent.item.is_some()
            && inner
                .model
                .structure()
                .nodes
                .get(&sent.message.from)
                .is_some_and(|node| node.contract.accepts.contains(SEND_UNDELIVERED));
        let told = sender_can_be_told.then(|| told_of(&sent.message, UndeliveredWhy::GaveUp, now));
        let (messages, taint) = if told.is_some() {
            (0, None)
        } else {
            (-1, Some(RunStatus::Failed))
        };
        self.commit(
            inner,
            RuntimeRecordV1::SendGivenUp {
                message_id: sent.message.id.clone(),
                run_id: sent.message.run_id.clone(),
                from: sent.message.from.clone(),
                to: sent.message.to.clone(),
                waited_ms: sent.waited_ms(now, inner.model.downtime_ms()),
                told,
                resulting_status: inner.model.status_after(
                    &sent.message.run_id,
                    messages,
                    0,
                    taint,
                ),
                given_up_at_ms: now,
            },
        )?;
        Ok(())
    }

    /// Stop waiting for a call that has not come back within its
    /// effect's deadline. A time-out is a failed attempt. If the effect
    /// may be tried again, that is recorded and the next attempt
    /// waits its turn. If not, the effect is settled as timed out, with
    /// a record like any other result, and the node is told by the
    /// request's error type. Either way the adapter is asked to cancel
    /// the call, where it can.
    fn time_out(
        self: &Arc<Self>,
        inner: &mut Inner,
        intent: &EffectIntent,
    ) -> Result<(), KernelError> {
        let Some(pending) = inner.model.pending_effects().get(&intent.id) else {
            return Ok(());
        };
        let source = pending.source.unwrap_or(EffectSource::Called);
        let attempt = pending.attempt;
        let waited = intent.deadline_ms.unwrap_or_default();
        let message = format!(
            "adapter `{}` did not answer within {waited} ms",
            intent.adapter
        );
        inner.in_flight.remove(&intent.id);
        let outcome = EffectOutcome::Failed {
            code: TIMED_OUT.into(),
            message,
        };
        self.settle_attempt(inner, intent, attempt, outcome, BTreeMap::new(), source)?;
        if let Some(adapter) = self.adapters.get(&intent.adapter) {
            let id = intent.id.clone();
            // Best effort. A call that comes back anyway is discarded,
            // and what it counted is metered as late.
            self.effects.spawn(async move {
                let _ = adapter.cancel(&id).await;
            });
        }
        Ok(())
    }

    /// Record what became of one attempt at an effect.
    ///
    /// A failure that may be tried again is recorded as a failed
    /// attempt, with when the next is due, and the node is told
    /// nothing. Anything else settles the effect: a success, the
    /// failure of the last attempt, a failure its adapter reported as
    /// final, a call that was not made because the store is a branch,
    /// any failure of an effect whose node has been removed, or any
    /// failure in a run that has been stopped. The node is then told,
    /// once.
    fn settle_attempt(
        &self,
        inner: &mut Inner,
        intent: &EffectIntent,
        attempt: u32,
        outcome: EffectOutcome,
        counters: BTreeMap<String, u64>,
        source: EffectSource,
    ) -> Result<(), KernelError> {
        let now = unix_time_ms();
        let (message_type, payload) = match &outcome {
            EffectOutcome::Succeeded(value) => (intent.result_type.clone(), value.clone()),
            EffectOutcome::Failed { code, message } => {
                // Nothing was called, so there is nothing to try again.
                let was_made = code != NOT_AVAILABLE_ON_BRANCH;
                // No new attempt is made for an effect once its node
                // has been removed. An attempt that was out is left to
                // return, and if it failed, that failure is the last.
                // So is the end written in place of an attempt that
                // was not made.
                let node_gone = inner
                    .model
                    .pending_effects()
                    .get(&intent.id)
                    .is_some_and(|pending| pending.orphaned_in.is_some());
                // The adapter said that trying again would fail the
                // same way. That settles the effect, whatever attempts
                // the request allows.
                let is_final = code == FINAL_FAILURE;
                let tries_left = attempt < intent.max_attempts;
                if was_made
                    && !is_final
                    && tries_left
                    && !node_gone
                    && !inner.model.is_stopped(&intent.run_id)
                {
                    // A reused attempt called nothing, and there is
                    // nothing to wait for before the next.
                    let wait = if source == EffectSource::Reused {
                        0
                    } else {
                        intent.retry_wait_ms
                    };
                    self.commit(
                        inner,
                        RuntimeRecordV1::EffectAttemptFailed {
                            effect_id: intent.id.clone(),
                            attempt,
                            code: code.clone(),
                            message: message.clone(),
                            counters,
                            source,
                            failed_at_ms: now,
                            retry_at_ms: now.saturating_add(wait),
                        },
                    )?;
                    return Ok(());
                }
                // The node can tell "not available on a branch", "did
                // not come back in time" and "failed for good" from any
                // other failure of an adapter by the kind. "Not made:
                // the node was removed" has a kind too, though the node
                // it is for is not there to read it.
                let payload = if code == NOT_AVAILABLE_ON_BRANCH
                    || code == TIMED_OUT
                    || code == FINAL_FAILURE
                    || code == NODE_REMOVED
                {
                    serde_json::json!({ "error": message, "kind": code })
                } else {
                    serde_json::json!({ "error": message })
                };
                (intent.error_type.clone(), payload)
            }
            // Neither is a result. Recovery records these itself.
            EffectOutcome::Indeterminate | EffectOutcome::Cancelled => return Ok(()),
        };
        // The result travels on a system route: no edge, but the node
        // must still accept the type.
        let message = DurableMessage {
            // An effect has one result, so the effect's id gives its id.
            id: MessageId::derived("result", &[intent.id.as_str()]),
            run_id: intent.run_id.clone(),
            attempt_id: intent.attempt_id.clone(),
            correlation_id: correlation_for(&intent.run_id),
            from: EFFECT.to_owned(),
            to: intent.node_id.clone(),
            message_type,
            payload,
            ttl: 0,
            created_at_ms: now,
            direct: false,
        };
        self.commit(
            inner,
            RuntimeRecordV1::EffectCompleted {
                effect_id: intent.id.clone(),
                outcome,
                result_message: Some(message.clone()),
                completed_at_ms: now,
                counters,
                source,
            },
        )?;
        self.dead_letter_if_undeliverable(inner, &message)?;
        Ok(())
    }

    /// Answer a timer that is due: one completion record, like any
    /// result, which carries the message the node asked to be sent.
    fn fire_timer(
        &self,
        inner: &mut Inner,
        intent: &EffectIntent,
        due_at_ms: u64,
    ) -> Result<(), KernelError> {
        let payload = timer_payload(intent, due_at_ms);
        let now = unix_time_ms();
        let message = DurableMessage {
            id: MessageId::derived("result", &[intent.id.as_str()]),
            run_id: intent.run_id.clone(),
            attempt_id: intent.attempt_id.clone(),
            correlation_id: correlation_for(&intent.run_id),
            from: EFFECT.to_owned(),
            to: intent.node_id.clone(),
            message_type: intent.result_type.clone(),
            payload: payload.clone(),
            ttl: 0,
            created_at_ms: now,
            direct: false,
        };
        self.commit(
            inner,
            RuntimeRecordV1::EffectCompleted {
                effect_id: intent.id.clone(),
                outcome: EffectOutcome::Succeeded(payload),
                result_message: Some(message.clone()),
                completed_at_ms: now,
                counters: BTreeMap::new(),
                source: EffectSource::Called,
            },
        )?;
        self.dead_letter_if_undeliverable(inner, &message)?;
        Ok(())
    }

    /// Send a schedule's message: one record, which starts a run of
    /// its own as a message from outside does, with the kernel's
    /// default cap.
    fn fire_schedule(
        &self,
        inner: &mut Inner,
        node: &str,
        name: &str,
        schedule: &ScheduleSpec,
        slot: u64,
        covers: u64,
    ) -> Result<(), KernelError> {
        let run_id = RunId::new();
        let message = DurableMessage {
            id: MessageId::new(),
            run_id: run_id.clone(),
            attempt_id: AttemptId::new(),
            correlation_id: correlation_for(&run_id),
            from: INGRESS.to_owned(),
            to: node.to_owned(),
            message_type: schedule.message_type.clone(),
            payload: schedule.payload.clone(),
            ttl: 0,
            created_at_ms: unix_time_ms(),
            direct: false,
        };
        self.commit(
            inner,
            RuntimeRecordV1::ScheduleFired {
                message,
                step_cap: self.default_step_cap,
                schedule: name.to_owned(),
                slot,
                covers,
            },
        )?;
        Ok(())
    }

    /// Tell a node that a queue it funds has stayed full. The notice
    /// starts a run of its own, as a message from outside does: a queue
    /// that stays full is the work of the clock and of many runs, and
    /// belongs to none of them.
    fn notice(
        &self,
        inner: &mut Inner,
        asker: &str,
        queue: &str,
        notice_type: &str,
        full_for_ms: u64,
    ) -> Result<(), KernelError> {
        let run_id = RunId::new();
        let message = DurableMessage {
            id: MessageId::new(),
            run_id: run_id.clone(),
            attempt_id: AttemptId::new(),
            correlation_id: correlation_for(&run_id),
            from: FLOW.to_owned(),
            to: asker.to_owned(),
            message_type: notice_type.to_owned(),
            payload: serde_json::json!({ "queue": queue, "full_for_ms": full_for_ms }),
            ttl: 0,
            created_at_ms: unix_time_ms(),
            direct: false,
        };
        self.commit(
            inner,
            RuntimeRecordV1::QueueFullNoticed {
                message,
                step_cap: self.default_step_cap,
                queue: queue.to_owned(),
                full_for_ms,
            },
        )?;
        Ok(())
    }

    /// Tell a node that a node it funds has been suspended. Like a
    /// notice of a full queue, the word starts a run of its own.
    fn notice_suspension(
        &self,
        inner: &mut Inner,
        funder: &str,
        node: &str,
        failures: u32,
        reason: &str,
    ) -> Result<(), KernelError> {
        let run_id = RunId::new();
        let message = DurableMessage {
            id: MessageId::new(),
            run_id: run_id.clone(),
            attempt_id: AttemptId::new(),
            correlation_id: correlation_for(&run_id),
            from: FLOW.to_owned(),
            to: funder.to_owned(),
            message_type: NODE_SUSPENDED.to_owned(),
            payload: serde_json::json!({ "node": node, "failures": failures, "reason": reason }),
            ttl: 0,
            created_at_ms: unix_time_ms(),
            direct: false,
        };
        self.commit(
            inner,
            RuntimeRecordV1::SuspensionNoticed {
                message,
                step_cap: self.default_step_cap,
                node: node.to_owned(),
            },
        )?;
        Ok(())
    }

    /// While a recording is being followed, do what the host did where
    /// the recording has it: pause, drain or resume a node, or cancel a
    /// run. Each is written as the host's own would be, one record.
    ///
    /// The recording holds every other step back until this is done, so
    /// the pause or the cancel falls here where it fell there. One that
    /// cannot be done here, because the node is not there, or is already
    /// so, or the run has ended, is a step the recording has that
    /// cannot be taken: following ends there. Once following has ended,
    /// nothing the host did is applied.
    ///
    /// One step that cannot be taken does not end following: a resume
    /// of a node that is here and has nothing to resume. A branch drops
    /// the host's pauses and drains, so a node the recording resumes may
    /// be working here already. That resume is skipped, with nothing
    /// written, and following goes on.
    fn apply_recorded_controls(self: &Arc<Self>, inner: &mut Inner) -> Result<(), KernelError> {
        loop {
            let Some(replay) = inner.replay.as_ref() else {
                return Ok(());
            };
            let Some(due) = replay.control_due().cloned() else {
                return Ok(());
            };
            let before = replay.followed();
            let can_be_done = match &due {
                RuntimeRecordV1::NodeControlled {
                    node_id, control, ..
                } => control_refused(&inner.model, node_id, *control).is_none(),
                RuntimeRecordV1::RunCancelled { run_id, .. } => {
                    cancel_refused(&inner.model, run_id).is_none()
                }
                _ => false,
            };
            if can_be_done {
                match due {
                    RuntimeRecordV1::NodeControlled {
                        node_id, control, ..
                    } => {
                        self.commit(
                            inner,
                            RuntimeRecordV1::NodeControlled {
                                node_id,
                                control,
                                at_ms: unix_time_ms(),
                            },
                        )?;
                    }
                    RuntimeRecordV1::RunCancelled { run_id, .. } => {
                        self.end_run(inner, &run_id, true)?;
                    }
                    _ => {}
                }
            } else {
                // Nothing to resume here: the step is passed over.
                let Inner { replay, model, .. } = &mut *inner;
                if replay
                    .as_mut()
                    .is_some_and(|replay| replay.skip_resume_with_nothing_to_resume(model))
                {
                    self.changed.notify_all();
                }
            }
            // Applied or skipped, the recording has moved on. Or what
            // was written differed, and following has ended. If
            // neither, the step could not be taken here.
            let moved_on = inner
                .replay
                .as_ref()
                .is_some_and(|replay| !replay.is_following() || replay.followed() > before);
            if !moved_on {
                if let Some(replay) = inner.replay.as_mut() {
                    replay.differed(None);
                }
                self.changed.notify_all();
                return Ok(());
            }
        }
    }

    /// Do whatever the clock says is due, and say when the next thing
    /// falls due. Called by the clock thread, with the lock held.
    fn settle_what_is_due(self: &Arc<Self>, inner: &mut Inner) -> Result<Option<u64>, KernelError> {
        let now = unix_time_ms();
        let mut next: Option<u64> = None;
        let mut sooner = |due: u64| next = Some(next.map_or(due, |soonest| soonest.min(due)));
        let downtime = inner.model.downtime_ms();
        let waiting: Vec<(MessageId, RunId, u64)> = inner
            .model
            .waiting_sends()
            .map(|sent| {
                (
                    sent.message.id.clone(),
                    sent.message.run_id.clone(),
                    sent.due_at_ms(downtime),
                )
            })
            .collect();
        for (id, run, due) in waiting {
            // While a recording is being followed the clock is not
            // consulted for the runs being replayed: a send is given up
            // where the recording gave it up.
            if inner.follows(&run) {
                let its_turn = inner
                    .replay
                    .as_ref()
                    .is_some_and(|replay| replay.expects_give_up(&id));
                if its_turn {
                    self.give_up_send(inner, &id)?;
                }
                continue;
            }
            if due <= now {
                self.give_up_send(inner, &id)?;
            } else {
                sooner(due);
            }
        }
        // Schedules. A slot is due by the clock, time down included,
        // so slots that passed with no process running are due now, and
        // one firing stands for all of them. A firing waits for room at
        // its node, as a notice does, and stands for every slot that
        // came due meanwhile. Nothing fires by the clock on a branch or
        // in any other replay: a recorded firing is sent again there.
        if !inner.model.is_branch() && inner.replay.is_none() {
            let structure = Arc::clone(inner.model.structure());
            for (node_id, node) in &structure.nodes {
                for (name, schedule) in &node.schedules {
                    let Some(state) = inner
                        .model
                        .schedule_states()
                        .get(&(node_id.clone(), name.clone()))
                        .copied()
                    else {
                        continue;
                    };
                    let Some(anchor) = state.anchor_ms else {
                        continue;
                    };
                    let every = schedule.every_ms.max(1);
                    let due_slot = now.saturating_sub(anchor) / every;
                    let slot_at = |slot: u64| anchor.saturating_add(slot.saturating_mul(every));
                    if due_slot <= state.last_slot {
                        sooner(slot_at(state.last_slot + 1));
                        continue;
                    }
                    // Any change wakes this thread to look again.
                    if inner.model.takes_no_more(node_id) {
                        continue;
                    }
                    let covers = due_slot - state.last_slot;
                    self.fire_schedule(inner, node_id, name, schedule, due_slot, covers)?;
                    sooner(slot_at(due_slot + 1));
                }
            }
        }
        // Holds. Time down does not count toward one, and while a
        // recording is being followed a hold runs out where the
        // recording let it, not by the clock.
        let holds: Vec<(String, MessageId, RunId, u64)> = inner
            .model
            .held_items()
            .filter_map(|(node, seat)| {
                Some((
                    node.to_owned(),
                    seat.item.clone(),
                    seat.run_id.clone(),
                    seat.hold?.due_at_ms(downtime),
                ))
            })
            .collect();
        for (node, item, run, due) in holds {
            if inner.follows(&run) {
                let its_turn = inner
                    .replay
                    .as_ref()
                    .is_some_and(|replay| replay.expects_hold_expiry(&item));
                if its_turn {
                    self.expire_hold(inner, &node, &item)?;
                }
                continue;
            }
            if due <= now {
                self.expire_hold(inner, &node, &item)?;
            } else {
                sooner(due);
            }
        }
        // Timers. Time with no process running counts toward a timer:
        // one that came due while the kernel was down fires now. A timer
        // a stand-in or a recording answers is not the clock's to fire.
        let timers: Vec<(EffectIntent, u64)> = inner
            .model
            .pending_effects()
            .values()
            .filter(|pending| pending.dispatched && pending.source == Some(EffectSource::Called))
            .filter_map(|pending| Some((pending.intent.clone(), pending.due_at_ms?)))
            .collect();
        for (intent, due) in timers {
            if due > now {
                sooner(due);
            } else if inner.may_complete(&intent) {
                // While a recording is being followed, a timer waits its
                // turn like any other result.
                self.fire_timer(inner, &intent, due)?;
            }
        }
        // Calls this process made that have a deadline.
        let calls: Vec<(EffectIntent, u64)> = inner
            .in_flight
            .iter()
            .filter_map(|(id, call)| {
                let intent = &inner.model.pending_effects().get(id)?.intent;
                let deadline = intent.deadline_ms?;
                Some((
                    intent.clone(),
                    call.dispatched_at_ms.saturating_add(deadline),
                ))
            })
            .collect();
        for (intent, due) in calls {
            if due > now {
                sooner(due);
            } else if inner.may_complete(&intent) {
                // While a recording is being followed, even a time-out
                // waits for its turn.
                self.time_out(inner, &intent)?;
            }
        }
        // Effects waiting between a failed attempt and the next. The
        // wait goes by the clock, time down included: one that fell due
        // with no process running is dispatched now. Each is handed on
        // once, and its dispatch is written when its turn comes.
        let retries: Vec<(EffectIntent, u64, bool)> = inner
            .model
            .pending_effects()
            .values()
            .filter(|pending| !pending.dispatched && !inner.retrying.contains(&pending.intent.id))
            .filter_map(|pending| {
                Some((
                    pending.intent.clone(),
                    pending.retry_at_ms?,
                    pending.orphaned_in.is_some(),
                ))
            })
            .collect();
        for (intent, due, node_gone) in retries {
            // An effect whose node has been removed is not tried again,
            // so there is nothing to wait for: it is handed on now, to
            // be ended in place of its next attempt.
            if due > now && !node_gone {
                sooner(due);
            } else {
                inner.retrying.insert(intent.id.clone());
                self.spawn_effect(intent);
            }
        }
        // Queues that have stayed full as long as the node that funds
        // them asked to be told after. While a recording is being
        // followed the clock raises no notice: a recorded one is sent
        // again as it was, with the messages from outside.
        let still_following = inner
            .replay
            .as_ref()
            .is_some_and(ReplayState::still_following);
        if !still_following {
            let watches: Vec<_> = inner
                .model
                .watches()
                .iter()
                .map(|(key, watch)| (key.clone(), watch.clone()))
                .collect();
            for ((asker, queue), watch) in watches {
                let Some(since) = inner.model.full_since(&queue) else {
                    continue;
                };
                // One notice for each spell of fullness.
                if inner.model.already_noticed(&asker, &queue) {
                    continue;
                }
                let full_for_ms = since.full_for_ms(now, downtime);
                if full_for_ms < watch.after_ms {
                    sooner(now.saturating_add(watch.after_ms - full_for_ms));
                    continue;
                }
                // A notice is work like any other and needs a seat or a
                // place in the queue. If the node to be told is itself
                // full, it is told when it has room, if the queue is
                // still full then. Any change wakes this thread to look.
                if inner.model.takes_no_more(&asker) {
                    continue;
                }
                self.notice(inner, &asker, &queue, &watch.notice_type, full_for_ms)?;
            }
            // Suspended nodes whose funders have not been told. A
            // funder is told if it is a node and takes such word. The
            // word is work like any other: a funder that is full is
            // told when it has room, if the node is still suspended
            // then.
            let untold: Vec<(String, u32, String)> = inner
                .model
                .suspensions()
                .iter()
                .filter(|(_, suspension)| !suspension.told)
                .map(|(node, suspension)| {
                    (node.clone(), suspension.failures, suspension.reason.clone())
                })
                .collect();
            let structure = Arc::clone(inner.model.structure());
            for (node, failures, reason) in untold {
                let funder = structure
                    .nodes
                    .get(&node)
                    .and_then(|spec| spec.funder.as_ref())
                    .and_then(|funder| structure.nodes.get(funder));
                let Some(funder) = funder else {
                    continue;
                };
                if !funder.contract.accepts.contains(NODE_SUSPENDED)
                    || inner.model.takes_no_more(&funder.id)
                {
                    continue;
                }
                self.notice_suspension(inner, &funder.id, &node, failures, &reason)?;
            }
        }
        Ok(next)
    }

    /// Run one attempt at an effect off the worker pool. Many run at
    /// once; a slow adapter delays only its own result.
    ///
    /// Every invocation gets a dispatch record of its own, written before
    /// the adapter is called. A crash in between is then known to be
    /// ambiguous, and an effect invoked again after a crash is counted
    /// again: the log counts attempts.
    fn spawn_effect(self: &Arc<Self>, intent: EffectIntent) {
        let shared = Arc::clone(self);
        self.effects.spawn(async move {
            let dispatched = tokio::task::block_in_place(|| {
                let mut inner = shared.inner.lock();
                let dispatched = shared.dispatch(&mut inner, &intent);
                // Dispatched or not, it is no longer on its way.
                inner.retrying.remove(&intent.id);
                dispatched
            });
            let Some(Dispatched {
                settle,
                attempt,
                timer_due,
            }) = dispatched
            else {
                return;
            };
            // A timer is armed by its dispatch record. The kernel's clock
            // answers it when it is due, from the log, in this process or
            // the next: there is nothing here to wait for.
            if matches!(settle, Settle::Clock) {
                return;
            }
            // While the call is out, this task keeps only a way back to
            // the kernel. A kernel that is stopped abandons the calls
            // that are still out. One that never returned would
            // otherwise hold the kernel, and the lock on its store with
            // it, and the store could not be opened again.
            let kernel = Arc::downgrade(&shared);
            drop(shared);
            let source = settle.source();
            let mut came_back_late = None;
            let (outcome, counters) = match settle {
                Settle::Reuse(recorded) => {
                    came_back_late = recorded.late;
                    (recorded.outcome, recorded.counters)
                }
                Settle::NotAvailable => (
                    EffectOutcome::Failed {
                        code: NOT_AVAILABLE_ON_BRANCH.into(),
                        message: format!(
                            "adapter `{}` may change the outside world, so it is not called on a branch",
                            intent.adapter
                        ),
                    },
                    BTreeMap::new(),
                ),
                Settle::Clock => return,
                Settle::Call(adapter) | Settle::StandIn(adapter) => {
                    let report = match adapter {
                        Some(adapter) => {
                            adapter
                                .execute(&intent.id, &intent.operation, &intent.input)
                                .await
                        }
                        None => EffectReport::err(EffectAdapterError::NotRegistered(
                            intent.adapter.clone(),
                        )),
                    };
                    let outcome = match report.result {
                        Ok(value) => EffectOutcome::Succeeded(value),
                        // A failure is final only where its adapter
                        // says so. The code is what records it, and
                        // what a replay that reuses the result reads.
                        Err(error) => EffectOutcome::Failed {
                            code: if report.final_failure {
                                FINAL_FAILURE.into()
                            } else {
                                "adapter_error".into()
                            },
                            message: error.to_string(),
                        },
                    };
                    // A stand-in for the clock says when; what the node
                    // is told is the same as when the clock itself fires.
                    let outcome = match (outcome, timer_due) {
                        (EffectOutcome::Succeeded(_), Some(due)) => {
                            EffectOutcome::Succeeded(timer_payload(&intent, due))
                        }
                        (outcome, _) => outcome,
                    };
                    // Whatever the adapter counted, on success or failure.
                    (outcome, report.counters)
                }
            };
            // If the kernel has gone there is nowhere to record the
            // result. The dispatch is in the log, and whoever opens the
            // store next settles the effect from that.
            let Some(shared) = kernel.upgrade() else {
                return;
            };
            tokio::task::block_in_place(|| {
                shared.complete_effect(&intent, attempt, outcome, counters, source);
                // A reused time-out brings with it what the recorded
                // call counted when it came back late.
                if let Some(counters) = came_back_late {
                    shared.note_late_return(&intent, attempt, counters);
                }
            });
        });
    }

    /// Write the dispatch record for the attempt at an effect that is
    /// next to be made, when its turn comes, and say how the attempt is
    /// to be settled. `None` if there is nothing to dispatch.
    fn dispatch(
        self: &Arc<Self>,
        inner: &mut parking_lot::MutexGuard<'_, Inner>,
        intent: &EffectIntent,
    ) -> Option<Dispatched> {
        // While a recording is being followed, wait for the place in it
        // where this effect was dispatched.
        loop {
            if inner.shutdown {
                return None;
            }
            // A timer that was cancelled, or an effect that went with
            // its stopped run, before it was dispatched.
            let pending = inner.model.pending_effects().get(&intent.id)?;
            // An effect whose node has been removed is not dispatched
            // but ended. A recording made the same way has its end
            // where this would have its dispatch.
            let node_gone = pending.orphaned_in.is_some();
            if inner.may_dispatch(intent) || (node_gone && inner.may_complete(intent)) {
                break;
            }
            self.changed.wait(inner);
        }
        // A dispatch is a step. A stopped run takes none, and a run at
        // its cap is stopped rather than take this one.
        if inner.model.is_stopped(&intent.run_id) {
            return None;
        }
        // No new attempt is made for an effect once its node has been
        // removed: not the next after one that failed, and not the
        // first, if that had not been made. Nothing is called and no
        // dispatch is written, so this is no step of the run. The
        // effect ends as failed, and its word is set aside, as any
        // result for a removed node is. A call that was out when the
        // process stopped is seen to at start-up, before this.
        let gone = inner
            .model
            .pending_effects()
            .get(&intent.id)
            .and_then(|pending| Some((pending.orphaned_in?, pending.attempt)));
        if let Some((removed_in, attempt)) = gone {
            let outcome = EffectOutcome::Failed {
                code: NODE_REMOVED.into(),
                message: format!(
                    "attempt {attempt} was not made: node `{}` was removed in version {removed_in}",
                    intent.node_id
                ),
            };
            let _ = self.settle_attempt(
                inner,
                intent,
                attempt,
                outcome,
                BTreeMap::new(),
                EffectSource::NotAvailable,
            );
            return None;
        }
        if inner.model.at_cap(&intent.run_id) {
            let _ = self.stop_run(inner, &intent.run_id);
            return None;
        }
        let pending = inner.model.pending_effects().get(&intent.id)?;
        let (attempt, timer_due) = (pending.attempt, pending.due_at_ms);
        // How the attempt will be settled is decided, and written down,
        // before anything is called. On a branch that is a step like any
        // other, whichever way it goes, so a replay stops at its cap
        // where the recording did.
        let settle = self.how_to_settle(inner, intent);
        let dispatched_at_ms = unix_time_ms();
        self.commit(
            inner,
            RuntimeRecordV1::EffectDispatched {
                effect_id: intent.id.clone(),
                dispatched_at_ms,
                source: settle.source(),
                attempt,
            },
        )
        .ok()?;
        // A reused time-out may bring a late count with it, to be
        // written once the result is in.
        if matches!(&settle, Settle::Reuse(recorded) if recorded.late.is_some()) {
            inner.late_counts_to_write += 1;
        }
        // Only a call that is really made can fail to come back.
        if matches!(settle, Settle::Call(_) | Settle::StandIn(_)) {
            inner.in_flight.insert(
                intent.id.clone(),
                InFlight {
                    attempt,
                    dispatched_at_ms,
                },
            );
            self.changed.notify_all();
        }
        Some(Dispatched {
            settle,
            attempt,
            timer_due,
        })
    }

    /// Carry over to a branch what a timed-out call counted when it came
    /// back late in the recording. Nothing is called here, so nothing
    /// comes back: the record is written where the recording has it.
    fn note_late_return(
        &self,
        intent: &EffectIntent,
        attempt: u32,
        counters: BTreeMap<String, u64>,
    ) {
        let mut inner = self.inner.lock();
        loop {
            if inner.shutdown {
                return;
            }
            if inner.may_note_late(intent, attempt) {
                break;
            }
            self.changed.wait(&mut inner);
        }
        inner.late_counts_to_write = inner.late_counts_to_write.saturating_sub(1);
        self.changed.notify_all();
        if inner.model.timed_out(&intent.id) {
            let _ = self.commit(
                &mut inner,
                RuntimeRecordV1::EffectReturnedLate {
                    effect_id: intent.id.clone(),
                    run_id: intent.run_id.clone(),
                    node_id: intent.node_id.clone(),
                    counters,
                    source: EffectSource::Reused,
                    returned_at_ms: unix_time_ms(),
                    attempt,
                },
            );
        }
    }

    /// How the attempt at an effect that is next to be made is to be
    /// settled.
    ///
    /// Off a branch, the registered adapter is called. On a branch, in
    /// this order: an attempt the recording has a result for reuses that
    /// result, with nothing called; a stand-in is called if the host
    /// supplied one for the adapter; the registered adapter is called if
    /// it says it is safe on a branch; and otherwise the call is not
    /// made at all. That last rule holds on any store that is a branch,
    /// however the kernel on it was started.
    fn how_to_settle(&self, inner: &Inner, intent: &EffectIntent) -> Settle {
        let (ordinal, attempt) = inner
            .model
            .pending_effects()
            .get(&intent.id)
            .map_or((0, 1), |pending| (pending.ordinal, pending.attempt));
        // A timer is answered by the kernel's own clock. On a branch a
        // recorded firing is reused, and the host may put a stand-in in
        // the clock's place so that a new timer does not really wait.
        if is_timer(intent) {
            if let Some(replay) = inner.replay.as_ref().filter(|_| inner.model.is_branch()) {
                if let Some(recorded) = replay.reusable(intent, ordinal, attempt) {
                    return Settle::Reuse(recorded);
                }
                if let Some(stand_in) = replay.stand_in(CLOCK) {
                    return Settle::StandIn(Some(stand_in));
                }
            }
            return Settle::Clock;
        }
        let registered = self.adapters.get(&intent.adapter);
        if !inner.model.is_branch() {
            return Settle::Call(registered);
        }
        if let Some(replay) = &inner.replay {
            if let Some(recorded) = replay.reusable(intent, ordinal, attempt) {
                return Settle::Reuse(recorded);
            }
            if let Some(stand_in) = replay.stand_in(&intent.adapter) {
                return Settle::StandIn(Some(stand_in));
            }
        }
        match registered {
            Some(adapter) if adapter.safe_on_branch() => Settle::Call(Some(adapter)),
            Some(_) => Settle::NotAvailable,
            // Nothing is registered, so nothing can be called: the node
            // is told so, as it would be anywhere.
            None => Settle::Call(None),
        }
    }

    /// An attempt at an effect has come back. Record what became of it:
    /// see [`Self::settle_attempt`].
    fn complete_effect(
        &self,
        intent: &EffectIntent,
        attempt: u32,
        outcome: EffectOutcome,
        counters: BTreeMap<String, u64>,
        source: EffectSource,
    ) {
        let mut inner = self.inner.lock();
        // While a recording is being followed, the result waits for the
        // place in it where this attempt was settled.
        loop {
            if inner.shutdown {
                return;
            }
            // The kernel stopped waiting for this call: it settled the
            // effect as timed out, or gave up on this attempt and went
            // on to the next. Whatever is out by now, the result is
            // discarded. What the call counted is still metered, marked
            // late.
            let awaited = inner
                .model
                .pending_effects()
                .get(&intent.id)
                .is_some_and(|pending| pending.attempt == attempt && pending.dispatched);
            if !awaited {
                if inner
                    .in_flight
                    .get(&intent.id)
                    .is_some_and(|call| call.attempt == attempt)
                {
                    inner.in_flight.remove(&intent.id);
                }
                if inner.model.timed_out(&intent.id) {
                    let _ = self.commit(
                        &mut inner,
                        RuntimeRecordV1::EffectReturnedLate {
                            effect_id: intent.id.clone(),
                            run_id: intent.run_id.clone(),
                            node_id: intent.node_id.clone(),
                            counters,
                            source,
                            returned_at_ms: unix_time_ms(),
                            attempt,
                        },
                    );
                }
                return;
            }
            if inner.may_complete(intent) {
                break;
            }
            self.changed.wait(&mut inner);
        }
        inner.in_flight.remove(&intent.id);
        // Ignoring the error is right: commit has already stopped the
        // kernel and recorded why.
        let _ = self.settle_attempt(&mut inner, intent, attempt, outcome, counters, source);
    }

    /// Dead-letter a message whose target is gone or no longer accepts it.
    fn dead_letter_if_undeliverable(
        &self,
        inner: &mut Inner,
        message: &DurableMessage,
    ) -> Result<bool, KernelError> {
        let orphaned_in = inner.model.orphaned_in(&message.id);
        let (cause, reason) = match inner.model.structure().nodes.get(&message.to) {
            _ if inner.model.is_cancelled(&message.run_id) => (
                DeadLetterCause::RunStopped,
                "its run was cancelled by the host".to_owned(),
            ),
            _ if inner.model.is_stopped(&message.run_id) => (
                DeadLetterCause::RunStopped,
                "its run was stopped at its cap".to_owned(),
            ),
            // A new node may have taken the id since. The result is not
            // for it.
            _ if orphaned_in.is_some() => (
                DeadLetterCause::TargetGone,
                format!(
                    "node `{}`, which asked for this, was removed in version {}",
                    message.to,
                    orphaned_in.unwrap_or_default()
                ),
            ),
            None => (
                DeadLetterCause::TargetGone,
                format!("node `{}` no longer exists", message.to),
            ),
            Some(node) if !accepts_by_its_route(node, message) => (
                DeadLetterCause::NotAccepted,
                format!(
                    "node `{}` does not accept `{}`",
                    message.to, message.message_type
                ),
            ),
            Some(_) => return Ok(false),
        };
        self.commit(
            inner,
            RuntimeRecordV1::MessageDeadLettered {
                resulting_status: inner.model.status_after(
                    &message.run_id,
                    -1,
                    0,
                    Some(RunStatus::Failed),
                ),
                message_id: message.id.clone(),
                run_id: message.run_id.clone(),
                node_id: message.to.clone(),
                reason,
                dead_lettered_at_ms: unix_time_ms(),
                cause,
                suspends_node: false,
            },
        )?;
        Ok(true)
    }
}

/// Why a pause, drain or resume of a node would be refused, if it would.
/// A node that is not there cannot be stopped or started. A control that
/// would change nothing is refused, so that every record of one says
/// something happened.
fn control_refused(model: &Model, node: &str, control: NodeControl) -> Option<ControlError> {
    if !model.structure().nodes.contains_key(node) {
        return Some(ControlError::UnknownNode(node.to_owned()));
    }
    let already = |state| ControlError::Already {
        node: node.to_owned(),
        state,
    };
    match (control, model.host_hold(node)) {
        (NodeControl::Pause, HostHold::Paused) => Some(already("paused")),
        (NodeControl::Drain, HostHold::Draining) => Some(already("draining")),
        (NodeControl::Resume, HostHold::Open) if model.suspension(node).is_none() => {
            Some(ControlError::NotStopped(node.to_owned()))
        }
        _ => None,
    }
}

/// Why a cancel of a run would be refused, if it would: the store does
/// not know the run, or it has ended.
fn cancel_refused(model: &Model, run: &RunId) -> Option<ControlError> {
    match model.run_status(run) {
        None => Some(ControlError::UnknownRun(run.clone())),
        Some(status) if status.is_terminal() => Some(ControlError::RunEnded {
            run: run.clone(),
            status,
        }),
        Some(_) => None,
    }
}

/// Whether a node takes a message, by the route the message came by. One
/// from outside must be of a type the node accepts from outside. Any
/// other, along an edge or back from an effect or the door, must be of a
/// type it accepts.
///
/// The two lists are separate, and a type may be in one and not the
/// other. Judging outside mail by the second list would dead-letter, on
/// recovery, every outside message that was still waiting at a crash.
pub(crate) fn accepts_by_its_route(node: &NodeSpec, message: &DurableMessage) -> bool {
    let types = if message.from == INGRESS {
        &node.contract.accepts_external
    } else {
        &node.contract.accepts
    };
    types.contains(&message.message_type)
}

/// Submit nodes' change requests, one at a time, in the order they were
/// committed. This is its own thread because the door may wait for the
/// nodes a change touches, and no worker should stand idle while it does.
fn request_loop(shared: &Arc<Shared>) {
    loop {
        let pending = {
            let mut inner = shared.inner.lock();
            loop {
                if inner.shutdown {
                    return;
                }
                // While a recording is being followed, a request waits
                // for the place in it where it was settled.
                if let Some(pending) = inner.model.pending_requests().first() {
                    if inner.may_submit(pending) {
                        break pending.clone();
                    }
                }
                shared.changed.wait(&mut inner);
            }
        };
        ChangeDoor::new(Arc::clone(shared)).submit_for_node(&pending);
        // The door settles a request by a change record or a refusal. If
        // it is still pending, the kernel has stopped; do not spin on it.
        let inner = shared.inner.lock();
        let unsettled = inner
            .model
            .pending_requests()
            .first()
            .is_some_and(|first| first.request.id == pending.request.id);
        if unsettled {
            return;
        }
    }
}

/// The message of this id, if this record is the one that carries it.
/// Every message has its body in one record, but for word that a send
/// was dropped with its target, which is in none.
fn body_in<'a>(record: &'a RuntimeRecordV1, id: &MessageId) -> Option<&'a DurableMessage> {
    let found: Option<&DurableMessage> =
        match record {
            RuntimeRecordV1::RunStarted { message, .. }
            | RuntimeRecordV1::QueueFullNoticed { message, .. }
            | RuntimeRecordV1::ScheduleFired { message, .. }
            | RuntimeRecordV1::SuspensionNoticed { message, .. }
            | RuntimeRecordV1::MessageResent { message, .. }
            | RuntimeRecordV1::MessageEnqueued(message)
            | RuntimeRecordV1::HoldExpired { told: message, .. } => Some(message),
            RuntimeRecordV1::ActivationCommitted(commit) => commit
                .emitted_messages
                .iter()
                .chain(commit.flow.undelivered.iter().flat_map(|refused| {
                    std::iter::once(&refused.message).chain(refused.told.as_ref())
                }))
                .find(|message| message.id == *id),
            RuntimeRecordV1::EffectCompleted { result_message, .. } => result_message.as_ref(),
            RuntimeRecordV1::StructureChanged(change) => change.outcome_message.as_ref(),
            RuntimeRecordV1::ChangeRefused {
                outcome_message, ..
            } => outcome_message.as_ref(),
            RuntimeRecordV1::SendGivenUp { told, .. } => told.as_ref(),
            _ => None,
        };
    found.filter(|message| message.id == *id)
}

/// What a node is told when a timer of its fires: the key it gave the
/// timer, and when it was due.
fn timer_payload(intent: &EffectIntent, due_at_ms: u64) -> serde_json::Value {
    serde_json::json!({ "key": intent.key, "due_at_ms": due_at_ms })
}

/// A stand-in for the kernel's clock that answers at once. Given to a
/// branch under the name [`CLOCK`], it lets a timer that the recording
/// does not have fire without the replay waiting for it.
#[derive(Debug, Clone, Copy, Default)]
pub struct ClockAtOnce;

impl DurableEffectAdapter for ClockAtOnce {
    fn replay_policy(&self) -> ReplayPolicy {
        ReplayPolicy::Idempotent
    }

    fn execute<'a>(
        &'a self,
        _effect_id: &'a EffectId,
        _operation: &'a str,
        _input: &'a serde_json::Value,
    ) -> graphreact_persistence::ReportFuture<'a> {
        Box::pin(async { EffectReport::ok(serde_json::Value::Null) })
    }

    fn safe_on_branch(&self) -> bool {
        true
    }
}

/// An attempt at an effect whose dispatch record is written.
struct Dispatched {
    /// How the attempt is to be settled.
    settle: Settle,
    /// Which attempt it is, counted from one.
    attempt: u32,
    /// For a timer, when it is due.
    timer_due: Option<u64>,
}

/// What a handler asked for about seats, apart from its sends.
struct FlowAsks {
    hold: bool,
    hold_ms: Option<u64>,
    released: Vec<MessageId>,
    full_asks: Vec<FullAsk>,
    cancelled_timers: Vec<EffectId>,
    resumed: Vec<String>,
}

/// What became of the messages one activation sent.
struct Sends {
    /// Those that are in the log to be delivered: in their target's
    /// queue or a seat, or waiting to get in.
    emitted: Vec<DurableMessage>,
    /// What each of those does if its target is full, and those that
    /// were refused at once.
    flow: ActivationFlow,
    /// How many of `emitted` will wait to leave.
    waiting: usize,
}

/// Watch the clock for what falls due: a send that has waited as long as
/// it may. One thread, woken by every change and by the next deadline.
fn clock_loop(shared: &Arc<Shared>) {
    let mut inner = shared.inner.lock();
    loop {
        if inner.shutdown {
            return;
        }
        // If either of these fails the kernel has stopped and recorded
        // why.
        if shared.apply_recorded_controls(&mut inner).is_err() {
            return;
        }
        if inner.note_stall() {
            shared.changed.notify_all();
        }
        let Ok(next) = shared.settle_what_is_due(&mut inner) else {
            return;
        };
        match next {
            Some(due) => {
                let wait = Duration::from_millis(due.saturating_sub(unix_time_ms()).max(1));
                shared.changed.wait_for(&mut inner, wait);
            }
            None => shared.changed.wait(&mut inner),
        }
    }
}

fn worker_loop(shared: &Arc<Shared>) {
    loop {
        let job = {
            let mut inner = shared.inner.lock();
            loop {
                if inner.shutdown {
                    return;
                }
                if let Some(job) = shared.start_activation(&mut inner) {
                    break job;
                }
                // Nothing can start. If that is because the recording
                // being followed asks for a step that cannot be taken
                // here, following ends, and everything is looked at
                // again.
                if inner.note_stall() {
                    shared.changed.notify_all();
                    continue;
                }
                shared.changed.wait(&mut inner);
            }
        };
        // The handler runs with no lock held. However long it takes, only
        // this node's mail waits.
        let outcome = shared.run_handler(&job);
        shared.finish_activation(job, outcome);
    }
}

pub struct Kernel {
    shared: Arc<Shared>,
    workers: Vec<JoinHandle<()>>,
    runtime: Option<tokio::runtime::Runtime>,
}

impl Kernel {
    /// Start a new store at `config.root` with `genesis` as version 1.
    pub fn create(
        config: &KernelConfig,
        components: Components,
        adapters: EffectAdapterRegistry,
        genesis: Structure,
    ) -> Result<Self, KernelError> {
        Self::create_with(config, components, adapters, genesis, None)
    }

    /// Start a new store with `genesis` as version 1, to replay a
    /// recording that began from the same structure with nothing in it.
    /// Call [`Self::replay`] to send the recorded outside messages.
    ///
    /// To replay runs that began part-way through a store's life, with
    /// its state as it then was, take a branch of that store instead.
    pub fn create_replaying(
        config: &KernelConfig,
        components: Components,
        adapters: EffectAdapterRegistry,
        genesis: Structure,
        recording: Recording,
        options: &ReplayOptions,
    ) -> Result<Self, KernelError> {
        let replay = ReplayState::new(recording, options);
        Self::create_with(config, components, adapters, genesis, Some(replay))
    }

    fn create_with(
        config: &KernelConfig,
        components: Components,
        adapters: EffectAdapterRegistry,
        genesis: Structure,
        replay: Option<ReplayState>,
    ) -> Result<Self, KernelError> {
        let bundles = config.root.join("bundles");
        if bundles
            .read_dir()
            .is_ok_and(|mut entries| entries.next().is_some())
        {
            return Err(KernelError::AlreadyExists(config.root.clone()));
        }
        check_runnable(&genesis, &components)?;
        let deployment_id = DeploymentId::new();
        let bundle = genesis.to_bundle(deployment_id.clone());
        let engine = LocalPersistence::open(config.store(LocalConfig::new(
            &config.root,
            deployment_id,
            bundle.digest,
        )))?;
        futures::executor::block_on(engine.put_bundle(&bundle))?;
        Self::start(
            config,
            engine,
            1,
            components,
            adapters,
            Model::genesis(genesis),
            replay,
        )
    }

    /// Reopen the store at `config.root` and rebuild everything from its log.
    pub fn recover(
        config: &KernelConfig,
        components: Components,
        adapters: EffectAdapterRegistry,
    ) -> Result<Self, KernelError> {
        let store = config.store(LocalConfig::discover(&config.root)?);
        let fencing = store.fencing_token;
        // Opening the store cuts off a record that a crash left half
        // written. The model is read after that, from the newest
        // snapshot that can be used and the records after it.
        let engine = LocalPersistence::open(store)?;
        let loaded = snapshot::load(&config.place().reader()?)?;
        let started = Started::of(&loaded);
        let mut model = loaded.model;
        check_runnable(model.structure(), &components)?;
        // A branch opened this way is still a branch. If its replay was
        // left part-way, the log is made to say so here too.
        note_a_replay_found_part_way(&engine, fencing, &mut model)?;
        let kernel = Self::start(config, engine, fencing, components, adapters, model, None)?;
        kernel.shared.inner.lock().started = Some(started);
        Ok(kernel)
    }

    /// How this kernel's model was read when it started on its store:
    /// from which snapshot, and how many records after it. `None` for a
    /// kernel that made its store.
    #[must_use]
    pub fn started(&self) -> Option<Started> {
        self.shared.inner.lock().started.clone()
    }

    pub(crate) fn start(
        config: &KernelConfig,
        engine: LocalPersistence,
        fencing: u64,
        components: Components,
        adapters: EffectAdapterRegistry,
        model: Model,
        replay: Option<ReplayState>,
    ) -> Result<Self, KernelError> {
        if adapters.get(CLOCK).is_some() {
            return Err(KernelError::ReservedAdapter(CLOCK.to_owned()));
        }
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .thread_name("grx-kernel-effects")
            .enable_all()
            .build()
            .map_err(KernelError::Runtime)?;
        let shared = Arc::new(Shared {
            place: config.place(),
            engine: Arc::new(engine),
            fencing,
            components,
            adapters,
            inner: Mutex::new(Inner {
                model,
                running: HashSet::new(),
                held: HashSet::new(),
                ready: VecDeque::new(),
                queued: HashSet::new(),
                shutdown: false,
                fault: None,
                replay,
                in_flight: HashMap::new(),
                retrying: HashSet::new(),
                late_counts_to_write: 0,
                last_record_at: Instant::now(),
                started: None,
            }),
            changed: Condvar::new(),
            door: Mutex::new(()),
            door_wait_timeout: config.door_wait_timeout,
            default_step_cap: config.default_step_cap,
            default_send_deadline_ms: u64::try_from(config.default_send_deadline.as_millis())
                .unwrap_or(u64::MAX),
            defaults: Defaults {
                effect_deadline_ms: u64::try_from(config.default_effect_deadline.as_millis())
                    .unwrap_or(u64::MAX),
                hold_ms: u64::try_from(config.default_hold_deadline.as_millis())
                    .unwrap_or(u64::MAX),
            },
            suspend_after: config.suspend_after.max(1),
            effects: runtime.handle().clone(),
        });
        shared.resume()?;
        let mut workers = (0..config.workers.max(1))
            .map(|index| {
                let shared = Arc::clone(&shared);
                std::thread::Builder::new()
                    .name(format!("grx-kernel-worker-{index}"))
                    .spawn(move || worker_loop(&shared))
                    .map_err(KernelError::Runtime)
            })
            .collect::<Result<Vec<_>, _>>()?;
        let requests = Arc::clone(&shared);
        workers.push(
            std::thread::Builder::new()
                .name("grx-kernel-requests".to_owned())
                .spawn(move || request_loop(&requests))
                .map_err(KernelError::Runtime)?,
        );
        let clock = Arc::clone(&shared);
        workers.push(
            std::thread::Builder::new()
                .name("grx-kernel-clock".to_owned())
                .spawn(move || clock_loop(&clock))
                .map_err(KernelError::Runtime)?,
        );
        Ok(Self {
            shared,
            workers,
            runtime: Some(runtime),
        })
    }

    /// Send a message in from outside. This starts a run, which ends when
    /// nothing it caused is left undelivered or unfinished, or when it is
    /// stopped at the kernel's default cap on steps.
    pub fn send(
        &self,
        target: &str,
        message_type: &str,
        payload: serde_json::Value,
    ) -> Result<RunId, SendError> {
        self.send_with_cap(target, message_type, payload, self.shared.default_step_cap)
    }

    /// Send a message in from outside with a cap of its own on the steps
    /// its run may take, in place of the kernel's default.
    pub fn send_with_cap(
        &self,
        target: &str,
        message_type: &str,
        payload: serde_json::Value,
        step_cap: u64,
    ) -> Result<RunId, SendError> {
        let mut inner = self.shared.inner.lock();
        inner.check_alive()?;
        let node = inner
            .model
            .structure()
            .nodes
            .get(target)
            .ok_or_else(|| SendError::UnknownNode(target.to_owned()))?;
        if !node.contract.accepts_external.contains(message_type) {
            return Err(SendError::NotAcceptedFromOutside {
                node: target.to_owned(),
                message_type: message_type.to_owned(),
            });
        }
        // The host is not made to wait: a node that takes nothing more
        // refuses, and nothing is written. The error says whether the
        // node is full or has been stopped.
        if let Some(why) = inner.model.no_room(target) {
            return Err(SendError::no_room(target, why));
        }
        let run_id = RunId::new();
        let message = DurableMessage {
            id: MessageId::new(),
            run_id: run_id.clone(),
            attempt_id: AttemptId::new(),
            correlation_id: correlation_for(&run_id),
            from: INGRESS.to_owned(),
            to: target.to_owned(),
            message_type: message_type.to_owned(),
            payload,
            ttl: 0,
            created_at_ms: unix_time_ms(),
            direct: false,
        };
        // The cap goes into the log with the message that starts the run,
        // so recovery knows it.
        self.shared.commit(
            &mut inner,
            RuntimeRecordV1::RunStarted { message, step_cap },
        )?;
        Ok(run_id)
    }

    /// The records of `runs` in this store's log, as something another
    /// kernel can replay.
    pub fn recording(&self, runs: &[RunId]) -> Result<Recording, RecordingError> {
        let genesis = futures::executor::block_on(self.shared.engine.read_bundle())
            .map_err(KernelError::from)?
            .ok_or(KernelError::MissingGenesis)?;
        let genesis = Structure::from_bundle(&genesis).map_err(KernelError::from)?;
        Recording::of(&genesis, &self.log()?, runs)
    }

    /// How far this kernel has followed the recording it is replaying.
    /// `None` if it was not started to replay one.
    #[must_use]
    pub fn followed(&self) -> Option<FollowReport> {
        self.shared
            .inner
            .lock()
            .replay
            .as_ref()
            .map(ReplayState::report)
    }

    /// Send the recorded outside messages again, in their original order,
    /// and wait for the runs they start to end.
    ///
    /// While the recording is being followed, each message is sent at the
    /// place in it where it arrived. Otherwise a message is sent once
    /// every chosen run that had ended before it in the recording has
    /// ended here; runs that overlapped in the recording may overlap.
    ///
    /// The replay goes on waiting for as long as records are being
    /// written here, by any run. It gives up only when nothing has been
    /// written for the replay's wait setting: then nothing further is
    /// sent, the kernel stops following, and the error names the runs
    /// that were being waited on. So a replay that is slow but moving is
    /// never given up, and one that is stuck on a call that will not
    /// return is.
    ///
    /// A replay that is following is not over when its runs have ended.
    /// It is over when it has written everything the recording has for
    /// them, or has stopped following. If every run has ended and the
    /// rest of the recording is not written within the wait, following
    /// ends there and the replay returns: the report says where it
    /// stopped.
    pub fn replay(&self) -> Result<ReplayReport, ReplayError> {
        let (outside, wait) = {
            let inner = self.shared.inner.lock();
            let replay = inner.replay.as_ref().ok_or(ReplayError::NotReplaying)?;
            (replay.recording().outside().to_vec(), replay.wait)
        };
        let all: Vec<RunId> = outside
            .iter()
            .map(|sent| sent.message.run_id.clone())
            .collect();
        let unfinished = |inner: &Inner, runs: &[RunId]| -> Vec<RunId> {
            runs.iter()
                .filter(|run| {
                    !inner
                        .model
                        .run_status(run)
                        .is_some_and(RunStatus::is_terminal)
                })
                .cloned()
                .collect()
        };
        // The moment the replay gives up, unless a record is written
        // first: the wait, counted from the last record or from when
        // this wait began, whichever is later. A record written long
        // before the replay was asked for does not count against it.
        let gives_up_at =
            |inner: &Inner, started: Instant| inner.last_record_at.max(started) + wait;
        for (index, sent) in outside.iter().enumerate() {
            let run = &sent.message.run_id;
            let started = Instant::now();
            let mut inner = self.shared.inner.lock();
            loop {
                inner.check_alive()?;
                // Sent already, by an earlier call.
                if inner.model.run_status(run).is_some() {
                    break;
                }
                let turn = inner
                    .replay
                    .as_ref()
                    .is_none_or(|replay| replay.may_send(run));
                let mut waiting_on = unfinished(&inner, &sent.after);
                if turn && waiting_on.is_empty() {
                    self.send_recorded(&mut inner, sent)?;
                    break;
                }
                let deadline = gives_up_at(&inner, started);
                if Instant::now() >= deadline {
                    if waiting_on.is_empty() {
                        // Its turn in the recording never came: the runs
                        // already sent did not get that far.
                        waiting_on = unfinished(&inner, &all[..index]);
                    }
                    let still_going = unfinished(&inner, &all[..index]);
                    return Err(self.give_up(
                        &mut inner,
                        waiting_on,
                        started,
                        &all[index..],
                        still_going,
                    ));
                }
                self.shared.changed.wait_until(&mut inner, deadline);
            }
        }
        let started = Instant::now();
        let mut inner = self.shared.inner.lock();
        loop {
            inner.check_alive()?;
            let waiting_on = unfinished(&inner, &all);
            // A replay that is following is not over until it has
            // written everything the recording has for its runs. A run
            // can have ended with something of it still to be written:
            // a cancelled run whose call has yet to come back, or a
            // call that timed out and comes back late.
            let more_to_write = inner
                .replay
                .as_ref()
                .is_some_and(ReplayState::still_following);
            if waiting_on.is_empty() && !more_to_write {
                break;
            }
            let deadline = gives_up_at(&inner, started);
            if Instant::now() >= deadline {
                if waiting_on.is_empty() {
                    // Every run has ended, and what the recording has
                    // after that was not written in the time given.
                    // Following ends there, as it does at any step that
                    // cannot be taken, and the replay is over: it did
                    // not reproduce its recording.
                    if let Some(replay) = inner.replay.as_mut() {
                        replay.differed(None);
                    }
                    self.shared.changed.notify_all();
                    break;
                }
                let still_going = waiting_on.clone();
                return Err(self.give_up(&mut inner, waiting_on, started, &[], still_going));
            }
            self.shared.changed.wait_until(&mut inner, deadline);
        }
        let follow = inner
            .replay
            .as_ref()
            .map(ReplayState::report)
            .ok_or(ReplayError::NotReplaying)?;
        let runs = all
            .into_iter()
            .filter_map(|run| inner.model.run_status(&run).map(|status| (run, status)))
            .collect();
        Ok(ReplayReport { follow, runs })
    }

    /// The replay has waited as long as it may. Record that it was
    /// interrupted, stop following, so that whatever was held back by the
    /// recording can go on, and say what was being waited for.
    ///
    /// `unsent` are the chosen runs whose outside messages were never
    /// sent, and `unfinished` those that had begun and not ended.
    fn give_up(
        &self,
        inner: &mut Inner,
        waiting_on: Vec<RunId>,
        started: Instant,
        unsent: &[RunId],
        unfinished: Vec<RunId>,
    ) -> ReplayError {
        // If this fails the kernel has stopped and recorded why.
        let _ = self.shared.commit(
            inner,
            RuntimeRecordV1::ReplayInterrupted {
                kind: ReplayInterruption::GaveUp,
                unsent: unsent.to_vec(),
                unfinished,
                interrupted_at_ms: unix_time_ms(),
            },
        );
        if let Some(replay) = inner.replay.as_mut() {
            replay.differed(None);
        }
        self.shared.changed.notify_all();
        ReplayError::TimedOut {
            waiting_on,
            waited: started.elapsed(),
            unsent: unsent.to_vec(),
        }
    }

    /// Send one recorded outside message again, exactly as it was: the
    /// same message id, run id and cap. If the node it was for is gone, or
    /// no longer takes that type from outside, the message is recorded and
    /// then dead-lettered, so the run is seen to have failed here.
    fn send_recorded(&self, inner: &mut Inner, sent: &Outside) -> Result<(), KernelError> {
        let message = &sent.message;
        // A message from outside must be of a type the node takes from
        // outside. A notice travels on a system route, like a result. A
        // message sent again is judged by the route it first came by.
        let accepts = |node: &NodeSpec| {
            if sent.resent.is_some() {
                accepts_by_its_route(node, message)
            } else if sent.full_queue.is_some() || sent.suspended.is_some() {
                node.contract.accepts.contains(&message.message_type)
            } else {
                node.contract
                    .accepts_external
                    .contains(&message.message_type)
            }
        };
        let undeliverable = match inner.model.structure().nodes.get(&message.to) {
            None => Some((
                DeadLetterCause::TargetGone,
                format!("node `{}` does not exist here", message.to),
            )),
            Some(node) if !accepts(node) => Some((
                DeadLetterCause::NotAccepted,
                format!(
                    "node `{}` does not accept `{}` here",
                    message.to, message.message_type
                ),
            )),
            // The host would have been refused. A replay has to send the
            // message all the same, so that the run is seen here, and
            // seen to have failed.
            // The cause is the one for a message that found no room.
            // The reason says whether the node is full or was stopped.
            Some(_) if inner.model.takes_no_more(&message.to) => Some((
                DeadLetterCause::Full,
                format!(
                    "node `{}` is {} here",
                    message.to,
                    match inner.model.no_room(&message.to) {
                        Some(NoRoom::Draining) => "draining",
                        Some(NoRoom::Paused) => "paused, with its queue at its limit,",
                        Some(NoRoom::Suspended) => "suspended, with its queue at its limit,",
                        Some(NoRoom::Full) | None => "full",
                    }
                ),
            )),
            Some(_) => None,
        };
        let began = if let Some(queue) = &sent.full_queue {
            RuntimeRecordV1::QueueFullNoticed {
                message: message.clone(),
                step_cap: sent.step_cap,
                queue: queue.clone(),
                full_for_ms: 0,
            }
        } else if let Some(fired) = &sent.fired {
            RuntimeRecordV1::ScheduleFired {
                message: message.clone(),
                step_cap: sent.step_cap,
                schedule: fired.schedule.clone(),
                slot: fired.slot,
                covers: fired.covers,
            }
        } else if let Some(node) = &sent.suspended {
            RuntimeRecordV1::SuspensionNoticed {
                message: message.clone(),
                step_cap: sent.step_cap,
                node: node.clone(),
            }
        } else if let Some(resent) = &sent.resent {
            RuntimeRecordV1::MessageResent {
                message: message.clone(),
                step_cap: sent.step_cap,
                original: resent.original.clone(),
                original_run: resent.original_run.clone(),
            }
        } else {
            RuntimeRecordV1::RunStarted {
                message: message.clone(),
                step_cap: sent.step_cap,
            }
        };
        self.shared.commit(inner, began)?;
        if let Some((cause, reason)) = undeliverable {
            self.shared.commit(
                inner,
                RuntimeRecordV1::MessageDeadLettered {
                    resulting_status: inner.model.status_after(
                        &message.run_id,
                        -1,
                        0,
                        Some(RunStatus::Failed),
                    ),
                    message_id: message.id.clone(),
                    run_id: message.run_id.clone(),
                    node_id: message.to.clone(),
                    reason,
                    dead_lettered_at_ms: unix_time_ms(),
                    cause,
                    suspends_node: false,
                },
            )?;
        }
        Ok(())
    }

    /// Pause a node. It handles nothing until it is resumed. Mail still
    /// enters its queue until that is at its limit, and then senders
    /// wait and the host is refused, with an error that says the node is
    /// paused. A node the host paused is not full, and nobody who asked
    /// to be told of a full queue is told of this one.
    ///
    /// Pausing, draining and resuming are the host's, and each is one
    /// record. None is a structural change: the structure and its
    /// version stay as they are. Each is refused when called on a
    /// thread that is running a handler.
    pub fn pause_node(&self, node: &str) -> Result<(), ControlError> {
        self.control(node, NodeControl::Pause)
    }

    /// Drain a node. It handles what it has in hand and in its queue,
    /// and takes in nothing new: senders wait, and the host is refused,
    /// with an error that says the node is draining. Once it is empty
    /// it stays closed until it is resumed. A draining node is not
    /// full, and nobody who asked to be told of a full queue is told of
    /// this one.
    pub fn drain_node(&self, node: &str) -> Result<(), ControlError> {
        self.control(node, NodeControl::Drain)
    }

    /// Resume a node that is paused, draining or suspended. It works
    /// again and takes mail again, and its count of failures starts
    /// afresh.
    pub fn resume_node(&self, node: &str) -> Result<(), ControlError> {
        self.control(node, NodeControl::Resume)
    }

    fn control(&self, node: &str, control: NodeControl) -> Result<(), ControlError> {
        if in_handler() {
            return Err(ControlError::CalledFromHandler);
        }
        let mut inner = self.shared.inner.lock();
        inner.check_alive()?;
        if let Some(refused) = control_refused(&inner.model, node, control) {
            return Err(refused);
        }
        self.shared.commit(
            &mut inner,
            RuntimeRecordV1::NodeControlled {
                node_id: node.to_owned(),
                control,
                at_ms: unix_time_ms(),
            },
        )?;
        Ok(())
    }

    /// Cancel a run that has not ended. One record: the run's waiting
    /// mail is set aside in it, by id, including the input of any
    /// activation in progress, whose work is then discarded. Its seats
    /// are freed and its timers cancelled. Calls it has out are asked
    /// to stop, where their adapter can; one that comes back anyway is
    /// recorded, and its result set aside. The run ends `Cancelled`.
    pub fn cancel_run(&self, run: &RunId) -> Result<(), ControlError> {
        if in_handler() {
            return Err(ControlError::CalledFromHandler);
        }
        let mut inner = self.shared.inner.lock();
        inner.check_alive()?;
        if let Some(refused) = cancel_refused(&inner.model, run) {
            return Err(refused);
        }
        self.shared.end_run(&mut inner, run, true)?;
        Ok(())
    }

    /// Send a set-aside message again. Every dead letter is set aside,
    /// whatever set it aside.
    ///
    /// This starts a new run, with the kernel's default cap, and the run
    /// the message was first part of stays as it ended. The message
    /// sent is the body of the first under a new id. It is work,
    /// needing a seat or room in the queue, even if it was first an
    /// answer: the item it answered is gone.
    ///
    /// The model does not keep the bodies of set-aside messages. The
    /// body is read from the log. Nothing is written if it cannot be,
    /// or if the node the message was for is gone, no longer takes the
    /// type by the route the message first came by, or is full.
    pub fn resend(&self, message: &MessageId) -> Result<RunId, ResendError> {
        if in_handler() {
            return Err(ResendError::CalledFromHandler);
        }
        {
            let inner = self.shared.inner.lock();
            inner.check_alive()?;
            if inner.model.set_aside(message).is_none() {
                return Err(ResendError::NotSetAside(message.clone()));
            }
        }
        // The log is read without the lock, so the kernel goes on
        // working meanwhile. A set-aside message stays set aside, so
        // nothing found here can be out of date.
        let unreadable = |detail: String| ResendError::BodyUnreadable {
            message: message.clone(),
            detail,
        };
        // Every segment that can be found is read: the live ones, and
        // the archived ones where the archive is.
        let log = self
            .shared
            .place
            .reader()
            .and_then(|reader| reader.read_log())
            .map_err(|error| unreadable(error.to_string()))?;
        let Some(body) = log
            .records
            .iter()
            .find_map(|record| body_in(record, message))
        else {
            // Not in what could be read. If that was not the whole log,
            // it is in a segment that could not be found.
            if log.first_sequence > 0 {
                return Err(unreadable(format!(
                    "records before {} of the log are in no segment of the store and in no archive this kernel was told of, and the message is not among the records that are",
                    log.first_sequence
                )));
            }
            return Err(unreadable(
                "no record holds it; word that a send was dropped with its target is worked out from the change record and never written"
                    .to_owned(),
            ));
        };
        let mut inner = self.shared.inner.lock();
        inner.check_alive()?;
        let Some(node) = inner.model.structure().nodes.get(&body.to) else {
            return Err(ResendError::TargetGone(body.to.clone()));
        };
        if !accepts_by_its_route(node, body) {
            return Err(ResendError::NotAccepted {
                node: body.to.clone(),
                message_type: body.message_type.clone(),
            });
        }
        if let Some(why) = inner.model.no_room(&body.to) {
            return Err(ResendError::no_room(&body.to, why));
        }
        let run_id = RunId::new();
        let again = DurableMessage {
            id: MessageId::new(),
            run_id: run_id.clone(),
            attempt_id: AttemptId::new(),
            correlation_id: correlation_for(&run_id),
            created_at_ms: unix_time_ms(),
            ..body.clone()
        };
        self.shared.commit(
            &mut inner,
            RuntimeRecordV1::MessageResent {
                message: again,
                step_cap: self.shared.default_step_cap,
                original: message.clone(),
                original_run: body.run_id.clone(),
            },
        )?;
        Ok(run_id)
    }

    /// Score a run or one message as the host, under a label of the
    /// host's choosing. The kernel adds every structure digest the subject
    /// ran under.
    ///
    /// Nothing is written if the score is not accepted. It is refused when
    /// called on a thread that is running a handler: a node scores with
    /// `ctx.score`, and only if it is a judge. Like the door's, that guard
    /// catches accidents, not a handler that starts a thread of its own.
    pub fn score<I, S>(
        &self,
        subject: ScoreSubject,
        label: impl Into<String>,
        measures: I,
    ) -> Result<Score, ScoreError>
    where
        I: IntoIterator<Item = (S, Measure)>,
        S: Into<String>,
    {
        if in_handler() {
            return Err(ScoreError::CalledFromHandler);
        }
        let measures = measures_of(measures)?;
        let mut inner = self.shared.inner.lock();
        inner.check_alive()?;
        let Some(digests) = inner.model.ran_under(&subject) else {
            return Err(ScoreError::UnknownSubject(subject));
        };
        let score = Score {
            subject,
            judge: Judge::Host {
                label: label.into(),
            },
            measures,
            digests,
            scored_at_ms: unix_time_ms(),
        };
        self.shared
            .commit(&mut inner, RuntimeRecordV1::ScoreRecorded(score.clone()))?;
        Ok(score)
    }

    /// Every score given, by a judge node or by the host, in log order.
    #[must_use]
    pub fn scores(&self) -> Vec<Score> {
        self.shared.inner.lock().model.scores().to_vec()
    }

    /// Scores that were refused, in log order.
    #[must_use]
    pub fn refused_scores(&self) -> Vec<RefusedScoreEntry> {
        self.shared.inner.lock().model.refused_scores().to_vec()
    }

    /// The one way to change the structure.
    #[must_use]
    pub fn door(&self) -> ChangeDoor {
        ChangeDoor::new(Arc::clone(&self.shared))
    }

    #[must_use]
    pub fn version(&self) -> u64 {
        self.shared.inner.lock().model.version()
    }

    #[must_use]
    pub fn digest(&self) -> DeploymentDigest {
        self.shared.inner.lock().model.digest()
    }

    #[must_use]
    pub fn structure(&self) -> Arc<Structure> {
        Arc::clone(self.shared.inner.lock().model.structure())
    }

    #[must_use]
    pub fn history(&self) -> Vec<VersionEntry> {
        self.shared.inner.lock().model.history().to_vec()
    }

    #[must_use]
    pub fn state(&self, node: &str, key: &str) -> Option<serde_json::Value> {
        self.shared.inner.lock().model.node_state(node).remove(key)
    }

    #[must_use]
    pub fn run_status(&self, run: &RunId) -> Option<RunStatus> {
        self.shared.inner.lock().model.run_status(run)
    }

    #[must_use]
    pub fn dead_letters(&self) -> Vec<DeadLetter> {
        self.shared.inner.lock().model.dead_letters().to_vec()
    }

    /// What a node has left of its structure budget, from the log.
    #[must_use]
    pub fn balance(&self, node: &str) -> Option<u64> {
        self.shared.inner.lock().model.balance(node)
    }

    /// Every node's balance.
    #[must_use]
    pub fn balances(&self) -> BTreeMap<String, u64> {
        self.shared.inner.lock().model.balances().clone()
    }

    /// What a node has done, counted from the log. Recorded, never enforced.
    #[must_use]
    pub fn meter(&self, node: &str) -> Option<NodeMeter> {
        self.shared.inner.lock().model.meter(node).cloned()
    }

    /// Every living node's meter.
    #[must_use]
    pub fn meters(&self) -> BTreeMap<String, NodeMeter> {
        self.shared.inner.lock().model.meters().clone()
    }

    /// The meters of nodes that have been removed, oldest first.
    #[must_use]
    pub fn retired_meters(&self) -> Vec<RetiredMeter> {
        self.shared.inner.lock().model.retired_meters().to_vec()
    }

    /// How far a run has got against its cap on steps.
    #[must_use]
    pub fn run_steps(&self, run: &RunId) -> Option<RunSteps> {
        self.shared.inner.lock().model.run_steps(run)
    }

    /// Number of messages a node has not yet handled: what it may handle
    /// now, and the work queued for a seat.
    #[must_use]
    pub fn mailbox_len(&self, node: &str) -> usize {
        let inner = self.shared.inner.lock();
        inner.model.mailbox(node).map_or(0, VecDeque::len) + inner.model.queue(node).count()
    }

    /// Whether a node has an activation in progress right now.
    #[must_use]
    pub fn is_running(&self, node: &str) -> bool {
        self.shared.inner.lock().running.contains(node)
    }

    /// Why the kernel stopped, if it stopped on a failure.
    #[must_use]
    pub fn fault(&self) -> Option<String> {
        self.shared.inner.lock().fault.clone()
    }

    /// Take a snapshot of this kernel's store, as far as its log has
    /// been written. See [`crate::write_snapshot`]: the log is read as
    /// any reader reads it, outside the kernel's lock, so the kernel goes
    /// on working meanwhile, and one file is added to the store.
    pub fn snapshot(&self) -> Result<SnapshotInfo, KernelError> {
        snapshot::write_snapshot(self.shared.place.clone())
    }

    /// Move the segments of the log that the store can start without
    /// into its `archive` directory. Nothing is deleted.
    ///
    /// A segment is moved only once a snapshot taken after every record
    /// in it has been read back and checked: the file is whole by its
    /// checksum, the model in it reads, and the log still holds the
    /// record it was taken after. The newest snapshot that passes is
    /// used, and the report says which.
    ///
    /// Two segments stay whatever the snapshot stands in for. The last,
    /// which is being written to. And the one that holds the record the
    /// snapshot was taken after: a snapshot is checked against that
    /// record every time it is used, so the store cannot start from the
    /// snapshot without it.
    ///
    /// The host may afterwards move the archive directory away. A kernel
    /// started on the store then has to be told where it went to read
    /// what is in it: to send again a message whose body is there, or to
    /// read the whole log. Such a kernel still archives into the store's
    /// own directory, and reads both places.
    pub fn archive(&self) -> Result<ArchiveReport, KernelError> {
        let reader = self.shared.place.reader()?;
        let (position, passed_over) = snapshot::newest_that_reads_back(&reader)?;
        let Some(snapshot_position) = position else {
            return Err(KernelError::NoSnapshot(passed_over));
        };
        // Everything before the record the snapshot was taken after.
        let moved = self
            .shared
            .engine
            .archive_segments(snapshot_position.saturating_sub(1))?;
        Ok(ArchiveReport {
            snapshot_position,
            moved,
            passed_over,
        })
    }

    pub(crate) fn note_started(&self, started: Started) {
        self.shared.inner.lock().started = Some(started);
    }

    /// Where this kernel's store is, and its archive.
    #[must_use]
    pub fn place(&self) -> StorePlace {
        self.shared.place.clone()
    }

    /// Every record in the log, in order. An error if the log cannot be
    /// read from its beginning: its early segments were archived and the
    /// archive is not where this kernel was told.
    pub fn log(&self) -> Result<Vec<RuntimeRecordV1>, KernelError> {
        Ok(futures::executor::block_on(self.shared.engine.replay(0))?)
    }

    /// Block until `condition` holds for the model, or the timeout passes.
    /// Returns whether it held.
    pub fn wait_until(&self, timeout: Duration, mut condition: impl FnMut(&Model) -> bool) -> bool {
        let deadline = Instant::now() + timeout;
        let mut inner = self.shared.inner.lock();
        loop {
            if condition(&inner.model) {
                return true;
            }
            if inner.shutdown
                || self
                    .shared
                    .changed
                    .wait_until(&mut inner, deadline)
                    .timed_out()
            {
                return condition(&inner.model);
            }
        }
    }

    /// Block until no node has mail, no activation is running and no effect
    /// is unfinished, or the timeout passes. Returns whether it got there.
    pub fn wait_idle(&self, timeout: Duration) -> bool {
        let deadline = Instant::now() + timeout;
        let mut inner = self.shared.inner.lock();
        loop {
            if inner.idle() {
                return true;
            }
            if inner.shutdown
                || self
                    .shared
                    .changed
                    .wait_until(&mut inner, deadline)
                    .timed_out()
            {
                return inner.idle();
            }
        }
    }

    /// Stop the workers after their current activation and release the store.
    pub fn shutdown(mut self) {
        self.stop();
    }

    fn stop(&mut self) {
        {
            let mut inner = self.shared.inner.lock();
            inner.shutdown = true;
            self.shared.changed.notify_all();
        }
        for worker in self.workers.drain(..) {
            let _ = worker.join();
        }
        if let Some(runtime) = self.runtime.take() {
            // Effects still in flight are abandoned. Their intents are in
            // the log, so recovery picks them up.
            runtime.shutdown_background();
        }
    }
}

impl Drop for Kernel {
    fn drop(&mut self) {
        self.stop();
    }
}

impl Shared {
    /// Bring a freshly built model to a runnable state: settle anything a
    /// crash left half done, then queue every node that has mail.
    fn resume(self: &Arc<Self>) -> Result<(), KernelError> {
        let mut inner = self.inner.lock();

        // Mail for a node that no longer exists: an effect result that was
        // recorded just before a crash, with its dead letter not yet written.
        // Time with no process running does not count toward the wait of
        // a send, or toward how long a queue has been full. The process
        // cannot have said when it stopped, so the last record's time is
        // taken for that.
        // A schedule of the first structure has nothing to count its
        // slots from until the store has a record with a stamp. This
        // start is that record. A branch fires no schedules.
        let starts_a_schedule = inner.model.any_schedule_unanchored() && !inner.model.is_branch();
        if inner.model.has_waiting_sends()
            || inner.model.any_queue_timed()
            || inner.model.any_hold_timed()
            || starts_a_schedule
        {
            let last = inner.model.now_ms();
            let now = unix_time_ms().max(last);
            // A store with no record yet was not down before this.
            let stopped_at_ms = if last == 0 { now } else { last };
            self.commit(
                &mut inner,
                RuntimeRecordV1::Resumed {
                    stopped_at_ms,
                    resumed_at_ms: now,
                },
            )?;
        }

        let stranded: Vec<DurableMessage> = inner.model.undelivered_mail().cloned().collect();
        for message in &stranded {
            self.dead_letter_if_undeliverable(&mut inner, message)?;
        }

        // Effects with no completion record. One that was dispatched may or
        // may not have happened.
        let pending: Vec<_> = inner.model.pending_effects().values().cloned().collect();
        for effect in pending {
            // An effect left in flight by a stopped run is not called
            // again, whatever its replay rule. Whether it happened is not
            // known.
            // A timer the clock is to answer was armed by its dispatch
            // record. It is armed again from the log, with nothing
            // called and no new record.
            if is_timer(&effect.intent)
                && effect.dispatched
                && effect.source == Some(EffectSource::Called)
            {
                continue;
            }
            // An effect waiting between a failed attempt and the next
            // is the clock's to dispatch, when the next is due.
            if !effect.dispatched && effect.retry_at_ms.is_some() {
                continue;
            }
            let run_stopped = inner.model.is_stopped(&effect.intent.run_id);
            // A dispatch that reused a result, or held the call back,
            // called nothing, so settling it again risks nothing.
            let may_have_been_called = effect.dispatched
                && !matches!(
                    effect.source,
                    Some(EffectSource::Reused | EffectSource::NotAvailable)
                );
            // A call of a node that has since been removed, out when
            // the process stopped, will not return now, and is not made
            // again: no new attempt is made for an effect once its node
            // is gone. Whether it happened is not known.
            let node_gone = effect.orphaned_in.is_some();
            if run_stopped
                || (may_have_been_called
                    && (node_gone || effect.intent.replay_policy == ReplayPolicy::NonReplayable))
            {
                self.commit(
                    &mut inner,
                    RuntimeRecordV1::EffectCompleted {
                        effect_id: effect.intent.id.clone(),
                        outcome: EffectOutcome::Indeterminate,
                        result_message: None,
                        completed_at_ms: unix_time_ms(),
                        counters: BTreeMap::new(),
                        source: EffectSource::Called,
                    },
                )?;
            } else {
                // Idempotent: call again with the same effect id.
                self.spawn_effect(effect.intent);
            }
        }

        let waiting: Vec<String> = inner.model.nodes_with_mail().map(str::to_owned).collect();
        for node in waiting {
            inner.make_ready(&node);
        }
        Ok(())
    }
}

/// If the store is a branch whose replay was begun and is not finished,
/// record that the replay was interrupted: the process that was running
/// it stopped. Whatever is written after this is then never taken for
/// part of one unbroken replay.
///
/// This is done by whatever opens the store, before any worker starts,
/// so it does not matter how the store was opened.
pub(crate) fn note_a_replay_found_part_way(
    engine: &LocalPersistence,
    fencing: u64,
    model: &mut Model,
) -> Result<(), KernelError> {
    let Some(origin) = model.origin() else {
        return Ok(());
    };
    let (mut unsent, mut unfinished) = (Vec::new(), Vec::new());
    for run in &origin.chosen {
        match model.run_status(run) {
            None => unsent.push(run.clone()),
            Some(status) if !status.is_terminal() => unfinished.push(run.clone()),
            Some(_) => {}
        }
    }
    let begun = unsent.len() < origin.chosen.len();
    if !begun || (unsent.is_empty() && unfinished.is_empty()) {
        return Ok(());
    }
    let interrupted = RuntimeRecordV1::ReplayInterrupted {
        kind: ReplayInterruption::FoundPartWay,
        unsent,
        unfinished,
        interrupted_at_ms: unix_time_ms(),
    };
    futures::executor::block_on(engine.commit(fencing, std::slice::from_ref(&interrupted)))?;
    model.apply(&interrupted)?;
    Ok(())
}

impl Started {
    pub(crate) fn of(loaded: &snapshot::Loaded) -> Self {
        Self {
            from_snapshot: loaded.began_from,
            records_applied: loaded.records_applied,
            passed_over: loaded.passed_over.clone(),
        }
    }
}

/// Read a store into the model: from the newest snapshot that can be
/// used and the records after it, or from the first record.
pub(crate) fn fold(place: &StorePlace) -> Result<Model, KernelError> {
    Ok(snapshot::load(&place.reader()?)?.model)
}

/// Read what a store says, without starting a kernel on it: the
/// structure and its version, balances, meters, mailboxes, runs.
///
/// Nothing is written and nothing runs: the store is read through a
/// [`StoreReader`], which takes no lock and changes nothing. The store may
/// be open elsewhere, and a kernel may be running on it; what comes back
/// is the log as far as it had been written.
///
/// It is read as a kernel reads it on starting: from the newest snapshot
/// that can be used and the records after it. A store whose early
/// segments are archived somewhere else is named with that place:
/// `StorePlace::new(root).with_archive(dir)`.
pub fn read_model(store: impl Into<StorePlace>) -> Result<Model, KernelError> {
    let place: StorePlace = store.into();
    fold(&place)
}

/// The first structure of the store a reader is on.
pub(crate) fn genesis_of(reader: &StoreReader) -> Result<Structure, KernelError> {
    let genesis = reader
        .read_bundle(reader.deployment_digest())?
        .ok_or(KernelError::MissingGenesis)?;
    Ok(Structure::from_bundle(&genesis)?)
}

/// A structure can run when it is valid and every node's component is
/// registered with the contract the node declares.
pub(crate) fn check_runnable(
    structure: &Structure,
    components: &Components,
) -> Result<(), KernelError> {
    let mut errors: Vec<PlanError> = structure
        .validate()
        .into_iter()
        .map(PlanError::Invalid)
        .collect();
    errors.extend(
        structure
            .nodes
            .values()
            .filter_map(|node| components.check(node)),
    );
    if errors.is_empty() {
        Ok(())
    } else {
        Err(KernelError::InvalidStructure(errors))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_handler_mark_lasts_exactly_as_long_as_the_handler() {
        assert!(!in_handler());
        {
            let _outer = HandlerScope::enter();
            assert!(in_handler());
            {
                let _inner = HandlerScope::enter();
                assert!(in_handler());
            }
            assert!(in_handler(), "leaving an inner call does not clear it");
        }
        assert!(!in_handler());

        // A handler that panics leaves no mark behind.
        let panicked = catch_unwind(|| {
            let _inside = HandlerScope::enter();
            panic!("handler failed");
        });
        assert!(panicked.is_err());
        assert!(!in_handler());

        // The mark belongs to the thread. Another thread does not have it.
        let _inside = HandlerScope::enter();
        let elsewhere = std::thread::spawn(in_handler).join().unwrap();
        assert!(!elsewhere);
    }
    /// Makes a record around the message it is given.
    type Make = Box<dyn Fn(DurableMessage) -> RuntimeRecordV1>;

    #[test]
    fn the_body_of_a_message_is_found_in_whichever_kind_of_record_carries_it() {
        use graphreact_persistence::{
            ChangeRequestId, CorrelationId, RefusalKind, StructureChange,
        };
        let run = RunId::new();
        let message = || DurableMessage {
            id: MessageId::new(),
            run_id: run.clone(),
            attempt_id: AttemptId::new(),
            correlation_id: CorrelationId::new(),
            from: INGRESS.into(),
            to: "worker".into(),
            message_type: "job".into(),
            payload: serde_json::json!({ "n": 1 }),
            ttl: 0,
            created_at_ms: 5,
            direct: false,
        };
        let digest = DeploymentDigest::of(b"structure");
        // One record of every kind that carries a message, each made
        // around the message it is given.
        let commit = |emitted: Vec<DurableMessage>, flow: ActivationFlow| {
            RuntimeRecordV1::ActivationCommitted(ActivationCommit {
                flow,
                run_id: RunId::new(),
                attempt_id: AttemptId::new(),
                input_message_id: MessageId::new(),
                state_writes: Vec::new(),
                emitted_messages: emitted,
                timers_scheduled: Vec::new(),
                timers_cancelled: Vec::new(),
                effect_intents: Vec::new(),
                artifacts: Vec::new(),
                resulting_status: RunStatus::Running,
                blocked_emits: Vec::new(),
                change_requests: Vec::new(),
                edge_responses: Vec::new(),
                scores: Vec::new(),
                refused_scores: Vec::new(),
            })
        };
        let other = message();
        let kinds: Vec<(&str, Make)> = vec![
            (
                "a message from outside",
                Box::new(|message| RuntimeRecordV1::RunStarted {
                    message,
                    step_cap: 9,
                }),
            ),
            (
                "notice of a full queue",
                Box::new(|message| RuntimeRecordV1::QueueFullNoticed {
                    message,
                    step_cap: 9,
                    queue: "q".into(),
                    full_for_ms: 1,
                }),
            ),
            (
                "the firing of a schedule",
                Box::new(|message| RuntimeRecordV1::ScheduleFired {
                    message,
                    step_cap: 9,
                    schedule: "beat".into(),
                    slot: 1,
                    covers: 1,
                }),
            ),
            (
                "word of a suspension",
                Box::new(|message| RuntimeRecordV1::SuspensionNoticed {
                    message,
                    step_cap: 9,
                    node: "worker".into(),
                }),
            ),
            (
                "a message sent again",
                Box::new(|message| RuntimeRecordV1::MessageResent {
                    message,
                    step_cap: 9,
                    original: MessageId::new(),
                    original_run: RunId::new(),
                }),
            ),
            (
                "an enqueued message",
                Box::new(RuntimeRecordV1::MessageEnqueued),
            ),
            (
                "word that a hold ran out",
                Box::new(|told| RuntimeRecordV1::HoldExpired {
                    message_id: MessageId::new(),
                    run_id: RunId::new(),
                    node_id: "worker".into(),
                    held_ms: 1,
                    told,
                    expired_at_ms: 6,
                }),
            ),
            (
                "a send, second of two",
                Box::new({
                    let other = other.clone();
                    move |sent| commit(vec![other.clone(), sent], ActivationFlow::default())
                }),
            ),
            (
                "a send refused at once",
                Box::new({
                    let other = other.clone();
                    move |refused| {
                        let flow = ActivationFlow {
                            undelivered: vec![UndeliveredSend {
                                message: refused,
                                told: Some(other.clone()),
                            }],
                            ..ActivationFlow::default()
                        };
                        commit(Vec::new(), flow)
                    }
                }),
            ),
            (
                "word that a send was refused",
                Box::new({
                    let other = other.clone();
                    move |told| {
                        let flow = ActivationFlow {
                            undelivered: vec![UndeliveredSend {
                                message: other.clone(),
                                told: Some(told),
                            }],
                            ..ActivationFlow::default()
                        };
                        commit(Vec::new(), flow)
                    }
                }),
            ),
            (
                "the result of an effect",
                Box::new(|result| RuntimeRecordV1::EffectCompleted {
                    effect_id: EffectId::new(),
                    outcome: EffectOutcome::Succeeded(serde_json::Value::Null),
                    result_message: Some(result),
                    completed_at_ms: 6,
                    counters: BTreeMap::new(),
                    source: EffectSource::Called,
                }),
            ),
            (
                "word that a change was made",
                Box::new(move |outcome| {
                    RuntimeRecordV1::structure_changed(StructureChange {
                        version: 2,
                        digest_before: digest,
                        digest_after: digest,
                        changeset: serde_json::json!([]),
                        inverse: serde_json::json!([]),
                        author: "test".into(),
                        reason: "test".into(),
                        reverts: None,
                        dead_lettered: Vec::new(),
                        committed_at_ms: 6,
                        requested_by: graphreact_persistence::Party::Host,
                        cause: None,
                        charges: Vec::new(),
                        edge_grounds: Vec::new(),
                        outcome_message: Some(outcome),
                        replaced_state: Vec::new(),
                    })
                }),
            ),
            (
                "word that a change was refused",
                Box::new(|outcome| RuntimeRecordV1::ChangeRefused {
                    request_id: ChangeRequestId::new(),
                    node_id: "worker".into(),
                    run_id: RunId::new(),
                    input_message_id: MessageId::new(),
                    kind: RefusalKind::Invalid,
                    detail: "no".into(),
                    outcome_message: Some(outcome),
                    refused_at_ms: 6,
                }),
            ),
            (
                "word that a send was given up",
                Box::new(|told| RuntimeRecordV1::SendGivenUp {
                    message_id: MessageId::new(),
                    run_id: RunId::new(),
                    from: "feeder".into(),
                    to: "worker".into(),
                    waited_ms: 1,
                    told: Some(told),
                    resulting_status: RunStatus::Running,
                    given_up_at_ms: 6,
                }),
            ),
        ];
        assert_eq!(kinds.len(), 14);
        for (what, make) in &kinds {
            let wanted = message();
            let record = make(wanted.clone());
            assert_eq!(body_in(&record, &wanted.id), Some(&wanted), "{what}");
            // A record that carries some other message does not hold
            // this one.
            assert_eq!(body_in(&record, &MessageId::new()), None, "{what}");
        }
        // A record that carries no message holds none.
        let dispatched = RuntimeRecordV1::EffectDispatched {
            effect_id: EffectId::new(),
            dispatched_at_ms: 6,
            source: EffectSource::Called,
            attempt: 1,
        };
        assert_eq!(body_in(&dispatched, &other.id), None);
    }
}
