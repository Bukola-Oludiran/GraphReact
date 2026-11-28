//! A durable, actor-style kernel for GraphReact.
//!
//! One append-only log is the source of truth for both the work and the
//! structure. See `docs/kernel/` for the design and the decisions behind
//! this slice.
//!
//! - [`structure`]: nodes, contracts and directed, typed edges.
//! - [`changeset`]: structural operations, plans and inverses.
//! - [`authority`]: who may make a change: authority from funding, or consent.
//! - [`model`]: everything the kernel knows, as a fold over the log.
//! - [`activation`]: what a node's handler sees.
//! - [`kernel`]: mailboxes, workers, effects and recovery.
//! - [`door`]: the one way the structure changes.
//! - [`replay`]: replaying recorded runs, and checking that they reproduce.
//! - [`branch`]: a new store that replays a parent's runs under a change.
//! - [`compare`]: what replays under different changes came to, read from
//!   their stores.
//! - [`snapshot`]: the model at a place in the log, in a file beside it,
//!   so that a store need not be read from its first record.

pub mod activation;
pub mod authority;
pub mod branch;
pub mod changeset;
pub mod compare;
pub mod door;
pub mod kernel;
pub mod model;
pub mod replay;
pub mod snapshot;
pub mod structure;
pub mod views;

pub use activation::{
    ActivationCtx, ChangeAsk, ChangeAskError, EffectRequest, EffectRequestError, EffectTerms,
    FullAskError, HandlerError, IfFull, Incoming, NodeBehavior, Retry, ScoreError, SendDenied,
};
pub use authority::{authorize, Refusal};
pub use branch::{changeset_digest, Branch, BranchError, BranchPlan};
pub use changeset::{apply_ops, plan, Changeset, Funded, Op, Plan, PlanError, Touched};
pub use compare::{
    compare, CallCounts, CompareError, Comparison, CounterSpread, Group, JudgeSpread, Spread,
    Tested, Warning,
};
pub use door::{ChangeDoor, ChangeError, ChangeReceipt, Submission};
#[doc(hidden)]
#[cfg(feature = "test-clock")]
pub use kernel::skew_clock_for_tests;
pub use kernel::{
    read_model, ArchiveReport, ClockAtOnce, Component, Components, ControlError, Converter, Kernel,
    KernelConfig, KernelError, NodeState, ResendError, SendError, Started, CLOCK,
    DEFAULT_EFFECT_DEADLINE, DEFAULT_HOLD_DEADLINE, DEFAULT_SEND_DEADLINE, DEFAULT_STEP_CAP,
    DEFAULT_SUSPEND_AFTER, DOOR, EFFECT, FLOW, INGRESS, NODE_REMOVED,
};
pub use model::{
    is_timer, DeadLetter, FullSince, HoldTerms, HostHold, Interruption, ItemRef, Model, ModelError,
    NoRoom, NodeMeter, Passage, PendingRequest, Place, RefusedScoreEntry, RetiredMeter, RunMeter,
    RunSteps, ScheduleState, Seat, Suspension, Undelivered, UndeliveredWhy, VersionEntry,
    WaitingSend, Watch, GENESIS_VERSION,
};
pub use replay::{
    normalised, Difference, Fired, FollowReport, Outside, Recording, RecordingError, ReplayError,
    ReplayOptions, ReplayReport, Resent, DEFAULT_REPLAY_WAIT, REPLAY_WAIT_MARGIN,
};
pub use snapshot::{
    list_snapshots, write_snapshot, Loaded, SnapshotFile, SnapshotInfo, StorePlace,
    SNAPSHOT_VERSION,
};
pub use structure::{
    Consent, Contract, Declared, EdgeSpec, EmitDenied, NodeSpec, ScheduleSpec, Structure,
    StructureError, ValidationError, ValidationWarning, DEFAULT_CAPACITY,
    DEFAULT_COMPONENT_VERSION, DEFAULT_QUEUE_LIMIT, MIN_SCHEDULE_INTERVAL_MS,
};
pub use views::{
    flow_view, run_participants, FlowView, MessageStanding, NodeFlow, Participant, Standing,
    Suspended,
};
