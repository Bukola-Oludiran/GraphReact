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
pub const FORMAT_VERSION: u16 = 4;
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
    /// The call would change the outside world, so it was not made.
    NotAvailable,
}

/// The `code` of a failed outcome that stands for "not available on a
/// branch". The same word is the `kind` in the message the node receives.
pub const NOT_AVAILABLE_ON_BRANCH: &str = "not_available_on_branch";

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
    RunStopped,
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
    /// Messages that were waiting for a node this change removed. Their
    /// bodies are already in the log; this lists them by id only.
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
    /// How long the replay waits for the runs it is waiting on before it
    /// gives up and sends nothing further.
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
mod format_4_tests {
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
        });
        assert_eq!(round_trip(&commit), commit);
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
        assert_eq!(FORMAT_VERSION, 4);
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
    }
}
