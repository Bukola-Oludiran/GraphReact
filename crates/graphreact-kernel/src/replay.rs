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

use std::collections::HashSet;
use std::time::Duration;

use graphreact_persistence::{
    DurableMessage, EffectId, EffectIntent, EffectSource, RunId, RunStatus, RuntimeRecordV1,
};

use crate::kernel::KernelError;
use crate::model::{Model, ModelError, PendingRequest};
use crate::structure::Structure;

/// How long a replay waits, unless told otherwise, for the runs it is
/// waiting on before it gives up.
///
/// A run that keeps taking steps ends at its cap, and a reused call
/// returns at once. What can hold a run open without a step is a call
/// that never returns, and nothing stops such a call. This bounds how
/// long a replay waits for one.
pub const DEFAULT_REPLAY_WAIT: Duration = Duration::from_secs(300);

/// The run a record belongs to, if it belongs to one. `run_of_effect`
/// answers for the two records that name only an effect.
pub(crate) fn run_of(
    record: &RuntimeRecordV1,
    run_of_effect: impl Fn(&EffectId) -> Option<RunId>,
) -> Option<RunId> {
    match record {
        RuntimeRecordV1::RunStarted { message, .. } => Some(message.run_id.clone()),
        RuntimeRecordV1::ActivationCommitted(commit) => Some(commit.run_id.clone()),
        RuntimeRecordV1::EffectDispatched { effect_id, .. }
        | RuntimeRecordV1::EffectCompleted { effect_id, .. } => run_of_effect(effect_id),
        RuntimeRecordV1::MessageDeadLettered { run_id, .. }
        | RuntimeRecordV1::ChangeRefused { run_id, .. }
        | RuntimeRecordV1::RunStopped { run_id, .. } => Some(run_id.clone()),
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
        RuntimeRecordV1::RunStarted { message, .. } => unstamp(message),
        RuntimeRecordV1::ActivationCommitted(commit) => {
            commit.emitted_messages.iter_mut().for_each(unstamp);
            for score in &mut commit.scores {
                score.scored_at_ms = 0;
            }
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
    /// The chosen runs that had already ended when this message arrived in
    /// the recording. On a replay it is not sent until they have ended
    /// there too.
    pub after: Vec<RunId>,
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
    runs: Vec<RunId>,
    position: u64,
    records: Vec<RuntimeRecordV1>,
    normalised: Vec<RuntimeRecordV1>,
    outside: Vec<Outside>,
    host_changes: usize,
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
        for (index, record) in log.iter().enumerate() {
            let run = run_of(record, |effect| {
                model
                    .pending_effects()
                    .get(effect)
                    .map(|pending| pending.intent.run_id.clone())
            });
            if run.as_ref().is_some_and(|run| chosen.contains(run)) {
                if let RuntimeRecordV1::RunStarted { message, step_cap } = record {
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
                    outside.push(Outside {
                        message: message.clone(),
                        step_cap: *step_cap,
                        after,
                    });
                }
                records.push(record.clone());
                host_changes = host_changes_seen;
            } else if position.is_some()
                && matches!(record, RuntimeRecordV1::StructureChanged(change) if change.cause.is_none())
            {
                host_changes_seen += 1;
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
        })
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

    /// Compare a replay's log with this recording, record by record,
    /// without running anything.
    ///
    /// Only the chosen runs' records are compared, and clock stamps and
    /// how each effect was settled are set aside.
    #[must_use]
    pub fn compare(&self, replayed_log: &[RuntimeRecordV1]) -> FollowReport {
        let chosen: HashSet<&RunId> = self.runs.iter().collect();
        // Effects are attributed through the commits that asked for them.
        let mut effect_runs = std::collections::HashMap::new();
        let mut replayed = Vec::new();
        for record in replayed_log {
            if let RuntimeRecordV1::ActivationCommitted(commit) = record {
                for intent in &commit.effect_intents {
                    effect_runs.insert(intent.id.clone(), intent.run_id.clone());
                }
            }
            let run = run_of(record, |effect| effect_runs.get(effect).cloned());
            if run.as_ref().is_some_and(|run| chosen.contains(run)) {
                replayed.push(record);
            }
        }
        let mut report = FollowReport {
            recorded: self.records.len(),
            followed: 0,
            difference: None,
            host_changes: self.host_changes,
        };
        for index in 0..self.records.len().max(replayed.len()) {
            let expected = self.normalised.get(index);
            let found = replayed.get(index).map(|record| normalised(record));
            if expected == found.as_ref() {
                report.followed += 1;
                continue;
            }
            report.difference = Some(Difference {
                position: index,
                expected: self.records.get(index).cloned(),
                found: replayed.get(index).map(|record| (*record).clone()),
            });
            break;
        }
        report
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
    /// How many of them the replay matched, in order, from the start.
    pub followed: usize,
    pub difference: Option<Difference>,
    /// Structural changes the host made during the recording. A replay
    /// does not repeat them; if this is not nought, that is why the
    /// replay differs.
    pub host_changes: usize,
}

impl FollowReport {
    /// Whether the replay gave the same records as the recording, from
    /// the first to the last.
    #[must_use]
    pub fn reproduced(&self) -> bool {
        self.difference.is_none() && self.followed == self.recorded
    }
}

impl std::fmt::Display for FollowReport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.reproduced() {
            return write!(f, "reproduced all {} records", self.recorded);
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
    /// How long to wait for the runs the replay is waiting on.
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
    /// How many of the recording's records have been matched.
    cursor: usize,
    following: bool,
    difference: Option<Difference>,
    pub wait: Duration,
}

impl ReplayState {
    pub fn new(recording: Recording, options: &ReplayOptions) -> Self {
        Self {
            chosen: recording.runs.iter().cloned().collect(),
            recording,
            cursor: 0,
            following: options.follow,
            difference: None,
            wait: options.wait,
        }
    }

    pub fn recording(&self) -> &Recording {
        &self.recording
    }

    pub fn is_following(&self) -> bool {
        self.following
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
        matches!(
            self.expecting(),
            Some(RuntimeRecordV1::EffectCompleted { effect_id, .. }) if *effect_id == intent.id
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
            Some(RuntimeRecordV1::RunStarted { message, .. }) if message.run_id == *run
        )
    }

    /// A record has been written. If it belongs to a chosen run, it must
    /// be the one the recording has next; if it is not, following ends
    /// here.
    pub fn observe(&mut self, record: &RuntimeRecordV1, run: Option<&RunId>) {
        if !self.following || !run.is_some_and(|run| self.chosen.contains(run)) {
            return;
        }
        if self.recording.normalised.get(self.cursor) == Some(&normalised(record)) {
            self.cursor += 1;
            return;
        }
        self.differed(Some(record.clone()));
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
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::structure::fixtures::pipeline;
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
        let recording = Recording::of(&pipeline(), &scene.log, &scene.runs).unwrap();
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

        let recording = Recording::of(&pipeline(), &log, &[scene.runs[1].clone()]).unwrap();
        // The second chosen run's outside message is the fourth record.
        assert_eq!(recording.position(), 3);
        assert_eq!(recording.runs(), &[scene.runs[1].clone()]);
        // Its outside message, its commit, a dispatch, a completion, and
        // the commit that handled the result: found through the effect.
        assert_eq!(recording.records().len(), 5);
        assert_eq!(recording.outside()[0].message, scene.briefs[1]);
        assert_eq!(recording.host_changes(), 0);

        assert!(matches!(
            Recording::of(&pipeline(), &log, &[RunId::new()]),
            Err(RecordingError::UnknownRun(_))
        ));
        assert!(matches!(
            Recording::of(&pipeline(), &log, &[]),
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
}
