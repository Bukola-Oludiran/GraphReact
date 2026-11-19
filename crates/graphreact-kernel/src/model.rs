//! Everything the kernel knows, as a fold over the log.
//!
//! [`Model::apply`] is the only way this state changes. The live kernel
//! appends a record and then applies it; recovery applies the same records
//! from the start. There is no state the log does not see.

use std::collections::{BTreeMap, HashMap, VecDeque};
use std::sync::Arc;

use graphreact_persistence::{
    DeploymentDigest, DurableMessage, EffectId, EffectIntent, EffectOutcome, MessageId, RunId,
    RunStatus, RuntimeRecordV1, StructureChange,
};

use crate::changeset::{apply_ops, Changeset, Op, PlanError};
use crate::structure::Structure;

/// The first structure is version 1. It has no change record.
pub const GENESIS_VERSION: u64 = 1;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VersionEntry {
    pub version: u64,
    pub digest: DeploymentDigest,
    pub author: String,
    pub reason: String,
    /// The version this one took back, if it was a revert.
    pub reverts: Option<u64>,
    /// The changeset that undoes this version. Empty for the first.
    pub inverse: Changeset,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeadLetter {
    pub message_id: MessageId,
    pub run_id: RunId,
    pub node_id: String,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PendingEffect {
    pub intent: EffectIntent,
    /// Whether a dispatch record is in the log. If it is, the adapter may
    /// already have been called.
    pub dispatched: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct RunState {
    /// Messages of this run sitting in mailboxes.
    messages: u64,
    /// Effects of this run without a completion record.
    effects: u64,
    /// The worst thing that has happened in the run so far.
    worst: RunStatus,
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

#[derive(Debug)]
pub struct Model {
    structure: Arc<Structure>,
    history: Vec<VersionEntry>,
    state: HashMap<String, BTreeMap<String, serde_json::Value>>,
    mailboxes: BTreeMap<String, VecDeque<DurableMessage>>,
    /// Which mailbox each undelivered message is in.
    location: HashMap<MessageId, String>,
    effects: BTreeMap<EffectId, PendingEffect>,
    runs: HashMap<RunId, RunState>,
    ended_runs: HashMap<RunId, RunStatus>,
    dead_letters: Vec<DeadLetter>,
}

impl Model {
    #[must_use]
    pub fn genesis(structure: Structure) -> Self {
        let digest = structure.digest();
        Self {
            structure: Arc::new(structure),
            history: vec![VersionEntry {
                version: GENESIS_VERSION,
                digest,
                author: String::new(),
                reason: "first structure".into(),
                reverts: None,
                inverse: Changeset::new(),
            }],
            state: HashMap::new(),
            mailboxes: BTreeMap::new(),
            location: HashMap::new(),
            effects: BTreeMap::new(),
            runs: HashMap::new(),
            ended_runs: HashMap::new(),
            dead_letters: Vec::new(),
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

    #[must_use]
    pub fn mailbox(&self, node: &str) -> Option<&VecDeque<DurableMessage>> {
        self.mailboxes.get(node)
    }

    /// Ids of nodes that have mail waiting, whether or not they exist.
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

    #[must_use]
    pub fn dead_letters(&self) -> &[DeadLetter] {
        &self.dead_letters
    }

    /// A run's status, or `None` if no record mentions it.
    #[must_use]
    pub fn run_status(&self, run: &RunId) -> Option<RunStatus> {
        if let Some(status) = self.ended_runs.get(run) {
            return Some(*status);
        }
        self.runs.get(run).map(|state| {
            if state.messages == 0 {
                RunStatus::WaitingEffect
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
        let state = self.runs.get(run).copied().unwrap_or(RunState {
            messages: 0,
            effects: 0,
            worst: RunStatus::Succeeded,
        });
        let messages = state.messages.saturating_add_signed(messages_delta);
        let effects = state.effects.saturating_add_signed(effects_delta);
        let worst = taint.map_or(state.worst, |taint| worse(state.worst, taint));
        if messages == 0 && effects == 0 {
            worst
        } else if messages == 0 {
            RunStatus::WaitingEffect
        } else {
            RunStatus::Running
        }
    }

    fn run_mut(&mut self, run: &RunId) -> &mut RunState {
        self.runs.entry(run.clone()).or_insert(RunState {
            messages: 0,
            effects: 0,
            worst: RunStatus::Succeeded,
        })
    }

    /// A run ends at the record that leaves it with no undelivered message
    /// and no unfinished effect.
    fn settle(&mut self, run: &RunId) {
        if let Some(state) = self.runs.get(run) {
            if state.messages == 0 && state.effects == 0 {
                self.ended_runs.insert(run.clone(), state.worst);
                self.runs.remove(run);
            }
        }
    }

    fn deliver(&mut self, message: &DurableMessage, applied: &mut Applied) {
        self.run_mut(&message.run_id).messages += 1;
        self.location.insert(message.id.clone(), message.to.clone());
        self.mailboxes
            .entry(message.to.clone())
            .or_default()
            .push_back(message.clone());
        if !applied.delivered_to.contains(&message.to) {
            applied.delivered_to.push(message.to.clone());
        }
    }

    fn take_message(&mut self, id: &MessageId) -> Result<DurableMessage, ModelError> {
        let node = self
            .location
            .remove(id)
            .ok_or_else(|| ModelError::UnknownMessage(id.clone()))?;
        let mailbox = self
            .mailboxes
            .get_mut(&node)
            .ok_or_else(|| ModelError::UnknownMessage(id.clone()))?;
        let position = mailbox
            .iter()
            .position(|message| message.id == *id)
            .ok_or_else(|| ModelError::UnknownMessage(id.clone()))?;
        let message = mailbox
            .remove(position)
            .ok_or_else(|| ModelError::UnknownMessage(id.clone()))?;
        let run = self.run_mut(&message.run_id);
        run.messages = run.messages.saturating_sub(1);
        Ok(message)
    }

    fn dead_letter(&mut self, id: &MessageId, reason: &str) -> Result<(), ModelError> {
        let message = self.take_message(id)?;
        let run = self.run_mut(&message.run_id);
        run.worst = worse(run.worst, RunStatus::Failed);
        self.dead_letters.push(DeadLetter {
            message_id: message.id,
            run_id: message.run_id.clone(),
            node_id: message.to,
            reason: reason.to_owned(),
        });
        self.settle(&message.run_id);
        Ok(())
    }

    /// Apply one record. Records the kernel does not write are ignored.
    pub fn apply(&mut self, record: &RuntimeRecordV1) -> Result<Applied, ModelError> {
        let mut applied = Applied::default();
        match record {
            // Outside mail starts a run. Mail the kernel itself originates
            // arrives as a plain enqueue.
            RuntimeRecordV1::RunStarted { message, .. }
            | RuntimeRecordV1::MessageEnqueued(message) => self.deliver(message, &mut applied),
            RuntimeRecordV1::ActivationCommitted(commit) => {
                let input = self.take_message(&commit.input_message_id)?;
                for write in &commit.state_writes {
                    self.state
                        .entry(write.node_id.clone())
                        .or_default()
                        .insert(write.key.clone(), write.value.clone());
                }
                // Emitted messages are delivered by virtue of this record.
                for message in &commit.emitted_messages {
                    self.deliver(message, &mut applied);
                }
                for intent in &commit.effect_intents {
                    self.run_mut(&intent.run_id).effects += 1;
                    self.effects.insert(
                        intent.id.clone(),
                        PendingEffect {
                            intent: intent.clone(),
                            dispatched: false,
                        },
                    );
                    applied.new_effects.push(intent.clone());
                }
                self.settle(&input.run_id);
            }
            RuntimeRecordV1::EffectDispatched { effect_id, .. } => {
                self.effects
                    .get_mut(effect_id)
                    .ok_or_else(|| ModelError::UnknownEffect(effect_id.clone()))?
                    .dispatched = true;
            }
            RuntimeRecordV1::EffectCompleted {
                effect_id,
                outcome,
                result_message,
                ..
            } => {
                let pending = self
                    .effects
                    .remove(effect_id)
                    .ok_or_else(|| ModelError::UnknownEffect(effect_id.clone()))?;
                let run_id = pending.intent.run_id;
                let run = self.run_mut(&run_id);
                run.effects = run.effects.saturating_sub(1);
                if matches!(outcome, EffectOutcome::Indeterminate) {
                    run.worst = worse(run.worst, RunStatus::Indeterminate);
                }
                if let Some(message) = result_message {
                    self.deliver(message, &mut applied);
                }
                self.settle(&run_id);
            }
            RuntimeRecordV1::MessageDeadLettered {
                message_id, reason, ..
            } => self.dead_letter(message_id, reason)?,
            RuntimeRecordV1::StructureChanged(change) => self.apply_change(change)?,
            _ => {}
        }
        Ok(applied)
    }

    fn apply_change(&mut self, change: &StructureChange) -> Result<(), ModelError> {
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

        // A removed node's state goes with it. Re-adding the id starts empty.
        for op in &ops {
            if let Op::RemoveNode { id } = op {
                self.state.remove(id);
            }
        }
        let reason = format!("node removed in version {version}");
        for id in &change.dead_lettered {
            self.dead_letter(id, &reason)?;
        }
        self.structure = Arc::new(next);
        self.history.push(VersionEntry {
            version,
            digest: change.digest_after,
            author: change.author.clone(),
            reason: change.reason.clone(),
            reverts: change.reverts,
            inverse: Changeset { ops: inverse },
        });
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::changeset::plan;
    use crate::structure::fixtures::*;
    use crate::structure::EdgeSpec;
    use graphreact_persistence::{ActivationCommit, AttemptId, CorrelationId, ReplayPolicy};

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
        }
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
        assert_eq!(model.run_status(&run), Some(RunStatus::WaitingEffect));

        model
            .apply(&RuntimeRecordV1::EffectDispatched {
                effect_id: intent.id.clone(),
                dispatched_at_ms: 0,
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
                cause: graphreact_persistence::DeadLetterCause::HandlerFailed,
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
            requested_by: graphreact_persistence::Party::Host,
            cause: None,
            charges: Vec::new(),
            edge_grounds: Vec::new(),
            outcome_message: None,
        }
    }

    fn insert_reviewer() -> Changeset {
        Changeset::new()
            .add_node(reviewer())
            .remove_edge(EdgeSpec::new("builder", "shipper", "handoff"))
            .add_edge(EdgeSpec::new("builder", "reviewer", "review"))
            .add_edge(EdgeSpec::new("reviewer", "shipper", "handoff"))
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
}
