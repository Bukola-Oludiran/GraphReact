//! Everything the kernel knows, as a fold over the log.
//!
//! [`Model::apply`] is the only way this state changes. The live kernel
//! appends a record and then applies it; recovery applies the same records
//! from the start. There is no state the log does not see.

use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};
use std::sync::Arc;

mod flow;

pub(crate) use flow::told_of;
use flow::{Flow, Removed, Sender, TimedOut};
pub use flow::{
    FullSince, HoldTerms, HostHold, ItemRef, NoRoom, Passage, Place, ScheduleState, Seat,
    Suspension, Undelivered, UndeliveredWhy, WaitingSend, Watch,
};

use graphreact_persistence::{
    AttemptId, BranchOrigin, ChangeRequest, ChangeRequestId, DeadLetterCause, DeploymentDigest,
    DurableMessage, EffectId, EffectIntent, EffectOutcome, EffectSource, MessageId, Party,
    RefusedScore, ReplayInterruption, RunId, RunStatus, RuntimeRecordV1, Score, ScoreSubject,
    StructureChange, WhenFull, TIMED_OUT,
};

use serde::{Deserialize, Serialize};

use crate::changeset::{apply_ops, Changeset, Op, PlanError, Touched};
use crate::kernel::{CLOCK, INGRESS};
use crate::replay::call_key;
use crate::structure::{Contract, Structure};

/// A value carried as JSON text inside an encoding that cannot carry
/// JSON of any shape as it is.
mod as_json {
    use serde::de::DeserializeOwned;
    use serde::{Deserializer, Serialize, Serializer};

    pub fn serialize<T, S>(value: &T, serializer: S) -> Result<S::Ok, S::Error>
    where
        T: Serialize,
        S: Serializer,
    {
        let bytes = serde_json::to_vec(value).map_err(serde::ser::Error::custom)?;
        serializer.serialize_bytes(&bytes)
    }

    pub fn deserialize<'de, T, D>(deserializer: D) -> Result<T, D::Error>
    where
        T: DeserializeOwned,
        D: Deserializer<'de>,
    {
        // The text is taken as one run of bytes where the encoding has
        // it so, and not byte by byte: a node's state can be large, and
        // a snapshot is read every time a store is opened.
        struct Text;
        impl<'de> serde::de::Visitor<'de> for Text {
            type Value = Vec<u8>;

            fn expecting(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                formatter.write_str("JSON text, as bytes")
            }

            fn visit_bytes<E: serde::de::Error>(self, bytes: &[u8]) -> Result<Vec<u8>, E> {
                Ok(bytes.to_vec())
            }

            fn visit_byte_buf<E: serde::de::Error>(self, bytes: Vec<u8>) -> Result<Vec<u8>, E> {
                Ok(bytes)
            }

            fn visit_seq<A: serde::de::SeqAccess<'de>>(
                self,
                mut seq: A,
            ) -> Result<Vec<u8>, A::Error> {
                let mut bytes = Vec::with_capacity(seq.size_hint().unwrap_or(0));
                while let Some(byte) = seq.next_element()? {
                    bytes.push(byte);
                }
                Ok(bytes)
            }
        }
        let bytes = deserializer.deserialize_bytes(Text)?;
        serde_json::from_slice(&bytes).map_err(serde::de::Error::custom)
    }
}

/// The same, for a value that is shared.
mod json_arc {
    use std::sync::Arc;

    use serde::de::DeserializeOwned;
    use serde::{Deserializer, Serialize, Serializer};

    pub fn serialize<T, S>(value: &Arc<T>, serializer: S) -> Result<S::Ok, S::Error>
    where
        T: Serialize,
        S: Serializer,
    {
        super::as_json::serialize(&**value, serializer)
    }

    pub fn deserialize<'de, T, D>(deserializer: D) -> Result<Arc<T>, D::Error>
    where
        T: DeserializeOwned,
        D: Deserializer<'de>,
    {
        super::as_json::deserialize(deserializer).map(Arc::new)
    }
}

/// The first structure is version 1. It has no change record.
pub const GENESIS_VERSION: u64 = 1;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VersionEntry {
    pub version: u64,
    pub digest: DeploymentDigest,
    pub author: String,
    pub reason: String,
    /// The version this one took back, if it was a revert.
    pub reverts: Option<u64>,
    /// The changeset that undoes this version. Empty for the first.
    pub inverse: Changeset,
    /// The nodes and edges the change that made this version touched.
    /// Nothing for the first.
    pub touched: Touched,
    /// If a node's request made this version, the input message of the
    /// activation that asked. It identifies that activation.
    pub asked_in: Option<MessageId>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeadLetter {
    pub message_id: MessageId,
    pub run_id: RunId,
    pub node_id: String,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PendingEffect {
    pub intent: EffectIntent,
    /// Whether a dispatch record is in the log. If it is, the adapter may
    /// already have been called.
    pub dispatched: bool,
    /// The version that removed the node that asked for this effect, if
    /// one has. What the effect goes on to count belongs to that node, not
    /// to a later one with the same id.
    pub orphaned_in: Option<u64>,
    /// How the effect was last dispatched, if it has been. `Called` and
    /// `StandIn` mean an adapter may have been called; the other two mean
    /// none was.
    pub source: Option<EffectSource>,
    /// On a branch: how many calls with the same node, adapter, operation
    /// and input its run had already asked for. The k-th such call here
    /// matches the k-th in the recording. Always nought off a branch.
    pub ordinal: u64,
    /// For a timer, when it is due: the time it named, or the stamp of
    /// the commit that asked for it and the delay it named. `None` for
    /// any other effect.
    pub due_at_ms: Option<u64>,
    /// Which attempt is out, or is next to be made, counted from one.
    pub attempt: u32,
    /// While the effect waits between a failed attempt and the next:
    /// when the next is due, by the clock. `None` at any other time.
    pub retry_at_ms: Option<u64>,
}

/// Whether an effect is a timer: one the kernel's own clock answers.
#[must_use]
pub fn is_timer(intent: &EffectIntent) -> bool {
    intent.adapter == CLOCK
}

/// When a timer is due, given the stamp of the commit that asked for it.
fn timer_due_at(intent: &EffectIntent, asked_at_ms: u64) -> Option<u64> {
    if !is_timer(intent) {
        return None;
    }
    let named = |field: &str| intent.input.get(field).and_then(serde_json::Value::as_u64);
    Some(match (named("at_ms"), named("after_ms")) {
        (Some(at), _) => at,
        (None, Some(after)) => asked_at_ms.saturating_add(after),
        (None, None) => asked_at_ms,
    })
}

/// A score a node tried to give that was not accepted.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RefusedScoreEntry {
    /// The node that tried.
    pub node_id: String,
    pub refused: RefusedScore,
}

/// The structure versions a run or a message lived through: from the
/// record that began it to the record that ended it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
struct Span {
    first: u64,
    /// `None` while the run is going, or the message is still waiting.
    last: Option<u64>,
}

/// What a node has done, counted from the log. Recorded, never enforced.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct NodeMeter {
    /// Activations that committed.
    pub activations: u64,
    /// Activations whose handler failed. Counted separately.
    pub failed_activations: u64,
    /// Effect dispatches. An effect invoked again after a crash is
    /// dispatched again and counts again.
    pub effect_dispatches: u64,
    /// Named counts reported by adapters, summed. Not interpreted.
    /// Counts carried over with reused results are included.
    pub counters: BTreeMap<String, u64>,
    /// Of the dispatches, those settled by reusing a recorded result.
    /// Nothing was called for these.
    pub reused_calls: u64,
    /// Of the dispatches, those that went to a stand-in.
    pub stand_in_calls: u64,
    /// Of the dispatches, those not made because the adapter may change
    /// the outside world and this is a branch.
    pub unavailable_calls: u64,
    /// The part of `counters` that came with reused results: what those
    /// calls counted when they were made, in the recording.
    pub reused_counters: BTreeMap<String, u64>,
    /// Calls that came back after their effect had been settled as timed
    /// out. Their results were discarded.
    pub late_returns: u64,
    /// The part of `counters` those late calls counted.
    pub late_counters: BTreeMap<String, u64>,
    /// Attempts at an effect that failed and were followed by another.
    /// The attempt that settles an effect, whichever way, is not one.
    pub failed_attempts: u64,
}

/// One time the replay on a store was interrupted.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Interruption {
    pub kind: ReplayInterruption,
    /// Chosen runs whose outside messages had not been sent.
    pub unsent: Vec<RunId>,
    /// Chosen runs that had begun and not ended.
    pub unfinished: Vec<RunId>,
}

/// What one run has spent on outside work, counted from the log.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RunMeter {
    /// Effect dispatches: every call the run asked for, each time it was
    /// dispatched, however it was settled.
    pub calls: u64,
    /// Of those, the ones settled by reusing a recorded result.
    pub reused_calls: u64,
    /// Of those, the ones that went to a stand-in.
    pub stand_in_calls: u64,
    /// Of those, the ones not made because this is a branch.
    pub unavailable_calls: u64,
    /// Named counts reported by adapters, summed, reused ones included.
    pub counters: BTreeMap<String, u64>,
    /// The part of `counters` that came with reused results.
    pub reused_counters: BTreeMap<String, u64>,
    /// Calls that came back after their effect had timed out.
    pub late_returns: u64,
    /// The part of `counters` those late calls counted.
    pub late_counters: BTreeMap<String, u64>,
    /// Attempts that failed and were followed by another.
    pub failed_attempts: u64,
}

/// The meter of a node that has been removed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RetiredMeter {
    pub node_id: String,
    /// The version that removed the node.
    pub removed_in: u64,
    pub meter: NodeMeter,
}

/// A change a node asked for that the door has not yet settled.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PendingRequest {
    pub request: ChangeRequest,
    /// The node that asked.
    pub node_id: String,
    pub run_id: RunId,
    pub attempt_id: AttemptId,
    /// The input message of the activation that asked.
    pub input_message_id: MessageId,
    /// The structure version the asking activation ran under: the version
    /// current where its commit sits in the log. Nothing is stored for
    /// this; it comes from the order of the records.
    pub asked_under: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
struct RunState {
    /// Messages of this run that are somewhere: in hand, queued, or
    /// waiting to leave their sender.
    messages: u64,
    /// Other work of this run that is not finished: effects without a
    /// completion record, change requests the door has not settled, and
    /// items a node is holding.
    effects: u64,
    /// The worst thing that has happened in the run so far.
    worst: RunStatus,
    /// Steps taken: activations committed and effects dispatched.
    steps: u64,
    /// The most steps the run may take.
    cap: u64,
}

impl RunState {
    const fn fresh() -> Self {
        Self {
            messages: 0,
            effects: 0,
            worst: RunStatus::Succeeded,
            steps: 0,
            cap: u64::MAX,
        }
    }
}

/// How far a run has got against its cap.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct RunSteps {
    /// Activations committed plus effects dispatched, repeats included.
    pub steps: u64,
    pub cap: u64,
}

/// What applying one record made runnable.
#[derive(Debug, Default)]
pub struct Applied {
    /// Nodes that received mail.
    pub delivered_to: Vec<String>,
    /// Effects that now need dispatching.
    pub new_effects: Vec<EffectIntent>,
}

#[derive(Debug, thiserror::Error)]
pub enum ModelError {
    #[error("record names message {0}, which is not waiting in any mailbox")]
    UnknownMessage(MessageId),
    #[error("record names effect {0}, which is not pending")]
    UnknownEffect(EffectId),
    #[error("record settles change request {0}, which is not pending")]
    UnknownRequest(ChangeRequestId),
    #[error("structure change is version {found} but the next version is {expected}")]
    VersionGap { expected: u64, found: u64 },
    #[error("structure change for version {version} does not start from the current digest")]
    WrongBase { version: u64 },
    #[error("replaying version {version} gives a different digest from the one recorded")]
    DigestMismatch { version: u64 },
    #[error("structure change for version {version} cannot be read: {detail}")]
    UnreadableChange { version: u64, detail: String },
    #[error("structure change for version {version} does not apply: {source}")]
    DoesNotApply { version: u64, source: PlanError },
    #[error(
        "the budget entries recorded for version {version} do not account for the balance of `{node}`"
    )]
    BalanceMismatch { version: u64, node: String },
    #[error("the branch's origin record leaves {0} unfinished, which it should have dropped")]
    BranchLeftWork(String),
    #[error("record handles message {0}, which its node does not have in hand")]
    NotInHand(MessageId),
    #[error("record gives up the send of message {0}, which is not waiting to leave its sender")]
    NotWaiting(MessageId),
    #[error("a hold ran out on message {0}, which its node is not holding")]
    NotHeld(MessageId),
    #[error("record is for attempt {found} at effect {effect}, which is at attempt {expected}")]
    WrongAttempt {
        effect: EffectId,
        expected: u32,
        found: u32,
    },
}

/// When a record was written, by its own stamp.
fn stamp_of(record: &RuntimeRecordV1) -> Option<u64> {
    match record {
        RuntimeRecordV1::RunStarted { message, .. }
        | RuntimeRecordV1::QueueFullNoticed { message, .. }
        | RuntimeRecordV1::ScheduleFired { message, .. }
        | RuntimeRecordV1::SuspensionNoticed { message, .. }
        | RuntimeRecordV1::MessageResent { message, .. }
        | RuntimeRecordV1::MessageEnqueued(message) => Some(message.created_at_ms),
        RuntimeRecordV1::NodeControlled { at_ms, .. } => Some(*at_ms),
        RuntimeRecordV1::RunCancelled {
            cancelled_at_ms, ..
        } => Some(*cancelled_at_ms),
        RuntimeRecordV1::ActivationCommitted(commit) => Some(commit.flow.committed_at_ms),
        RuntimeRecordV1::EffectDispatched {
            dispatched_at_ms, ..
        } => Some(*dispatched_at_ms),
        RuntimeRecordV1::EffectCompleted {
            completed_at_ms, ..
        } => Some(*completed_at_ms),
        RuntimeRecordV1::EffectAttemptFailed { failed_at_ms, .. } => Some(*failed_at_ms),
        RuntimeRecordV1::MessageDeadLettered {
            dead_lettered_at_ms,
            ..
        } => Some(*dead_lettered_at_ms),
        RuntimeRecordV1::StructureChanged(change) => Some(change.committed_at_ms),
        RuntimeRecordV1::ChangeRefused { refused_at_ms, .. } => Some(*refused_at_ms),
        RuntimeRecordV1::RunStopped { stopped_at_ms, .. } => Some(*stopped_at_ms),
        RuntimeRecordV1::ScoreRecorded(score) => Some(score.scored_at_ms),
        RuntimeRecordV1::BranchStarted(origin) => Some(origin.created_at_ms),
        RuntimeRecordV1::ReplayInterrupted {
            interrupted_at_ms, ..
        } => Some(*interrupted_at_ms),
        RuntimeRecordV1::SendGivenUp { given_up_at_ms, .. } => Some(*given_up_at_ms),
        RuntimeRecordV1::HoldExpired { expired_at_ms, .. } => Some(*expired_at_ms),
        RuntimeRecordV1::EffectReturnedLate { returned_at_ms, .. } => Some(*returned_at_ms),
        RuntimeRecordV1::Resumed { resumed_at_ms, .. } => Some(*resumed_at_ms),
        _ => None,
    }
}

fn severity(status: RunStatus) -> u8 {
    match status {
        RunStatus::Indeterminate => 2,
        RunStatus::Failed => 1,
        _ => 0,
    }
}

fn worse(a: RunStatus, b: RunStatus) -> RunStatus {
    if severity(b) > severity(a) {
        b
    } else {
        a
    }
}

/// Everything below is written into a snapshot, and read back from one.
/// Three fields hold JSON of any shape, which the snapshot's encoding
/// cannot carry as it is: they are carried as JSON text.
#[derive(Debug, PartialEq, Serialize, Deserialize)]
pub struct Model {
    #[serde(with = "json_arc")]
    structure: Arc<Structure>,
    #[serde(with = "as_json")]
    history: Vec<VersionEntry>,
    #[serde(with = "as_json")]
    state: HashMap<String, BTreeMap<String, serde_json::Value>>,
    /// What each node may handle now, oldest first: the work it has in
    /// hand and not yet handled, and the answers to what it asked for.
    mailboxes: BTreeMap<String, VecDeque<DurableMessage>>,
    /// Seats, queues and sends that wait.
    flow: Flow,
    effects: BTreeMap<EffectId, PendingEffect>,
    runs: HashMap<RunId, RunState>,
    ended_runs: HashMap<RunId, RunStatus>,
    /// What each ended run had taken of its cap when it ended.
    ended_steps: HashMap<RunId, RunSteps>,
    /// Where counts for a run that has already ended go. A stopped run can
    /// still see an effect complete; that must not bring the run back.
    ended_sink: RunState,
    dead_letters: Vec<DeadLetter>,
    /// Results of effects whose node was removed before they finished,
    /// with the version that removed it. Such a result is never delivered,
    /// not even to a new node that reuses the id.
    orphan_mail: HashMap<MessageId, u64>,
    /// One meter per living node. A node that is removed takes its meter
    /// with it, so a reused id starts a fresh one.
    meters: BTreeMap<String, NodeMeter>,
    retired_meters: Vec<RetiredMeter>,
    /// Change requests from nodes, in the order they were committed, that
    /// have neither become a version nor been refused.
    requests: Vec<PendingRequest>,
    /// What each node has left of its structure budget. Kept from the
    /// budget entries in the log, and checked against the structure at
    /// every change.
    balances: BTreeMap<String, u64>,
    /// Every score given, by a judge node or by the host, in log order.
    scores: Vec<Score>,
    refused_scores: Vec<RefusedScoreEntry>,
    /// The versions each run and each message lived through. This is what
    /// "the structures a subject ran under" is read from.
    run_spans: HashMap<RunId, Span>,
    message_spans: HashMap<MessageId, Span>,
    /// The run of every message the log has seen.
    message_runs: HashMap<MessageId, RunId>,
    /// The origin records in the log, oldest first. Empty for a store
    /// that is not a branch; more than one for a branch of a branch.
    origins: Vec<BranchOrigin>,
    /// Whether the host has changed the structure since the last origin
    /// record: that is, whether the branch's changeset has been applied.
    host_changed_since_origin: bool,
    /// On a branch: how many calls of each kind have been asked for since
    /// the origin record, by what identifies a call for reuse.
    call_counts: HashMap<[u8; 32], u64>,
    /// Each time the replay on this store was interrupted, since it
    /// became the branch it now is.
    interruptions: Vec<Interruption>,
    /// What each run has spent on outside work.
    run_meters: HashMap<RunId, RunMeter>,
    /// Every run the log has seen, in the order they began.
    run_order: Vec<RunId>,
}

impl Model {
    /// The whole model as bytes, for a snapshot.
    pub fn encode(&self) -> Result<Vec<u8>, String> {
        postcard::to_stdvec(self).map_err(|error| error.to_string())
    }

    /// A model from the bytes [`Self::encode`] gave.
    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        postcard::from_bytes(bytes).map_err(|error| error.to_string())
    }

    #[must_use]
    pub fn genesis(structure: Structure) -> Self {
        let digest = structure.digest();
        // The first structure has no change record. Its balances are what
        // each node's starting budget leaves after the nodes it funds.
        let balances = structure
            .nodes
            .keys()
            .map(|id| {
                let left = structure.balance(id).unwrap_or_default().max(0);
                (id.clone(), u64::try_from(left).unwrap_or(u64::MAX))
            })
            .collect();
        // A schedule of the first structure has no change record to
        // count its slots from. It counts them from the first stamp the
        // store has.
        let mut flow = Flow::default();
        for (id, node) in &structure.nodes {
            for name in node.schedules.keys() {
                flow.schedules.insert(
                    (id.clone(), name.clone()),
                    ScheduleState {
                        anchor_ms: None,
                        last_slot: 0,
                    },
                );
            }
        }
        Self {
            balances,
            orphan_mail: HashMap::new(),
            meters: BTreeMap::new(),
            retired_meters: Vec::new(),
            requests: Vec::new(),
            structure: Arc::new(structure),
            history: vec![VersionEntry {
                version: GENESIS_VERSION,
                digest,
                author: String::new(),
                reason: "first structure".into(),
                reverts: None,
                inverse: Changeset::new(),
                touched: Touched::default(),
                asked_in: None,
            }],
            state: HashMap::new(),
            mailboxes: BTreeMap::new(),
            flow,
            effects: BTreeMap::new(),
            runs: HashMap::new(),
            ended_runs: HashMap::new(),
            ended_steps: HashMap::new(),
            ended_sink: RunState::fresh(),
            dead_letters: Vec::new(),
            scores: Vec::new(),
            refused_scores: Vec::new(),
            run_spans: HashMap::new(),
            message_spans: HashMap::new(),
            message_runs: HashMap::new(),
            origins: Vec::new(),
            host_changed_since_origin: false,
            call_counts: HashMap::new(),
            interruptions: Vec::new(),
            run_meters: HashMap::new(),
            run_order: Vec::new(),
        }
    }

    #[must_use]
    pub fn structure(&self) -> &Arc<Structure> {
        &self.structure
    }

    #[must_use]
    pub fn version(&self) -> u64 {
        self.current().version
    }

    #[must_use]
    pub fn digest(&self) -> DeploymentDigest {
        self.current().digest
    }

    fn current(&self) -> &VersionEntry {
        self.history.last().expect("history starts with genesis")
    }

    #[must_use]
    pub fn history(&self) -> &[VersionEntry] {
        &self.history
    }

    #[must_use]
    pub fn node_state(&self, node: &str) -> BTreeMap<String, serde_json::Value> {
        self.state.get(node).cloned().unwrap_or_default()
    }

    /// What a node may handle now, oldest first: the work it has in hand
    /// and has not yet handled, and the answers to what it asked for.
    /// Work still waiting for a seat is in its queue, not here.
    #[must_use]
    pub fn mailbox(&self, node: &str) -> Option<&VecDeque<DurableMessage>> {
        self.mailboxes.get(node)
    }

    /// Ids of nodes that have something to handle now, whether or not
    /// they exist.
    pub fn nodes_with_mail(&self) -> impl Iterator<Item = &str> {
        self.mailboxes
            .iter()
            .filter(|(_, mailbox)| !mailbox.is_empty())
            .map(|(node, _)| node.as_str())
    }

    #[must_use]
    pub fn pending_effects(&self) -> &BTreeMap<EffectId, PendingEffect> {
        &self.effects
    }

    /// The timers a node has set that have not fired or been cancelled.
    /// A change that removes the node cancels these, and no others.
    ///
    /// The door asks this to say what a change will do, and the model
    /// asks it when it applies the record, so the two cannot disagree.
    #[must_use]
    pub fn timers_of(&self, node: &str) -> Vec<EffectId> {
        self.effects
            .iter()
            .filter(|(_, pending)| is_timer(&pending.intent) && pending.intent.node_id == node)
            .map(|(id, _)| id.clone())
            .collect()
    }

    #[must_use]
    pub fn dead_letters(&self) -> &[DeadLetter] {
        &self.dead_letters
    }

    /// Whether this store is a branch of another: its log has an origin
    /// record. On a branch a call that would change the outside world is
    /// never made, however the store was opened.
    #[must_use]
    pub fn is_branch(&self) -> bool {
        !self.origins.is_empty()
    }

    /// Where this store was branched from, if it is a branch. For a
    /// branch of a branch, this is the nearest.
    #[must_use]
    pub fn origin(&self) -> Option<&BranchOrigin> {
        self.origins.last()
    }

    /// Every origin record in the log, oldest first.
    #[must_use]
    pub fn origins(&self) -> &[BranchOrigin] {
        &self.origins
    }

    /// Whether the host has changed the structure since this store became
    /// a branch. The branch's changeset is the first such change.
    #[must_use]
    pub fn host_changed_since_origin(&self) -> bool {
        self.host_changed_since_origin
    }

    /// Every score given, by a judge node or by the host, in log order.
    #[must_use]
    pub fn scores(&self) -> &[Score] {
        &self.scores
    }

    /// Scores that were refused, in log order.
    #[must_use]
    pub fn refused_scores(&self) -> &[RefusedScoreEntry] {
        &self.refused_scores
    }

    /// Every structure digest a run or a message ran under, in order, or
    /// `None` if the log knows no such run or message.
    ///
    /// That is every version current from the subject's first record to
    /// its last: for a run, from the outside message that began it to the
    /// record that ended it; for a message, from the record that created
    /// it to the record that took it out of its mailbox. For a subject
    /// that has not finished, it is every version up to now.
    #[must_use]
    pub fn ran_under(&self, subject: &ScoreSubject) -> Option<Vec<DeploymentDigest>> {
        let span = match subject {
            ScoreSubject::Run(run) => self.run_spans.get(run),
            ScoreSubject::Message(message) => self.message_spans.get(message),
        }?;
        let last = span.last.unwrap_or_else(|| self.version());
        Some(
            self.history
                .iter()
                .filter(|entry| entry.version >= span.first && entry.version <= last)
                .map(|entry| entry.digest)
                .collect(),
        )
    }

    /// Each time the replay on this store was interrupted: it gave up
    /// waiting, or a kernel found it part-way on opening the store. A
    /// replay with any of these is not one unbroken replay.
    #[must_use]
    pub fn replay_interruptions(&self) -> &[Interruption] {
        &self.interruptions
    }

    /// Every run the log has seen, in the order they began.
    #[must_use]
    pub fn known_runs(&self) -> &[RunId] {
        &self.run_order
    }

    /// What a run has spent on outside work. `None` if it asked for none.
    #[must_use]
    pub fn run_meter(&self, run: &RunId) -> Option<&RunMeter> {
        self.run_meters.get(run)
    }

    /// The run a message belongs to, for any message the log has seen.
    #[must_use]
    pub fn run_of_message(&self, message: &MessageId) -> Option<&RunId> {
        self.message_runs.get(message)
    }

    /// If this message is the result of an effect whose node was removed
    /// before it finished, the version that removed the node.
    #[must_use]
    pub fn orphaned_in(&self, message: &MessageId) -> Option<u64> {
        self.orphan_mail.get(message).copied()
    }

    /// A living node's meter. `None` if it has done nothing yet.
    #[must_use]
    pub fn meter(&self, node: &str) -> Option<&NodeMeter> {
        self.meters.get(node)
    }

    /// Every living node's meter.
    #[must_use]
    pub fn meters(&self) -> &BTreeMap<String, NodeMeter> {
        &self.meters
    }

    /// The meters of nodes that have been removed, oldest first.
    #[must_use]
    pub fn retired_meters(&self) -> &[RetiredMeter] {
        &self.retired_meters
    }

    /// The meter a pending effect counts towards: its node's, or that
    /// node's retired meter if the node has since been removed.
    fn meter_for_effect(&mut self, effect_id: &EffectId) -> Option<&mut NodeMeter> {
        let pending = self.effects.get(effect_id)?;
        let node = pending.intent.node_id.clone();
        match pending.orphaned_in {
            None => Some(self.meters.entry(node).or_default()),
            Some(version) => {
                let position = self
                    .retired_meters
                    .iter()
                    .position(|retired| retired.node_id == node && retired.removed_in == version);
                let index = position.unwrap_or_else(|| {
                    self.retired_meters.push(RetiredMeter {
                        node_id: node,
                        removed_in: version,
                        meter: NodeMeter::default(),
                    });
                    self.retired_meters.len() - 1
                });
                self.retired_meters
                    .get_mut(index)
                    .map(|retired| &mut retired.meter)
            }
        }
    }

    /// The first change committed after `version` that touched anything
    /// in `wanted`, with what it was. It does not matter who made the
    /// change, the host or a node, with one exception.
    ///
    /// A change made by an earlier request from the activation named in
    /// `asking` is passed over. Requests from one activation were made
    /// together, about the same structure, and the later ones may build on
    /// the earlier: a node, and then an edge to it.
    #[must_use]
    pub fn changed_since(
        &self,
        version: u64,
        wanted: &Touched,
        asking: Option<&MessageId>,
    ) -> Option<(u64, String)> {
        self.history
            .iter()
            .filter(|entry| entry.version > version)
            .filter(|entry| asking.is_none() || entry.asked_in.as_ref() != asking)
            .find_map(|entry| {
                wanted
                    .overlap(&entry.touched)
                    .map(|what| (entry.version, what))
            })
    }

    /// Change requests from nodes that the door has not yet settled,
    /// oldest first.
    #[must_use]
    pub fn pending_requests(&self) -> &[PendingRequest] {
        &self.requests
    }

    /// What a node has left of its structure budget.
    #[must_use]
    pub fn balance(&self, node: &str) -> Option<u64> {
        self.balances.get(node).copied()
    }

    /// Every node's balance.
    #[must_use]
    pub fn balances(&self) -> &BTreeMap<String, u64> {
        &self.balances
    }

    /// A run's status, or `None` if no record mentions it.
    #[must_use]
    pub fn run_status(&self, run: &RunId) -> Option<RunStatus> {
        if let Some(status) = self.ended_runs.get(run) {
            return Some(*status);
        }
        self.runs.get(run).map(|state| {
            if state.messages == 0 {
                RunStatus::Waiting
            } else {
                RunStatus::Running
            }
        })
    }

    /// The status a run will have once a record changes its counts. Used
    /// to fill `resulting_status` before the record is written.
    #[must_use]
    pub fn status_after(
        &self,
        run: &RunId,
        messages_delta: i64,
        effects_delta: i64,
        taint: Option<RunStatus>,
    ) -> RunStatus {
        if let Some(ended) = self.ended_runs.get(run) {
            return *ended;
        }
        let state = self.runs.get(run).copied().unwrap_or(RunState::fresh());
        let messages = state.messages.saturating_add_signed(messages_delta);
        let effects = state.effects.saturating_add_signed(effects_delta);
        let worst = taint.map_or(state.worst, |taint| worse(state.worst, taint));
        if messages == 0 && effects == 0 {
            worst
        } else if messages == 0 {
            RunStatus::Waiting
        } else {
            RunStatus::Running
        }
    }

    /// How far a run has got against its cap, whether it is still going
    /// or has ended.
    #[must_use]
    pub fn run_steps(&self, run: &RunId) -> Option<RunSteps> {
        self.ended_steps.get(run).copied().or_else(|| {
            self.runs.get(run).map(|state| RunSteps {
                steps: state.steps,
                cap: state.cap,
            })
        })
    }

    /// Whether a live run has taken every step it may. Its next step
    /// would be one too many.
    #[must_use]
    pub fn at_cap(&self, run: &RunId) -> bool {
        self.runs
            .get(run)
            .is_some_and(|state| state.steps >= state.cap)
    }

    /// Whether a run was stopped: at its cap, or cancelled by the host.
    /// Either way it commits nothing further.
    #[must_use]
    pub fn is_stopped(&self, run: &RunId) -> bool {
        matches!(
            self.ended_runs.get(run),
            Some(RunStatus::StoppedAtCap | RunStatus::Cancelled)
        )
    }

    /// Whether the host cancelled a run.
    #[must_use]
    pub fn is_cancelled(&self, run: &RunId) -> bool {
        self.ended_runs.get(run) == Some(&RunStatus::Cancelled)
    }

    /// The dead letter for a message, if it was set aside.
    #[must_use]
    pub fn set_aside(&self, message: &MessageId) -> Option<&DeadLetter> {
        self.dead_letters
            .iter()
            .find(|letter| letter.message_id == *message)
    }

    /// Every message of a run that is somewhere, in hand, queued or
    /// waiting to leave its sender, including the input of any activation
    /// in progress.
    #[must_use]
    pub fn mail_of_run(&self, run: &RunId) -> Vec<MessageId> {
        self.undelivered_mail()
            .filter(|message| message.run_id == *run)
            .map(|message| message.id.clone())
            .collect()
    }

    /// A run's effects that have been dispatched and have not completed.
    #[must_use]
    pub fn effects_in_flight(&self, run: &RunId) -> Vec<EffectIntent> {
        self.effects
            .values()
            .filter(|pending| pending.dispatched && pending.intent.run_id == *run)
            .map(|pending| pending.intent.clone())
            .collect()
    }

    /// Effects that some run is still waiting on. An effect left in flight
    /// by a stopped run is not among them: nothing waits for it.
    #[must_use]
    pub fn awaited_effects(&self) -> usize {
        self.effects
            .values()
            .filter(|pending| !self.is_stopped(&pending.intent.run_id))
            .count()
    }

    fn run_mut(&mut self, run: &RunId) -> &mut RunState {
        if self.ended_runs.contains_key(run) {
            self.ended_sink = RunState::fresh();
            return &mut self.ended_sink;
        }
        self.runs.entry(run.clone()).or_insert(RunState::fresh())
    }

    /// A run ends at the record that leaves it with no undelivered message
    /// and no unfinished effect. It also ends when it is stopped.
    fn settle(&mut self, run: &RunId) {
        if let Some(state) = self.runs.get(run).copied() {
            if state.messages == 0 && state.effects == 0 {
                self.close_run_span(run);
                self.ended_runs.insert(run.clone(), state.worst);
                self.ended_steps.insert(
                    run.clone(),
                    RunSteps {
                        steps: state.steps,
                        cap: state.cap,
                    },
                );
                self.runs.remove(run);
            }
        }
    }

    /// A run has reached its cap, or the host has cancelled it. Its
    /// waiting mail is dead-lettered, by id; effects it had not yet
    /// dispatched never run; and the run ends, as `ended` says.
    fn stop_run(
        &mut self,
        run: &RunId,
        ended: RunStatus,
        cap: u64,
        steps: u64,
        dead_lettered: &[MessageId],
        applied: &mut Applied,
    ) -> Result<(), ModelError> {
        let reason = if ended == RunStatus::Cancelled {
            "run cancelled by the host".to_owned()
        } else {
            format!("run stopped at its cap of {cap} steps")
        };
        for id in dead_lettered {
            let removed = self.remove_message(id)?;
            self.dead_letters.push(DeadLetter {
                message_id: removed.message.id,
                run_id: removed.message.run_id,
                node_id: removed.message.to.clone(),
                reason: reason.clone(),
            });
            // A queued message leaves room behind it. Anything else of
            // the run counted against an item of the run, and those all
            // go below.
            if removed.place == Place::Queued {
                self.refill_and_settle(&removed.message.to, applied);
            }
        }
        // A call that is out stays, to be recorded when it comes back.
        // A timer is nothing that is out: the run's timers go with it.
        let flow = &mut self.flow;
        self.effects.retain(|id, pending| {
            let stays =
                (pending.dispatched && !is_timer(&pending.intent)) || pending.intent.run_id != *run;
            if !stays {
                flow.effect_items.remove(id);
            }
            stays
        });
        // Whatever the run had in hand is in hand no longer, even where
        // an effect of it is still in flight.
        self.clear_seats_of_run(run, applied);
        self.runs.remove(run);
        self.close_run_span(run);
        self.ended_runs.insert(run.clone(), ended);
        self.ended_steps
            .insert(run.clone(), RunSteps { steps, cap });
        Ok(())
    }

    /// A run's last record has been applied: it ran under nothing later.
    fn close_run_span(&mut self, run: &RunId) {
        let version = self.version();
        if let Some(span) = self.run_spans.get_mut(run) {
            span.last.get_or_insert(version);
        }
    }

    /// A message will not be delivered. Its run has failed. Wherever the
    /// message was, what was waiting behind it moves up.
    fn dead_letter(
        &mut self,
        id: &MessageId,
        reason: &str,
        applied: &mut Applied,
    ) -> Result<(), ModelError> {
        let removed = self.remove_message(id)?;
        let message = removed.message;
        let run = self.run_mut(&message.run_id);
        run.worst = worse(run.worst, RunStatus::Failed);
        self.dead_letters.push(DeadLetter {
            message_id: message.id.clone(),
            run_id: message.run_id.clone(),
            node_id: message.to.clone(),
            reason: reason.to_owned(),
        });
        match removed.place {
            // One thing less on the item it counted against: the item
            // itself, the item whose answer it was, or the sender's.
            Place::Ready | Place::WaitingToLeave => {
                self.one_less(removed.item.as_ref());
                self.settle_items(removed.item.into_iter().collect(), applied);
            }
            Place::Queued => self.refill_and_settle(&message.to, applied),
        }
        self.settle(&message.run_id);
        Ok(())
    }

    /// A send that was waiting to leave its sender will not be delivered:
    /// it was given up, or its target was removed. `removed` is the send,
    /// already taken out of the line. If its sender is told, the word is
    /// an answer on the item that sent it, and the run is none the
    /// worse. If nobody is, the message is simply lost, as a dead letter
    /// is, and `lost` says why.
    fn undeliver(
        &mut self,
        removed: Removed,
        why: UndeliveredWhy,
        told: Option<&DurableMessage>,
        lost: &str,
        applied: &mut Applied,
    ) {
        self.one_less(removed.item.as_ref());
        let run_id = removed.message.run_id.clone();
        self.flow.undelivered.push(Undelivered {
            message: removed.message.clone(),
            why,
            told: told.is_some(),
            at_ms: self.flow.now_ms,
        });
        if let Some(told) = told {
            self.deliver_reply(told, removed.item.as_ref(), applied);
        } else {
            let run = self.run_mut(&run_id);
            run.worst = worse(run.worst, RunStatus::Failed);
            self.dead_letters.push(DeadLetter {
                message_id: removed.message.id.clone(),
                run_id: run_id.clone(),
                node_id: removed.message.to.clone(),
                reason: lost.to_owned(),
            });
        }
        self.settle_items(removed.item.into_iter().collect(), applied);
        self.settle(&run_id);
    }

    /// Apply one record. Records the kernel does not write are ignored.
    pub fn apply(&mut self, record: &RuntimeRecordV1) -> Result<Applied, ModelError> {
        let mut applied = Applied::default();
        // Whatever this record causes happened when it was written.
        if let Some(stamp) = stamp_of(record) {
            self.flow.now_ms = self.flow.now_ms.max(stamp);
            // A schedule of the first structure counts its slots from
            // the first stamp the store has.
            let now = self.flow.now_ms;
            for state in self.flow.schedules.values_mut() {
                state.anchor_ms.get_or_insert(now);
            }
        }
        match record {
            // Outside mail starts a run, and says how many steps it may take.
            RuntimeRecordV1::RunStarted { message, step_cap } => {
                self.run_mut(&message.run_id).cap = *step_cap;
                self.arrive(message, None, &mut applied);
            }
            // So does word that a queue has stayed full.
            RuntimeRecordV1::QueueFullNoticed {
                message,
                step_cap,
                queue,
                ..
            } => {
                self.run_mut(&message.run_id).cap = *step_cap;
                self.arrive(message, None, &mut applied);
                let ask = (message.to.clone(), queue.clone());
                self.flow.noticed.insert(ask.clone());
                self.flow.notice_of.insert(message.id.clone(), ask);
            }
            // So does word to a funder that a node it funds is
            // suspended. The funder has been told by this record.
            RuntimeRecordV1::SuspensionNoticed {
                message,
                step_cap,
                node,
            } => {
                self.run_mut(&message.run_id).cap = *step_cap;
                self.arrive(message, None, &mut applied);
                if let Some(suspension) = self.flow.suspended.get_mut(node) {
                    suspension.told = true;
                }
                self.flow
                    .suspension_notices
                    .insert(message.id.clone(), node.clone());
            }
            // And so does a schedule that has come due.
            RuntimeRecordV1::ScheduleFired {
                message,
                step_cap,
                schedule,
                slot,
                ..
            } => {
                self.run_mut(&message.run_id).cap = *step_cap;
                self.arrive(message, None, &mut applied);
                if let Some(state) = self
                    .flow
                    .schedules
                    .get_mut(&(message.to.clone(), schedule.clone()))
                {
                    state.last_slot = state.last_slot.max(*slot);
                }
            }
            RuntimeRecordV1::MessageEnqueued(message) => self.arrive(message, None, &mut applied),
            RuntimeRecordV1::RunStopped {
                run_id,
                cap,
                steps,
                dead_lettered,
                ..
            } => self.stop_run(
                run_id,
                RunStatus::StoppedAtCap,
                *cap,
                *steps,
                dead_lettered,
                &mut applied,
            )?,
            // A run the host cancelled ends as one stopped at its cap
            // does, with another status.
            RuntimeRecordV1::RunCancelled {
                run_id,
                steps,
                cap,
                dead_lettered,
                ..
            } => self.stop_run(
                run_id,
                RunStatus::Cancelled,
                *cap,
                *steps,
                dead_lettered,
                &mut applied,
            )?,
            RuntimeRecordV1::NodeControlled {
                node_id, control, ..
            } => self.control_node(node_id, *control, &mut applied),
            // A set-aside message sent again starts a run, as a message
            // from outside does. It is work, whatever it first was.
            RuntimeRecordV1::MessageResent {
                message,
                step_cap,
                original,
                ..
            } => {
                self.run_mut(&message.run_id).cap = *step_cap;
                self.arrive(message, None, &mut applied);
                self.flow
                    .resent
                    .entry(original.clone())
                    .or_default()
                    .push(message.run_id.clone());
            }
            RuntimeRecordV1::ActivationCommitted(commit) => {
                let removed = self.remove_message(&commit.input_message_id)?;
                if removed.place != Place::Ready {
                    return Err(ModelError::NotInHand(commit.input_message_id.clone()));
                }
                let input = removed.message;
                // The item this activation works on: the message itself,
                // or the item whose answer it is. Its message is handled.
                let item = removed.item;
                self.one_less(item.as_ref());
                self.meters.entry(input.to.clone()).or_default().activations += 1;
                // An activation that commits starts the node's count
                // of failures in a row again.
                self.flow.failures.remove(&input.to);
                // A committed activation is one step of its run.
                self.run_mut(&commit.run_id).steps += 1;
                for write in &commit.state_writes {
                    self.state
                        .entry(write.node_id.clone())
                        .or_default()
                        .insert(write.key.clone(), write.value.clone());
                }
                // Emitted messages are durable by virtue of this record.
                // One whose target has no room waits to leave, and the
                // item keeps its seat until it has gone.
                for (index, message) in commit.emitted_messages.iter().enumerate() {
                    let wait_ms = match commit.flow.send_terms.get(index) {
                        Some(WhenFull::Wait { for_ms }) => *for_ms,
                        Some(WhenFull::Refuse) | None => u64::MAX,
                    };
                    let sender = Sender {
                        item: item.clone(),
                        wait_ms,
                    };
                    self.arrive(message, Some(sender), &mut applied);
                }
                // A send refused at once went nowhere. The sender is told.
                for refused in &commit.flow.undelivered {
                    self.flow.undelivered.push(Undelivered {
                        message: refused.message.clone(),
                        why: UndeliveredWhy::RefusedFull,
                        told: refused.told.is_some(),
                        at_ms: self.flow.now_ms,
                    });
                    if let Some(told) = &refused.told {
                        self.deliver_reply(told, item.as_ref(), &mut applied);
                    }
                }
                for intent in &commit.effect_intents {
                    self.one_more(item.as_ref());
                    if let Some(item) = &item {
                        self.flow
                            .effect_items
                            .insert(intent.id.clone(), item.clone());
                    }
                    self.run_mut(&intent.run_id).effects += 1;
                    let ordinal = if self.is_branch() {
                        let count = self.call_counts.entry(call_key(intent)).or_default();
                        let ordinal = *count;
                        *count += 1;
                        ordinal
                    } else {
                        0
                    };
                    self.effects.insert(
                        intent.id.clone(),
                        PendingEffect {
                            intent: intent.clone(),
                            dispatched: false,
                            orphaned_in: None,
                            source: None,
                            ordinal,
                            due_at_ms: timer_due_at(intent, commit.flow.committed_at_ms),
                            attempt: 1,
                            retry_at_ms: None,
                        },
                    );
                    applied.new_effects.push(intent.clone());
                }
                self.scores.extend(commit.scores.iter().cloned());
                for refused in &commit.refused_scores {
                    self.refused_scores.push(RefusedScoreEntry {
                        node_id: input.to.clone(),
                        refused: refused.clone(),
                    });
                }
                // A change the node asked for is recorded here and settled
                // later, by a change record or a refusal. Until then the
                // run has unfinished business.
                for request in &commit.change_requests {
                    self.one_more(item.as_ref());
                    if let Some(item) = &item {
                        self.flow
                            .request_items
                            .insert(request.id.clone(), item.clone());
                    }
                    self.run_mut(&commit.run_id).effects += 1;
                    self.requests.push(PendingRequest {
                        request: request.clone(),
                        node_id: input.to.clone(),
                        run_id: commit.run_id.clone(),
                        attempt_id: commit.attempt_id.clone(),
                        input_message_id: commit.input_message_id.clone(),
                        asked_under: self.version(),
                    });
                }
                // A held item keeps its seat with nothing outstanding,
                // and keeps its run open, until it is released.
                if commit.flow.held {
                    if let Some(seat) = item.as_ref().and_then(|item| self.seat_of(item)) {
                        if !seat.held {
                            let run = seat.run_id.clone();
                            // The hold runs from this record, for as
                            // long as the record says.
                            let terms = HoldTerms {
                                since_ms: self.flow.now_ms,
                                for_ms: commit.flow.hold_ms.unwrap_or(u64::MAX),
                                downtime_before_ms: self.flow.downtime_ms,
                            };
                            self.set_held(item.as_ref(), Some(terms));
                            self.run_mut(&run).effects += 1;
                        }
                    }
                }
                let mut to_settle: Vec<ItemRef> = item.iter().cloned().collect();
                let mut released_runs = Vec::new();
                for id in &commit.flow.released {
                    let held = ItemRef {
                        node: input.to.clone(),
                        item: id.clone(),
                    };
                    if let Some(seat) = self.seat_of(&held) {
                        if seat.held {
                            let run = seat.run_id.clone();
                            self.set_held(Some(&held), None);
                            let state = self.run_mut(&run);
                            state.effects = state.effects.saturating_sub(1);
                            released_runs.push(run);
                            to_settle.push(held);
                        }
                    }
                }
                // A cancelled timer never fires. It is finished with by
                // this record: one thing less on the item that asked
                // for it, which may be another item of this node, in
                // another run.
                for id in &commit.flow.cancelled_timers {
                    let pending = self
                        .effects
                        .remove(id)
                        .ok_or_else(|| ModelError::UnknownEffect(id.clone()))?;
                    let asked_on = self.flow.effect_items.remove(id);
                    self.one_less(asked_on.as_ref());
                    let run = self.run_mut(&pending.intent.run_id);
                    run.effects = run.effects.saturating_sub(1);
                    released_runs.push(pending.intent.run_id);
                    to_settle.extend(asked_on);
                }
                // A suspended node that its funder resumed works again,
                // by this record.
                for node in &commit.flow.resumed {
                    self.resume_node(node, &mut applied);
                }
                // An ask to be told of a full queue stands apart from
                // the item that made it, until it is asked again.
                for ask in &commit.flow.full_asks {
                    let key = (input.to.clone(), ask.queue.clone());
                    match ask.after_ms {
                        Some(after_ms) => {
                            self.flow.watches.insert(
                                key,
                                Watch {
                                    after_ms,
                                    notice_type: ask.notice_type.clone(),
                                },
                            );
                        }
                        None => {
                            self.flow.watches.remove(&key);
                        }
                    }
                }
                self.drop_watches_that_no_longer_hold();
                self.settle_items(to_settle, &mut applied);
                self.settle(&input.run_id);
                for run in released_runs {
                    self.settle(&run);
                }
            }
            RuntimeRecordV1::EffectDispatched {
                effect_id,
                source,
                attempt,
                ..
            } => {
                let pending = self
                    .effects
                    .get_mut(effect_id)
                    .ok_or_else(|| ModelError::UnknownEffect(effect_id.clone()))?;
                if *attempt != pending.attempt {
                    return Err(ModelError::WrongAttempt {
                        effect: effect_id.clone(),
                        expected: pending.attempt,
                        found: *attempt,
                    });
                }
                pending.dispatched = true;
                pending.source = Some(*source);
                // The wait since the attempt before, if there was one,
                // is over.
                pending.retry_at_ms = None;
                let run_meter = self
                    .run_meters
                    .entry(pending.intent.run_id.clone())
                    .or_default();
                run_meter.calls += 1;
                match source {
                    EffectSource::Called => {}
                    EffectSource::Reused => run_meter.reused_calls += 1,
                    EffectSource::StandIn => run_meter.stand_in_calls += 1,
                    EffectSource::NotAvailable => run_meter.unavailable_calls += 1,
                }
                if let Some(meter) = self.meter_for_effect(effect_id) {
                    meter.effect_dispatches += 1;
                    match source {
                        EffectSource::Called => {}
                        EffectSource::Reused => meter.reused_calls += 1,
                        EffectSource::StandIn => meter.stand_in_calls += 1,
                        EffectSource::NotAvailable => meter.unavailable_calls += 1,
                    }
                }
                // So is each dispatch of an effect, a repeat included.
                if let Some(run) = self
                    .effects
                    .get(effect_id)
                    .map(|pending| pending.intent.run_id.clone())
                {
                    self.run_mut(&run).steps += 1;
                }
            }
            RuntimeRecordV1::EffectCompleted {
                effect_id,
                outcome,
                result_message,
                counters,
                source,
                ..
            } => {
                if let Some(meter) = self.meter_for_effect(effect_id) {
                    for (name, count) in counters {
                        let total = meter.counters.entry(name.clone()).or_default();
                        *total = total.saturating_add(*count);
                        // What a reused result counted is metered like
                        // any other, and also kept apart.
                        if *source == EffectSource::Reused {
                            let reused = meter.reused_counters.entry(name.clone()).or_default();
                            *reused = reused.saturating_add(*count);
                        }
                    }
                }
                let pending = self
                    .effects
                    .remove(effect_id)
                    .ok_or_else(|| ModelError::UnknownEffect(effect_id.clone()))?;
                // The call may still come back. What it counts then is
                // metered against the node that asked.
                if matches!(outcome, EffectOutcome::Failed { code, .. } if code == TIMED_OUT) {
                    self.flow.timed_out.insert(
                        effect_id.clone(),
                        TimedOut {
                            node: pending.intent.node_id.clone(),
                            orphaned_in: pending.orphaned_in,
                        },
                    );
                }
                let item = self.flow.effect_items.remove(effect_id);
                self.one_less(item.as_ref());
                let run_id = pending.intent.run_id;
                let run_meter = self.run_meters.entry(run_id.clone()).or_default();
                for (name, count) in counters {
                    let total = run_meter.counters.entry(name.clone()).or_default();
                    *total = total.saturating_add(*count);
                    if *source == EffectSource::Reused {
                        let reused = run_meter.reused_counters.entry(name.clone()).or_default();
                        *reused = reused.saturating_add(*count);
                    }
                }
                let run = self.run_mut(&run_id);
                run.effects = run.effects.saturating_sub(1);
                if matches!(outcome, EffectOutcome::Indeterminate) {
                    run.worst = worse(run.worst, RunStatus::Indeterminate);
                }
                if let Some(message) = result_message {
                    // The node that asked is gone. Whatever now has its
                    // id, this result is not for it.
                    let asker = if pending.orphaned_in.is_some() {
                        None
                    } else {
                        item.as_ref()
                    };
                    self.deliver_reply(message, asker, &mut applied);
                    if let Some(version) = pending.orphaned_in {
                        self.orphan_mail.insert(message.id.clone(), version);
                    }
                }
                self.settle_items(item.into_iter().collect(), &mut applied);
                self.settle(&run_id);
            }
            // An attempt failed, and the effect will be tried again. What
            // the attempt counted is metered. The effect is as it was
            // before the attempt was dispatched, one attempt on: still
            // outstanding on its item and its run, and waiting for the
            // next to fall due.
            RuntimeRecordV1::EffectAttemptFailed {
                effect_id,
                attempt,
                code,
                counters,
                source,
                retry_at_ms,
                ..
            } => {
                let pending = self
                    .effects
                    .get(effect_id)
                    .ok_or_else(|| ModelError::UnknownEffect(effect_id.clone()))?;
                if *attempt != pending.attempt {
                    return Err(ModelError::WrongAttempt {
                        effect: effect_id.clone(),
                        expected: pending.attempt,
                        found: *attempt,
                    });
                }
                let run_id = pending.intent.run_id.clone();
                let reused = *source == EffectSource::Reused;
                let add = |totals: &mut BTreeMap<String, u64>| {
                    for (name, count) in counters {
                        let total = totals.entry(name.clone()).or_default();
                        *total = total.saturating_add(*count);
                    }
                };
                if let Some(meter) = self.meter_for_effect(effect_id) {
                    meter.failed_attempts += 1;
                    add(&mut meter.counters);
                    if reused {
                        add(&mut meter.reused_counters);
                    }
                }
                let run_meter = self.run_meters.entry(run_id).or_default();
                run_meter.failed_attempts += 1;
                add(&mut run_meter.counters);
                if reused {
                    add(&mut run_meter.reused_counters);
                }
                if let Some(pending) = self.effects.get_mut(effect_id) {
                    // The call may still come back, if it was only
                    // given up on. What it counts then is metered late.
                    if code == TIMED_OUT {
                        self.flow.timed_out.insert(
                            effect_id.clone(),
                            TimedOut {
                                node: pending.intent.node_id.clone(),
                                orphaned_in: pending.orphaned_in,
                            },
                        );
                    }
                    pending.attempt += 1;
                    pending.dispatched = false;
                    pending.source = None;
                    pending.retry_at_ms = Some(*retry_at_ms);
                }
            }
            RuntimeRecordV1::EffectReturnedLate {
                effect_id,
                run_id,
                counters,
                source,
                ..
            } => {
                let timed_out = self
                    .flow
                    .timed_out
                    .get(effect_id)
                    .cloned()
                    .ok_or_else(|| ModelError::UnknownEffect(effect_id.clone()))?;
                let reused = *source == EffectSource::Reused;
                let add = |totals: &mut BTreeMap<String, u64>| {
                    for (name, count) in counters {
                        let total = totals.entry(name.clone()).or_default();
                        *total = total.saturating_add(*count);
                    }
                };
                if let Some(meter) = self.meter_of(&timed_out.node, timed_out.orphaned_in) {
                    meter.late_returns += 1;
                    add(&mut meter.counters);
                    add(&mut meter.late_counters);
                    if reused {
                        add(&mut meter.reused_counters);
                    }
                }
                let run_meter = self.run_meters.entry(run_id.clone()).or_default();
                run_meter.late_returns += 1;
                add(&mut run_meter.counters);
                add(&mut run_meter.late_counters);
                if reused {
                    add(&mut run_meter.reused_counters);
                }
            }
            RuntimeRecordV1::SendGivenUp {
                message_id, told, ..
            } => {
                let removed = self.remove_message(message_id)?;
                if removed.place != Place::WaitingToLeave {
                    return Err(ModelError::NotWaiting(message_id.clone()));
                }
                self.undeliver(
                    removed,
                    UndeliveredWhy::GaveUp,
                    told.as_ref(),
                    "its send was given up, and its sender could not be told",
                    &mut applied,
                );
            }
            // A hold ran out. The item is held no longer, and its run is
            // no longer kept open by the hold. The word to the node is
            // an answer on the item, which keeps its seat until the
            // node has handled it.
            RuntimeRecordV1::HoldExpired {
                message_id,
                node_id,
                told,
                ..
            } => {
                let held = ItemRef {
                    node: node_id.clone(),
                    item: message_id.clone(),
                };
                let Some(seat) = self.seat_of(&held).filter(|seat| seat.held) else {
                    return Err(ModelError::NotHeld(message_id.clone()));
                };
                let run_id = seat.run_id.clone();
                self.set_held(Some(&held), None);
                if let Some(seat) = self
                    .flow
                    .seats
                    .get_mut(node_id)
                    .and_then(|seats| seats.iter_mut().find(|seat| seat.item == *message_id))
                {
                    seat.expiries += 1;
                }
                let run = self.run_mut(&run_id);
                run.effects = run.effects.saturating_sub(1);
                self.deliver_reply(told, Some(&held), &mut applied);
                self.settle_items(vec![held], &mut applied);
                self.settle(&run_id);
            }
            RuntimeRecordV1::Resumed {
                stopped_at_ms,
                resumed_at_ms,
            } => {
                self.flow.downtime_ms = self
                    .flow
                    .downtime_ms
                    .saturating_add(resumed_at_ms.saturating_sub(*stopped_at_ms));
            }
            RuntimeRecordV1::MessageDeadLettered {
                message_id,
                node_id,
                reason,
                cause,
                suspends_node,
                ..
            } => {
                let notice_of = self.flow.notice_of.get(message_id).cloned();
                let suspension_of = self.flow.suspension_notices.get(message_id).cloned();
                self.dead_letter(message_id, reason, &mut applied)?;
                if *cause == DeadLetterCause::HandlerFailed {
                    self.meters
                        .entry(node_id.clone())
                        .or_default()
                        .failed_activations += 1;
                    // One more failure in a row. How many suspend a
                    // node is a setting and not in the log, so the
                    // record that reaches that number says so itself.
                    let failures = self.flow.failures.entry(node_id.clone()).or_default();
                    *failures += 1;
                    if *suspends_node {
                        let suspension = Suspension {
                            since_ms: self.flow.now_ms,
                            failures: *failures,
                            reason: reason.clone(),
                            told: false,
                        };
                        self.flow.suspended.insert(node_id.clone(), suspension);
                    }
                }
                // A notice that found its node full was never the node's
                // to take. It does not count as the notice for this
                // spell of fullness: the node is still to be told, when
                // it has room, if the queue is still full then. A notice
                // the node was handed counts whatever became of it. Were
                // one whose handler failed not to count, another would
                // be raised at once and fail the same way, for ever.
                if *cause == DeadLetterCause::Full {
                    if let Some(ask) = notice_of {
                        self.flow.noticed.remove(&ask);
                    }
                    // Word of a suspension that found the funder full
                    // was never the funder's to take either. The
                    // funder is still to be told.
                    if let Some(suspension) =
                        suspension_of.and_then(|node| self.flow.suspended.get_mut(&node))
                    {
                        suspension.told = false;
                    }
                }
            }
            RuntimeRecordV1::StructureChanged(change) => {
                self.apply_change(change, &mut applied)?;
                if change.cause.is_none() {
                    self.host_changed_since_origin = true;
                }
                if let Some(cause) = &change.cause {
                    self.settle_request(
                        &cause.request_id,
                        change.outcome_message.as_ref(),
                        &mut applied,
                    )?;
                }
            }
            RuntimeRecordV1::ChangeRefused {
                request_id,
                outcome_message,
                ..
            } => self.settle_request(request_id, outcome_message.as_ref(), &mut applied)?,
            RuntimeRecordV1::ScoreRecorded(score) => self.scores.push(score.clone()),
            RuntimeRecordV1::BranchStarted(origin) => self.start_branch(origin)?,
            RuntimeRecordV1::ReplayInterrupted {
                kind,
                unsent,
                unfinished,
                ..
            } => self.interruptions.push(Interruption {
                kind: *kind,
                unsent: unsent.clone(),
                unfinished: unfinished.clone(),
            }),
            _ => {}
        }
        self.track_fullness();
        Ok(applied)
    }

    fn set_held(&mut self, item: Option<&ItemRef>, hold: Option<HoldTerms>) {
        let Some(item) = item else {
            return;
        };
        if let Some(seat) = self
            .flow
            .seats
            .get_mut(&item.node)
            .and_then(|seats| seats.iter_mut().find(|seat| seat.item == item.item))
        {
            seat.held = hold.is_some();
            seat.hold = hold;
        }
    }

    /// An ask to be told of a full queue lasts while the node that asked
    /// funds the node whose queue it is.
    fn drop_watches_that_no_longer_hold(&mut self) {
        let structure = Arc::clone(&self.structure);
        self.flow.watches.retain(|(asker, queue), _| {
            structure.nodes.contains_key(asker)
                && structure
                    .nodes
                    .get(queue)
                    .is_some_and(|spec| spec.funder.as_deref() == Some(asker.as_str()))
        });
        let watches = &self.flow.watches;
        self.flow.noticed.retain(|key| watches.contains_key(key));
    }

    /// The meter of a node, or the retired meter of the node that had
    /// its id until the version that removed it.
    fn meter_of(&mut self, node: &str, orphaned_in: Option<u64>) -> Option<&mut NodeMeter> {
        match orphaned_in {
            None => Some(self.meters.entry(node.to_owned()).or_default()),
            Some(version) => self
                .retired_meters
                .iter_mut()
                .find(|retired| retired.node_id == node && retired.removed_in == version)
                .map(|retired| &mut retired.meter),
        }
    }

    /// This store becomes a branch here. Everything that was unfinished
    /// at this point is dropped by the same record: waiting mail, effects
    /// without a result, requests the door had not settled. Every run
    /// that was still going ends, dropped. Node state stays as it was.
    fn start_branch(&mut self, origin: &BranchOrigin) -> Result<(), ModelError> {
        for id in &origin.dropped_messages {
            let message = self.remove_message(id)?.message;
            self.dead_letters.push(DeadLetter {
                message_id: message.id,
                run_id: message.run_id,
                node_id: message.to,
                reason: "left behind at the branch point".into(),
            });
        }
        for id in &origin.dropped_effects {
            self.effects
                .remove(id)
                .ok_or_else(|| ModelError::UnknownEffect(id.clone()))?;
        }
        for id in &origin.dropped_requests {
            let position = self
                .requests
                .iter()
                .position(|pending| pending.request.id == *id)
                .ok_or_else(|| ModelError::UnknownRequest(id.clone()))?;
            self.requests.remove(position);
        }
        // The record must have dropped everything. Anything left would
        // be taken up by the next kernel to start here, as if this were
        // still the parent.
        let left = if self.undelivered_mail().next().is_some() {
            Some("mail")
        } else if !self.effects.is_empty() {
            Some("an effect")
        } else if !self.requests.is_empty() {
            Some("a change request")
        } else {
            None
        };
        if let Some(left) = left {
            return Err(ModelError::BranchLeftWork(left.to_owned()));
        }
        let going: Vec<(RunId, RunState)> = self.runs.drain().collect();
        for (run, state) in going {
            self.close_run_span(&run);
            self.ended_steps.insert(
                run.clone(),
                RunSteps {
                    steps: state.steps,
                    cap: state.cap,
                },
            );
            self.ended_runs.insert(run, RunStatus::Dropped);
        }
        // With every run ended, nothing is in hand: every seat is free
        // and no item is held. An ask to be told of a full queue is a
        // standing instruction, like node state, and is kept.
        self.flow.seats.clear();
        self.flow.reply_items.clear();
        self.flow.effect_items.clear();
        self.flow.request_items.clear();
        self.flow.full_since.clear();
        self.flow.noticed.clear();
        self.flow.timed_out.clear();
        // What the host did to nodes in the parent is not carried over:
        // a pause or a drain is the host's, and the host is not replayed.
        // A suspension came of the runs, and is kept, with every node's
        // count of failures.
        self.flow.host_holds.clear();
        self.origins.push(origin.clone());
        self.host_changed_since_origin = false;
        // Calls are matched against the recording of the nearest parent,
        // so the count starts again here. So does the tale of this
        // store's own replay: an interruption copied from the parent
        // was the parent's.
        self.call_counts.clear();
        self.interruptions.clear();
        Ok(())
    }

    /// A node's request has become a version or been refused. The message
    /// that tells the node is delivered by virtue of the same record.
    fn settle_request(
        &mut self,
        id: &ChangeRequestId,
        outcome: Option<&DurableMessage>,
        applied: &mut Applied,
    ) -> Result<(), ModelError> {
        let position = self
            .requests
            .iter()
            .position(|pending| pending.request.id == *id)
            .ok_or_else(|| ModelError::UnknownRequest(id.clone()))?;
        let pending = self.requests.remove(position);
        let run = self.run_mut(&pending.run_id);
        run.effects = run.effects.saturating_sub(1);
        let item = self.flow.request_items.remove(id);
        self.one_less(item.as_ref());
        if let Some(message) = outcome {
            self.deliver_reply(message, item.as_ref(), applied);
        }
        self.settle_items(item.into_iter().collect(), applied);
        self.settle(&pending.run_id);
        Ok(())
    }

    fn apply_change(
        &mut self,
        change: &StructureChange,
        applied: &mut Applied,
    ) -> Result<(), ModelError> {
        let version = change.version;
        let expected = self.version() + 1;
        if version != expected {
            return Err(ModelError::VersionGap {
                expected,
                found: version,
            });
        }
        if change.digest_before != self.digest() {
            return Err(ModelError::WrongBase { version });
        }
        let unreadable = |error: serde_json::Error| ModelError::UnreadableChange {
            version,
            detail: error.to_string(),
        };
        let ops: Vec<Op> = serde_json::from_value(change.changeset.clone()).map_err(unreadable)?;
        let inverse: Vec<Op> =
            serde_json::from_value(change.inverse.clone()).map_err(unreadable)?;
        let next = apply_ops(&self.structure, &ops)
            .map_err(|source| ModelError::DoesNotApply { version, source })?;
        if next.digest() != change.digest_after {
            return Err(ModelError::DigestMismatch { version });
        }
        // The state a change of version replaced is read before anything
        // is changed, so that a record that cannot be read changes
        // nothing.
        let mut replaced_state = Vec::with_capacity(change.replaced_state.len());
        for replaced in &change.replaced_state {
            let serde_json::Value::Object(entries) = &replaced.state else {
                return Err(ModelError::UnreadableChange {
                    version,
                    detail: format!(
                        "the state it records for `{}` is not a JSON object",
                        replaced.node_id
                    ),
                });
            };
            let state: BTreeMap<String, serde_json::Value> = entries
                .iter()
                .map(|(key, value)| (key.clone(), value.clone()))
                .collect();
            replaced_state.push((replaced.node_id.clone(), state));
        }

        let balances = self.balances_after(change, &ops, &next)?;

        // A removed node's state goes with it, and so does its meter.
        // Re-adding the id starts both afresh.
        let mut timer_runs = Vec::new();
        for op in &ops {
            if let Op::RemoveNode { id, .. } = op {
                // Its timers go with it too, by this record. A timer is
                // nothing that is out in the world: it never fires, and
                // it keeps its run open no longer.
                for timer in self.timers_of(id) {
                    if let Some(pending) = self.effects.remove(&timer) {
                        self.flow.effect_items.remove(&timer);
                        let run = self.run_mut(&pending.intent.run_id);
                        run.effects = run.effects.saturating_sub(1);
                        timer_runs.push(pending.intent.run_id);
                    }
                }
                self.state.remove(id);
                if let Some(meter) = self.meters.remove(id) {
                    self.retired_meters.push(RetiredMeter {
                        node_id: id.clone(),
                        removed_in: version,
                        meter,
                    });
                }
                // An effect it asked for may still be in flight.
                for pending in self.effects.values_mut() {
                    if pending.intent.node_id == *id && pending.orphaned_in.is_none() {
                        pending.orphaned_in = Some(version);
                    }
                }
                // So may a call the kernel has stopped waiting for. If
                // it comes back, what it counted is this node's, not
                // that of whatever node has the id by then.
                for timed_out in self.flow.timed_out.values_mut() {
                    if timed_out.node == *id && timed_out.orphaned_in.is_none() {
                        timed_out.orphaned_in = Some(version);
                    }
                }
            }
        }
        self.balances = balances;
        // The new structure is in force before any mail is dropped. A
        // removed node is then a node that is not there: nothing takes
        // a seat at it or gets into its queue. Were the old structure
        // still in force, dropping a removed node's own mail would make
        // room at it, a send that was waiting for that room would go in
        // and be dropped as the node's mail, and its sender would never
        // be told.
        let next = Arc::new(next);
        self.structure = Arc::clone(&next);
        let reason = format!("node removed in version {version}");
        let removed_nodes: BTreeSet<String> = ops
            .iter()
            .filter_map(|op| match op {
                Op::RemoveNode { id, .. } => Some(id.clone()),
                _ => None,
            })
            .collect();
        // Sends that never got in are seen to first, before any of the
        // node's own mail is dropped. The same change may put another
        // node in the removed one's place, under its id. Dropping the
        // old node's mail would then make room at the new one, a send
        // still waiting would take it, and it would be dropped as the
        // node's mail with its sender never told.
        let (waiting, own): (Vec<&MessageId>, Vec<&MessageId>) = change
            .dead_lettered
            .iter()
            .partition(|id| matches!(self.place_of(id), Some((_, Place::WaitingToLeave))));
        for id in waiting {
            // A send that never got in is still its sender's business.
            // The sender is told, as it is when a send is given up, if
            // it is still there and takes such word. The change record
            // lists the send by id only, so the word is worked out
            // here, from the send and the record's stamp.
            let tell = self.sender_would_be_told(id, &next, &removed_nodes);
            let dropped = self.remove_message(id)?;
            let told = tell.then(|| {
                told_of(
                    &dropped.message,
                    UndeliveredWhy::TargetRemoved,
                    change.committed_at_ms,
                )
            });
            self.undeliver(
                dropped,
                UndeliveredWhy::TargetRemoved,
                told.as_ref(),
                &reason,
                applied,
            );
        }
        for id in own {
            self.dead_letter(id, &reason, applied)?;
        }
        // A removed node's seats go with it. A node with more seats, or
        // more room in its queue, takes in what was waiting for them.
        for op in &ops {
            match op {
                Op::RemoveNode { id, .. } => {
                    for run in self.forget_node(id) {
                        self.settle(&run);
                    }
                }
                Op::SetCapacity { id, .. } | Op::SetQueueLimit { id, .. } => {
                    self.refill_and_settle(id, applied);
                }
                // A node moved to another version is other code under
                // the same id. If the old code had the node suspended,
                // that is over, and its failures are counted afresh.
                // Its state, its mail and its seats are as they were.
                Op::ChangeVersion { id, .. } => self.resume_node(id, applied),
                _ => {}
            }
        }
        // Where the host supplied a converter, the record carries the
        // state it gave, and the node's state is that from here on.
        for (node, state) in replaced_state {
            self.state.insert(node, state);
        }
        // A run that was waiting only on a removed node's timer has
        // ended. It is looked at here, once the node's mail has been
        // dropped, so that a run that lost mail too ends as failed.
        for run in timer_runs {
            self.settle(&run);
        }
        // A schedule that this change gave or changed counts its slots
        // afresh from the change. One that is gone, with its node or by
        // itself, is forgotten.
        let fresh = ScheduleState {
            anchor_ms: Some(change.committed_at_ms),
            last_slot: 0,
        };
        for op in &ops {
            match op {
                Op::SetSchedule { id, name, .. } => {
                    self.flow
                        .schedules
                        .insert((id.clone(), name.clone()), fresh);
                }
                Op::AddNode { node } => {
                    for name in node.schedules.keys() {
                        self.flow
                            .schedules
                            .insert((node.id.clone(), name.clone()), fresh);
                    }
                }
                _ => {}
            }
        }
        let structure = Arc::clone(&self.structure);
        self.flow.schedules.retain(|(node, name), _| {
            structure
                .nodes
                .get(node)
                .is_some_and(|spec| spec.schedules.contains_key(name))
        });
        self.drop_watches_that_no_longer_hold();
        self.history.push(VersionEntry {
            version,
            digest: change.digest_after,
            author: change.author.clone(),
            reason: change.reason.clone(),
            reverts: change.reverts,
            inverse: Changeset { ops: inverse },
            touched: Touched::of(&ops),
            asked_in: change
                .cause
                .as_ref()
                .map(|cause| cause.input_message_id.clone()),
        });
        Ok(())
    }

    /// What a node has, or has still to come back to it, of a type that
    /// `contract` does not accept: what would be left with nobody to
    /// handle it if the node moved to a version with that contract.
    /// Each is described, for the refusal that names it.
    ///
    /// The door asks this with the node held, so nothing of the node is
    /// running, though mail may still arrive for it.
    #[must_use]
    pub fn not_accepted_under(&self, node: &str, contract: &Contract) -> Vec<String> {
        let mut found: Vec<String> = Vec::new();
        let mut add = |what: String| {
            if !found.contains(&what) {
                found.push(what);
            }
        };
        let takes = |message_type: &String| contract.accepts.contains(message_type);
        for message in self.mail_for(node) {
            // A message from outside is judged by the types the node
            // takes from outside, any other by the types it takes.
            let accepted = if message.from == INGRESS {
                contract.accepts_external.contains(&message.message_type)
            } else {
                takes(&message.message_type)
            };
            if !accepted {
                let place = match self.place_of(&message.id) {
                    Some((_, Place::Queued)) => "in its queue",
                    Some((_, Place::WaitingToLeave)) => "waiting to get into its queue",
                    _ => "in its hand",
                };
                add(format!("a `{}` {place}", message.message_type));
            }
        }
        // What is still to come back to it.
        for pending in self
            .effects
            .values()
            .filter(|pending| pending.intent.node_id == node && pending.orphaned_in.is_none())
        {
            for answer in [&pending.intent.result_type, &pending.intent.error_type] {
                if !takes(answer) {
                    add(format!(
                        "the `{answer}` that an effect it asked for, `{}`, may answer by",
                        pending.intent.key
                    ));
                }
            }
        }
        for pending in self
            .requests
            .iter()
            .filter(|pending| pending.node_id == node)
        {
            for answer in [
                &pending.request.committed_type,
                &pending.request.refused_type,
            ] {
                if !takes(answer) {
                    add(format!(
                        "the `{answer}` that a change it asked for may be answered by"
                    ));
                }
            }
        }
        let told_of_a_hold = graphreact_persistence::HOLD_EXPIRED.to_owned();
        if self.seats(node).iter().any(|seat| seat.held) && !takes(&told_of_a_hold) {
            add(format!(
                "the `{told_of_a_hold}` it is told by when a hold of its runs out"
            ));
        }
        // Word of a send of its that is given up, where it would be
        // told as it now stands.
        let told_of_a_send = graphreact_persistence::SEND_UNDELIVERED.to_owned();
        let is_told_now = self
            .structure
            .nodes
            .get(node)
            .is_some_and(|spec| spec.contract.accepts.contains(&told_of_a_send));
        let has_a_send_waiting = self
            .waiting_sends()
            .any(|sent| sent.message.from == node && sent.item.is_some());
        if is_told_now && has_a_send_waiting && !takes(&told_of_a_send) {
            add(format!(
                "the `{told_of_a_send}` it is told by if a send of its that is waiting is given up"
            ));
        }
        for ((asker, queue), watch) in self.watches() {
            if asker == node && !takes(&watch.notice_type) {
                add(format!(
                    "the `{}` it asked to be told by when the queue of `{queue}` stays full",
                    watch.notice_type
                ));
            }
        }
        found
    }

    /// Work out every balance after a change from the entries recorded
    /// with it, and check the result against the new structure.
    ///
    /// Each operation that moves budget recorded its entries in order: one
    /// for a node added or removed, two for a change of funder.
    fn balances_after(
        &self,
        change: &StructureChange,
        ops: &[Op],
        next: &Structure,
    ) -> Result<BTreeMap<String, u64>, ModelError> {
        let version = change.version;
        let mismatch = |node: &str| ModelError::BalanceMismatch {
            version,
            node: node.to_owned(),
        };
        let mut balances: BTreeMap<String, i128> = self
            .balances
            .iter()
            .map(|(id, balance)| (id.clone(), i128::from(*balance)))
            .collect();
        let mut entries = change.charges.iter();
        for op in ops {
            let (count, about) = match op {
                Op::AddNode { node } => {
                    balances.insert(node.id.clone(), i128::from(node.budget));
                    (1, node.id.as_str())
                }
                Op::RemoveNode { id, .. } => {
                    balances.remove(id);
                    (1, id.as_str())
                }
                Op::ChangeFunder { id, .. } => (2, id.as_str()),
                Op::SetCapacity { id, .. }
                | Op::SetSchedule { id, .. }
                | Op::RemoveSchedule { id, .. } => (1, id.as_str()),
                Op::AddEdge { .. }
                | Op::RemoveEdge { .. }
                | Op::SetQueueLimit { .. }
                | Op::ChangeVersion { .. } => continue,
            };
            for _ in 0..count {
                let entry = entries.next().ok_or_else(|| mismatch(about))?;
                if entry.node != about {
                    return Err(mismatch(about));
                }
                // The host has no balance: it is unlimited.
                if let Party::Node(account) = &entry.account {
                    if let Some(balance) = balances.get_mut(account) {
                        *balance += i128::from(entry.delta);
                    }
                }
            }
        }
        if let Some(extra) = entries.next() {
            return Err(mismatch(&extra.node));
        }
        // The entries must leave every node with exactly what its starting
        // budget and the nodes it funds say it has.
        let mut checked = BTreeMap::new();
        for id in next.nodes.keys() {
            let recorded = balances.get(id).copied();
            if recorded.is_none() || recorded != next.balance(id) {
                return Err(mismatch(id));
            }
            let balance = u64::try_from(recorded.unwrap_or_default()).map_err(|_| mismatch(id))?;
            checked.insert(id.clone(), balance);
        }
        Ok(checked)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::changeset::plan;
    use crate::structure::fixtures::*;
    use crate::structure::{EdgeSpec, NodeSpec};
    use graphreact_persistence::{
        ActivationCommit, AttemptId, CorrelationId, EffectSource, ReplayPolicy,
    };

    fn message(run: &RunId, from: &str, to: &str) -> DurableMessage {
        DurableMessage {
            id: MessageId::new(),
            run_id: run.clone(),
            attempt_id: AttemptId::new(),
            correlation_id: CorrelationId::new(),
            from: from.into(),
            to: to.into(),
            message_type: "draft".into(),
            payload: serde_json::Value::Null,
            ttl: 8,
            created_at_ms: 0,
            direct: false,
        }
    }

    fn commit(input: &DurableMessage, emitted: Vec<DurableMessage>) -> ActivationCommit {
        ActivationCommit {
            flow: graphreact_persistence::ActivationFlow::default(),
            run_id: input.run_id.clone(),
            attempt_id: input.attempt_id.clone(),
            input_message_id: input.id.clone(),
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
        }
    }

    fn effect(input: &DurableMessage) -> EffectIntent {
        EffectIntent {
            deadline_ms: None,
            max_attempts: 1,
            retry_wait_ms: 0,
            id: EffectId::new(),
            key: "call".into(),
            run_id: input.run_id.clone(),
            attempt_id: input.attempt_id.clone(),
            node_id: input.to.clone(),
            adapter: "tool".into(),
            operation: "build".into(),
            input: serde_json::Value::Null,
            result_type: "built".into(),
            error_type: "build_failed".into(),
            replay_policy: ReplayPolicy::Idempotent,
        }
    }

    #[test]
    fn a_failed_attempt_leaves_its_effect_outstanding_one_attempt_on() {
        let mut model = Model::genesis(pipeline());
        let run = RunId::new();
        let brief = message(&run, "__ingress__", "builder");
        enqueue(&mut model, &brief);
        let mut asked = commit(&brief, Vec::new());
        let intent = EffectIntent {
            max_attempts: 3,
            retry_wait_ms: 400,
            ..effect(&brief)
        };
        asked.effect_intents = vec![intent.clone()];
        model
            .apply(&RuntimeRecordV1::ActivationCommitted(asked))
            .unwrap();
        let dispatched = |attempt| RuntimeRecordV1::EffectDispatched {
            effect_id: intent.id.clone(),
            dispatched_at_ms: 10,
            source: EffectSource::Called,
            attempt,
        };
        let failed = |attempt| RuntimeRecordV1::EffectAttemptFailed {
            effect_id: intent.id.clone(),
            attempt,
            code: "adapter_error".into(),
            message: "no".into(),
            counters: BTreeMap::from([("tokens".to_owned(), 7)]),
            source: EffectSource::Called,
            failed_at_ms: 100,
            retry_at_ms: 500,
        };
        // The first dispatch is of the first attempt, and no other.
        assert!(matches!(
            model.apply(&dispatched(2)),
            Err(ModelError::WrongAttempt {
                expected: 1,
                found: 2,
                ..
            })
        ));
        model.apply(&dispatched(1)).unwrap();
        model.apply(&failed(1)).unwrap();
        // The effect is still asked for and not settled. It is at its
        // second attempt, which is not out yet, and waits to fall due.
        let pending = &model.pending_effects()[&intent.id];
        assert_eq!((pending.attempt, pending.dispatched), (2, false));
        assert_eq!(pending.retry_at_ms, Some(500));
        assert_eq!(pending.source, None);
        // So its run is open, and its item keeps its seat.
        assert_eq!(model.run_status(&run), Some(RunStatus::Waiting));
        assert_eq!(model.seats("builder").len(), 1);
        assert_eq!(model.seats("builder")[0].outstanding, 1);
        // What the attempt counted is on the meter, and the attempt is
        // counted as one that failed.
        let meter = model.meter("builder").unwrap();
        assert_eq!((meter.effect_dispatches, meter.failed_attempts), (1, 1));
        assert_eq!(meter.counters["tokens"], 7);
        assert_eq!(model.run_meter(&run).unwrap().failed_attempts, 1);

        // A record for the attempt that has already failed fits nothing.
        assert!(matches!(
            model.apply(&failed(1)),
            Err(ModelError::WrongAttempt {
                expected: 2,
                found: 1,
                ..
            })
        ));
        let mut model = Model::genesis(pipeline());
        enqueue(&mut model, &brief);
        let mut asked = commit(&brief, Vec::new());
        asked.effect_intents = vec![intent.clone()];
        model
            .apply(&RuntimeRecordV1::ActivationCommitted(asked))
            .unwrap();
        model.apply(&dispatched(1)).unwrap();
        model.apply(&failed(1)).unwrap();
        // The second dispatch ends the wait, and is a step like the first.
        model.apply(&dispatched(2)).unwrap();
        let pending = &model.pending_effects()[&intent.id];
        assert_eq!((pending.attempt, pending.dispatched), (2, true));
        assert_eq!(pending.retry_at_ms, None);
        assert_eq!(model.run_steps(&run).unwrap().steps, 3);
        assert_eq!(model.meter("builder").unwrap().effect_dispatches, 2);
    }

    #[test]
    fn work_takes_a_seat_or_queues_and_a_commit_for_queued_work_is_refused() {
        // The builder has one seat.
        let mut model = Model::genesis(pipeline());
        let run = RunId::new();
        let first = message(&run, "__ingress__", "builder");
        let second = message(&run, "__ingress__", "builder");
        for brief in [&first, &second] {
            model
                .apply(&RuntimeRecordV1::MessageEnqueued(brief.clone()))
                .unwrap();
        }
        assert_eq!(model.place_of(&first.id), Some(("builder", Place::Ready)));
        assert_eq!(model.place_of(&second.id), Some(("builder", Place::Queued)));
        assert_eq!(model.seats("builder").len(), 1);
        assert_eq!(model.mailbox("builder").unwrap().len(), 1);
        assert_eq!(model.mail_for("builder").count(), 2);

        // A record that handles the queued one does not fit this log.
        let mut wrong = Model::genesis(pipeline());
        for brief in [&first, &second] {
            wrong
                .apply(&RuntimeRecordV1::MessageEnqueued(brief.clone()))
                .unwrap();
        }
        assert!(matches!(
            wrong.apply(&RuntimeRecordV1::ActivationCommitted(commit(&second, Vec::new()))),
            Err(ModelError::NotInHand(id)) if id == second.id
        ));

        // Handling the first frees the seat, and the second takes it by
        // the same record.
        let applied = model
            .apply(&RuntimeRecordV1::ActivationCommitted(commit(
                &first,
                Vec::new(),
            )))
            .unwrap();
        assert_eq!(applied.delivered_to, vec!["builder".to_owned()]);
        assert_eq!(model.place_of(&first.id), None);
        assert_eq!(model.place_of(&second.id), Some(("builder", Place::Ready)));
        assert_eq!(model.seats("builder")[0].item, second.id);
    }

    /// Nodes with the seats and queue limit given, and no edges: the
    /// model does not check a message against the edges.
    fn sized(nodes: &[(&str, u32, u32)]) -> Structure {
        nodes
            .iter()
            .fold(Structure::new(), |structure, (id, seats, queue)| {
                structure.with_node(plain(id).with_capacity(*seats).with_queue_limit(*queue))
            })
    }

    fn enqueue(model: &mut Model, message: &DurableMessage) {
        model
            .apply(&RuntimeRecordV1::MessageEnqueued(message.clone()))
            .unwrap();
    }

    fn handle(model: &mut Model, input: &DurableMessage, emitted: Vec<DurableMessage>) -> Applied {
        model
            .apply(&RuntimeRecordV1::ActivationCommitted(commit(
                input, emitted,
            )))
            .unwrap()
    }

    #[test]
    fn sends_waiting_for_one_node_go_in_oldest_first_across_all_senders() {
        // The reviewer takes one item and has no room to wait. Two
        // senders, each able to work on two items at once.
        let mut model = Model::genesis(sized(&[("a", 2, 9), ("b", 2, 9), ("r", 1, 0)]));
        let run = RunId::new();
        let busy = message(&run, "__ingress__", "r");
        enqueue(&mut model, &busy);
        let (a1, a2) = (
            message(&run, "__ingress__", "a"),
            message(&run, "__ingress__", "a"),
        );
        let b1 = message(&run, "__ingress__", "b");
        for work in [&a1, &a2, &b1] {
            enqueue(&mut model, work);
        }
        // a sends first, then b, then a again.
        let (x1, y1, x2) = (
            message(&run, "a", "r"),
            message(&run, "b", "r"),
            message(&run, "a", "r"),
        );
        handle(&mut model, &a1, vec![x1.clone()]);
        handle(&mut model, &b1, vec![y1.clone()]);
        handle(&mut model, &a2, vec![x2.clone()]);
        let waiting: Vec<MessageId> = model
            .waiting_sends()
            .map(|sent| sent.message.id.clone())
            .collect();
        assert_eq!(waiting, [x1.id.clone(), y1.id.clone(), x2.id.clone()]);
        // Each sender keeps the seats of the items whose sends wait.
        assert_eq!(model.seats("a").len(), 2);
        assert_eq!(model.seats("b").len(), 1);
        assert!(model.is_full("r"));

        // The reviewer finishes. The oldest waiting send takes the seat,
        // and only its item gives up a seat at its sender.
        let applied = handle(&mut model, &busy, Vec::new());
        assert_eq!(applied.delivered_to, vec!["r".to_owned()]);
        assert_eq!(model.place_of(&x1.id), Some(("r", Place::Ready)));
        assert_eq!(model.place_of(&y1.id), Some(("r", Place::WaitingToLeave)));
        assert_eq!(model.seats("a").len(), 1);
        assert_eq!(model.seats("a")[0].item, a2.id);
        assert_eq!(model.seats("b").len(), 1);

        // Then b's, though a's second send has waited too.
        handle(&mut model, &x1, Vec::new());
        assert_eq!(model.place_of(&y1.id), Some(("r", Place::Ready)));
        assert_eq!(model.place_of(&x2.id), Some(("r", Place::WaitingToLeave)));
        assert_eq!(model.seats("b").len(), 0);
        handle(&mut model, &y1, Vec::new());
        handle(&mut model, &x2, Vec::new());
        assert!(!model.has_waiting_sends());
        assert_eq!(model.run_status(&run), Some(RunStatus::Succeeded));
    }

    #[test]
    fn one_seat_freed_at_the_end_of_a_line_lets_the_whole_line_move_by_the_same_record() {
        // a -> b -> c, each with one seat and no room to wait.
        let mut model = Model::genesis(sized(&[("a", 1, 0), ("b", 1, 0), ("c", 1, 0)]));
        let run = RunId::new();
        let at_c = message(&run, "__ingress__", "c");
        let at_b = message(&run, "__ingress__", "b");
        let at_a = message(&run, "__ingress__", "a");
        for work in [&at_c, &at_b, &at_a] {
            enqueue(&mut model, work);
        }
        // b's item sends to c, which is busy, so b stays full. a's item
        // sends to b, so a stays full too.
        let (to_c, to_b) = (message(&run, "b", "c"), message(&run, "a", "b"));
        handle(&mut model, &at_b, vec![to_c.clone()]);
        handle(&mut model, &at_a, vec![to_b.clone()]);
        assert!(model.is_full("a") && model.is_full("b") && model.is_full("c"));
        assert_eq!(model.waiting_sends().count(), 2);

        // c finishes. b's send takes c's seat, which frees b's seat,
        // which a's send takes, which frees a's seat.
        let applied = handle(&mut model, &at_c, Vec::new());
        assert_eq!(model.place_of(&to_c.id), Some(("c", Place::Ready)));
        assert_eq!(model.place_of(&to_b.id), Some(("b", Place::Ready)));
        assert!(model.seats("a").is_empty());
        assert!(!model.has_waiting_sends());
        assert!(applied.delivered_to.contains(&"c".to_owned()));
        assert!(applied.delivered_to.contains(&"b".to_owned()));
        // Every passage carries the stamp of the record that caused it.
        let passage = model.passage(&to_b.id).unwrap();
        assert!(passage.sent_at_ms.is_some());
        assert_eq!(passage.arrived_at_ms, passage.seated_at_ms);
    }

    #[test]
    fn only_a_send_that_is_waiting_to_leave_can_be_given_up() {
        let mut model = Model::genesis(sized(&[("a", 1, 9), ("r", 1, 9)]));
        let run = RunId::new();
        let busy = message(&run, "__ingress__", "r");
        enqueue(&mut model, &busy);
        let work = message(&run, "__ingress__", "a");
        enqueue(&mut model, &work);
        // The reviewer has room in its queue, so this send goes in.
        let sent = message(&run, "a", "r");
        handle(&mut model, &work, vec![sent.clone()]);
        assert_eq!(model.place_of(&sent.id), Some(("r", Place::Queued)));
        let given_up = RuntimeRecordV1::SendGivenUp {
            message_id: sent.id.clone(),
            run_id: run.clone(),
            from: "a".into(),
            to: "r".into(),
            waited_ms: 1,
            told: None,
            resulting_status: RunStatus::Failed,
            given_up_at_ms: 1,
        };
        assert!(matches!(
            model.apply(&given_up),
            Err(ModelError::NotWaiting(id)) if id == sent.id
        ));
    }

    /// A sender with one seat that takes word of undelivered sends, and
    /// a reviewer that takes one item and has no room for another to
    /// wait.
    fn sender_and_full_reviewer() -> (NodeSpec, Structure) {
        let mut sender = plain("a").with_capacity(1).with_queue_limit(9);
        sender
            .contract
            .accepts
            .insert(graphreact_persistence::SEND_UNDELIVERED.to_owned());
        let structure = Structure::new()
            .with_node(sender.clone())
            .with_node(plain("r").with_capacity(1).with_queue_limit(0));
        (sender, structure)
    }

    /// The record of a change that removes `node`, listing what was for
    /// it by id, as the door does.
    fn removal(model: &Model, node: &str, stamp: u64) -> RuntimeRecordV1 {
        let mut change = change_record(model, &Changeset::new().remove_node(node));
        change.dead_lettered = model
            .mail_for(node)
            .map(|message| message.id.clone())
            .collect();
        change.committed_at_ms = stamp;
        RuntimeRecordV1::structure_changed(change)
    }

    #[test]
    fn a_sender_keeps_its_seat_until_it_has_handled_word_that_its_send_was_dropped() {
        let (_, structure) = sender_and_full_reviewer();
        let mut model = Model::genesis(structure);
        let (run, other, later) = (RunId::new(), RunId::new(), RunId::new());
        let busy = message(&other, "__ingress__", "r");
        enqueue(&mut model, &busy);
        let work = message(&run, "__ingress__", "a");
        let next = message(&later, "__ingress__", "a");
        enqueue(&mut model, &work);
        enqueue(&mut model, &next);
        let sent = message(&run, "a", "r");
        handle(&mut model, &work, vec![sent.clone()]);
        assert_eq!(model.place_of(&sent.id), Some(("r", Place::WaitingToLeave)));
        assert_eq!(model.place_of(&next.id), Some(("a", Place::Queued)));

        // The reviewer is removed. Its record lists both messages alike.
        let record = removal(&model, "r", 77);
        let applied = model.apply(&record).unwrap();

        // The sender is told, by a message worked out from the send and
        // the record's stamp.
        let told = model.mailbox("a").unwrap().front().unwrap().clone();
        assert_eq!(
            told.id,
            MessageId::derived("undelivered", &[sent.id.as_str()])
        );
        assert_eq!(told.from, crate::kernel::FLOW);
        assert_eq!(told.message_type, graphreact_persistence::SEND_UNDELIVERED);
        assert_eq!(told.payload["why"], "target_removed");
        assert_eq!(told.payload["message_id"], sent.id.as_str());
        assert_eq!(told.created_at_ms, 77);
        assert_eq!(told.run_id, run);
        assert_eq!(applied.delivered_to, vec!["a".to_owned()]);
        // The word is an answer on the item that sent it, so that item
        // keeps its seat, and the next brief still waits for one.
        assert_eq!(model.seats("a").len(), 1);
        assert_eq!(model.seats("a")[0].item, work.id);
        assert_eq!(model.seats("a")[0].outstanding, 1);
        assert_eq!(model.place_of(&next.id), Some(("a", Place::Queued)));
        // What the reviewer had in hand is a dead letter. The send is not.
        assert_eq!(model.dead_letters().len(), 1);
        assert_eq!(model.dead_letters()[0].message_id, busy.id);
        assert_eq!(model.run_status(&other), Some(RunStatus::Failed));
        assert_eq!(model.undelivered().len(), 1);
        assert_eq!(model.undelivered()[0].why, UndeliveredWhy::TargetRemoved);
        assert!(model.undelivered()[0].told);

        // Once the word is handled the seat is freed, the next brief
        // takes it, and the run ends none the worse.
        handle(&mut model, &told, Vec::new());
        assert_eq!(model.seats("a").len(), 1);
        assert_eq!(model.seats("a")[0].item, next.id);
        assert_eq!(model.place_of(&next.id), Some(("a", Place::Ready)));
        assert_eq!(model.run_status(&run), Some(RunStatus::Succeeded));
    }

    #[test]
    fn word_of_a_dropped_send_reaches_its_sender_though_the_change_puts_a_node_in_the_targets_place(
    ) {
        let (_, structure) = sender_and_full_reviewer();
        let mut model = Model::genesis(structure);
        let (run, other) = (RunId::new(), RunId::new());
        let busy = message(&other, "__ingress__", "r");
        enqueue(&mut model, &busy);
        let work = message(&run, "__ingress__", "a");
        enqueue(&mut model, &work);
        let sent = message(&run, "a", "r");
        handle(&mut model, &work, vec![sent.clone()]);
        assert_eq!(model.place_of(&sent.id), Some(("r", Place::WaitingToLeave)));

        // One change takes the reviewer out and puts a node of the same
        // id in its place. The record lists what was for the old one:
        // the message in its hand, and then the send that waited.
        let replace = Changeset::new()
            .remove_node("r")
            .add_node(plain("r").with_capacity(1).with_queue_limit(3));
        let mut change = change_record(&model, &replace);
        change.dead_lettered = model
            .mail_for("r")
            .map(|message| message.id.clone())
            .collect();
        assert_eq!(change.dead_lettered, [busy.id.clone(), sent.id.clone()]);
        change.committed_at_ms = 77;
        model
            .apply(&RuntimeRecordV1::structure_changed(change))
            .unwrap();

        // Dropping the old node's message leaves a free seat at the
        // node that has its id now. The send does not take it: it was
        // for the node that is gone, and its sender is told.
        let told = model.mailbox("a").unwrap().front().unwrap().clone();
        assert_eq!(told.message_type, graphreact_persistence::SEND_UNDELIVERED);
        assert_eq!(told.payload["why"], "target_removed");
        assert_eq!(told.payload["message_id"], sent.id.as_str());
        assert_eq!(model.place_of(&sent.id), None);
        assert_eq!(model.dead_letters().len(), 1);
        assert_eq!(model.dead_letters()[0].message_id, busy.id);
        assert_eq!(model.undelivered().len(), 1);
        assert!(model.undelivered()[0].told);
        // The new node starts with nothing in hand and nothing queued.
        assert!(model.seats("r").is_empty());
        assert_eq!(model.mail_for("r").count(), 0);
        assert_eq!(model.run_status(&run), Some(RunStatus::Running));
    }

    #[test]
    fn word_of_a_dropped_send_is_for_the_node_that_sent_it_and_no_other() {
        let (sender, structure) = sender_and_full_reviewer();
        let mut model = Model::genesis(structure);
        let (run, other) = (RunId::new(), RunId::new());
        let busy = message(&other, "__ingress__", "r");
        enqueue(&mut model, &busy);
        let work = message(&run, "__ingress__", "a");
        enqueue(&mut model, &work);
        let sent = message(&run, "a", "r");
        handle(&mut model, &work, vec![sent.clone()]);

        // The sender is removed. Its send goes on waiting, with no seat
        // behind it any more.
        let record = removal(&model, "a", 5);
        model.apply(&record).unwrap();
        let waiting: Vec<_> = model.waiting_sends().collect();
        assert_eq!(waiting.len(), 1);
        assert_eq!(waiting[0].message.id, sent.id);
        assert_eq!(waiting[0].item, None);
        assert_eq!(model.run_status(&run), Some(RunStatus::Running));

        // Another node is added under the sender's id, and it takes
        // word of undelivered sends too.
        let added = change_record(&model, &Changeset::new().add_node(sender));
        model
            .apply(&RuntimeRecordV1::structure_changed(added))
            .unwrap();

        // Then the reviewer is removed. The new node sent nothing, and
        // is told nothing: the send is lost, and its run has failed.
        let record = removal(&model, "r", 9);
        model.apply(&record).unwrap();
        assert!(model.mailbox("a").is_none_or(VecDeque::is_empty));
        assert!(model.seats("a").is_empty());
        assert_eq!(model.undelivered().len(), 1);
        assert_eq!(model.undelivered()[0].why, UndeliveredWhy::TargetRemoved);
        assert!(!model.undelivered()[0].told);
        let lost: Vec<_> = model
            .dead_letters()
            .iter()
            .filter(|letter| letter.message_id == sent.id)
            .collect();
        assert_eq!(lost.len(), 1);
        assert_eq!(model.run_status(&run), Some(RunStatus::Failed));
    }

    #[test]
    fn only_an_item_that_is_held_can_have_its_hold_run_out() {
        let mut model = Model::genesis(sized(&[("a", 2, 9)]));
        let run = RunId::new();
        let work = message(&run, "__ingress__", "a");
        enqueue(&mut model, &work);
        let mut word = message(&run, "__flow__", "a");
        word.message_type = graphreact_persistence::HOLD_EXPIRED.into();
        let expired = RuntimeRecordV1::HoldExpired {
            message_id: work.id.clone(),
            run_id: run.clone(),
            node_id: "a".into(),
            held_ms: 1,
            told: word.clone(),
            expired_at_ms: 9,
        };
        // In hand, but not held.
        assert!(matches!(
            model.apply(&expired),
            Err(ModelError::NotHeld(id)) if id == work.id
        ));

        // Held by its commit, for 50 ms from that commit's stamp.
        let mut model = Model::genesis(sized(&[("a", 2, 9)]));
        enqueue(&mut model, &work);
        let mut holding = commit(&work, Vec::new());
        holding.flow.committed_at_ms = 100;
        holding.flow.held = true;
        holding.flow.hold_ms = Some(50);
        model
            .apply(&RuntimeRecordV1::ActivationCommitted(holding))
            .unwrap();
        let seat = model.seats("a")[0].clone();
        assert!(seat.held);
        let terms = seat.hold.unwrap();
        assert_eq!((terms.since_ms, terms.for_ms), (100, 50));
        assert_eq!(terms.due_at_ms(model.downtime_ms()), 150);
        assert!(model.any_hold_timed());
        assert_eq!(model.run_status(&run), Some(RunStatus::Waiting));

        // Time with no process running does not count toward it.
        model
            .apply(&RuntimeRecordV1::Resumed {
                stopped_at_ms: 110,
                resumed_at_ms: 1_110,
            })
            .unwrap();
        assert_eq!(terms.due_at_ms(model.downtime_ms()), 1_150);
        assert_eq!(terms.held_ms(1_130, model.downtime_ms()), 30);

        // It runs out. The item is held no longer and keeps its seat for
        // the word, and once the word is handled the run has ended.
        model.apply(&expired).unwrap();
        let seat = model.seats("a")[0].clone();
        assert!(!seat.held);
        assert_eq!((seat.outstanding, seat.expiries), (1, 1));
        assert!(!model.any_hold_timed());
        assert_eq!(model.mailbox("a").unwrap().front(), Some(&word));
        handle(&mut model, &word, Vec::new());
        assert!(model.seats("a").is_empty());
        assert_eq!(model.run_status(&run), Some(RunStatus::Succeeded));
    }

    #[test]
    fn a_run_ends_when_its_last_message_is_consumed() {
        let mut model = Model::genesis(pipeline());
        let run = RunId::new();
        let brief = message(&run, "__ingress__", "builder");
        model
            .apply(&RuntimeRecordV1::MessageEnqueued(brief.clone()))
            .unwrap();
        assert_eq!(model.run_status(&run), Some(RunStatus::Running));

        // The commit both consumes the brief and delivers the draft.
        let draft = message(&run, "builder", "shipper");
        assert_eq!(model.status_after(&run, 0, 0, None), RunStatus::Running);
        let applied = model
            .apply(&RuntimeRecordV1::ActivationCommitted(commit(
                &brief,
                vec![draft.clone()],
            )))
            .unwrap();
        assert_eq!(applied.delivered_to, vec!["shipper".to_owned()]);
        assert_eq!(model.mailbox("shipper").unwrap().len(), 1);
        assert!(model.mailbox("builder").unwrap().is_empty());
        assert_eq!(model.run_status(&run), Some(RunStatus::Running));

        assert_eq!(model.status_after(&run, -1, 0, None), RunStatus::Succeeded);
        model
            .apply(&RuntimeRecordV1::ActivationCommitted(commit(
                &draft,
                Vec::new(),
            )))
            .unwrap();
        assert_eq!(model.run_status(&run), Some(RunStatus::Succeeded));
    }

    #[test]
    fn a_run_waits_on_an_unfinished_effect_and_ends_after_its_result_is_handled() {
        let mut model = Model::genesis(pipeline());
        let run = RunId::new();
        let brief = message(&run, "__ingress__", "builder");
        model
            .apply(&RuntimeRecordV1::MessageEnqueued(brief.clone()))
            .unwrap();
        let intent = effect(&brief);
        let mut record = commit(&brief, Vec::new());
        record.effect_intents.push(intent.clone());
        let applied = model
            .apply(&RuntimeRecordV1::ActivationCommitted(record))
            .unwrap();
        assert_eq!(applied.new_effects, vec![intent.clone()]);
        assert_eq!(model.run_status(&run), Some(RunStatus::Waiting));

        model
            .apply(&RuntimeRecordV1::EffectDispatched {
                effect_id: intent.id.clone(),
                dispatched_at_ms: 0,
                source: EffectSource::Called,
                attempt: 1,
            })
            .unwrap();
        assert!(model.pending_effects()[&intent.id].dispatched);

        let result = message(&run, "__effect__", "builder");
        model
            .apply(&RuntimeRecordV1::EffectCompleted {
                effect_id: intent.id.clone(),
                outcome: EffectOutcome::Succeeded(serde_json::Value::Null),
                result_message: Some(result.clone()),
                completed_at_ms: 0,
                counters: std::collections::BTreeMap::new(),
                source: EffectSource::Called,
            })
            .unwrap();
        assert!(model.pending_effects().is_empty());
        assert_eq!(model.run_status(&run), Some(RunStatus::Running));
        model
            .apply(&RuntimeRecordV1::ActivationCommitted(commit(
                &result,
                Vec::new(),
            )))
            .unwrap();
        assert_eq!(model.run_status(&run), Some(RunStatus::Succeeded));
    }

    #[test]
    fn a_dead_letter_fails_the_run_and_is_kept_by_id() {
        let mut model = Model::genesis(pipeline());
        let run = RunId::new();
        let brief = message(&run, "__ingress__", "builder");
        model
            .apply(&RuntimeRecordV1::MessageEnqueued(brief.clone()))
            .unwrap();
        assert_eq!(
            model.status_after(&run, -1, 0, Some(RunStatus::Failed)),
            RunStatus::Failed
        );
        model
            .apply(&RuntimeRecordV1::MessageDeadLettered {
                message_id: brief.id.clone(),
                run_id: run.clone(),
                node_id: "builder".into(),
                reason: "handler failed".into(),
                resulting_status: RunStatus::Failed,
                dead_lettered_at_ms: 0,
                cause: DeadLetterCause::HandlerFailed,
                suspends_node: false,
            })
            .unwrap();
        assert_eq!(model.run_status(&run), Some(RunStatus::Failed));
        assert_eq!(model.dead_letters()[0].message_id, brief.id);
        assert!(model.mailbox("builder").unwrap().is_empty());
    }

    fn change_record(model: &Model, changeset: &Changeset) -> StructureChange {
        let planned = plan(model.structure(), model.version(), changeset);
        assert_eq!(planned.errors, Vec::new());
        StructureChange {
            version: model.version() + 1,
            digest_before: planned.base_digest,
            digest_after: planned.target_digest,
            changeset: serde_json::to_value(&planned.ops).unwrap(),
            inverse: serde_json::to_value(&planned.inverse.ops).unwrap(),
            author: "test".into(),
            reason: "test".into(),
            reverts: None,
            dead_lettered: Vec::new(),
            committed_at_ms: 0,
            requested_by: Party::Host,
            cause: None,
            charges: planned.charges.clone(),
            edge_grounds: Vec::new(),
            outcome_message: None,
            replaced_state: Vec::new(),
        }
    }

    fn insert_reviewer() -> Changeset {
        Changeset::new()
            .add_node(reviewer())
            .remove_edge(EdgeSpec::new("builder", "shipper", "handoff"))
            .add_edge(drafts("builder", "reviewer", "review"))
            .add_edge(drafts("reviewer", "shipper", "handoff"))
    }

    #[test]
    fn structure_changes_count_versions_up_and_a_revert_returns_to_the_first_digest() {
        let mut model = Model::genesis(pipeline());
        let first = model.digest();
        assert_eq!(model.version(), 1);

        let forward = change_record(&model, &insert_reviewer());
        model
            .apply(&RuntimeRecordV1::structure_changed(forward))
            .unwrap();
        assert_eq!(model.version(), 2);
        assert_ne!(model.digest(), first);

        let inverse = model.history()[1].inverse.clone();
        let mut back = change_record(&model, &inverse);
        back.reverts = Some(2);
        model
            .apply(&RuntimeRecordV1::structure_changed(back))
            .unwrap();
        assert_eq!(model.version(), 3);
        assert_eq!(model.digest(), first);
        assert_eq!(model.history()[2].reverts, Some(2));
    }

    #[test]
    fn removing_a_node_dead_letters_the_listed_mail_and_drops_its_state() {
        let mut model = Model::genesis(pipeline());
        let forward = change_record(&model, &insert_reviewer());
        model
            .apply(&RuntimeRecordV1::structure_changed(forward))
            .unwrap();

        let run = RunId::new();
        let waiting = message(&run, "builder", "reviewer");
        model
            .apply(&RuntimeRecordV1::MessageEnqueued(waiting.clone()))
            .unwrap();
        model
            .state
            .entry("reviewer".into())
            .or_default()
            .insert("seen".into(), serde_json::json!(1));

        let inverse = model.history()[1].inverse.clone();
        let mut back = change_record(&model, &inverse);
        back.dead_lettered = vec![waiting.id.clone()];
        model
            .apply(&RuntimeRecordV1::structure_changed(back))
            .unwrap();

        assert_eq!(model.dead_letters().len(), 1);
        assert_eq!(model.dead_letters()[0].message_id, waiting.id);
        assert_eq!(model.run_status(&run), Some(RunStatus::Failed));
        assert!(model.node_state("reviewer").is_empty());
        assert_eq!(model.nodes_with_mail().count(), 0);
    }

    #[test]
    fn a_change_record_that_does_not_fit_is_refused() {
        let mut model = Model::genesis(pipeline());
        let good = change_record(&model, &insert_reviewer());

        let mut gap = good.clone();
        gap.version = 5;
        assert!(matches!(
            model.apply(&RuntimeRecordV1::structure_changed(gap)),
            Err(ModelError::VersionGap {
                expected: 2,
                found: 5
            })
        ));

        let mut wrong_digest = good.clone();
        wrong_digest.digest_after = DeploymentDigest::of(b"something else");
        assert!(matches!(
            model.apply(&RuntimeRecordV1::structure_changed(wrong_digest)),
            Err(ModelError::DigestMismatch { version: 2 })
        ));

        let mut wrong_base = good;
        wrong_base.digest_before = DeploymentDigest::of(b"not the base");
        assert!(matches!(
            model.apply(&RuntimeRecordV1::structure_changed(wrong_base)),
            Err(ModelError::WrongBase { version: 2 })
        ));
        assert_eq!(model.version(), 1, "a refused record changes nothing");
    }

    #[test]
    fn balances_follow_the_entries_in_the_log_and_always_match_the_structure() {
        let base = funded_tree(10);
        let mut model = Model::genesis(base.clone());
        assert_eq!(model.balance("top"), Some(3));
        assert_eq!(model.balance("mid"), Some(2));

        let matches_structure = |model: &Model| {
            for id in model.structure().nodes.keys() {
                assert_eq!(
                    model.balance(id).map(i128::from),
                    model.structure().balance(id),
                    "balance of {id}"
                );
            }
            assert_eq!(model.balances().len(), model.structure().nodes.len());
        };

        // A hand-over removal, then its revert.
        let hand_over = change_record(&model, &Changeset::new().remove_node_handing_over("mid"));
        model
            .apply(&RuntimeRecordV1::structure_changed(hand_over))
            .unwrap();
        assert_eq!(model.balance("top"), Some(6));
        assert_eq!(model.balance("mid"), None, "a removed node has no balance");
        matches_structure(&model);

        let inverse = model.history()[1].inverse.clone();
        let back = change_record(&model, &inverse);
        model
            .apply(&RuntimeRecordV1::structure_changed(back))
            .unwrap();
        assert_eq!(*model.structure().as_ref(), base);
        for id in ["top", "mid", "side", "leaf", "outsider"] {
            assert_eq!(
                model.balance(id).map(i128::from),
                base.balance(id),
                "balance of {id} is exactly as it started"
            );
        }

        // A cascade, a new node, and a move.
        for changeset in [
            Changeset::new().remove_node("mid"),
            Changeset::new().add_node(plain("extra").funded_by("top").with_budget(2)),
            Changeset::new().change_funder("extra", None),
        ] {
            let record = change_record(&model, &changeset);
            model
                .apply(&RuntimeRecordV1::structure_changed(record))
                .unwrap();
            matches_structure(&model);
        }
    }

    #[test]
    fn a_change_record_whose_entries_do_not_add_up_is_refused() {
        let model = Model::genesis(funded_tree(10));
        let good = change_record(
            &model,
            &Changeset::new().add_node(plain("extra").funded_by("top").with_budget(2)),
        );

        let mut undercharged = good.clone();
        undercharged.charges[0].delta = -1;
        let mut missing = good.clone();
        missing.charges.clear();
        let mut padded = good.clone();
        padded.charges.push(padded.charges[0].clone());
        let mut misdirected = good;
        misdirected.charges[0].account = Party::Node("side".into());
        for tampered in [undercharged, missing, padded, misdirected] {
            let mut model = Model::genesis(funded_tree(10));
            assert!(matches!(
                model.apply(&RuntimeRecordV1::structure_changed(tampered)),
                Err(ModelError::BalanceMismatch { version: 2, .. })
            ));
            assert_eq!(model.version(), 1);
        }
    }

    fn request(changeset: &Changeset) -> ChangeRequest {
        ChangeRequest {
            id: ChangeRequestId::new(),
            changeset: serde_json::to_value(&changeset.ops).unwrap(),
            reason: "test".into(),
            committed_type: "change_committed".into(),
            refused_type: "change_refused".into(),
        }
    }

    #[test]
    fn a_request_is_asked_under_the_version_where_its_commit_sits_in_the_log() {
        // Two seats: the builder takes the second brief while the request
        // it made on the first is still unsettled.
        let mut model = Model::genesis(two_seat_pipeline());
        let run = RunId::new();
        let early = message(&run, "__ingress__", "builder");
        let late = message(&run, "__ingress__", "builder");
        for brief in [&early, &late] {
            model
                .apply(&RuntimeRecordV1::MessageEnqueued(brief.clone()))
                .unwrap();
        }
        let ask = Changeset::new().add_node(plain("spare"));

        // One activation commits its request, then the structure changes,
        // then another activation commits the same request.
        let mut first = commit(&early, Vec::new());
        first.change_requests.push(request(&ask));
        model
            .apply(&RuntimeRecordV1::ActivationCommitted(first))
            .unwrap();
        let change = change_record(&model, &insert_reviewer());
        model
            .apply(&RuntimeRecordV1::structure_changed(change))
            .unwrap();
        let mut second = commit(&late, Vec::new());
        second.change_requests.push(request(&ask));
        model
            .apply(&RuntimeRecordV1::ActivationCommitted(second))
            .unwrap();

        let asked: Vec<u64> = model
            .pending_requests()
            .iter()
            .map(|pending| pending.asked_under)
            .collect();
        assert_eq!(asked, vec![1, 2], "taken from the order of the records");
        assert_eq!(model.pending_requests()[0].node_id, "builder");
    }

    #[test]
    fn any_later_change_that_touches_the_same_things_counts_whoever_made_it() {
        let mut model = Model::genesis(pipeline());
        // The host inserts a reviewer: version 2 touches the builder, the
        // reviewer and the shipper.
        let by_host = change_record(&model, &insert_reviewer());
        assert_eq!(by_host.requested_by, Party::Host);
        model
            .apply(&RuntimeRecordV1::structure_changed(by_host))
            .unwrap();
        // Then an unrelated node: version 3.
        let unrelated = change_record(&model, &Changeset::new().add_node(plain("spare")));
        model
            .apply(&RuntimeRecordV1::structure_changed(unrelated))
            .unwrap();

        let beside = Touched::of(
            &Changeset::new()
                .add_node(node("second", "Reviewer", reviewer().contract))
                .add_edge(drafts("builder", "second", "review"))
                .add_edge(drafts("second", "shipper", "handoff"))
                .ops,
        );
        // Asked under version 1, it is stale because of version 2.
        assert_eq!(
            model.changed_since(1, &beside, None),
            Some((2, "node `builder`".to_owned()))
        );
        // Asked under version 2 or later, nothing it touches has changed.
        assert_eq!(model.changed_since(2, &beside, None), None);
        assert_eq!(model.changed_since(3, &beside, None), None);
        // The host's changes belong to no activation.
        assert!(model.history().iter().all(|entry| entry.asked_in.is_none()));
        // What a change touched is kept with its version, from the log.
        assert!(model.history()[0].touched.nodes.is_empty());
        assert_eq!(model.history()[1].touched.nodes.len(), 3);
        assert_eq!(
            model.history()[2].touched.nodes,
            std::collections::BTreeSet::from(["spare".to_owned()])
        );
    }

    #[test]
    fn an_earlier_request_from_the_same_activation_does_not_make_a_later_one_stale() {
        let mut model = Model::genesis(funded_tree(10));
        let run = RunId::new();
        let asking = message(&run, "__ingress__", "top");
        let other = message(&run, "__ingress__", "side");
        for input in [&asking, &other] {
            model
                .apply(&RuntimeRecordV1::MessageEnqueued(input.clone()))
                .unwrap();
        }
        // Version 2 is made by a request from the activation on `asking`.
        let add_extra = Changeset::new().add_node(plain("extra").funded_by("top"));
        let mut first = change_record(&model, &add_extra);
        first.cause = Some(graphreact_persistence::ChangeCause {
            request_id: ChangeRequestId::new(),
            run_id: run.clone(),
            input_message_id: asking.id.clone(),
        });
        let mut commit_asking = commit(&asking, Vec::new());
        commit_asking.change_requests.push(ChangeRequest {
            id: first.cause.as_ref().unwrap().request_id.clone(),
            ..request(&add_extra)
        });
        model
            .apply(&RuntimeRecordV1::ActivationCommitted(commit_asking))
            .unwrap();
        model
            .apply(&RuntimeRecordV1::structure_changed(first))
            .unwrap();
        assert_eq!(model.history()[1].asked_in, Some(asking.id.clone()));

        // A second request touches the node the first one added.
        let touches_extra = Touched::of(&Changeset::new().change_funder("extra", None).ops);
        // From the same activation, it is not stale.
        assert_eq!(
            model.changed_since(1, &touches_extra, Some(&asking.id)),
            None
        );
        // From any other activation, asked under the same version, it is.
        assert_eq!(
            model.changed_since(1, &touches_extra, Some(&other.id)),
            Some((2, "node `extra`".to_owned()))
        );

        // The exemption covers that activation's own changes and no others.
        // The host removes the node again: version 3.
        let removal = change_record(&model, &Changeset::new().remove_node("extra"));
        model
            .apply(&RuntimeRecordV1::structure_changed(removal))
            .unwrap();
        assert_eq!(
            model.changed_since(1, &touches_extra, Some(&asking.id)),
            Some((3, "node `extra`".to_owned()))
        );
    }

    #[test]
    fn a_subject_ran_under_every_version_from_its_first_record_to_its_last() {
        let mut model = Model::genesis(pipeline());
        let first = model.digest();
        let run = RunId::new();
        let brief = message(&run, "__ingress__", "builder");
        model
            .apply(&RuntimeRecordV1::MessageEnqueued(brief.clone()))
            .unwrap();
        let of_run = ScoreSubject::Run(run.clone());
        let of_brief = ScoreSubject::Message(brief.id.clone());
        assert_eq!(model.ran_under(&of_run), Some(vec![first]));
        assert_eq!(model.ran_under(&of_brief), Some(vec![first]));

        // The structure changes while the brief is still waiting.
        let change = change_record(&model, &insert_reviewer());
        model
            .apply(&RuntimeRecordV1::structure_changed(change))
            .unwrap();
        let second = model.digest();
        assert_eq!(model.ran_under(&of_brief), Some(vec![first, second]));

        // Handling it ends the brief and starts a draft, which never saw
        // the first structure.
        let draft = message(&run, "builder", "reviewer");
        model
            .apply(&RuntimeRecordV1::ActivationCommitted(commit(
                &brief,
                vec![draft.clone()],
            )))
            .unwrap();
        let of_draft = ScoreSubject::Message(draft.id.clone());
        assert_eq!(model.ran_under(&of_draft), Some(vec![second]));

        // A third version arrives. The brief had already been handled, so
        // it did not run under it. The run is still going, so it did.
        let revert = change_record(&model, &model.history()[1].inverse.clone());
        model
            .apply(&RuntimeRecordV1::structure_changed(revert))
            .unwrap();
        assert_eq!(model.digest(), first);
        assert_eq!(model.ran_under(&of_brief), Some(vec![first, second]));
        assert_eq!(model.ran_under(&of_run), Some(vec![first, second, first]));
        assert_eq!(model.run_of_message(&draft.id), Some(&run));

        // Nothing is known about a run or a message the log never saw.
        assert_eq!(model.ran_under(&ScoreSubject::Run(RunId::new())), None);
        assert_eq!(
            model.ran_under(&ScoreSubject::Message(MessageId::new())),
            None
        );
    }

    fn origin(messages: Vec<MessageId>, effects: Vec<EffectId>) -> BranchOrigin {
        BranchOrigin {
            parent: graphreact_persistence::DeploymentId::new(),
            position: 0,
            prefix_sha256: [0; 32],
            changeset: serde_json::json!([]),
            changeset_digest: DeploymentDigest::of(b"[]"),
            label: "test".into(),
            settings: graphreact_persistence::BranchSettings {
                reuse: true,
                follow: true,
                wait_ms: 1,
            },
            chosen: Vec::new(),
            dropped_messages: messages,
            dropped_effects: effects,
            dropped_requests: Vec::new(),
            created_at_ms: 0,
        }
    }

    #[test]
    fn an_origin_record_drops_everything_unfinished_and_keeps_node_state() {
        let mut model = Model::genesis(pipeline());
        // One run that finished, and one caught half-way: its brief has
        // been handled, an effect is out, and a draft is waiting.
        let done = RunId::new();
        let tick = message(&done, "__ingress__", "builder");
        model
            .apply(&RuntimeRecordV1::MessageEnqueued(tick.clone()))
            .unwrap();
        model
            .apply(&RuntimeRecordV1::ActivationCommitted(commit(
                &tick,
                Vec::new(),
            )))
            .unwrap();
        let half = RunId::new();
        let brief = message(&half, "__ingress__", "builder");
        let draft = message(&half, "builder", "shipper");
        let intent = effect(&brief);
        let mut handled = commit(&brief, vec![draft.clone()]);
        handled.effect_intents.push(intent.clone());
        handled
            .state_writes
            .push(graphreact_persistence::DurableStateWrite {
                node_id: "builder".into(),
                key: "briefs".into(),
                value: serde_json::json!(1),
            });
        model
            .apply(&RuntimeRecordV1::MessageEnqueued(brief.clone()))
            .unwrap();
        model
            .apply(&RuntimeRecordV1::ActivationCommitted(handled))
            .unwrap();
        assert!(!model.is_branch());

        model
            .apply(&RuntimeRecordV1::branch_started(origin(
                vec![draft.id.clone()],
                vec![intent.id.clone()],
            )))
            .unwrap();
        assert!(model.is_branch());
        assert_eq!(model.run_status(&done), Some(RunStatus::Succeeded));
        assert_eq!(model.run_status(&half), Some(RunStatus::Dropped));
        assert!(model.pending_effects().is_empty());
        assert_eq!(model.nodes_with_mail().count(), 0);
        assert_eq!(model.dead_letters()[0].message_id, draft.id);
        assert_eq!(model.node_state("builder")["briefs"], serde_json::json!(1));
        assert!(!model.host_changed_since_origin());
    }

    #[test]
    fn an_origin_record_that_leaves_work_unfinished_is_refused() {
        let pending = |model: &mut Model| {
            let run = RunId::new();
            let brief = message(&run, "__ingress__", "builder");
            let draft = message(&run, "builder", "shipper");
            let intent = effect(&brief);
            let mut handled = commit(&brief, vec![draft.clone()]);
            handled.effect_intents.push(intent.clone());
            model
                .apply(&RuntimeRecordV1::MessageEnqueued(brief.clone()))
                .unwrap();
            model
                .apply(&RuntimeRecordV1::ActivationCommitted(handled))
                .unwrap();
            (draft.id, intent.id)
        };
        // Leaving out the waiting mail, or the effect, is caught: either
        // would be taken up by the next kernel to start on the branch.
        let mut model = Model::genesis(pipeline());
        let (_, intent) = pending(&mut model);
        assert!(matches!(
            model.apply(&RuntimeRecordV1::branch_started(origin(Vec::new(), vec![intent]))),
            Err(ModelError::BranchLeftWork(what)) if what == "mail"
        ));
        let mut model = Model::genesis(pipeline());
        let (draft, _) = pending(&mut model);
        assert!(matches!(
            model.apply(&RuntimeRecordV1::branch_started(origin(vec![draft], Vec::new()))),
            Err(ModelError::BranchLeftWork(what)) if what == "an effect"
        ));
    }
    fn failed_handler(model: &mut Model, node: &str, suspends: bool) -> DurableMessage {
        let run = RunId::new();
        let work = message(&run, "__ingress__", node);
        enqueue(model, &work);
        model
            .apply(&RuntimeRecordV1::MessageDeadLettered {
                message_id: work.id.clone(),
                run_id: run,
                node_id: node.to_owned(),
                reason: "handler failed: no".into(),
                resulting_status: RunStatus::Failed,
                dead_lettered_at_ms: 9,
                cause: DeadLetterCause::HandlerFailed,
                suspends_node: suspends,
            })
            .unwrap();
        work
    }

    #[test]
    fn whether_a_failure_suspends_its_node_is_the_records_word_whatever_the_count() {
        // How many failures suspend a node is a setting of the kernel
        // that wrote the record, and the model does not know it. Five
        // failures in a row whose records do not say so suspend nothing.
        let mut model = Model::genesis(sized(&[("w", 1, 9)]));
        for _ in 0..5 {
            failed_handler(&mut model, "w", false);
        }
        assert_eq!(model.failures_in_a_row("w"), 5);
        assert!(model.suspension("w").is_none() && model.works("w"));

        // A first failure whose record says it suspends, does.
        let mut model = Model::genesis(sized(&[("w", 1, 9)]));
        failed_handler(&mut model, "w", true);
        let suspension = model.suspension("w").expect("the record said so");
        assert_eq!(suspension.failures, 1);
        assert_eq!(suspension.reason, "handler failed: no");
        assert!(!suspension.told && !model.works("w"));

        // Only a failed handler counts. A message set aside for any
        // other cause is no failure of its node, whatever its record
        // says, and suspends nothing.
        let mut model = Model::genesis(sized(&[("w", 1, 9)]));
        let run = RunId::new();
        let work = message(&run, "__ingress__", "w");
        enqueue(&mut model, &work);
        model
            .apply(&RuntimeRecordV1::MessageDeadLettered {
                message_id: work.id.clone(),
                run_id: run,
                node_id: "w".into(),
                reason: "its run was stopped at its cap".into(),
                resulting_status: RunStatus::Failed,
                dead_lettered_at_ms: 9,
                cause: DeadLetterCause::RunStopped,
                suspends_node: true,
            })
            .unwrap();
        assert_eq!(model.failures_in_a_row("w"), 0);
        assert!(model.suspension("w").is_none());
    }

    #[test]
    fn a_watched_queue_is_timed_while_it_is_full_and_not_while_the_host_has_stopped_its_node() {
        // top funds w, which has one seat and room for one to wait, and
        // asks to be told when w's queue stays full.
        let structure = Structure::new()
            .with_node(plain("top").with_budget(5))
            .with_node(
                plain("w")
                    .funded_by("top")
                    .with_capacity(1)
                    .with_queue_limit(1),
            );
        let mut model = Model::genesis(structure);
        let run = RunId::new();
        let ask = message(&run, "__ingress__", "top");
        enqueue(&mut model, &ask);
        let mut asked = commit(&ask, Vec::new());
        asked.flow.full_asks = vec![graphreact_persistence::FullAsk {
            queue: "w".into(),
            after_ms: Some(10),
            notice_type: "queue.full".into(),
        }];
        model
            .apply(&RuntimeRecordV1::ActivationCommitted(asked))
            .unwrap();
        let control = |model: &mut Model, control, at_ms| {
            model
                .apply(&RuntimeRecordV1::NodeControlled {
                    node_id: "w".into(),
                    control,
                    at_ms,
                })
                .unwrap();
        };
        let since = |model: &Model| model.full_since("w").map(|full| full.since_ms);

        // One in its seat: it has room, and is not timed.
        let first = message(&run, "__ingress__", "w");
        enqueue(&mut model, &first);
        assert_eq!((model.no_room("w"), since(&model)), (None, None));
        // One more, in its queue: it is full, and timed from here.
        enqueue(&mut model, &message(&run, "__ingress__", "w"));
        assert_eq!(model.no_room("w"), Some(NoRoom::Full));
        assert!(model.is_full("w") && model.takes_no_more("w"));
        assert_eq!(since(&model), Some(0));

        // Paused, it takes no more, and that is the pause: it is not
        // full, and the spell is over.
        control(&mut model, graphreact_persistence::NodeControl::Pause, 100);
        assert_eq!(model.no_room("w"), Some(NoRoom::Paused));
        assert!(!model.is_full("w") && model.takes_no_more("w"));
        assert_eq!(since(&model), None);
        // Resumed with its seat and its queue still taken, it is full
        // again, in a spell that begins at the resume.
        control(&mut model, graphreact_persistence::NodeControl::Resume, 200);
        assert_eq!(model.no_room("w"), Some(NoRoom::Full));
        assert_eq!(since(&model), Some(200));
        // Draining ends the spell the same way.
        control(&mut model, graphreact_persistence::NodeControl::Drain, 300);
        assert_eq!(model.no_room("w"), Some(NoRoom::Draining));
        assert!(!model.is_full("w"));
        assert_eq!(since(&model), None);
        control(&mut model, graphreact_persistence::NodeControl::Resume, 400);
        assert_eq!(since(&model), Some(400));

        // A draining node with room to spare still takes nothing, and
        // is still not full.
        let mut roomy = Model::genesis(sized(&[("w", 1, 9)]));
        control(&mut roomy, graphreact_persistence::NodeControl::Drain, 5);
        assert_eq!(roomy.no_room("w"), Some(NoRoom::Draining));
        assert!(!roomy.is_full("w"));

        // A queue that has filled behind a suspended node is not called
        // full either, but it is still timed: the node that funds it is
        // told of the suspension, and of the queue as well.
        model
            .apply(&RuntimeRecordV1::MessageDeadLettered {
                message_id: first.id.clone(),
                run_id: run.clone(),
                node_id: "w".into(),
                reason: "handler failed: no".into(),
                resulting_status: RunStatus::Failed,
                dead_lettered_at_ms: 500,
                cause: DeadLetterCause::HandlerFailed,
                suspends_node: true,
            })
            .unwrap();
        // The failed message left its seat to the one that was queued.
        assert_eq!((model.no_room("w"), since(&model)), (None, None));
        let mut late = message(&run, "__ingress__", "w");
        late.created_at_ms = 600;
        enqueue(&mut model, &late);
        assert_eq!(model.no_room("w"), Some(NoRoom::Suspended));
        assert!(!model.is_full("w"));
        assert_eq!(since(&model), Some(600));
        // Paused as well, it is the host's doing that is named, and the
        // queue is timed no longer.
        control(&mut model, graphreact_persistence::NodeControl::Pause, 700);
        assert_eq!(model.no_room("w"), Some(NoRoom::Paused));
        assert_eq!(since(&model), None);
    }

    #[test]
    fn draining_a_paused_node_says_its_mail_may_be_handled_now() {
        let mut model = Model::genesis(sized(&[("w", 1, 9)]));
        let control = |model: &mut Model, control| {
            model
                .apply(&RuntimeRecordV1::NodeControlled {
                    node_id: "w".into(),
                    control,
                    at_ms: 5,
                })
                .unwrap()
        };
        control(&mut model, graphreact_persistence::NodeControl::Pause);
        enqueue(&mut model, &message(&RunId::new(), "__ingress__", "w"));
        assert!(!model.works("w"));
        // A draining node works. The record that makes a paused node a
        // draining one is what lets its mail be handled, so it has to
        // say so: nothing else will come to wake the node.
        let applied = control(&mut model, graphreact_persistence::NodeControl::Drain);
        assert!(model.works("w"));
        assert_eq!(applied.delivered_to, ["w".to_owned()]);
        // Draining a node that was not paused changes nothing about
        // what it may handle.
        let mut model = Model::genesis(sized(&[("w", 1, 9)]));
        enqueue(&mut model, &message(&RunId::new(), "__ingress__", "w"));
        let applied = control(&mut model, graphreact_persistence::NodeControl::Drain);
        assert_eq!(applied.delivered_to, Vec::<String>::new());
    }
    #[test]
    fn a_change_of_version_puts_the_state_its_record_carries_in_place_of_the_nodes() {
        // A builder with state: a count of the briefs it has handled.
        let run = RunId::new();
        let brief = message(&run, "__ingress__", "builder");
        let with_state = || {
            let mut model = Model::genesis(pipeline());
            enqueue(&mut model, &brief);
            let mut counted = commit(&brief, Vec::new());
            counted
                .state_writes
                .push(graphreact_persistence::DurableStateWrite {
                    node_id: "builder".into(),
                    key: "n".into(),
                    value: serde_json::json!(1),
                });
            model
                .apply(&RuntimeRecordV1::ActivationCommitted(counted))
                .unwrap();
            model
        };
        let model = with_state();
        assert_eq!(model.node_state("builder")["n"], serde_json::json!(1));
        let wider = Contract::new()
            .accepts_external(["brief", "note"])
            .emits(["draft"]);
        let to_second = Changeset::new().change_version("builder", "2", wider, false);

        // A record that carries no state leaves the node's as it is.
        let mut plain = with_state();
        plain
            .apply(&RuntimeRecordV1::structure_changed(change_record(
                &model, &to_second,
            )))
            .unwrap();
        assert_eq!(plain.structure().nodes["builder"].version, "2");
        assert_eq!(plain.node_state("builder"), model.node_state("builder"));

        // One that carries a state puts it in place of the node's, all
        // of it: what the old state had and the new does not is gone.
        let mut converted = with_state();
        let mut record = change_record(&model, &to_second);
        record.replaced_state = vec![graphreact_persistence::ReplacedState {
            node_id: "builder".into(),
            state: serde_json::json!({ "total": 1 }),
        }];
        converted
            .apply(&RuntimeRecordV1::structure_changed(record.clone()))
            .unwrap();
        assert_eq!(
            converted.node_state("builder"),
            BTreeMap::from([("total".to_owned(), serde_json::json!(1))])
        );

        // A state that is not an object is no state. The record is
        // refused whole, and nothing is changed: not the version, and
        // not the node's state.
        record.replaced_state[0].state = serde_json::json!([1, 2]);
        let mut refused = with_state();
        assert!(matches!(
            refused.apply(&RuntimeRecordV1::structure_changed(record)),
            Err(ModelError::UnreadableChange { version: 2, .. })
        ));
        assert!(refused == model);
    }

    #[test]
    fn what_a_node_has_that_another_contract_would_not_take_is_named_one_by_one() {
        // a sends to r, which takes one item and has no room to wait.
        let takes_all = Contract::new().accepts_external(["draft"]).accepts([
            "draft",
            "built",
            "build_failed",
            "change_committed",
            "change_refused",
            graphreact_persistence::HOLD_EXPIRED,
            graphreact_persistence::SEND_UNDELIVERED,
            "queue.full",
        ]);
        let node = |id: &str| crate::structure::fixtures::node(id, "Plain", takes_all.clone());
        let structure = Structure::new()
            .with_node(node("a").with_capacity(4).with_budget(5))
            .with_node(
                node("r")
                    .funded_by("a")
                    .with_capacity(1)
                    .with_queue_limit(0),
            );
        let mut model = Model::genesis(structure);
        let run = RunId::new();
        // Under the contract it has, a takes everything it has.
        assert_eq!(
            model.not_accepted_under("a", &takes_all),
            Vec::<String>::new()
        );

        // r is busy, so a send of a's waits to leave.
        enqueue(&mut model, &message(&run, "__ingress__", "r"));
        let sends = message(&run, "__ingress__", "a");
        enqueue(&mut model, &sends);
        handle(&mut model, &sends, vec![message(&run, "a", "r")]);
        // An item a holds, and an effect it asked for.
        let holds = message(&run, "__ingress__", "a");
        enqueue(&mut model, &holds);
        let mut held = commit(&holds, Vec::new());
        held.flow.held = true;
        held.flow.hold_ms = Some(1_000);
        held.effect_intents = vec![effect(&holds)];
        // And it asks to be told when r's queue stays full.
        held.flow.full_asks = vec![graphreact_persistence::FullAsk {
            queue: "r".into(),
            after_ms: Some(10),
            notice_type: "queue.full".into(),
        }];
        // And it asks for a change, which is not yet answered.
        held.change_requests = vec![request(&Changeset::new().set_queue_limit("r", 3))];
        model
            .apply(&RuntimeRecordV1::ActivationCommitted(held))
            .unwrap();
        assert_eq!(model.pending_requests().len(), 1);
        // One more message from outside, not yet handled.
        enqueue(&mut model, &message(&run, "__ingress__", "a"));

        // A contract that takes none of it: each thing is named, once.
        let takes_nothing = Contract::new();
        let named = model.not_accepted_under("a", &takes_nothing);
        assert_eq!(
            named,
            [
                "a `draft` in its hand",
                "the `built` that an effect it asked for, `call`, may answer by",
                "the `build_failed` that an effect it asked for, `call`, may answer by",
                "the `change_committed` that a change it asked for may be answered by",
                "the `change_refused` that a change it asked for may be answered by",
                "the `hold.expired` it is told by when a hold of its runs out",
                "the `send.undelivered` it is told by if a send of its that is waiting is given up",
                "the `queue.full` it asked to be told by when the queue of `r` stays full",
            ]
        );
        // One that takes drafts from an edge and not from outside still
        // leaves the draft that came from outside.
        let from_edges_only = Contract::new().accepts([
            "draft",
            "built",
            "build_failed",
            "change_committed",
            "change_refused",
            graphreact_persistence::HOLD_EXPIRED,
            graphreact_persistence::SEND_UNDELIVERED,
            "queue.full",
        ]);
        assert_eq!(
            model.not_accepted_under("a", &from_edges_only),
            ["a `draft` in its hand"]
        );
        // Mail for r that is still waiting to get in is r's to take.
        assert_eq!(
            model.not_accepted_under("r", &Contract::new().accepts_external(["draft"])),
            ["a `draft` waiting to get into its queue"]
        );
        // A node that is not told of its sends as it stands loses
        // nothing by a contract that does not take the word either.
        let untold = Contract::new()
            .accepts_external(["draft"])
            .accepts(["draft"]);
        let node = |id: &str| crate::structure::fixtures::node(id, "Plain", untold.clone());
        let structure = Structure::new()
            .with_node(node("a"))
            .with_node(node("r").with_capacity(1).with_queue_limit(0));
        let mut model = Model::genesis(structure);
        enqueue(&mut model, &message(&run, "__ingress__", "r"));
        let sends = message(&run, "__ingress__", "a");
        enqueue(&mut model, &sends);
        handle(&mut model, &sends, vec![message(&run, "a", "r")]);
        assert_eq!(model.waiting_sends().count(), 1);
        assert_eq!(model.not_accepted_under("a", &untold), Vec::<String>::new());
    }
}
