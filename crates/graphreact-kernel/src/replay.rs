//! Replaying recorded runs.
//!
//! A [`Recording`] is the part of a log that belongs to chosen runs. A
//! kernel that is replaying one sends the same outside messages again and,
//! while it is following, takes its steps in the recorded order: it starts
//! only the activation the recording committed next, and dispatches,
//! completes and submits only what the recording did next.
//!
//! Following ends at the first record the replay writes that differs from
//! the recording. The kernel notes where, and the ordinary scheduler takes
//! over. A replay that reaches the end of the recording with no difference
//! has reproduced it.
//!
//! This rests on handlers being deterministic: what a handler does may
//! depend only on its node's state and the message it is given. A handler
//! that reads a clock, a random number or anything else from outside
//! writes a different record on replay, and the check says so.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Arc;
use std::time::Duration;

use graphreact_persistence::{
    canonical_json_bytes, DeadLetterCause, DurableEffectAdapter, DurableMessage,
    EffectAdapterRegistry, EffectId, EffectIntent, EffectOutcome, EffectSource, MessageId,
    NodeControl, RunId, RunStatus, RuntimeRecordV1, TIMED_OUT,
};
use sha2::{Digest, Sha256};

use crate::kernel::{KernelError, DEFAULT_EFFECT_DEADLINE, DEFAULT_SEND_DEADLINE};
use crate::model::{HostHold, Model, ModelError, PendingRequest, Place};
use crate::structure::Structure;

/// How much longer than a send may wait for room a replay waits, unless
/// told otherwise: time for the work a given-up send was holding back to
/// move on and end. A guess, like the deadline it is added to.
pub const REPLAY_WAIT_MARGIN: Duration = Duration::from_secs(60);

/// How long a replay goes on waiting with no record written, unless
/// told otherwise, before it gives up on the runs it is waiting on: as
/// long as a send may wait for room by default, and a margin.
///
/// The wait is an idle wait. Every record the kernel writes, for any
/// run, starts it again, so a replay that is slow but moving is never
/// given up.
///
/// A run that keeps taking steps ends at its cap, and a reused call
/// returns at once. What can hold a run open with nothing written is a
/// call that never returns, and nothing stops such a call. This bounds
/// how long a replay waits for one.
///
/// Nodes each waiting on the next write nothing either, until a send's
/// deadline parts them, and giving a send up is a record. So the wait is
/// worked out from that deadline, and is longer: whenever the nodes came
/// to wait on each other, the deadline parts them before the replay
/// gives up. That holds for the default deadline. A send that may wait
/// longer than the replay does can still outlast it.
pub const DEFAULT_REPLAY_WAIT: Duration = Duration::from_secs(
    longer(
        DEFAULT_SEND_DEADLINE.as_secs(),
        DEFAULT_EFFECT_DEADLINE.as_secs(),
    ) + REPLAY_WAIT_MARGIN.as_secs(),
);

/// The longer of two lengths of time. The replay's wait is worked out
/// from the longer of the two default deadlines after which the kernel
/// gives something up and writes a record: a send waiting for room, and
/// a call that has not come back. A replay that waits longer than both
/// sees either parted before it gives up.
const fn longer(one: u64, other: u64) -> u64 {
    if one > other {
        one
    } else {
        other
    }
}

/// What identifies a call for reuse: the run, the node, the adapter, the
/// operation and the input. Two calls with the same key are the same call
/// as far as a replay is concerned; the k-th on a branch matches the k-th
/// in the recording.
///
/// The deadline a call was given is no part of this. It decides only
/// whether a recorded time-out may be reused: see
/// [`RecordedResult::answers`].
pub(crate) fn call_key(intent: &EffectIntent) -> [u8; 32] {
    let mut hasher = Sha256::new();
    for part in [
        intent.run_id.as_str(),
        intent.node_id.as_str(),
        intent.adapter.as_str(),
        intent.operation.as_str(),
    ] {
        hasher.update((part.len() as u64).to_be_bytes());
        hasher.update(part.as_bytes());
    }
    hasher.update(canonical_json_bytes(&intent.input));
    hasher.finalize().into()
}

/// The result of a call as the recording has it: what the node saw, and
/// what the call counted.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct RecordedResult {
    pub outcome: EffectOutcome,
    pub counters: BTreeMap<String, u64>,
    /// What the call counted when it came back late, if it timed out in
    /// the recording and came back afterwards. A replay that reuses the
    /// time-out carries this over too.
    pub late: Option<BTreeMap<String, u64>>,
    /// The deadline the recorded call was given, if it was given one.
    pub deadline_ms: Option<u64>,
}

impl RecordedResult {
    /// Whether the kernel settled the recorded call as timed out.
    pub fn timed_out(&self) -> bool {
        matches!(&self.outcome, EffectOutcome::Failed { code, .. } if code == TIMED_OUT)
    }

    /// Whether this result answers a call made with the given deadline.
    ///
    /// A time-out says only that the call did not answer within the
    /// deadline it had. Of the same call under another deadline, or
    /// under none, it says nothing, so it is reused only where the
    /// deadline is the same. Any other result is the call's own answer
    /// and holds whatever deadline the call is given.
    pub fn answers(&self, deadline_ms: Option<u64>) -> bool {
        !self.timed_out() || self.deadline_ms == deadline_ms
    }
}

/// The run a record belongs to, if it belongs to one. `run_of_effect`
/// answers for the two records that name only an effect.
pub(crate) fn run_of(
    record: &RuntimeRecordV1,
    run_of_effect: impl Fn(&EffectId) -> Option<RunId>,
) -> Option<RunId> {
    match record {
        RuntimeRecordV1::RunStarted { message, .. }
        | RuntimeRecordV1::QueueFullNoticed { message, .. }
        | RuntimeRecordV1::ScheduleFired { message, .. }
        | RuntimeRecordV1::SuspensionNoticed { message, .. }
        | RuntimeRecordV1::MessageResent { message, .. } => Some(message.run_id.clone()),
        RuntimeRecordV1::ActivationCommitted(commit) => Some(commit.run_id.clone()),
        RuntimeRecordV1::EffectDispatched { effect_id, .. }
        | RuntimeRecordV1::EffectCompleted { effect_id, .. }
        | RuntimeRecordV1::EffectAttemptFailed { effect_id, .. } => run_of_effect(effect_id),
        RuntimeRecordV1::MessageDeadLettered { run_id, .. }
        | RuntimeRecordV1::ChangeRefused { run_id, .. }
        | RuntimeRecordV1::RunStopped { run_id, .. }
        | RuntimeRecordV1::SendGivenUp { run_id, .. }
        | RuntimeRecordV1::HoldExpired { run_id, .. }
        | RuntimeRecordV1::EffectReturnedLate { run_id, .. }
        // The host's cancel of a run is a record of that run: it is in
        // the run's recording where it fell, and a replay that is
        // following applies it there.
        | RuntimeRecordV1::RunCancelled { run_id, .. } => Some(run_id.clone()),
        // What the host did to a node belongs to no run, so a
        // `NodeControlled` falls to the last arm. A recording takes in
        // those that fell while its runs were going: see
        // [`Recording::of`].
        //
        // A change a node asked for belongs to the run that asked. One the
        // host made belongs to no run.
        RuntimeRecordV1::StructureChanged(change) => {
            change.cause.as_ref().map(|cause| cause.run_id.clone())
        }
        _ => None,
    }
}

/// A record with everything set aside that a faithful replay is allowed
/// to differ in: clock stamps, and how an effect was settled.
#[must_use]
pub fn normalised(record: &RuntimeRecordV1) -> RuntimeRecordV1 {
    fn unstamp(message: &mut DurableMessage) {
        message.created_at_ms = 0;
    }
    let mut record = record.clone();
    match &mut record {
        RuntimeRecordV1::RunStarted { message, .. }
        | RuntimeRecordV1::ScheduleFired { message, .. }
        | RuntimeRecordV1::SuspensionNoticed { message, .. }
        | RuntimeRecordV1::MessageResent { message, .. } => unstamp(message),
        RuntimeRecordV1::NodeControlled { at_ms, .. } => *at_ms = 0,
        RuntimeRecordV1::RunCancelled {
            cancelled_at_ms, ..
        } => *cancelled_at_ms = 0,
        RuntimeRecordV1::ActivationCommitted(commit) => {
            commit.emitted_messages.iter_mut().for_each(unstamp);
            for score in &mut commit.scores {
                score.scored_at_ms = 0;
            }
            commit.flow.committed_at_ms = 0;
            for refused in &mut commit.flow.undelivered {
                unstamp(&mut refused.message);
                if let Some(told) = &mut refused.told {
                    unstamp(told);
                }
            }
        }
        // How long a send had waited, and how long a queue had been
        // full, are read off the clock.
        RuntimeRecordV1::SendGivenUp {
            waited_ms,
            told,
            given_up_at_ms,
            ..
        } => {
            *waited_ms = 0;
            *given_up_at_ms = 0;
            if let Some(told) = told {
                unstamp(told);
            }
        }
        RuntimeRecordV1::QueueFullNoticed {
            message,
            full_for_ms,
            ..
        } => {
            unstamp(message);
            *full_for_ms = 0;
        }
        // How long an item had been held is read off the clock.
        RuntimeRecordV1::HoldExpired {
            held_ms,
            told,
            expired_at_ms,
            ..
        } => {
            *held_ms = 0;
            *expired_at_ms = 0;
            unstamp(told);
        }
        RuntimeRecordV1::EffectReturnedLate {
            source,
            returned_at_ms,
            ..
        } => {
            *source = EffectSource::Called;
            *returned_at_ms = 0;
        }
        RuntimeRecordV1::EffectDispatched {
            dispatched_at_ms,
            source,
            ..
        } => {
            *dispatched_at_ms = 0;
            *source = EffectSource::Called;
        }
        RuntimeRecordV1::EffectCompleted {
            result_message,
            completed_at_ms,
            source,
            ..
        } => {
            *completed_at_ms = 0;
            *source = EffectSource::Called;
            if let Some(message) = result_message {
                unstamp(message);
            }
        }
        // When an attempt failed and when the next was due are read off
        // the clock.
        RuntimeRecordV1::EffectAttemptFailed {
            source,
            failed_at_ms,
            retry_at_ms,
            ..
        } => {
            *source = EffectSource::Called;
            *failed_at_ms = 0;
            *retry_at_ms = 0;
        }
        RuntimeRecordV1::MessageDeadLettered {
            dead_lettered_at_ms,
            ..
        } => *dead_lettered_at_ms = 0,
        RuntimeRecordV1::StructureChanged(change) => {
            change.committed_at_ms = 0;
            if let Some(message) = &mut change.outcome_message {
                unstamp(message);
            }
        }
        RuntimeRecordV1::ChangeRefused {
            outcome_message,
            refused_at_ms,
            ..
        } => {
            *refused_at_ms = 0;
            if let Some(message) = outcome_message {
                unstamp(message);
            }
        }
        RuntimeRecordV1::RunStopped { stopped_at_ms, .. } => *stopped_at_ms = 0,
        RuntimeRecordV1::ScoreRecorded(score) => score.scored_at_ms = 0,
        RuntimeRecordV1::BranchStarted(origin) => origin.created_at_ms = 0,
        RuntimeRecordV1::ReplayInterrupted {
            interrupted_at_ms, ..
        } => *interrupted_at_ms = 0,
        _ => {}
    }
    record
}

/// One outside message of a recording, and what must have ended before it
/// is sent again.
#[derive(Debug, Clone, PartialEq)]
pub struct Outside {
    pub message: DurableMessage,
    pub step_cap: u64,
    /// For a notice that a queue had stayed full, the node whose queue
    /// it was. `None` for a message from outside.
    pub full_queue: Option<String>,
    /// For the firing of a schedule, which schedule and which slot.
    /// `None` for anything else.
    pub fired: Option<Fired>,
    /// For word to a funder that a node was suspended, the node.
    /// `None` for anything else.
    pub suspended: Option<String>,
    /// For a set-aside message that the host sent again, which message
    /// it was. `None` for anything else.
    pub resent: Option<Resent>,
    /// The chosen runs that had already ended when this message arrived in
    /// the recording. On a replay it is not sent until they have ended
    /// there too.
    pub after: Vec<RunId>,
}

/// A set-aside message that was sent again, as a recording has it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Resent {
    /// The message that was set aside.
    pub original: MessageId,
    /// The run it was first part of.
    pub original_run: RunId,
}

/// What began a run in a recording.
enum Began {
    /// A message the host sent.
    Sent,
    /// Notice that this node's queue had stayed full.
    FullQueue(String),
    Fired(Fired),
    /// Word to a funder that this node was suspended.
    Suspended(String),
    Resent(Resent),
}

/// The firing of a schedule, as a recording has it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fired {
    /// The schedule's name on the node the message was for.
    pub schedule: String,
    pub slot: u64,
    pub covers: u64,
}

#[derive(Debug, thiserror::Error)]
pub enum RecordingError {
    #[error("run {0} is not in the log")]
    UnknownRun(RunId),
    #[error("no runs were chosen")]
    NoRuns,
    #[error("the log could not be read as far as the chosen runs: {0}")]
    Model(#[from] ModelError),
    #[error(transparent)]
    Kernel(#[from] KernelError),
}

/// The part of a log that belongs to chosen runs.
#[derive(Debug, Clone, PartialEq)]
pub struct Recording {
    /// The first structure of the log the recording was taken from. A
    /// replay's store begins with the same one, and comparing a replay's
    /// log with the recording reads that log from it.
    genesis: Structure,
    runs: Vec<RunId>,
    position: u64,
    records: Vec<RuntimeRecordV1>,
    normalised: Vec<RuntimeRecordV1>,
    outside: Vec<Outside>,
    host_changes: usize,
    /// How many runs that are not in the recording the host cancelled
    /// while the recording's runs were going. No replay applies these:
    /// those runs are not replayed.
    cancels_elsewhere: usize,
    /// The results a replay may reuse, by what identifies the call,
    /// which of the calls so identified it was, and which attempt at it,
    /// counted from one.
    results: HashMap<([u8; 32], u64, u32), RecordedResult>,
}

impl Recording {
    /// Take the records of `runs` out of a whole log, which began with
    /// `genesis` as its first structure.
    pub fn of(
        genesis: &Structure,
        log: &[RuntimeRecordV1],
        runs: &[RunId],
    ) -> Result<Self, RecordingError> {
        if runs.is_empty() {
            return Err(RecordingError::NoRuns);
        }
        let chosen: HashSet<&RunId> = runs.iter().collect();
        let mut model = Model::genesis(genesis.clone());
        let mut position = None;
        let mut records = Vec::new();
        let mut outside: Vec<Outside> = Vec::new();
        // Changes the host made after the first chosen run began, and how
        // many of those came before the last record of a chosen run.
        let mut host_changes_seen = 0;
        let mut host_changes = 0;
        // What else the host did after the first chosen run began. A
        // cancel of a chosen run is a record of that run. A pause, drain
        // or resume of a node goes into the recording where it fell,
        // once a later record of a chosen run shows that it fell while
        // the chosen runs were going: a replay that is following
        // applies it there. A cancel of a run that is not chosen is
        // only counted, the same way as the host's changes.
        let mut node_controls_since: Vec<RuntimeRecordV1> = Vec::new();
        let mut cancels_elsewhere_seen = 0;
        let mut cancels_elsewhere = 0;
        // The chosen runs' calls: which call each effect was, and the
        // result of each that a replay may reuse.
        let mut counts: HashMap<[u8; 32], u64> = HashMap::new();
        let mut calls: HashMap<EffectId, ([u8; 32], u64)> = HashMap::new();
        let mut deadlines: HashMap<EffectId, Option<u64>> = HashMap::new();
        // How many attempts at each effect have failed and been
        // followed by another.
        let mut failed: HashMap<EffectId, u32> = HashMap::new();
        let mut results = HashMap::new();
        for (index, record) in log.iter().enumerate() {
            let run = run_of(record, |effect| {
                model
                    .pending_effects()
                    .get(effect)
                    .map(|pending| pending.intent.run_id.clone())
            });
            if run.as_ref().is_some_and(|run| chosen.contains(run)) {
                // A run begins with a message from outside, or with a
                // notice that a queue has stayed full. A replay sends
                // either again as it was recorded.
                let began = match record {
                    RuntimeRecordV1::RunStarted { message, step_cap } => {
                        Some((message, *step_cap, Began::Sent))
                    }
                    RuntimeRecordV1::QueueFullNoticed {
                        message,
                        step_cap,
                        queue,
                        ..
                    } => Some((message, *step_cap, Began::FullQueue(queue.clone()))),
                    // And so does word to a funder that a node was
                    // suspended. On a replay the clock raises none
                    // while the recording is followed.
                    RuntimeRecordV1::SuspensionNoticed {
                        message,
                        step_cap,
                        node,
                    } => Some((message, *step_cap, Began::Suspended(node.clone()))),
                    // So does a schedule that came due. On a replay no
                    // schedule fires by the clock, and a recorded firing
                    // is sent again as it was.
                    RuntimeRecordV1::ScheduleFired {
                        message,
                        step_cap,
                        schedule,
                        slot,
                        covers,
                    } => Some((
                        message,
                        *step_cap,
                        Began::Fired(Fired {
                            schedule: schedule.clone(),
                            slot: *slot,
                            covers: *covers,
                        }),
                    )),
                    // And so does a set-aside message that the host sent
                    // again. Its record carries the message, so a replay
                    // sends it again as it was.
                    RuntimeRecordV1::MessageResent {
                        message,
                        step_cap,
                        original,
                        original_run,
                    } => Some((
                        message,
                        *step_cap,
                        Began::Resent(Resent {
                            original: original.clone(),
                            original_run: original_run.clone(),
                        }),
                    )),
                    _ => None,
                };
                if let Some((message, step_cap, how)) = began {
                    position.get_or_insert(index as u64);
                    let after = outside
                        .iter()
                        .map(|earlier| &earlier.message.run_id)
                        .filter(|earlier| {
                            model
                                .run_status(earlier)
                                .is_some_and(RunStatus::is_terminal)
                        })
                        .cloned()
                        .collect();
                    let mut sent = Outside {
                        message: message.clone(),
                        step_cap,
                        full_queue: None,
                        fired: None,
                        suspended: None,
                        resent: None,
                        after,
                    };
                    match how {
                        Began::Sent => {}
                        Began::FullQueue(queue) => sent.full_queue = Some(queue),
                        Began::Fired(fired) => sent.fired = Some(fired),
                        Began::Suspended(node) => sent.suspended = Some(node),
                        Began::Resent(resent) => sent.resent = Some(resent),
                    }
                    outside.push(sent);
                }
                match record {
                    RuntimeRecordV1::ActivationCommitted(commit) => {
                        for intent in &commit.effect_intents {
                            let key = call_key(intent);
                            let count = counts.entry(key).or_default();
                            calls.insert(intent.id.clone(), (key, *count));
                            deadlines.insert(intent.id.clone(), intent.deadline_ms);
                            *count += 1;
                        }
                    }
                    // A result the node saw can be reused, however it was
                    // come by: a success or a failure, whether called,
                    // reused or from a stand-in. One that was held back
                    // as not available is no result, and an indeterminate
                    // one was never seen.
                    RuntimeRecordV1::EffectCompleted {
                        effect_id,
                        outcome:
                            outcome @ (EffectOutcome::Succeeded(_) | EffectOutcome::Failed { .. }),
                        counters,
                        source,
                        ..
                    } if *source != EffectSource::NotAvailable => {
                        if let Some((key, ordinal)) = calls.get(effect_id) {
                            // The attempt that settled it comes after
                            // every one that failed.
                            let attempt = failed.get(effect_id).copied().unwrap_or(0) + 1;
                            results.insert(
                                (*key, *ordinal, attempt),
                                RecordedResult {
                                    outcome: outcome.clone(),
                                    counters: counters.clone(),
                                    late: None,
                                    deadline_ms: deadlines.get(effect_id).copied().flatten(),
                                },
                            );
                        }
                    }
                    // An attempt that failed and was followed by another
                    // can be reused as that attempt, in its turn.
                    RuntimeRecordV1::EffectAttemptFailed {
                        effect_id,
                        attempt,
                        code,
                        message,
                        counters,
                        ..
                    } => {
                        if let Some((key, ordinal)) = calls.get(effect_id) {
                            results.insert(
                                (*key, *ordinal, *attempt),
                                RecordedResult {
                                    outcome: EffectOutcome::Failed {
                                        code: code.clone(),
                                        message: message.clone(),
                                    },
                                    counters: counters.clone(),
                                    late: None,
                                    deadline_ms: deadlines.get(effect_id).copied().flatten(),
                                },
                            );
                        }
                        failed.insert(effect_id.clone(), *attempt);
                    }
                    // What a timed-out call counted when it came back
                    // goes with the result of its attempt.
                    RuntimeRecordV1::EffectReturnedLate {
                        effect_id,
                        counters,
                        attempt,
                        ..
                    } => {
                        if let Some(result) = calls
                            .get(effect_id)
                            .and_then(|(key, ordinal)| results.get_mut(&(*key, *ordinal, *attempt)))
                        {
                            result.late = Some(counters.clone());
                        }
                    }
                    _ => {}
                }
                records.append(&mut node_controls_since);
                records.push(record.clone());
                host_changes = host_changes_seen;
                cancels_elsewhere = cancels_elsewhere_seen;
            } else if position.is_some() {
                match record {
                    RuntimeRecordV1::StructureChanged(change) if change.cause.is_none() => {
                        host_changes_seen += 1;
                    }
                    RuntimeRecordV1::NodeControlled { .. } => {
                        node_controls_since.push(record.clone());
                    }
                    RuntimeRecordV1::RunCancelled { .. } => cancels_elsewhere_seen += 1,
                    _ => {}
                }
            }
            model.apply(record)?;
        }
        if let Some(missing) = runs
            .iter()
            .find(|run| !outside.iter().any(|sent| sent.message.run_id == **run))
        {
            return Err(RecordingError::UnknownRun(missing.clone()));
        }
        Ok(Self {
            genesis: genesis.clone(),
            // In the order their outside messages arrived.
            runs: outside
                .iter()
                .map(|sent| sent.message.run_id.clone())
                .collect(),
            position: position.unwrap_or_default(),
            normalised: records.iter().map(normalised).collect(),
            records,
            outside,
            host_changes,
            cancels_elsewhere,
            results,
        })
    }

    /// How many of the chosen runs' calls have a result a replay may
    /// reuse.
    #[must_use]
    pub fn reusable_results(&self) -> usize {
        self.results
            .keys()
            .map(|(key, ordinal, _)| (key, ordinal))
            .collect::<HashSet<_>>()
            .len()
    }

    /// The chosen runs, in the order their outside messages arrived.
    #[must_use]
    pub fn runs(&self) -> &[RunId] {
        &self.runs
    }

    /// Where in the log the earliest chosen run began: the number of
    /// records before its outside message.
    #[must_use]
    pub fn position(&self) -> u64 {
        self.position
    }

    /// The records of the chosen runs, in log order.
    #[must_use]
    pub fn records(&self) -> &[RuntimeRecordV1] {
        &self.records
    }

    /// The outside messages that began the chosen runs, in order.
    #[must_use]
    pub fn outside(&self) -> &[Outside] {
        &self.outside
    }

    /// How many structural changes the host made while the chosen runs
    /// were going. A replay does not repeat them, so a recording with any
    /// cannot be reproduced.
    #[must_use]
    pub fn host_changes(&self) -> usize {
        self.host_changes
    }

    /// How many times the host paused, drained or resumed a node, or
    /// cancelled a run, while the chosen runs were going. A cancel of a
    /// chosen run is always counted.
    ///
    /// A replay that is following applies each of these where the
    /// recording has it, but for a cancel of a run that is not chosen.
    /// Once following has ended it applies none. A replay's report says
    /// how many it did not apply.
    #[must_use]
    pub fn host_controls(&self) -> usize {
        self.host_controls_from(0)
    }

    /// How many of the host's pauses, drains, resumes and cancels a
    /// replay that matched the first `followed` records did not apply:
    /// those the recording has after that, and every cancel of a run
    /// that is not chosen.
    fn host_controls_from(&self, followed: usize) -> usize {
        self.cancels_elsewhere
            + self
                .records
                .iter()
                .skip(followed)
                .filter(|record| is_host_control(record))
                .count()
    }

    /// Compare a replay's log with this recording, record by record,
    /// without running anything.
    ///
    /// Only the chosen runs' records are compared, and clock stamps and
    /// how each effect was settled are set aside.
    ///
    /// `replayed_log` is the replay's whole log, from its first record.
    /// It is read into a model as it is compared, to tell a recorded
    /// resume that had nothing to resume there, which a replay skips,
    /// from one it should have applied.
    #[must_use]
    pub fn compare(&self, replayed_log: &[RuntimeRecordV1]) -> FollowReport {
        let chosen: HashSet<&RunId> = self.runs.iter().collect();
        // Effects are attributed through the commits that asked for them.
        let mut effect_runs = std::collections::HashMap::new();
        let mut followed = 0;
        let mut resumes_skipped = 0;
        let mut difference = None;
        // The replay's store as each record finds it. If the log given
        // does not read as a store's whole log, nothing is taken as
        // skipped from there on.
        let mut store = Some(Model::genesis(self.genesis.clone()));
        for record in replayed_log {
            if let RuntimeRecordV1::ActivationCommitted(commit) = record {
                for intent in &commit.effect_intents {
                    effect_runs.insert(intent.id.clone(), intent.run_id.clone());
                }
            }
            let run = run_of(record, |effect| effect_runs.get(effect).cloned());
            let of_a_chosen_run = run.as_ref().is_some_and(|run| chosen.contains(run));
            // A recorded resume that had nothing to resume in the
            // replay's store was skipped there, with nothing written.
            while self.normalised.get(followed) != Some(&normalised(record))
                && self.skipped_in(store.as_ref(), followed)
            {
                followed += 1;
                resumes_skipped += 1;
            }
            if store
                .as_mut()
                .is_some_and(|store| store.apply(record).is_err())
            {
                store = None;
            }
            let next = self.normalised.get(followed) == Some(&normalised(record));
            // What was done to a node counts only where it is what the
            // recording has next. Anywhere else it is passed over, as a
            // record of a run that was not replayed is.
            if matches!(record, RuntimeRecordV1::NodeControlled { .. }) {
                if next {
                    followed += 1;
                }
                continue;
            }
            if !of_a_chosen_run {
                continue;
            }
            if next {
                followed += 1;
                continue;
            }
            difference = Some(Difference {
                position: followed,
                expected: self.records.get(followed).cloned(),
                found: Some(record.clone()),
            });
            break;
        }
        if difference.is_none() {
            while self.skipped_in(store.as_ref(), followed) {
                followed += 1;
                resumes_skipped += 1;
            }
        }
        // The replay wrote less than the recording has.
        if difference.is_none() && followed < self.records.len() {
            difference = Some(Difference {
                position: followed,
                expected: self.records.get(followed).cloned(),
                found: None,
            });
        }
        FollowReport {
            recorded: self.records.len(),
            followed,
            difference,
            host_changes: self.host_changes,
            host_controls: self.host_controls_from(followed),
            resumes_skipped,
        }
    }

    /// Whether the record at `position` is a resume that has nothing to
    /// resume in `store`, and so one a replay skips.
    fn skipped_in(&self, store: Option<&Model>, position: usize) -> bool {
        match (store, self.records.get(position)) {
            (Some(store), Some(record)) => nothing_to_resume(store, record),
            _ => false,
        }
    }
}

/// Whether a record is a resume of a node that has nothing to resume in
/// a store as it stands: the node is there, and is neither paused,
/// draining nor suspended.
///
/// A branch drops the host's pauses and drains at its branch point. So a
/// node that was paused before the point, and that the recording resumes
/// after it, is working on the branch already. A replay skips such a
/// resume: there is nothing to do and nothing to write.
pub(crate) fn nothing_to_resume(store: &Model, record: &RuntimeRecordV1) -> bool {
    match record {
        RuntimeRecordV1::NodeControlled {
            node_id,
            control: NodeControl::Resume,
            ..
        } => {
            store.structure().nodes.contains_key(node_id)
                && store.host_hold(node_id) == HostHold::Open
                && store.suspension(node_id).is_none()
        }
        _ => false,
    }
}

/// Where a replay first differed from its recording.
#[derive(Debug, Clone, PartialEq)]
pub struct Difference {
    /// How many of the recording's records had been matched before this.
    pub position: usize,
    /// What the recording has at that position. `None` if it had ended.
    pub expected: Option<RuntimeRecordV1>,
    /// What the replay wrote instead. `None` if it wrote nothing more, or
    /// could not take the recorded step in the time it was given.
    pub found: Option<RuntimeRecordV1>,
}

/// How far a replay followed its recording.
#[derive(Debug, Clone, PartialEq)]
pub struct FollowReport {
    /// Records in the recording.
    pub recorded: usize,
    /// How many of them the replay got past, in order, from the start:
    /// those it matched, and the resumes it skipped.
    pub followed: usize,
    pub difference: Option<Difference>,
    /// Structural changes the host made during the recording. A replay
    /// does not repeat them; if this is not nought, that is why the
    /// replay differs.
    pub host_changes: usize,
    /// Times the host paused, drained or resumed a node, or cancelled a
    /// run, during the recording, that the replay did not apply. A
    /// replay applies each where the recording has it for as long as it
    /// is following. It applies none once following has ended, and
    /// never a cancel of a run that is not being replayed.
    pub host_controls: usize,
    /// Resumes in the recording that the replay skipped, because the
    /// node had nothing to resume in the replay's store: it was neither
    /// paused, draining nor suspended there. The replay wrote no record
    /// for these, and went on.
    pub resumes_skipped: usize,
}

impl FollowReport {
    /// Whether the replay gave the same records as the recording, from
    /// the first to the last, but for resumes that had nothing to resume
    /// in the replay's store. Those are skipped, and counted in
    /// `resumes_skipped`.
    #[must_use]
    pub fn reproduced(&self) -> bool {
        self.difference.is_none() && self.followed == self.recorded
    }
}

impl std::fmt::Display for FollowReport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.reproduced() {
            write!(f, "reproduced all {} records", self.recorded)?;
            if self.resumes_skipped > 0 {
                write!(
                    f,
                    ", but for {} resume(s) of a node that had nothing to resume here, which it skipped",
                    self.resumes_skipped
                )?;
            }
            return Ok(());
        }
        write!(
            f,
            "matched {} of {} records, then differed",
            self.followed, self.recorded
        )?;
        if self.host_changes > 0 {
            write!(
                f,
                "; the host changed the structure {} time(s) during the recording, which a replay does not repeat",
                self.host_changes
            )?;
        }
        if self.host_controls > 0 {
            write!(
                f,
                "; the host paused, drained or resumed a node, or cancelled a run, {} time(s) during the recording that the replay did not apply",
                self.host_controls
            )?;
        }
        Ok(())
    }
}

/// What a replay did.
#[derive(Debug, Clone, PartialEq)]
pub struct ReplayReport {
    pub follow: FollowReport,
    /// How each chosen run ended on the replay, in the order sent.
    pub runs: Vec<(RunId, RunStatus)>,
}

#[derive(Debug, thiserror::Error)]
pub enum ReplayError {
    #[error("this kernel was not started to replay anything")]
    NotReplaying,
    #[error(
        "gave up after {waited:?} waiting for {} to end; {} outside message(s) were not sent",
        .waiting_on.iter().map(ToString::to_string).collect::<Vec<_>>().join(", "),
        .unsent.len()
    )]
    TimedOut {
        /// The runs the replay was waiting on.
        waiting_on: Vec<RunId>,
        /// How long the replay had been waiting for them. Nothing had
        /// been written for the last of that, as long as its wait.
        waited: Duration,
        /// The chosen runs whose outside messages were never sent.
        unsent: Vec<RunId>,
    },
    #[error(transparent)]
    Kernel(#[from] KernelError),
}

/// How a kernel is to replay a recording.
#[derive(Debug, Clone)]
pub struct ReplayOptions {
    /// Follow the recorded order until the replay first differs from it.
    pub follow: bool,
    /// How long to go on waiting, with no record written, for the runs
    /// the replay is waiting on.
    pub wait: Duration,
}

impl Default for ReplayOptions {
    fn default() -> Self {
        Self {
            follow: true,
            wait: DEFAULT_REPLAY_WAIT,
        }
    }
}

/// The replay a kernel is carrying out. Lives under the kernel's lock.
pub(crate) struct ReplayState {
    recording: Recording,
    chosen: HashSet<RunId>,
    /// How many of the recording's records have been matched, or
    /// skipped as a resume with nothing to resume.
    cursor: usize,
    /// How many of those were skipped.
    resumes_skipped: usize,
    following: bool,
    difference: Option<Difference>,
    pub wait: Duration,
    /// Whether a call the recording completed reuses that result.
    reuse: bool,
    /// Adapters the host supplied for use on this branch in place of the
    /// registered ones.
    stand_ins: EffectAdapterRegistry,
}

impl ReplayState {
    pub fn new(recording: Recording, options: &ReplayOptions) -> Self {
        Self {
            chosen: recording.runs.iter().cloned().collect(),
            recording,
            cursor: 0,
            resumes_skipped: 0,
            following: options.follow,
            difference: None,
            wait: options.wait,
            reuse: false,
            stand_ins: EffectAdapterRegistry::default(),
        }
    }

    /// Replay on a branch: say whether recorded results are reused, and
    /// give the stand-ins the host supplied.
    #[must_use]
    pub fn on_branch(mut self, reuse: bool, stand_ins: EffectAdapterRegistry) -> Self {
        self.reuse = reuse;
        self.stand_ins = stand_ins;
        self
    }

    /// The recorded result this attempt at a call reuses, if reuse is on
    /// and the recording has one for the same attempt at the same call:
    /// the same run, node, adapter, operation and input, and the same
    /// place among such calls. A recorded time-out is reused only by a
    /// call with the same deadline.
    pub fn reusable(
        &self,
        intent: &EffectIntent,
        ordinal: u64,
        attempt: u32,
    ) -> Option<RecordedResult> {
        if !self.reuse {
            return None;
        }
        self.recording
            .results
            .get(&(call_key(intent), ordinal, attempt))
            .filter(|recorded| recorded.answers(intent.deadline_ms))
            .cloned()
    }

    /// The stand-in the host supplied for an adapter, if it supplied one.
    pub fn stand_in(&self, adapter: &str) -> Option<Arc<dyn DurableEffectAdapter>> {
        self.stand_ins.get(adapter)
    }

    pub fn recording(&self) -> &Recording {
        &self.recording
    }

    pub fn is_following(&self) -> bool {
        self.following
    }

    /// Whether the recording is still being followed: it has not been
    /// differed from, and has not been followed to its end.
    pub fn still_following(&self) -> bool {
        self.following && self.cursor < self.recording.records.len()
    }

    /// The record the recording has next, while following.
    fn expecting(&self) -> Option<&RuntimeRecordV1> {
        if self.following {
            self.recording.records.get(self.cursor)
        } else {
            None
        }
    }

    /// Whether a step is free of the recording: nothing is being
    /// followed, the recording has been followed to its end, or the step
    /// belongs to a run that is not being replayed.
    fn free(&self, run: &RunId) -> bool {
        !self.following || self.cursor >= self.recording.records.len() || !self.chosen.contains(run)
    }

    /// Whether a run's steps are being held to the recording just now.
    pub fn follows(&self, run: &RunId) -> bool {
        !self.free(run)
    }

    /// Whether the activation that would handle `message` may start now.
    pub fn may_start(&self, message: &DurableMessage) -> bool {
        if self.free(&message.run_id) {
            return true;
        }
        match self.expecting() {
            Some(RuntimeRecordV1::ActivationCommitted(commit)) => {
                commit.input_message_id == message.id
            }
            // The recorded handler failed, or the message belonged to a
            // run that had been stopped.
            Some(RuntimeRecordV1::MessageDeadLettered { message_id, .. }) => {
                *message_id == message.id
            }
            // The recorded run was stopped here, by whichever of its
            // steps came next.
            Some(RuntimeRecordV1::RunStopped { run_id, .. }) => *run_id == message.run_id,
            _ => false,
        }
    }

    pub fn may_dispatch(&self, intent: &EffectIntent) -> bool {
        if self.free(&intent.run_id) {
            return true;
        }
        match self.expecting() {
            Some(RuntimeRecordV1::EffectDispatched { effect_id, .. }) => *effect_id == intent.id,
            Some(RuntimeRecordV1::RunStopped { run_id, .. }) => *run_id == intent.run_id,
            _ => false,
        }
    }

    pub fn may_complete(&self, intent: &EffectIntent) -> bool {
        if self.free(&intent.run_id) {
            return true;
        }
        // An attempt is settled by the record that completes its
        // effect, or by the record that says it failed and another will
        // follow.
        matches!(
            self.expecting(),
            Some(
                RuntimeRecordV1::EffectCompleted { effect_id, .. }
                | RuntimeRecordV1::EffectAttemptFailed { effect_id, .. }
            ) if *effect_id == intent.id
        )
    }

    pub fn may_submit(&self, pending: &PendingRequest) -> bool {
        if self.free(&pending.run_id) {
            return true;
        }
        match self.expecting() {
            Some(RuntimeRecordV1::StructureChanged(change)) => change
                .cause
                .as_ref()
                .is_some_and(|cause| cause.request_id == pending.request.id),
            Some(RuntimeRecordV1::ChangeRefused { request_id, .. }) => {
                *request_id == pending.request.id
            }
            _ => false,
        }
    }

    pub fn may_send(&self, run: &RunId) -> bool {
        if self.free(run) {
            return true;
        }
        matches!(
            self.expecting(),
            Some(
                RuntimeRecordV1::RunStarted { message, .. }
                | RuntimeRecordV1::QueueFullNoticed { message, .. }
                | RuntimeRecordV1::ScheduleFired { message, .. }
                | RuntimeRecordV1::SuspensionNoticed { message, .. }
                | RuntimeRecordV1::MessageResent { message, .. }
            ) if message.run_id == *run
        )
    }

    /// Whether the recording gives up the send of this message next.
    /// While a recording is followed a send is given up there, and
    /// nowhere else: the clock is not consulted.
    pub fn expects_give_up(&self, message: &MessageId) -> bool {
        matches!(
            self.expecting(),
            Some(RuntimeRecordV1::SendGivenUp { message_id, .. }) if message_id == message
        )
    }

    /// Whether the recording lets the hold on this item run out next.
    /// While a recording is followed a hold expires there, and nowhere
    /// else: the clock is not consulted.
    pub fn expects_hold_expiry(&self, item: &MessageId) -> bool {
        matches!(
            self.expecting(),
            Some(RuntimeRecordV1::HoldExpired { message_id, .. }) if message_id == item
        )
    }

    /// Whether word that a timed-out call came back late may be written
    /// now: the call that was this attempt at this effect. Two attempts
    /// at one effect may both have come back late, and each is written
    /// in its own place.
    pub fn may_note_late(&self, intent: &EffectIntent, attempt: u32) -> bool {
        if self.free(&intent.run_id) {
            return true;
        }
        matches!(
            self.expecting(),
            Some(RuntimeRecordV1::EffectReturnedLate { effect_id, attempt: recorded, .. })
                if *effect_id == intent.id && *recorded == attempt
        )
    }

    /// Whether the recording's next step cannot be taken here, and no
    /// record would ever show it.
    ///
    /// The recording says, by its order, what each node had in hand and
    /// which sends were waiting. Here that can differ with no record
    /// differing: a change that gave a node fewer seats leaves a message
    /// queued that the recording handles next, and one that gave it more
    /// room lets in a send the recording gives up next. Following would
    /// wait for ever. So this counts as a difference.
    ///
    /// `running` are the nodes with an activation in progress.
    pub fn stalled(&self, model: &Model, running: &HashSet<String>) -> bool {
        // A message that is queued or waiting to leave cannot be
        // handled. Nor can one in the hand of a node that is not
        // working here, unless the node is handling something this
        // moment: a node that was stopped while its handler ran still
        // commits what that handler did, and this is looked at again
        // when it has.
        let not_in_hand = |id: &MessageId| match model.place_of(id) {
            Some((_, Place::Queued | Place::WaitingToLeave)) => true,
            Some((node, Place::Ready)) => !model.works(node) && !running.contains(node),
            None => false,
        };
        match self.expecting() {
            Some(RuntimeRecordV1::ActivationCommitted(commit)) => {
                not_in_hand(&commit.input_message_id)
            }
            Some(RuntimeRecordV1::MessageDeadLettered {
                message_id,
                cause: DeadLetterCause::HandlerFailed,
                ..
            }) => not_in_hand(message_id),
            Some(RuntimeRecordV1::SendGivenUp { message_id, .. }) => {
                !matches!(model.place_of(message_id), Some((_, Place::WaitingToLeave)))
            }
            // The recording lets a hold run out that is not a hold here.
            Some(RuntimeRecordV1::HoldExpired {
                message_id,
                node_id,
                ..
            }) => !model
                .seats(node_id)
                .iter()
                .any(|seat| seat.item == *message_id && seat.held),
            _ => false,
        }
    }

    /// A record has been written. If it belongs to a chosen run, it must
    /// be the one the recording has next; if it is not, following ends
    /// here.
    pub fn observe(&mut self, record: &RuntimeRecordV1, run: Option<&RunId>) {
        if !self.following {
            return;
        }
        let next = self.recording.normalised.get(self.cursor) == Some(&normalised(record));
        // What is done to a node belongs to no run. It counts here only
        // where it is what the recording has next: then it is the
        // recorded pause, drain or resume, applied. Any other is passed
        // over, as a record of a run that is not being replayed is.
        if matches!(record, RuntimeRecordV1::NodeControlled { .. }) {
            if next {
                self.cursor += 1;
            }
            return;
        }
        if !run.is_some_and(|run| self.chosen.contains(run)) {
            return;
        }
        if next {
            self.cursor += 1;
            return;
        }
        self.differed(Some(record.clone()));
    }

    /// The host's pause, drain, resume or cancel that the recording has
    /// next, while following. The kernel applies it before any other
    /// step is taken.
    pub fn control_due(&self) -> Option<&RuntimeRecordV1> {
        self.expecting().filter(|record| is_host_control(record))
    }

    /// Pass over the resume the recording has next, if `store` has
    /// nothing for it to resume. Nothing is written for it, and
    /// following goes on. Returns whether it was passed over.
    pub fn skip_resume_with_nothing_to_resume(&mut self, store: &Model) -> bool {
        let skip = self
            .control_due()
            .is_some_and(|due| nothing_to_resume(store, due));
        if skip {
            self.cursor += 1;
            self.resumes_skipped += 1;
        }
        skip
    }

    /// How many of the recording's records have been matched or skipped.
    pub fn followed(&self) -> usize {
        self.cursor
    }

    /// Stop following and note where. `found` is what was written in
    /// place of the recorded record, if anything was.
    pub fn differed(&mut self, found: Option<RuntimeRecordV1>) {
        if !self.following {
            return;
        }
        self.following = false;
        self.difference = Some(Difference {
            position: self.cursor,
            expected: self.recording.records.get(self.cursor).cloned(),
            found,
        });
    }

    pub fn report(&self) -> FollowReport {
        FollowReport {
            recorded: self.recording.records.len(),
            followed: self.cursor,
            difference: self.difference.clone(),
            host_changes: self.recording.host_changes,
            host_controls: self.recording.host_controls_from(self.cursor),
            resumes_skipped: self.resumes_skipped,
        }
    }
}

/// Whether a record is something the host did to a node or a run that
/// is not a structural change: a pause, a drain, a resume or a cancel.
fn is_host_control(record: &RuntimeRecordV1) -> bool {
    matches!(
        record,
        RuntimeRecordV1::NodeControlled { .. } | RuntimeRecordV1::RunCancelled { .. }
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::structure::fixtures::two_seat_pipeline;
    use graphreact_persistence::{
        ActivationCommit, AttemptId, CorrelationId, EffectOutcome, MessageId, ReplayPolicy,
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
            payload: serde_json::json!({}),
            ttl: 0,
            created_at_ms: 5,
            direct: false,
        }
    }

    fn commit(
        input: &DurableMessage,
        emitted: Vec<DurableMessage>,
        effects: Vec<EffectIntent>,
    ) -> RuntimeRecordV1 {
        RuntimeRecordV1::ActivationCommitted(ActivationCommit {
            flow: graphreact_persistence::ActivationFlow::default(),
            run_id: input.run_id.clone(),
            attempt_id: input.attempt_id.clone(),
            input_message_id: input.id.clone(),
            state_writes: Vec::new(),
            emitted_messages: emitted,
            timers_scheduled: Vec::new(),
            timers_cancelled: Vec::new(),
            effect_intents: effects,
            artifacts: Vec::new(),
            resulting_status: RunStatus::Running,
            blocked_emits: Vec::new(),
            change_requests: Vec::new(),
            edge_responses: Vec::new(),
            scores: Vec::new(),
            refused_scores: Vec::new(),
        })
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
    fn a_resume_has_nothing_to_resume_only_at_a_node_that_is_there_and_is_not_stopped() {
        let control = |node: &str, control| RuntimeRecordV1::NodeControlled {
            node_id: node.into(),
            control,
            at_ms: 9,
        };
        let resume = |node: &str| control(node, NodeControl::Resume);
        let mut store = Model::genesis(two_seat_pipeline());
        // A node that is working has nothing to resume.
        assert!(nothing_to_resume(&store, &resume("builder")));
        // Only a resume is ever skipped.
        assert!(!nothing_to_resume(
            &store,
            &control("builder", NodeControl::Pause)
        ));
        assert!(!nothing_to_resume(
            &store,
            &control("builder", NodeControl::Drain)
        ));
        // A node that is not there is not a node with nothing to resume.
        assert!(!nothing_to_resume(&store, &resume("nobody")));
        // Paused, or draining, it has something to resume.
        store
            .apply(&control("builder", NodeControl::Pause))
            .unwrap();
        assert!(!nothing_to_resume(&store, &resume("builder")));
        store
            .apply(&control("builder", NodeControl::Drain))
            .unwrap();
        assert!(!nothing_to_resume(&store, &resume("builder")));
        store.apply(&resume("builder")).unwrap();
        assert!(nothing_to_resume(&store, &resume("builder")));
        // So has a node that is suspended, though the host has not
        // stopped it.
        let run = RunId::new();
        let brief = message(&run, "__ingress__", "builder");
        store
            .apply(&RuntimeRecordV1::RunStarted {
                message: brief.clone(),
                step_cap: 100,
            })
            .unwrap();
        store
            .apply(&RuntimeRecordV1::MessageDeadLettered {
                message_id: brief.id.clone(),
                run_id: run,
                node_id: "builder".into(),
                reason: "its handler failed".into(),
                resulting_status: RunStatus::Failed,
                dead_lettered_at_ms: 10,
                cause: DeadLetterCause::HandlerFailed,
                suspends_node: true,
            })
            .unwrap();
        assert_eq!(store.host_hold("builder"), HostHold::Open);
        assert!(store.suspension("builder").is_some());
        assert!(!nothing_to_resume(&store, &resume("builder")));
    }

    /// Two runs through the pipeline, each with one effect, interleaved:
    /// both briefs arrive, both effects are dispatched, and the second
    /// run's result comes back first.
    struct Scene {
        log: Vec<RuntimeRecordV1>,
        runs: [RunId; 2],
        briefs: [DurableMessage; 2],
        effects: [EffectIntent; 2],
        results: [DurableMessage; 2],
    }

    fn scene() -> Scene {
        let runs = [RunId::new(), RunId::new()];
        let briefs = [
            message(&runs[0], "__ingress__", "builder"),
            message(&runs[1], "__ingress__", "builder"),
        ];
        let effects = [effect(&briefs[0]), effect(&briefs[1])];
        let results = [
            message(&runs[0], "__effect__", "builder"),
            message(&runs[1], "__effect__", "builder"),
        ];
        let started = |brief: &DurableMessage| RuntimeRecordV1::RunStarted {
            message: brief.clone(),
            step_cap: 100,
        };
        let dispatched = |intent: &EffectIntent| RuntimeRecordV1::EffectDispatched {
            effect_id: intent.id.clone(),
            dispatched_at_ms: 9,
            source: EffectSource::Called,
            attempt: 1,
        };
        let completed =
            |intent: &EffectIntent, result: &DurableMessage| RuntimeRecordV1::EffectCompleted {
                effect_id: intent.id.clone(),
                outcome: EffectOutcome::Succeeded(serde_json::Value::Null),
                result_message: Some(result.clone()),
                completed_at_ms: 9,
                counters: std::collections::BTreeMap::new(),
                source: EffectSource::Called,
            };
        let log = vec![
            started(&briefs[0]),
            started(&briefs[1]),
            commit(&briefs[0], Vec::new(), vec![effects[0].clone()]),
            commit(&briefs[1], Vec::new(), vec![effects[1].clone()]),
            dispatched(&effects[0]),
            dispatched(&effects[1]),
            completed(&effects[1], &results[1]),
            completed(&effects[0], &results[0]),
            commit(&results[1], Vec::new(), Vec::new()),
            commit(&results[0], Vec::new(), Vec::new()),
        ];
        Scene {
            log,
            runs,
            briefs,
            effects,
            results,
        }
    }

    fn following(scene: &Scene) -> ReplayState {
        let recording = Recording::of(&two_seat_pipeline(), &scene.log, &scene.runs).unwrap();
        ReplayState::new(recording, &ReplayOptions::default())
    }

    #[test]
    fn a_recording_is_the_chosen_runs_records_from_where_the_first_began() {
        let scene = scene();
        // An earlier run that is not chosen, before the two that are.
        let earlier = RunId::new();
        let tick = message(&earlier, "__ingress__", "builder");
        let mut log = vec![
            RuntimeRecordV1::RunStarted {
                message: tick.clone(),
                step_cap: 100,
            },
            commit(&tick, Vec::new(), Vec::new()),
        ];
        log.extend(scene.log.iter().cloned());

        let recording =
            Recording::of(&two_seat_pipeline(), &log, &[scene.runs[1].clone()]).unwrap();
        // The second chosen run's outside message is the fourth record.
        assert_eq!(recording.position(), 3);
        assert_eq!(recording.runs(), &[scene.runs[1].clone()]);
        // Its outside message, its commit, a dispatch, a completion, and
        // the commit that handled the result: found through the effect.
        assert_eq!(recording.records().len(), 5);
        assert_eq!(recording.outside()[0].message, scene.briefs[1]);
        assert_eq!(recording.host_changes(), 0);

        assert!(matches!(
            Recording::of(&two_seat_pipeline(), &log, &[RunId::new()]),
            Err(RecordingError::UnknownRun(_))
        ));
        assert!(matches!(
            Recording::of(&two_seat_pipeline(), &log, &[]),
            Err(RecordingError::NoRuns)
        ));
    }

    #[test]
    fn while_following_only_the_recorded_next_step_may_be_taken() {
        let scene = scene();
        let mut replay = following(&scene);
        let [first, second] = &scene.runs;
        let step = |replay: &mut ReplayState, index: usize, run: &RunId| {
            replay.observe(&scene.log[index], Some(run));
            assert!(replay.is_following(), "differed at record {index}");
        };

        // Outside messages, in the order they arrived.
        assert!(replay.may_send(first));
        assert!(!replay.may_send(second));
        assert!(!replay.may_start(&scene.briefs[0]));
        step(&mut replay, 0, first);
        assert!(replay.may_send(second));
        step(&mut replay, 1, second);

        // Activations: the first brief, then the second.
        assert!(replay.may_start(&scene.briefs[0]));
        assert!(!replay.may_start(&scene.briefs[1]));
        assert!(!replay.may_dispatch(&scene.effects[0]));
        step(&mut replay, 2, first);
        assert!(replay.may_start(&scene.briefs[1]));
        step(&mut replay, 3, second);

        // Dispatches in the recorded order, and no result before both.
        assert!(replay.may_dispatch(&scene.effects[0]));
        assert!(!replay.may_dispatch(&scene.effects[1]));
        assert!(!replay.may_complete(&scene.effects[0]));
        step(&mut replay, 4, first);
        assert!(replay.may_dispatch(&scene.effects[1]));
        step(&mut replay, 5, second);

        // The second run's result came back first in the recording, so it
        // goes first here, however soon the first run's is ready.
        assert!(replay.may_complete(&scene.effects[1]));
        assert!(!replay.may_complete(&scene.effects[0]));
        step(&mut replay, 6, second);
        assert!(replay.may_complete(&scene.effects[0]));
        step(&mut replay, 7, first);

        assert!(replay.may_start(&scene.results[1]));
        assert!(!replay.may_start(&scene.results[0]));
        step(&mut replay, 8, second);
        step(&mut replay, 9, first);
        assert!(replay.report().reproduced());

        // A run that is not being replayed is never held back.
        let other = RunId::new();
        assert!(following(&scene).may_start(&message(&other, "__ingress__", "builder")));
        assert!(following(&scene).may_send(&other));
    }

    #[test]
    fn following_ends_at_the_first_record_that_differs_and_says_where() {
        let scene = scene();
        let mut replay = following(&scene);
        replay.observe(&scene.log[0], Some(&scene.runs[0]));
        replay.observe(&scene.log[1], Some(&scene.runs[1]));

        // A clock stamp may differ, and so may how an effect was settled.
        let mut later = scene.log[0].clone();
        if let RuntimeRecordV1::RunStarted { message, .. } = &mut later {
            message.created_at_ms += 1_000;
        }
        assert_ne!(later, scene.log[0]);
        assert_eq!(normalised(&later), normalised(&scene.log[0]));
        let reused = RuntimeRecordV1::EffectDispatched {
            effect_id: scene.effects[0].id.clone(),
            dispatched_at_ms: 12_345,
            source: EffectSource::Reused,
            attempt: 1,
        };
        assert_eq!(normalised(&reused), normalised(&scene.log[4]));

        // A record of a run that is not being replayed is passed over.
        let other = RunId::new();
        replay.observe(&scene.log[9], Some(&other));
        replay.observe(&scene.log[9], None);
        assert!(replay.is_following());

        // The wrong record for a replayed run ends the following.
        replay.observe(&scene.log[3], Some(&scene.runs[1]));
        assert!(!replay.is_following());
        let report = replay.report();
        assert_eq!(report.followed, 2);
        let difference = report.difference.unwrap();
        assert_eq!(difference.position, 2);
        assert_eq!(difference.expected, Some(scene.log[2].clone()));
        assert_eq!(difference.found, Some(scene.log[3].clone()));

        // From then on nothing is held back, and the first difference
        // stays the one reported.
        assert!(replay.may_start(&scene.results[0]));
        assert!(replay.may_complete(&scene.effects[0]));
        replay.observe(&scene.log[4], Some(&scene.runs[0]));
        assert_eq!(replay.report().difference.unwrap().position, 2);

        // Writing more for a replayed run than the recording holds is a
        // difference too.
        let mut whole = following(&scene);
        for (index, record) in scene.log.iter().enumerate() {
            // Records 0, 2, 4, 7 and 9 belong to the first run.
            let run = usize::from(![0, 2, 4, 7, 9].contains(&index));
            whole.observe(record, Some(&scene.runs[run]));
        }
        assert!(whole.report().reproduced());
        whole.observe(&scene.log[9], Some(&scene.runs[0]));
        let extra = whole.report().difference.unwrap();
        assert_eq!(extra.position, scene.log.len());
        assert_eq!(extra.expected, None);
    }

    #[test]
    fn a_recorded_step_that_needs_a_message_still_queued_here_cannot_be_taken() {
        // Recorded with two seats: the second brief is in hand, and its
        // handler fails, while the first is still in hand.
        let runs = [RunId::new(), RunId::new()];
        let briefs = [
            message(&runs[0], "__ingress__", "builder"),
            message(&runs[1], "__ingress__", "builder"),
        ];
        let started = |brief: &DurableMessage| RuntimeRecordV1::RunStarted {
            message: brief.clone(),
            step_cap: 100,
        };
        let failed = |brief: &DurableMessage| RuntimeRecordV1::MessageDeadLettered {
            message_id: brief.id.clone(),
            run_id: brief.run_id.clone(),
            node_id: "builder".into(),
            reason: "handler failed".into(),
            resulting_status: RunStatus::Failed,
            dead_lettered_at_ms: 9,
            cause: DeadLetterCause::HandlerFailed,
            suspends_node: false,
        };
        let log = vec![
            started(&briefs[0]),
            started(&briefs[1]),
            failed(&briefs[1]),
            failed(&briefs[0]),
        ];
        let recording = Recording::of(&two_seat_pipeline(), &log, &runs).unwrap();
        let mut replay = ReplayState::new(recording, &ReplayOptions::default());

        // Replayed where the builder has one seat.
        let mut here = Model::genesis(crate::structure::fixtures::pipeline());
        for record in &log[..2] {
            assert!(!replay.stalled(&here, &HashSet::new()));
            here.apply(record).unwrap();
            replay.observe(record, run_of(record, |_| None).as_ref());
        }
        // The recording fails the second brief next. Here it is queued
        // behind the first, so that step cannot be taken.
        assert_eq!(
            here.place_of(&briefs[1].id),
            Some(("builder", Place::Queued))
        );
        assert!(replay.stalled(&here, &HashSet::new()));
        // Where it is in hand, the step can be taken.
        let mut roomy = Model::genesis(two_seat_pipeline());
        for record in &log[..2] {
            roomy.apply(record).unwrap();
        }
        assert!(!replay.stalled(&roomy, &HashSet::new()));
    }

    #[test]
    fn only_a_result_the_node_saw_can_be_reused() {
        let scene = scene();
        let reusable = |log: &[RuntimeRecordV1]| {
            Recording::of(&two_seat_pipeline(), log, &scene.runs)
                .unwrap()
                .reusable_results()
        };
        // Both runs' calls came back with a result.
        assert_eq!(reusable(&scene.log), 2);

        // A call held back as not available on a branch gave the node no
        // result of the call, so a branch of that branch has nothing to
        // reuse for it. A stand-in's answer, or a reused one, is a result.
        let mut log = scene.log.clone();
        for (index, how, expected) in [
            (7, EffectSource::NotAvailable, 1),
            (7, EffectSource::StandIn, 2),
            (7, EffectSource::Reused, 2),
        ] {
            if let RuntimeRecordV1::EffectCompleted { source, .. } = &mut log[index] {
                *source = how;
            }
            assert_eq!(reusable(&log), expected, "{how:?}");
        }

        // An effect that ended indeterminate was never seen by the node.
        let mut log = scene.log.clone();
        log[6] = RuntimeRecordV1::EffectCompleted {
            effect_id: scene.effects[1].id.clone(),
            outcome: EffectOutcome::Indeterminate,
            result_message: None,
            completed_at_ms: 9,
            counters: BTreeMap::new(),
            source: EffectSource::Called,
        };
        log.truncate(8);
        assert_eq!(reusable(&log), 1);

        // The same call in two runs is two calls: each run reuses its own.
        let key_of = |index: usize| call_key(&scene.effects[index]);
        assert_ne!(key_of(0), key_of(1));
        let mut same_run = scene.effects[1].clone();
        same_run.run_id = scene.effects[0].run_id.clone();
        assert_eq!(call_key(&same_run), key_of(0));
        let mut other_input = scene.effects[0].clone();
        other_input.input = serde_json::json!({"n": 2});
        assert_ne!(call_key(&other_input), key_of(0));
    }

    #[test]
    fn a_replay_waits_by_default_as_long_as_a_send_may_and_a_margin() {
        assert_eq!(
            DEFAULT_REPLAY_WAIT,
            DEFAULT_SEND_DEADLINE.max(DEFAULT_EFFECT_DEADLINE) + REPLAY_WAIT_MARGIN
        );
        assert!(DEFAULT_REPLAY_WAIT > DEFAULT_SEND_DEADLINE);
        assert!(DEFAULT_REPLAY_WAIT > DEFAULT_EFFECT_DEADLINE);
        // Whichever of the two deadlines is the longer is the one that
        // counts. Today they are the same, so this is checked apart.
        assert_eq!(longer(3, 7), 7);
        assert_eq!(longer(7, 3), 7);
        assert!(REPLAY_WAIT_MARGIN > Duration::ZERO);
        assert_eq!(ReplayOptions::default().wait, DEFAULT_REPLAY_WAIT);
    }

    #[test]
    fn a_time_out_answers_only_a_call_with_the_deadline_it_had() {
        let timed_out = RecordedResult {
            outcome: EffectOutcome::Failed {
                code: TIMED_OUT.into(),
                message: "no answer within 60 ms".into(),
            },
            counters: BTreeMap::new(),
            late: None,
            deadline_ms: Some(60),
        };
        assert!(timed_out.answers(Some(60)));
        assert!(!timed_out.answers(Some(61)), "a longer deadline");
        assert!(!timed_out.answers(Some(59)), "a shorter one");
        assert!(!timed_out.answers(None), "no deadline at all");

        // Any other result is the call's own answer, whatever deadline
        // the call is given.
        for outcome in [
            EffectOutcome::Succeeded(serde_json::json!({"ok": true})),
            EffectOutcome::Failed {
                code: "adapter_error".into(),
                message: "refused".into(),
            },
        ] {
            let other = RecordedResult {
                outcome,
                ..timed_out.clone()
            };
            assert!(other.answers(Some(5)) && other.answers(None));
        }

        // The deadline is no part of what identifies the call, so calls
        // still line up one for one with the recording's.
        let scene = scene();
        let mut hurried = scene.effects[0].clone();
        hurried.deadline_ms = Some(5);
        assert_eq!(call_key(&hurried), call_key(&scene.effects[0]));
    }
}
