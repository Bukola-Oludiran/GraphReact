use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fmt::Write as _;

use std::collections::BTreeMap;

use crate::{
    ArtifactId, AttemptId, ChangeRequestId, CorrelationId, DeploymentId, EffectId, MessageId,
    RunId, TimerId,
};

/// Version 2 added `ActivationCommit::blocked_emits`. Version 3 added, in
/// one step, everything budgets, metering, the per-run cap and node change
/// requests need: fields on `ActivationCommit`, `StructureChange`,
/// `EffectCompleted` and `MessageDeadLettered`, the records `ChangeRefused`,
/// `RunStopped` and `RunStarted`, and `RunStatus::StoppedAtCap`. Existing
/// records changed encoding each time, so older logs are refused on open.
/// Version 4 added, in one step, what judging and replay need: scores and
/// refused scores on `ActivationCommit`, the records `ScoreRecorded` and
/// `BranchStarted`, how an effect was settled on `EffectDispatched` and
/// `EffectCompleted`, `RunStatus::Dropped`, and a refusal kind for a judge
/// that asks for a structural change. It also renamed the run status that
/// was called `WaitingEffect`: it is `Waiting`.
///
/// `ReplayInterrupted` was added afterwards as one more kind of record at
/// the end of the list. That leaves the encoding of every earlier record
/// as it was, so a log written before it reads the same, and the version
/// did not change.
///
/// Version 5 added, in one step, what capacity and flow need: a clock
/// stamp and the flow outputs on `ActivationCommit` (what each send does
/// when its target is full, sends refused at once, a hold, releases, and
/// asks to be told of a full queue), a deadline on `EffectIntent`, the
/// records `SendGivenUp`, `QueueFullNoticed`, `EffectReturnedLate` and
/// `Resumed`, a dead-letter cause for a full queue, and a budget entry
/// for a change of capacity.
///
/// Version 6 added, in one step, what time needs: how long a hold may
/// last and timers cancelled on `ActivationFlow`, the records
/// `HoldExpired` and `ScheduleFired`, and a budget entry for a schedule.
///
/// Version 7 added, in one step, what failure needs: how often an effect
/// may be tried and the wait between tries on `EffectIntent`, which
/// attempt it is on `EffectDispatched` and `EffectReturnedLate`, whether
/// a failure suspends its node on `MessageDeadLettered`, nodes resumed
/// on `ActivationFlow`, and the records `EffectAttemptFailed`,
/// `SuspensionNoticed`, `NodeControlled`, `RunCancelled` and
/// `MessageResent`.
///
/// Version 8 changed, in one step, what lasting for months needs, and
/// what a ruling on failure left to it. The log is laid out in segments,
/// each a file named by the sequence of its first record, where it was
/// one file. A `StructureChange` carries the state that a change of a
/// node's component version replaced. And a failed outcome has a code,
/// `final_failure`, for a failure its adapter reports as final.
///
/// From this version on, a change of format ships with a migration from
/// the version before, by copy, and a stored sample of that version to
/// test it against. A store in an older format is refused with an error
/// that says to migrate it.
pub const FORMAT_VERSION: u16 = 8;
pub const MAX_RECORD_BYTES: usize = 16 * 1024 * 1024;
pub const SEGMENT_TARGET_BYTES: u64 = 64 * 1024 * 1024;
pub const MAX_ARTIFACT_BYTES: u64 = 64 * 1024 * 1024;
pub const SNAPSHOT_ACTIVATION_INTERVAL: u64 = 10_000;

mod json_value {
    use serde::{Deserialize, Deserializer, Serializer};

    pub fn serialize<S>(value: &serde_json::Value, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let bytes = serde_json::to_vec(value).map_err(serde::ser::Error::custom)?;
        serializer.serialize_bytes(&bytes)
    }

    pub fn deserialize<'de, D>(deserializer: D) -> Result<serde_json::Value, D::Error>
    where
        D: Deserializer<'de>,
    {
        let bytes = Vec::<u8>::deserialize(deserializer)?;
        serde_json::from_slice(&bytes).map_err(serde::de::Error::custom)
    }
}

mod json_option {
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    #[allow(clippy::ref_option)]
    pub fn serialize<S>(value: &Option<serde_json::Value>, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let encoded = value
            .as_ref()
            .map(serde_json::to_vec)
            .transpose()
            .map_err(serde::ser::Error::custom)?;
        encoded.serialize(serializer)
    }

    pub fn deserialize<'de, D>(deserializer: D) -> Result<Option<serde_json::Value>, D::Error>
    where
        D: Deserializer<'de>,
    {
        let encoded = Option::<Vec<u8>>::deserialize(deserializer)?;
        encoded
            .map(|bytes| serde_json::from_slice(&bytes))
            .transpose()
            .map_err(serde::de::Error::custom)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct DeploymentDigest(pub [u8; 32]);

impl DeploymentDigest {
    #[must_use]
    pub fn of(bytes: &[u8]) -> Self {
        Self(Sha256::digest(bytes).into())
    }

    #[must_use]
    pub fn hex(&self) -> String {
        self.0
            .iter()
            .fold(String::with_capacity(64), |mut output, byte| {
                let _ = write!(output, "{byte:02x}");
                output
            })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeploymentBundle {
    pub deployment_id: DeploymentId,
    pub digest: DeploymentDigest,
    #[serde(with = "json_value")]
    pub manifest: serde_json::Value,
    pub payload: Vec<u8>,
}

impl DeploymentBundle {
    #[must_use]
    pub fn new(deployment_id: DeploymentId, manifest: serde_json::Value, payload: Vec<u8>) -> Self {
        let mut canonical = canonical_json_bytes(&manifest);
        canonical.extend_from_slice(&payload);
        Self {
            deployment_id,
            digest: DeploymentDigest::of(&canonical),
            manifest,
            payload,
        }
    }

    #[must_use]
    pub fn verify_digest(&self) -> bool {
        let mut canonical = canonical_json_bytes(&self.manifest);
        canonical.extend_from_slice(&self.payload);
        self.digest == DeploymentDigest::of(&canonical)
    }
}

/// Deterministic JSON encoding with recursively sorted object keys.
#[must_use]
pub fn canonical_json_bytes(value: &serde_json::Value) -> Vec<u8> {
    fn canonicalize(value: &serde_json::Value) -> serde_json::Value {
        match value {
            serde_json::Value::Object(object) => {
                let sorted: std::collections::BTreeMap<_, _> = object
                    .iter()
                    .map(|(key, value)| (key.clone(), canonicalize(value)))
                    .collect();
                serde_json::Value::Object(sorted.into_iter().collect())
            }
            serde_json::Value::Array(values) => {
                serde_json::Value::Array(values.iter().map(canonicalize).collect())
            }
            other => other.clone(),
        }
    }
    serde_json::to_vec(&canonicalize(value)).unwrap_or_default()
}

#[cfg(test)]
mod bundle_tests {
    use super::*;

    #[test]
    fn bundle_digest_is_independent_of_manifest_key_order() {
        let deployment_id = DeploymentId::new();
        let left = DeploymentBundle::new(
            deployment_id.clone(),
            serde_json::json!({"b": 2, "nested": {"z": 1, "a": 2}, "a": 1}),
            b"payload".to_vec(),
        );
        let right = DeploymentBundle::new(
            deployment_id,
            serde_json::json!({"a": 1, "nested": {"a": 2, "z": 1}, "b": 2}),
            b"payload".to_vec(),
        );
        assert_eq!(left.digest, right.digest);
        assert!(left.verify_digest());
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RunStatus {
    Queued,
    Running,
    /// Nothing of the run is in a mailbox, and something it asked for is
    /// not settled: an effect, or a change request.
    Waiting,
    Cancelling,
    Succeeded,
    Failed,
    Cancelled,
    Indeterminate,
    /// The run reached its cap on steps and was stopped.
    StoppedAtCap,
    /// The run was unfinished at the point a branch was taken, and was
    /// left behind on the branch. It goes on in the parent store.
    Dropped,
}

impl RunStatus {
    #[must_use]
    pub const fn is_terminal(self) -> bool {
        matches!(
            self,
            Self::Succeeded
                | Self::Failed
                | Self::Cancelled
                | Self::Indeterminate
                | Self::StoppedAtCap
                | Self::Dropped
        )
    }
}

/// The host, or one node. Used for who asked for a change and for whose
/// budget an entry moves. Always set by the runtime, never by a request.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Party {
    Host,
    Node(String),
}

impl std::fmt::Display for Party {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Host => f.write_str("the host"),
            Self::Node(id) => write!(f, "node `{id}`"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReplayPolicy {
    Idempotent,
    NonReplayable,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DurableMessage {
    pub id: MessageId,
    pub run_id: RunId,
    pub attempt_id: AttemptId,
    pub correlation_id: CorrelationId,
    pub from: String,
    pub to: String,
    pub message_type: String,
    #[serde(with = "json_value")]
    pub payload: serde_json::Value,
    pub ttl: u32,
    pub created_at_ms: u64,
    pub direct: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DurableStateWrite {
    pub node_id: String,
    pub key: String,
    #[serde(with = "json_value")]
    pub value: serde_json::Value,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TimerIntent {
    pub id: TimerId,
    pub key: String,
    pub run_id: RunId,
    pub attempt_id: AttemptId,
    pub node_id: String,
    pub deadline_unix_ms: u64,
    pub message_type: String,
    #[serde(with = "json_value")]
    pub payload: serde_json::Value,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EffectIntent {
    pub id: EffectId,
    pub key: String,
    pub run_id: RunId,
    pub attempt_id: AttemptId,
    pub node_id: String,
    pub adapter: String,
    pub operation: String,
    #[serde(with = "json_value")]
    pub input: serde_json::Value,
    pub result_type: String,
    pub error_type: String,
    pub replay_policy: ReplayPolicy,
    /// How long the runtime waits for the call, from each dispatch,
    /// before it settles the effect as timed out. `None` waits for ever.
    pub deadline_ms: Option<u64>,
    /// How many times the call may be made in all before the node is
    /// given its failure. One for an effect that is not tried again,
    /// which is every effect that is not safe to repeat.
    pub max_attempts: u32,
    /// How long the runtime waits after an attempt fails before it makes
    /// the next.
    pub retry_wait_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum EffectOutcome {
    Succeeded(#[serde(with = "json_value")] serde_json::Value),
    Failed { code: String, message: String },
    Indeterminate,
    Cancelled,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArtifactMetadata {
    pub id: ArtifactId,
    pub run_id: RunId,
    pub logical_name: String,
    pub media_type: String,
    pub size: u64,
    pub sha256: [u8; 32],
    pub created_at_ms: u64,
}

/// An emit a node attempted that the structure does not allow. Recorded in
/// the activation that attempted it; no message was created.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BlockedEmit {
    pub from: String,
    /// The named target, or `None` for an emit to every legal recipient.
    pub to: Option<String>,
    pub message_type: String,
    pub reason: String,
}

/// A structural change a node asks for, as an output of its activation.
/// The runtime submits it after the activation has committed.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChangeRequest {
    pub id: ChangeRequestId,
    /// The operations asked for, as JSON, like `StructureChange::changeset`.
    #[serde(with = "json_value")]
    pub changeset: serde_json::Value,
    pub reason: String,
    /// Type of the message the node receives if the change is committed.
    pub committed_type: String,
    /// Type of the message the node receives if the change is refused.
    pub refused_type: String,
}

/// A node's answer to an edge proposal. Reserved for the live handshake.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EdgeResponse {
    /// The proposal message being answered.
    pub proposal: MessageId,
    pub accept: bool,
}

/// What a score is about.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ScoreSubject {
    Run(RunId),
    Message(MessageId),
}

impl std::fmt::Display for ScoreSubject {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Run(id) => write!(f, "run {id}"),
            Self::Message(id) => write!(f, "message {id}"),
        }
    }
}

/// Who gave a score: a judge node, with the component and version it ran,
/// or the host under a label of its choosing.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Judge {
    Node {
        node_id: String,
        component: String,
        version: String,
    },
    Host {
        label: String,
    },
}

/// One named measure in a score.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Measure {
    Number(f64),
    YesNo(bool),
}

impl Measure {
    /// The measure as a number. Yes is one and no is nought, so the
    /// average of a yes/no measure is the share that said yes.
    #[must_use]
    pub fn as_number(self) -> f64 {
        match self {
            Self::Number(value) => value,
            Self::YesNo(true) => 1.0,
            Self::YesNo(false) => 0.0,
        }
    }
}

/// A judge's verdict on a run or on one message.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Score {
    pub subject: ScoreSubject,
    pub judge: Judge,
    pub measures: BTreeMap<String, Measure>,
    /// Every structure digest the subject ran under, in order. Filled in
    /// by the runtime, never by the judge.
    pub digests: Vec<DeploymentDigest>,
    pub scored_at_ms: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ScoreRefusal {
    /// The node that tried to score is not a judge.
    NotAJudge,
    /// The store knows no such run or message.
    UnknownSubject,
}

/// A score that was not accepted. Recorded in the activation that tried.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RefusedScore {
    pub subject: ScoreSubject,
    pub measures: BTreeMap<String, Measure>,
    pub kind: ScoreRefusal,
    pub reason: String,
}

/// How an effect a node asked for was settled.
///
/// Off a branch every effect is `Called`. On a branch a call may instead
/// reuse the result of the same call in the recorded run, go to a stand-in
/// the host supplied, or not be made at all.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EffectSource {
    /// The adapter was called.
    Called,
    /// The result of the same call in the recorded run was used. Nothing
    /// was called.
    Reused,
    /// A stand-in the host supplied for the adapter was called.
    StandIn,
    /// The call was not made: on a branch, because it would change the
    /// outside world, or anywhere, because the node that asked for it had
    /// been removed.
    NotAvailable,
}

/// The `code` of a failed outcome that stands for "not available on a
/// branch". The same word is the `kind` in the message the node receives.
pub const NOT_AVAILABLE_ON_BRANCH: &str = "not_available_on_branch";

/// The `code` of a failed outcome that stands for "the call did not come
/// back within its deadline". The same word is the `kind` in the message
/// the node receives.
pub const TIMED_OUT: &str = "timed_out";

/// The `code` of a failed outcome that its adapter reported as final: the
/// call failed, and making it again would fail the same way. Such a
/// failure settles its effect whatever attempts the request allows. The
/// same word is the `kind` in the message the node receives.
pub const FINAL_FAILURE: &str = "final_failure";

/// The type of the message that tells a node one of its sends did not
/// reach its target: it was refused at once, or given up at its deadline.
pub const SEND_UNDELIVERED: &str = "send.undelivered";

/// The type of the message that tells a node a hold of its has run out
/// and the item is held no longer. It travels on a system route, like an
/// effect's result, so a node that holds must accept it.
pub const HOLD_EXPIRED: &str = "hold.expired";

/// The type of the message that tells a node that a node it funds has
/// been suspended: its handler failed too many times in a row, and it
/// takes no more work until it is resumed or replaced. It travels on a
/// system route, like an effect's result, and starts a run of its own.
pub const NODE_SUSPENDED: &str = "node.suspended";

/// Something the host does to one node that is not a structural change.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NodeControl {
    /// The node handles nothing. Mail still enters its queue until that
    /// is full.
    Pause,
    /// The node handles what it has in hand and in its queue, and takes
    /// in nothing new, as if it were full. Once empty it stays closed.
    Drain,
    /// The node works again: a pause, a drain or a suspension is ended.
    Resume,
}

/// What a send does when its target's queue is full.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WhenFull {
    /// Wait for room, for at most this long. The sender keeps its seat
    /// for the item until the send goes through or is given up.
    Wait { for_ms: u64 },
    /// Do not wait. If there is no room when the activation commits, the
    /// send is refused there and then.
    Refuse,
}

/// A send that was refused at once because its target was full. Recorded
/// in the activation that tried it; the message went nowhere.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UndeliveredSend {
    pub message: DurableMessage,
    /// Tells the sender. Delivered by virtue of the record this is in.
    pub told: Option<DurableMessage>,
}

/// A node asks to be told when a queue it funds has stayed full.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FullAsk {
    /// The node whose queue it is.
    pub queue: String,
    /// How long the queue must have stayed full. `None` withdraws the ask.
    pub after_ms: Option<u64>,
    /// The type of the notice. The asking node's contract accepts it.
    pub notice_type: String,
}

/// What one activation did about seats, queues and waiting.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ActivationFlow {
    /// When the activation was committed. Whatever this record causes, a
    /// message arriving, a seat taken, a seat freed, happened then.
    pub committed_at_ms: u64,
    /// For each emitted message, in the same order, what it does if its
    /// target is full. A message with no entry waits without limit.
    pub send_terms: Vec<WhenFull>,
    /// Sends that asked to be refused at once and were, because their
    /// target was full when this activation committed.
    pub undelivered: Vec<UndeliveredSend>,
    /// Whether the node holds this item from here on: it keeps its seat
    /// until a later activation of the node releases it.
    pub held: bool,
    /// Why a hold the handler asked for was refused, if it was.
    pub refused_hold: Option<String>,
    /// Held items this activation released, by the id of their message.
    pub released: Vec<MessageId>,
    /// Releases of something the node was not holding.
    pub refused_releases: Vec<MessageId>,
    /// Asks to be told when a queue the node funds has stayed full.
    pub full_asks: Vec<FullAsk>,
    /// How long the hold may last, if this activation holds its item.
    /// Past that the item is held no longer and the node is told.
    pub hold_ms: Option<u64>,
    /// Timers of this node that this activation cancelled, by the id of
    /// their effect. A cancelled timer never fires and is finished with
    /// by virtue of this record.
    pub cancelled_timers: Vec<EffectId>,
    /// Cancels of something that was not a timer of this node still
    /// waiting to fire.
    pub refused_cancels: Vec<EffectId>,
    /// Suspended nodes this activation resumed, by id. Each was funded
    /// by the node that asked, and works again by virtue of this record.
    pub resumed: Vec<String>,
    /// Asks to resume a node that was not suspended, or not funded by
    /// the node that asked.
    pub refused_resumes: Vec<String>,
}

/// One activation: one input message and everything it caused.
///
/// The messages in `emitted_messages` are durable, and will be delivered,
/// by virtue of this record. No further record is written for them.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ActivationCommit {
    pub run_id: RunId,
    pub attempt_id: AttemptId,
    pub input_message_id: MessageId,
    pub state_writes: Vec<DurableStateWrite>,
    pub emitted_messages: Vec<DurableMessage>,
    pub timers_scheduled: Vec<TimerIntent>,
    pub timers_cancelled: Vec<TimerId>,
    pub effect_intents: Vec<EffectIntent>,
    pub artifacts: Vec<ArtifactMetadata>,
    pub resulting_status: RunStatus,
    pub blocked_emits: Vec<BlockedEmit>,
    /// Structural changes the node asks for.
    pub change_requests: Vec<ChangeRequest>,
    /// Answers to edge proposals. Always empty until the handshake exists.
    pub edge_responses: Vec<EdgeResponse>,
    /// Scores the node gave. Only a judge's are accepted.
    pub scores: Vec<Score>,
    /// Scores that were refused: the node is not a judge, or the store
    /// does not know the subject.
    pub refused_scores: Vec<RefusedScore>,
    /// Seats, queues and waiting: see [`ActivationFlow`].
    pub flow: ActivationFlow,
}

/// The node request that led to a structural change or a refusal.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChangeCause {
    pub request_id: ChangeRequestId,
    pub run_id: RunId,
    /// The input message of the activation that asked.
    pub input_message_id: MessageId,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BudgetEntryKind {
    /// A funder paid for a new node.
    NodeCreated,
    /// A funder paid for a node brought back by a revert.
    NodeRestored,
    /// A funder got back a removed node's unit and unspent budget.
    NodeRemoved,
    /// A node moved between funders: the new one paid the old one.
    FunderChanged,
    /// A node's capacity changed: its funder paid for more seats, or got
    /// back the units of the seats given up.
    CapacityChanged,
    /// A schedule was added to a node or taken from it: its funder paid
    /// a unit for it, or got the unit back.
    ScheduleChanged,
}

/// One movement of structure budget. A balance is the node's starting
/// budget plus every entry on its account.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BudgetEntry {
    pub account: Party,
    /// Negative for a payment, positive for a return.
    pub delta: i64,
    /// The node the entry is about.
    pub node: String,
    pub kind: BudgetEntryKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EdgeEnd {
    Source,
    Target,
}

/// Why one end of a new edge was allowed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConsentGround {
    /// The requester has authority over this end.
    Authority,
    /// This end's contract accepts by rule.
    Rule,
    /// This end accepted a proposal. Reserved for the live handshake.
    Acceptance(MessageId),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EdgeGround {
    pub source: String,
    pub target: String,
    pub kind: String,
    pub end: EdgeEnd,
    pub ground: ConsentGround,
}

/// Why a node's change request was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RefusalKind {
    NoAuthority,
    ConsentRefused,
    /// An end said "ask me", and the handshake is not built.
    NeedsHandshake,
    CannotPay,
    Invalid,
    DoorTimeout,
    RunStopped,
    /// The node that asked no longer exists.
    RequesterGone,
    /// Something the request touches was changed after the node asked.
    Stale,
    /// The node that asked is a judge. A judge may not ask for structural
    /// changes.
    JudgeMayNotAsk,
}

/// Why a message will not be delivered.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DeadLetterCause {
    /// The handler returned an error or panicked: a failed activation.
    HandlerFailed,
    TargetGone,
    NotAccepted,
    /// The message's run was stopped: at its cap, or cancelled by the
    /// host. The reason says which.
    RunStopped,
    /// The target's queue was full. Only a message from outside that a
    /// replay sends again is recorded and then refused this way; a host's
    /// own send to a full queue is refused before anything is written.
    Full,
}

/// The whole state of a node after a structural change that replaced
/// it: a change of the node's component version, where the host supplied
/// a converter. The converter is code and is not run again when the log
/// is read, so its result is recorded.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ReplacedState {
    pub node_id: String,
    /// The node's state from this record on, as a JSON object with
    /// every key the node has. A key that is not in it is gone.
    #[serde(with = "json_value")]
    pub state: serde_json::Value,
}

/// One committed change to the structure: a new version.
///
/// The changeset and its inverse are stored as JSON so that this crate does
/// not need to know a runtime's operation types.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StructureChange {
    /// The version this record creates. Counts up by one and never repeats.
    pub version: u64,
    pub digest_before: DeploymentDigest,
    pub digest_after: DeploymentDigest,
    /// Operations in the order they were applied.
    #[serde(with = "json_value")]
    pub changeset: serde_json::Value,
    /// The changeset that undoes this one, captured when it was applied.
    #[serde(with = "json_value")]
    pub inverse: serde_json::Value,
    pub author: String,
    pub reason: String,
    /// The version this change takes back, if it is a revert.
    pub reverts: Option<u64>,
    /// Messages that were for a node this change removed: in its hand,
    /// in its queue, or still waiting to get into its queue. Their
    /// bodies are already in the log; this lists them by id only. All
    /// are dropped. Those of the first two kinds are dead letters. The
    /// sender of one of the third kind is told it was not delivered, if
    /// the sender is still there and takes such word, and that word is
    /// worked out from this record and is in no record of its own.
    pub dead_lettered: Vec<MessageId>,
    pub committed_at_ms: u64,
    /// Who asked. Set by the runtime.
    pub requested_by: Party,
    /// The node request behind this change, if a node asked.
    pub cause: Option<ChangeCause>,
    /// Who paid what, and what was returned to whom.
    pub charges: Vec<BudgetEntry>,
    /// For each end of each added edge, why it was allowed.
    pub edge_grounds: Vec<EdgeGround>,
    /// Tells the node that asked that its change was committed. Delivered
    /// by virtue of this record, like an effect's result.
    pub outcome_message: Option<DurableMessage>,
    /// The state of each node whose state this change replaced. Empty
    /// for a change that replaced none.
    pub replaced_state: Vec<ReplacedState>,
}

/// The settings a branch was made with.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BranchSettings {
    /// Whether a call identical to one completed in the recorded run
    /// reuses that result.
    pub reuse: bool,
    /// Whether the replay follows the order of the recorded run until it
    /// first differs from it.
    pub follow: bool,
    /// How long the replay goes on waiting for the runs it is waiting
    /// on, with no record written on the branch, before it gives up and
    /// sends nothing further.
    pub wait_ms: u64,
}

/// Where a branch came from. Written once, as the first record after the
/// records copied from the parent.
///
/// Everything unfinished at the branch point is dropped by this record,
/// by id, so that dropping it and becoming a branch are one step.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BranchOrigin {
    /// The store this was branched from.
    pub parent: DeploymentId,
    /// How many of the parent's records the branch holds. The parent's
    /// record at this position is the first one not copied: the start of
    /// the earliest chosen run.
    pub position: u64,
    /// SHA-256 of those records as the parent's log holds them.
    pub prefix_sha256: [u8; 32],
    /// The change under test, as JSON operations. Applied through the
    /// change door with host authority before any message is sent.
    #[serde(with = "json_value")]
    pub changeset: serde_json::Value,
    /// Digest of the changeset: the same change has the same digest.
    pub changeset_digest: DeploymentDigest,
    /// What the caller calls this test. Repeats with the same label are
    /// compared as one group.
    pub label: String,
    pub settings: BranchSettings,
    /// The runs to replay, in the order their outside messages arrived.
    pub chosen: Vec<RunId>,
    pub dropped_messages: Vec<MessageId>,
    pub dropped_effects: Vec<EffectId>,
    pub dropped_requests: Vec<ChangeRequestId>,
    pub created_at_ms: u64,
}

/// How a replay came to be interrupted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReplayInterruption {
    /// The replay waited as long as it may for a run and gave up.
    GaveUp,
    /// A kernel opened the store and found a replay begun and not
    /// finished: the process that was running it had stopped.
    FoundPartWay,
}

// An activation's commit is the largest record and by far the commonest.
// Boxing it would cost an allocation for every activation, to save space
// in the records that are rare.
#[allow(clippy::large_enum_variant)]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum RuntimeRecordV1 {
    RunCreated {
        run_id: RunId,
        entrypoint: String,
        request_hash: [u8; 32],
        idempotency_key: String,
        created_at_ms: u64,
    },
    AttemptStarted {
        run_id: RunId,
        attempt_id: AttemptId,
        number: u32,
        started_at_ms: u64,
    },
    MessageEnqueued(DurableMessage),
    ActivationCommitted(ActivationCommit),
    EffectDispatched {
        effect_id: EffectId,
        dispatched_at_ms: u64,
        /// How the effect is about to be settled. Written before
        /// anything is called, so `Called` and `StandIn` mean a call may
        /// have been made, and the other two mean none was.
        source: EffectSource,
        /// Which attempt at the effect this is, counted from one. An
        /// attempt cut off by a crash is dispatched again under the same
        /// number.
        attempt: u32,
    },
    EffectCompleted {
        effect_id: EffectId,
        outcome: EffectOutcome,
        /// Result/error delivery persisted in the same record. The scheduler
        /// makes it visible only after this record is durable.
        result_message: Option<DurableMessage>,
        completed_at_ms: u64,
        /// Named counts the adapter reported, tokens for example. Stored,
        /// not interpreted. For a reused result, the counts of the call
        /// it was reused from.
        counters: BTreeMap<String, u64>,
        /// How the effect was settled.
        source: EffectSource,
    },
    TimerFired {
        timer_id: TimerId,
        result_message: DurableMessage,
        fired_at_ms: u64,
    },
    TimerCancelled {
        timer_id: TimerId,
        cancelled_at_ms: u64,
    },
    CancellationRequested {
        run_id: RunId,
        requested_at_ms: u64,
    },
    ArtifactCommitted(ArtifactMetadata),
    RunStatusChanged {
        run_id: RunId,
        status: RunStatus,
        #[serde(with = "json_option")]
        result: Option<serde_json::Value>,
        error: Option<String>,
        changed_at_ms: u64,
    },
    SnapshotInstalled {
        sequence: u64,
        digest: [u8; 32],
    },
    /// A new structure version. Appended after the original variants so
    /// their encoding is unchanged.
    StructureChanged(Box<StructureChange>),
    /// A message that will not be delivered: its handler failed, or its
    /// target no longer exists.
    MessageDeadLettered {
        message_id: MessageId,
        run_id: RunId,
        node_id: String,
        reason: String,
        /// The run's status once this message is gone.
        resulting_status: RunStatus,
        dead_lettered_at_ms: u64,
        cause: DeadLetterCause,
        /// Whether this failure suspends the node: its handler has now
        /// failed as many times in a row as the runtime allows. How many
        /// that is is a setting and not in the log, so the record that
        /// reaches it says so itself.
        suspends_node: bool,
    },
    /// A node's change request was refused. Never written for the host.
    /// The request itself is in the `ActivationCommit` that carried it.
    ChangeRefused {
        request_id: ChangeRequestId,
        node_id: String,
        run_id: RunId,
        input_message_id: MessageId,
        kind: RefusalKind,
        detail: String,
        /// Tells the node that asked. Delivered by virtue of this record.
        outcome_message: Option<DurableMessage>,
        refused_at_ms: u64,
    },
    /// A run reached its cap on steps. Its waiting mail is dead-lettered
    /// here, by id, including the input of any activation in progress.
    RunStopped {
        run_id: RunId,
        cap: u64,
        steps: u64,
        dead_lettered: Vec<MessageId>,
        stopped_at_ms: u64,
    },
    /// A message from outside, which starts a run, with the run's cap.
    RunStarted {
        message: DurableMessage,
        step_cap: u64,
    },
    /// A score the host gave. A judge node's scores are in the
    /// `ActivationCommit` of the activation that gave them.
    ScoreRecorded(Score),
    /// This store is a branch of another. See [`BranchOrigin`].
    BranchStarted(Box<BranchOrigin>),
    /// The replay on this store was interrupted. What it wrote before and
    /// what it writes after are not one unbroken replay, and anything
    /// that compares replays should say so.
    ReplayInterrupted {
        kind: ReplayInterruption,
        /// Chosen runs whose outside messages had not been sent.
        unsent: Vec<RunId>,
        /// Chosen runs that had begun and not ended.
        unfinished: Vec<RunId>,
        interrupted_at_ms: u64,
    },
    /// A send that was waiting for room in its target's queue was given
    /// up: its deadline passed. The message will not be delivered.
    SendGivenUp {
        message_id: MessageId,
        run_id: RunId,
        from: String,
        to: String,
        /// How long it had waited, not counting time the process was down.
        waited_ms: u64,
        /// Tells the sender. Delivered by virtue of this record.
        told: Option<DurableMessage>,
        /// The run's status once this send is gone.
        resulting_status: RunStatus,
        given_up_at_ms: u64,
    },
    /// A node is told that a queue it funds has stayed full. The notice
    /// starts a run of its own, as a message from outside does.
    QueueFullNoticed {
        message: DurableMessage,
        step_cap: u64,
        /// The node whose queue it is.
        queue: String,
        /// How long the queue had been full, not counting time the
        /// process was down.
        full_for_ms: u64,
    },
    /// The call for an effect came back after the effect had been settled
    /// as timed out. Its result is discarded. What it counted is metered,
    /// marked late.
    EffectReturnedLate {
        effect_id: EffectId,
        run_id: RunId,
        node_id: String,
        counters: BTreeMap<String, u64>,
        /// `Called` or `StandIn` for a call that came back late here;
        /// `Reused` where a branch carries over what the recorded call
        /// counted late.
        source: EffectSource,
        returned_at_ms: u64,
        /// Which attempt came back, counted from one.
        attempt: u32,
    },
    /// A runtime started on a store that had work waiting on a deadline.
    /// The time between the last record before it and this one is taken
    /// as time the process was down, and does not count toward the
    /// deadline of a waiting send or toward how long a queue has been
    /// full.
    Resumed {
        stopped_at_ms: u64,
        resumed_at_ms: u64,
    },
    /// A hold ran out. The item is held no longer, and the node is told
    /// by the message this record carries, which is an answer on the
    /// item: the item keeps its seat until the node has handled it.
    HoldExpired {
        /// The item that was held, by the id of its message.
        message_id: MessageId,
        run_id: RunId,
        node_id: String,
        /// How long it had been held, not counting time with no process
        /// running.
        held_ms: u64,
        told: DurableMessage,
        expired_at_ms: u64,
    },
    /// A schedule came due and its message was sent. Like `RunStarted`
    /// this starts a run, with a cap on its steps.
    ScheduleFired {
        message: DurableMessage,
        step_cap: u64,
        /// The schedule's name on the node the message is for.
        schedule: String,
        /// Which slot this firing is for, counted from one.
        slot: u64,
        /// How many slots it stands for: one, or more where slots came
        /// due with no process running or with the node full.
        covers: u64,
    },
    /// An attempt at an effect failed, or did not come back within the
    /// effect's deadline, and the effect will be tried again. What the
    /// attempt counted is metered. The node is told nothing: it hears of
    /// the effect once, by the `EffectCompleted` that settles it.
    EffectAttemptFailed {
        effect_id: EffectId,
        /// Which attempt failed, counted from one.
        attempt: u32,
        /// As in a failed `EffectOutcome`.
        code: String,
        message: String,
        counters: BTreeMap<String, u64>,
        /// How the attempt was settled.
        source: EffectSource,
        failed_at_ms: u64,
        /// When the next attempt is due, by the clock. Time with no
        /// process running counts toward it.
        retry_at_ms: u64,
    },
    /// A node's funder is told that the node has been suspended. Like a
    /// notice of a full queue, this starts a run of its own.
    SuspensionNoticed {
        message: DurableMessage,
        step_cap: u64,
        /// The node that is suspended.
        node: String,
    },
    /// The host paused, drained or resumed a node. This is operating
    /// state, not a structural change: the structure and its version
    /// are as they were.
    NodeControlled {
        node_id: String,
        control: NodeControl,
        at_ms: u64,
    },
    /// The host cancelled a run. Like `RunStopped`: its waiting mail is
    /// dead-lettered here, by id, including the input of any activation
    /// in progress.
    RunCancelled {
        run_id: RunId,
        /// How many steps the run had taken, and its cap.
        steps: u64,
        cap: u64,
        dead_lettered: Vec<MessageId>,
        cancelled_at_ms: u64,
    },
    /// The host sent a set-aside message again. This starts a new run,
    /// as a message from outside does. The run the message was first
    /// part of stays as it ended.
    MessageResent {
        /// The message as it is sent now: the body of the first, under
        /// a new id and in a new run.
        message: DurableMessage,
        step_cap: u64,
        /// The message that was set aside, and the run it was part of.
        original: MessageId,
        original_run: RunId,
    },
}

impl RuntimeRecordV1 {
    /// A structural-change record. The change is boxed because it is far
    /// larger than any other record.
    #[must_use]
    pub fn structure_changed(change: StructureChange) -> Self {
        Self::StructureChanged(Box::new(change))
    }

    /// The record that makes a store a branch.
    #[must_use]
    pub fn branch_started(origin: BranchOrigin) -> Self {
        Self::BranchStarted(Box::new(origin))
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RuntimeSnapshotV1 {
    pub deployment_id: DeploymentId,
    pub deployment_digest: DeploymentDigest,
    pub through_sequence: u64,
    #[serde(with = "json_value")]
    pub graph: serde_json::Value,
    #[serde(with = "json_value")]
    pub manifests: serde_json::Value,
    pub durable_state: Vec<DurableStateWrite>,
    pub inbox: Vec<DurableMessage>,
    pub postponed: Vec<DurableMessage>,
    #[serde(with = "json_value")]
    pub supervision: serde_json::Value,
    pub timers: Vec<TimerIntent>,
    pub effects: Vec<EffectIntent>,
    pub artifacts: Vec<ArtifactMetadata>,
    #[serde(with = "json_value")]
    pub runs: serde_json::Value,
}

#[cfg(test)]
mod format_tests {
    use super::*;
    use crate::{decode_local_frame, decode_runtime_record, encode_local_frame, PersistenceError};

    fn round_trip(record: &RuntimeRecordV1) -> RuntimeRecordV1 {
        let bytes = postcard::to_stdvec(record).unwrap();
        decode_runtime_record(&bytes).unwrap()
    }

    fn score(judge: Judge) -> Score {
        Score {
            subject: ScoreSubject::Run(RunId::new()),
            judge,
            measures: BTreeMap::from([
                ("quality".to_owned(), Measure::Number(0.75)),
                ("shipped".to_owned(), Measure::YesNo(true)),
            ]),
            digests: vec![DeploymentDigest::of(b"one"), DeploymentDigest::of(b"two")],
            scored_at_ms: 7,
        }
    }

    #[test]
    fn the_records_judging_and_replay_add_survive_the_log_encoding() {
        let host = RuntimeRecordV1::ScoreRecorded(score(Judge::Host {
            label: "by hand".into(),
        }));
        assert_eq!(round_trip(&host), host);

        let origin = RuntimeRecordV1::branch_started(BranchOrigin {
            parent: DeploymentId::new(),
            position: 12,
            prefix_sha256: [9; 32],
            changeset: serde_json::json!([{"remove_node": {"id": "a"}}]),
            changeset_digest: DeploymentDigest::of(b"change"),
            label: "with a reviewer".into(),
            settings: BranchSettings {
                reuse: true,
                follow: true,
                wait_ms: 30_000,
            },
            chosen: vec![RunId::new(), RunId::new()],
            dropped_messages: vec![MessageId::new()],
            dropped_effects: vec![EffectId::new()],
            dropped_requests: vec![ChangeRequestId::new()],
            created_at_ms: 3,
        });
        assert_eq!(round_trip(&origin), origin);

        for source in [
            EffectSource::Called,
            EffectSource::Reused,
            EffectSource::StandIn,
            EffectSource::NotAvailable,
        ] {
            let dispatched = RuntimeRecordV1::EffectDispatched {
                effect_id: EffectId::new(),
                dispatched_at_ms: 1,
                source,
                attempt: 1,
            };
            assert_eq!(round_trip(&dispatched), dispatched);
            let completed = RuntimeRecordV1::EffectCompleted {
                effect_id: EffectId::new(),
                outcome: EffectOutcome::Failed {
                    code: NOT_AVAILABLE_ON_BRANCH.into(),
                    message: "not available on a branch".into(),
                },
                result_message: None,
                completed_at_ms: 2,
                counters: BTreeMap::from([("tokens".to_owned(), 40)]),
                source,
            };
            assert_eq!(round_trip(&completed), completed);
        }

        for kind in [ReplayInterruption::GaveUp, ReplayInterruption::FoundPartWay] {
            let interrupted = RuntimeRecordV1::ReplayInterrupted {
                kind,
                unsent: vec![RunId::new()],
                unfinished: vec![RunId::new(), RunId::new()],
                interrupted_at_ms: 4,
            };
            assert_eq!(round_trip(&interrupted), interrupted);
        }

        let commit = RuntimeRecordV1::ActivationCommitted(ActivationCommit {
            run_id: RunId::new(),
            attempt_id: AttemptId::new(),
            input_message_id: MessageId::new(),
            state_writes: Vec::new(),
            emitted_messages: Vec::new(),
            timers_scheduled: Vec::new(),
            timers_cancelled: Vec::new(),
            effect_intents: Vec::new(),
            artifacts: Vec::new(),
            resulting_status: RunStatus::Waiting,
            blocked_emits: Vec::new(),
            change_requests: Vec::new(),
            edge_responses: Vec::new(),
            scores: vec![score(Judge::Node {
                node_id: "judge".into(),
                component: "Judge".into(),
                version: "2".into(),
            })],
            refused_scores: vec![RefusedScore {
                subject: ScoreSubject::Message(MessageId::new()),
                measures: BTreeMap::from([("quality".to_owned(), Measure::Number(1.0))]),
                kind: ScoreRefusal::NotAJudge,
                reason: "node `builder` is not a judge".into(),
            }],
            flow: ActivationFlow::default(),
        });
        assert_eq!(round_trip(&commit), commit);
    }

    fn message() -> DurableMessage {
        let run_id = RunId::new();
        DurableMessage {
            id: MessageId::new(),
            correlation_id: CorrelationId::new(),
            run_id,
            attempt_id: AttemptId::new(),
            from: "builder".into(),
            to: "reviewer".into(),
            message_type: "draft".into(),
            payload: serde_json::json!({"n": 1}),
            ttl: 0,
            created_at_ms: 5,
            direct: false,
        }
    }

    #[test]
    fn the_records_capacity_and_flow_add_survive_the_log_encoding() {
        let commit = RuntimeRecordV1::ActivationCommitted(ActivationCommit {
            run_id: RunId::new(),
            attempt_id: AttemptId::new(),
            input_message_id: MessageId::new(),
            state_writes: Vec::new(),
            emitted_messages: vec![message(), message()],
            timers_scheduled: Vec::new(),
            timers_cancelled: Vec::new(),
            effect_intents: vec![EffectIntent {
                id: EffectId::new(),
                key: "call".into(),
                run_id: RunId::new(),
                attempt_id: AttemptId::new(),
                node_id: "reviewer".into(),
                adapter: "model".into(),
                operation: "review".into(),
                input: serde_json::json!({}),
                result_type: "reviewed".into(),
                error_type: "review.failed".into(),
                replay_policy: ReplayPolicy::Idempotent,
                deadline_ms: Some(2_000),
                max_attempts: 3,
                retry_wait_ms: 500,
            }],
            artifacts: Vec::new(),
            resulting_status: RunStatus::Running,
            blocked_emits: Vec::new(),
            change_requests: Vec::new(),
            edge_responses: Vec::new(),
            scores: Vec::new(),
            refused_scores: Vec::new(),
            flow: ActivationFlow {
                committed_at_ms: 11,
                send_terms: vec![WhenFull::Wait { for_ms: 600_000 }, WhenFull::Refuse],
                undelivered: vec![UndeliveredSend {
                    message: message(),
                    told: Some(message()),
                }],
                held: true,
                refused_hold: Some("it would take the last free seat".into()),
                released: vec![MessageId::new()],
                refused_releases: vec![MessageId::new()],
                full_asks: vec![
                    FullAsk {
                        queue: "reviewer".into(),
                        after_ms: Some(30_000),
                        notice_type: "reviewer.full".into(),
                    },
                    FullAsk {
                        queue: "shipper".into(),
                        after_ms: None,
                        notice_type: "shipper.full".into(),
                    },
                ],
                hold_ms: Some(600_000),
                cancelled_timers: vec![EffectId::new()],
                refused_cancels: vec![EffectId::new()],
                resumed: vec!["reviewer".into()],
                refused_resumes: vec!["shipper".into()],
            },
        });
        assert_eq!(round_trip(&commit), commit);

        let given_up = RuntimeRecordV1::SendGivenUp {
            message_id: MessageId::new(),
            run_id: RunId::new(),
            from: "builder".into(),
            to: "reviewer".into(),
            waited_ms: 600_000,
            told: Some(message()),
            resulting_status: RunStatus::Running,
            given_up_at_ms: 12,
        };
        assert_eq!(round_trip(&given_up), given_up);

        let noticed = RuntimeRecordV1::QueueFullNoticed {
            message: message(),
            step_cap: 10_000,
            queue: "reviewer".into(),
            full_for_ms: 30_000,
        };
        assert_eq!(round_trip(&noticed), noticed);

        let late = RuntimeRecordV1::EffectReturnedLate {
            effect_id: EffectId::new(),
            run_id: RunId::new(),
            node_id: "reviewer".into(),
            counters: BTreeMap::from([("tokens".to_owned(), 40)]),
            source: EffectSource::Called,
            returned_at_ms: 13,
            attempt: 2,
        };
        assert_eq!(round_trip(&late), late);

        let resumed = RuntimeRecordV1::Resumed {
            stopped_at_ms: 14,
            resumed_at_ms: 15,
        };
        assert_eq!(round_trip(&resumed), resumed);

        let full = RuntimeRecordV1::MessageDeadLettered {
            message_id: MessageId::new(),
            run_id: RunId::new(),
            node_id: "reviewer".into(),
            reason: "its queue was full".into(),
            resulting_status: RunStatus::Failed,
            dead_lettered_at_ms: 16,
            cause: DeadLetterCause::Full,
            suspends_node: false,
        };
        assert_eq!(round_trip(&full), full);

        let word = DurableMessage {
            id: MessageId::new(),
            run_id: RunId::new(),
            attempt_id: AttemptId::new(),
            correlation_id: CorrelationId::new(),
            from: "__flow__".into(),
            to: "pairer".into(),
            message_type: HOLD_EXPIRED.into(),
            payload: serde_json::json!({ "held_ms": 600_000 }),
            ttl: 0,
            created_at_ms: 17,
            direct: false,
        };
        let expired = RuntimeRecordV1::HoldExpired {
            message_id: MessageId::new(),
            run_id: word.run_id.clone(),
            node_id: "pairer".into(),
            held_ms: 600_000,
            told: word.clone(),
            expired_at_ms: 17,
        };
        assert_eq!(round_trip(&expired), expired);

        let fired = RuntimeRecordV1::ScheduleFired {
            message: word.clone(),
            step_cap: 10_000,
            schedule: "nightly".into(),
            slot: 4,
            covers: 3,
        };
        assert_eq!(round_trip(&fired), fired);

        // What failure adds.
        let failed = RuntimeRecordV1::EffectAttemptFailed {
            effect_id: EffectId::new(),
            attempt: 2,
            code: TIMED_OUT.into(),
            message: "adapter `model` did not answer within 2000 ms".into(),
            counters: BTreeMap::from([("tokens".to_owned(), 40)]),
            source: EffectSource::Called,
            failed_at_ms: 18,
            retry_at_ms: 518,
        };
        assert_eq!(round_trip(&failed), failed);
        let suspending = RuntimeRecordV1::MessageDeadLettered {
            message_id: MessageId::new(),
            run_id: RunId::new(),
            node_id: "reviewer".into(),
            reason: "handler failed: no".into(),
            resulting_status: RunStatus::Failed,
            dead_lettered_at_ms: 19,
            cause: DeadLetterCause::HandlerFailed,
            suspends_node: true,
        };
        assert_eq!(round_trip(&suspending), suspending);
        let noticed = RuntimeRecordV1::SuspensionNoticed {
            message: word.clone(),
            step_cap: 10_000,
            node: "reviewer".into(),
        };
        assert_eq!(round_trip(&noticed), noticed);
        for control in [NodeControl::Pause, NodeControl::Drain, NodeControl::Resume] {
            let controlled = RuntimeRecordV1::NodeControlled {
                node_id: "reviewer".into(),
                control,
                at_ms: 20,
            };
            assert_eq!(round_trip(&controlled), controlled);
        }
        let cancelled = RuntimeRecordV1::RunCancelled {
            run_id: RunId::new(),
            steps: 7,
            cap: 10_000,
            dead_lettered: vec![MessageId::new()],
            cancelled_at_ms: 21,
        };
        assert_eq!(round_trip(&cancelled), cancelled);
        let resent = RuntimeRecordV1::MessageResent {
            message: word,
            step_cap: 10_000,
            original: MessageId::new(),
            original_run: RunId::new(),
        };
        assert_eq!(round_trip(&resent), resent);

        let flow = ActivationFlow {
            hold_ms: Some(600_000),
            cancelled_timers: vec![EffectId::new()],
            refused_cancels: vec![EffectId::new()],
            resumed: vec!["reviewer".into()],
            refused_resumes: vec!["shipper".into()],
            ..ActivationFlow::default()
        };
        let bytes = postcard::to_stdvec(&flow).unwrap();
        assert_eq!(
            postcard::from_bytes::<ActivationFlow>(&bytes).unwrap(),
            flow
        );
    }

    #[test]
    fn a_dropped_run_has_ended_and_a_waiting_one_has_not() {
        assert!(RunStatus::Dropped.is_terminal());
        assert!(!RunStatus::Waiting.is_terminal());
        assert!((Measure::YesNo(true).as_number() - 1.0).abs() < f64::EPSILON);
        assert!(Measure::YesNo(false).as_number().abs() < f64::EPSILON);
    }

    #[test]
    fn a_log_frame_in_the_format_before_this_one_is_refused() {
        let digest = DeploymentDigest::of(b"store");
        let payload = postcard::to_stdvec(&RuntimeRecordV1::EffectDispatched {
            effect_id: EffectId::new(),
            dispatched_at_ms: 1,
            source: EffectSource::Called,
            attempt: 1,
        })
        .unwrap();
        let mut frame = encode_local_frame(digest, 1, 0, &payload).unwrap();
        assert!(decode_local_frame(&frame, digest, 1, 0).is_ok());
        // The format version is the two bytes after the magic.
        frame[8..10].copy_from_slice(&(FORMAT_VERSION - 1).to_be_bytes());
        match decode_local_frame(&frame, digest, 1, 0) {
            Err(PersistenceError::UnsupportedVersion { found, supported }) => {
                assert_eq!(found, FORMAT_VERSION - 1);
                assert_eq!(supported, FORMAT_VERSION);
            }
            other => panic!("expected the frame to be refused, got {other:?}"),
        }
        assert_eq!(FORMAT_VERSION, 8);
    }

    #[test]
    fn a_change_record_carries_the_state_it_replaced_through_the_log_encoding() {
        let digest = DeploymentDigest::of(b"structure");
        let change = RuntimeRecordV1::structure_changed(StructureChange {
            version: 2,
            digest_before: digest,
            digest_after: digest,
            changeset: serde_json::json!([{"op": "change_version", "id": "worker"}]),
            inverse: serde_json::json!([]),
            author: "host".into(),
            reason: "a new version".into(),
            reverts: None,
            dead_lettered: Vec::new(),
            committed_at_ms: 9,
            requested_by: Party::Host,
            cause: None,
            charges: Vec::new(),
            edge_grounds: Vec::new(),
            outcome_message: None,
            replaced_state: vec![ReplacedState {
                node_id: "worker".into(),
                state: serde_json::json!({ "done": ["a", "b"], "count": 2, "nested": { "x": null } }),
            }],
        });
        assert_eq!(round_trip(&change), change);
        // The new field is the last of the change, and an empty one is a
        // single byte: a change record of the format before this one is
        // this one's, less that byte.
        let RuntimeRecordV1::StructureChanged(mut plain) = change else {
            unreachable!()
        };
        plain.replaced_state.clear();
        let bytes = postcard::to_stdvec(&RuntimeRecordV1::StructureChanged(plain)).unwrap();
        assert_eq!(bytes.last(), Some(&0));
    }

    #[test]
    fn the_code_for_a_final_failure_is_a_word_of_its_own() {
        assert_eq!(FINAL_FAILURE, "final_failure");
        for other in [TIMED_OUT, NOT_AVAILABLE_ON_BRANCH] {
            assert_ne!(FINAL_FAILURE, other);
        }
    }

    #[test]
    fn a_kind_of_record_added_at_the_end_leaves_the_earlier_kinds_where_they_were() {
        // A record's kind is written as its place in the list. Adding
        // `ReplayInterrupted` after the others moved none of them, which
        // is why a log written before it still reads, and why the format
        // version did not have to change.
        let place = |record: &RuntimeRecordV1| postcard::to_stdvec(record).unwrap()[0];
        assert_eq!(
            place(&RuntimeRecordV1::EffectDispatched {
                effect_id: EffectId::new(),
                dispatched_at_ms: 0,
                source: EffectSource::Called,
                attempt: 1,
            }),
            4
        );
        assert_eq!(
            place(&RuntimeRecordV1::RunStopped {
                run_id: RunId::new(),
                cap: 1,
                steps: 1,
                dead_lettered: Vec::new(),
                stopped_at_ms: 0,
            }),
            15
        );
        assert_eq!(
            place(&RuntimeRecordV1::ScoreRecorded(score(Judge::Host {
                label: "h".into()
            }))),
            17
        );
        assert_eq!(
            place(&RuntimeRecordV1::ReplayInterrupted {
                kind: ReplayInterruption::GaveUp,
                unsent: Vec::new(),
                unfinished: Vec::new(),
                interrupted_at_ms: 0,
            }),
            19
        );
        // The four that capacity and flow added follow, in this order.
        assert_eq!(
            place(&RuntimeRecordV1::SendGivenUp {
                message_id: MessageId::new(),
                run_id: RunId::new(),
                from: "a".into(),
                to: "b".into(),
                waited_ms: 0,
                told: None,
                resulting_status: RunStatus::Failed,
                given_up_at_ms: 0,
            }),
            20
        );
        assert_eq!(
            place(&RuntimeRecordV1::ScheduleFired {
                message: message(),
                step_cap: 1,
                schedule: "daily".into(),
                slot: 1,
                covers: 1,
            }),
            25
        );
        assert_eq!(
            place(&RuntimeRecordV1::Resumed {
                stopped_at_ms: 0,
                resumed_at_ms: 0,
            }),
            23
        );
        // The five that failure added follow the two that time added.
        assert_eq!(
            place(&RuntimeRecordV1::EffectAttemptFailed {
                effect_id: EffectId::new(),
                attempt: 1,
                code: "adapter_error".into(),
                message: String::new(),
                counters: BTreeMap::new(),
                source: EffectSource::Called,
                failed_at_ms: 0,
                retry_at_ms: 0,
            }),
            26
        );
        assert_eq!(
            place(&RuntimeRecordV1::MessageResent {
                message: message(),
                step_cap: 1,
                original: MessageId::new(),
                original_run: RunId::new(),
            }),
            30
        );
    }
}
