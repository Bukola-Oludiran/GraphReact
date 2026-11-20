//! One activation: what a node's handler sees and what it may ask for.
//!
//! A handler takes one message. Everything it does goes through the
//! [`ActivationCtx`] and is buffered there; nothing is visible to any other
//! node until the kernel commits the whole activation as one record.

use std::collections::{BTreeMap, BTreeSet};

use graphreact_persistence::{
    BlockedEmit, ChangeRequest, ChangeRequestId, CorrelationId, DurableMessage,
    EffectAdapterRegistry, EffectId, EffectIntent, Judge, Measure, MessageId, RefusedScore, RunId,
    Score, ScoreRefusal, ScoreSubject,
};

use crate::changeset::Changeset;
use crate::structure::{EmitDenied, NodeSpec, Structure};

/// What a handler returns when it cannot handle a message.
pub type HandlerError = Box<dyn std::error::Error + Send + Sync>;

/// The message a handler is given.
#[derive(Debug, Clone, PartialEq)]
pub struct Incoming {
    pub id: MessageId,
    pub run_id: RunId,
    /// The sending node, or `__ingress__` or `__effect__`.
    pub from: String,
    pub message_type: String,
    pub payload: serde_json::Value,
}

/// A node's behaviour: one handler, called once per message.
pub trait NodeBehavior: Send + Sync + 'static {
    fn handle(&self, ctx: &mut ActivationCtx<'_>, message: &Incoming) -> Result<(), HandlerError>;
}

impl<F> NodeBehavior for F
where
    F: Fn(&mut ActivationCtx<'_>, &Incoming) -> Result<(), HandlerError> + Send + Sync + 'static,
{
    fn handle(&self, ctx: &mut ActivationCtx<'_>, message: &Incoming) -> Result<(), HandlerError> {
        self(ctx, message)
    }
}

/// Outside work a node asks for. The result comes back later as a message
/// of type `result_type`, or `error_type` if the adapter fails.
#[derive(Debug, Clone, PartialEq)]
pub struct EffectRequest {
    /// Names this request within the activation. A second request with the
    /// same key in one activation is refused.
    pub key: String,
    pub adapter: String,
    pub operation: String,
    pub input: serde_json::Value,
    pub result_type: String,
    pub error_type: String,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum EffectRequestError {
    #[error("effect key must not be empty")]
    EmptyKey,
    #[error("effect key `{0}` was already used in this activation")]
    DuplicateKey(String),
    #[error("effect adapter `{0}` is not registered")]
    UnknownAdapter(String),
    #[error(
        "node `{node}` does not accept `{message_type}`, so the result could not be delivered"
    )]
    ResultNotAccepted { node: String, message_type: String },
}

/// A structural change a node asks for. The handler does not wait: the
/// request is recorded with the activation, the kernel submits it through
/// the change door once the activation has committed, and the outcome
/// arrives as a message of type `committed_type` or `refused_type`.
///
/// The node asks as itself. Any node the changeset adds is funded by the
/// node that asked, whatever the changeset says.
#[derive(Debug, Clone, PartialEq)]
pub struct ChangeAsk {
    pub changeset: Changeset,
    pub reason: String,
    pub committed_type: String,
    pub refused_type: String,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ChangeAskError {
    #[error(
        "node `{node}` does not accept `{message_type}`, so the outcome could not be delivered"
    )]
    OutcomeNotAccepted { node: String, message_type: String },
}

/// Why a score was not accepted.
#[derive(Debug, thiserror::Error)]
pub enum ScoreError {
    #[error("node `{0}` is not a judge, and only a judge may score")]
    NotAJudge(String),
    #[error("a score needs at least one measure")]
    NoMeasures,
    #[error("measure `{0}` is not a finite number")]
    NotFinite(String),
    #[error("the store knows no {0}")]
    UnknownSubject(ScoreSubject),
    #[error(
        "the host's score was asked for from inside a node's handler; a node scores with `ctx.score`, and only if it is a judge"
    )]
    CalledFromHandler,
    #[error(transparent)]
    Kernel(#[from] crate::kernel::KernelError),
}

/// Check and collect the measures of a score: at least one, and every
/// number finite.
pub(crate) fn measures_of<I, S>(measures: I) -> Result<BTreeMap<String, Measure>, ScoreError>
where
    I: IntoIterator<Item = (S, Measure)>,
    S: Into<String>,
{
    let measures: BTreeMap<String, Measure> = measures
        .into_iter()
        .map(|(name, measure)| (name.into(), measure))
        .collect();
    if measures.is_empty() {
        return Err(ScoreError::NoMeasures);
    }
    for (name, measure) in &measures {
        if matches!(measure, Measure::Number(value) if !value.is_finite()) {
            return Err(ScoreError::NotFinite(name.clone()));
        }
    }
    Ok(measures)
}

/// Everything one activation produced, ready to be committed.
#[derive(Debug, Default)]
pub(crate) struct ActivationOutput {
    pub state_writes: BTreeMap<String, serde_json::Value>,
    pub emitted: Vec<DurableMessage>,
    pub effects: Vec<EffectIntent>,
    pub blocked: Vec<BlockedEmit>,
    pub change_requests: Vec<ChangeRequest>,
    /// Scores, with the structures their subjects ran under still to be
    /// filled in by the kernel when the activation commits.
    pub scores: Vec<Score>,
    pub refused_scores: Vec<RefusedScore>,
}

pub struct ActivationCtx<'a> {
    node: &'a NodeSpec,
    structure: &'a Structure,
    adapters: &'a EffectAdapterRegistry,
    input: &'a DurableMessage,
    state: BTreeMap<String, serde_json::Value>,
    effect_keys: BTreeSet<String>,
    output: ActivationOutput,
}

impl<'a> ActivationCtx<'a> {
    pub(crate) fn new(
        node: &'a NodeSpec,
        structure: &'a Structure,
        adapters: &'a EffectAdapterRegistry,
        input: &'a DurableMessage,
        state: BTreeMap<String, serde_json::Value>,
    ) -> Self {
        Self {
            node,
            structure,
            adapters,
            input,
            state,
            effect_keys: BTreeSet::new(),
            output: ActivationOutput::default(),
        }
    }

    pub(crate) fn finish(self) -> ActivationOutput {
        self.output
    }

    #[must_use]
    pub fn node_id(&self) -> &str {
        &self.node.id
    }

    #[must_use]
    pub fn props(&self) -> &serde_json::Value {
        &self.node.props
    }

    /// Read a state value, including one written earlier in this activation.
    #[must_use]
    pub fn state(&self, key: &str) -> Option<&serde_json::Value> {
        self.state.get(key)
    }

    /// Write a state value. It becomes durable when the activation commits.
    pub fn set_state(&mut self, key: impl Into<String>, value: serde_json::Value) {
        let key = key.into();
        self.state.insert(key.clone(), value.clone());
        self.output.state_writes.insert(key, value);
    }

    fn block(&mut self, to: Option<&str>, message_type: &str, denied: EmitDenied) -> EmitDenied {
        self.output.blocked.push(BlockedEmit {
            from: self.node.id.clone(),
            to: to.map(str::to_owned),
            message_type: message_type.to_owned(),
            reason: denied.to_string(),
        });
        denied
    }

    fn outgoing(
        &self,
        to: String,
        message_type: &str,
        payload: serde_json::Value,
    ) -> DurableMessage {
        DurableMessage {
            // Worked out from the message being handled and how many this
            // activation has already sent, so the same activation gives
            // its messages the same ids wherever it is replayed.
            id: MessageId::derived(
                "message",
                &[
                    self.input.id.as_str(),
                    &self.output.emitted.len().to_string(),
                ],
            ),
            run_id: self.input.run_id.clone(),
            attempt_id: self.input.attempt_id.clone(),
            correlation_id: self.input.correlation_id.clone(),
            from: self.node.id.clone(),
            to,
            message_type: message_type.to_owned(),
            payload,
            // Unused. The per-run cap on steps bounds a run, not a count
            // of hops; the field stays because other crates share the type.
            ttl: 0,
            created_at_ms: crate::kernel::unix_time_ms(),
            direct: false,
        }
    }

    /// Send a message along every outgoing edge that leads to a node that
    /// accepts the type. Returns how many nodes it went to.
    ///
    /// A blocked emit returns an error and is recorded in the activation.
    pub fn emit(
        &mut self,
        message_type: &str,
        payload: serde_json::Value,
    ) -> Result<usize, EmitDenied> {
        let recipients = match self.structure.recipients(&self.node.id, message_type) {
            Ok(recipients) => recipients,
            Err(denied) => return Err(self.block(None, message_type, denied)),
        };
        let count = recipients.len();
        for to in recipients {
            let message = self.outgoing(to, message_type, payload.clone());
            self.output.emitted.push(message);
        }
        Ok(count)
    }

    /// Send a message to one named node. There must be an edge to it and
    /// it must accept the type.
    pub fn emit_to(
        &mut self,
        target: &str,
        message_type: &str,
        payload: serde_json::Value,
    ) -> Result<(), EmitDenied> {
        if let Err(denied) = self
            .structure
            .check_emit_to(&self.node.id, target, message_type)
        {
            return Err(self.block(Some(target), message_type, denied));
        }
        let message = self.outgoing(target.to_owned(), message_type, payload);
        self.output.emitted.push(message);
        Ok(())
    }

    /// Ask for outside work. The handler does not wait: the request is
    /// recorded with the activation and the result arrives as a message.
    pub fn effect(&mut self, request: EffectRequest) -> Result<EffectId, EffectRequestError> {
        if request.key.trim().is_empty() {
            return Err(EffectRequestError::EmptyKey);
        }
        let adapter = self
            .adapters
            .get(&request.adapter)
            .ok_or_else(|| EffectRequestError::UnknownAdapter(request.adapter.clone()))?;
        for message_type in [&request.result_type, &request.error_type] {
            if !self.node.contract.accepts.contains(message_type) {
                return Err(EffectRequestError::ResultNotAccepted {
                    node: self.node.id.clone(),
                    message_type: message_type.clone(),
                });
            }
        }
        if !self.effect_keys.insert(request.key.clone()) {
            return Err(EffectRequestError::DuplicateKey(request.key));
        }
        let id = EffectId::derived(
            "effect",
            &[
                self.input.id.as_str(),
                &self.output.effects.len().to_string(),
            ],
        );
        self.output.effects.push(EffectIntent {
            deadline_ms: None,
            id: id.clone(),
            key: request.key,
            run_id: self.input.run_id.clone(),
            attempt_id: self.input.attempt_id.clone(),
            node_id: self.node.id.clone(),
            adapter: request.adapter,
            operation: request.operation,
            input: request.input,
            result_type: request.result_type,
            error_type: request.error_type,
            replay_policy: adapter.replay_policy(),
        });
        Ok(id)
    }
}

impl ActivationCtx<'_> {
    /// Ask for a structural change. See [`ChangeAsk`].
    pub fn request_change(&mut self, ask: ChangeAsk) -> Result<ChangeRequestId, ChangeAskError> {
        for message_type in [&ask.committed_type, &ask.refused_type] {
            if !self.node.contract.accepts.contains(message_type) {
                return Err(ChangeAskError::OutcomeNotAccepted {
                    node: self.node.id.clone(),
                    message_type: message_type.clone(),
                });
            }
        }
        let id = ChangeRequestId::derived(
            "request",
            &[
                self.input.id.as_str(),
                &self.output.change_requests.len().to_string(),
            ],
        );
        self.output.change_requests.push(ChangeRequest {
            id: id.clone(),
            changeset: serde_json::to_value(&ask.changeset.ops).expect("operations are valid JSON"),
            reason: ask.reason,
            committed_type: ask.committed_type,
            refused_type: ask.refused_type,
        });
        Ok(id)
    }
}

impl ActivationCtx<'_> {
    /// Whether this node is a judge.
    #[must_use]
    pub fn is_judge(&self) -> bool {
        self.node.judge
    }

    /// Score a run or one message. Only a judge may: from any other node
    /// this returns an error, and the attempt is recorded in the
    /// activation.
    ///
    /// The kernel adds who the judge is and every structure digest the
    /// subject ran under. If the store knows no such subject, the score is
    /// recorded as refused when the activation commits; the handler has
    /// returned by then and is not told.
    pub fn score<I, S>(&mut self, subject: ScoreSubject, measures: I) -> Result<(), ScoreError>
    where
        I: IntoIterator<Item = (S, Measure)>,
        S: Into<String>,
    {
        if !self.node.judge {
            self.output.refused_scores.push(RefusedScore {
                subject,
                measures: measures
                    .into_iter()
                    .map(|(name, measure)| (name.into(), measure))
                    .collect(),
                kind: ScoreRefusal::NotAJudge,
                reason: format!("node `{}` is not a judge", self.node.id),
            });
            return Err(ScoreError::NotAJudge(self.node.id.clone()));
        }
        let measures = measures_of(measures)?;
        self.output.scores.push(Score {
            subject,
            judge: Judge::Node {
                node_id: self.node.id.clone(),
                component: self.node.component.clone(),
                version: self.node.version.clone(),
            },
            measures,
            // Filled in by the kernel under its lock, from the log.
            digests: Vec::new(),
            scored_at_ms: crate::kernel::unix_time_ms(),
        });
        Ok(())
    }
}

/// The correlation id of every message in a run is the run id itself, so
/// the field links a message to the outside message that caused it.
pub(crate) fn correlation_for(run: &RunId) -> CorrelationId {
    CorrelationId::parse(run.as_str()).unwrap_or_default()
}
