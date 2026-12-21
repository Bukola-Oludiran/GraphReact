//! One activation: what a node's handler sees and what it may ask for.
//!
//! A handler takes one message. Everything it does goes through the
//! [`ActivationCtx`] and is buffered there; nothing is visible to any other
//! node until the kernel commits the whole activation as one record.

use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

use graphreact_persistence::{
    BlockedEmit, ChangeRequest, ChangeRequestId, CorrelationId, DurableMessage,
    EffectAdapterRegistry, EffectId, EffectIntent, FullAsk, Judge, Measure, MessageId,
    RefusedScore, ReplayPolicy, RunId, Score, ScoreRefusal, ScoreSubject, SEND_UNDELIVERED,
};

use crate::changeset::Changeset;
use crate::kernel::CLOCK;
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

/// How an effect is tried again when an attempt at it fails.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Retry {
    /// How many times the call may be made in all. Less than one is
    /// taken as one.
    pub attempts: u32,
    /// How long to wait after an attempt fails before the next.
    pub wait: Duration,
}

/// What a handler may say about an effect beyond what it asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct EffectTerms {
    /// How long each attempt may take. `None` takes the adapter's own
    /// figure, or failing that the kernel's.
    pub deadline: Option<Duration>,
    /// Whether, and how, a failed attempt is followed by another.
    /// `None` makes the call once.
    pub retry: Option<Retry>,
}

impl EffectTerms {
    /// Each attempt must come back within `deadline`.
    #[must_use]
    pub fn within(mut self, deadline: Duration) -> Self {
        self.deadline = Some(deadline);
        self
    }

    /// The call may be made `attempts` times in all, with `wait` after
    /// each attempt that fails.
    #[must_use]
    pub fn retrying(mut self, attempts: u32, wait: Duration) -> Self {
        self.retry = Some(Retry { attempts, wait });
        self
    }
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

/// What a send does if its target is full when the activation commits:
/// every seat taken and the queue at its limit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum IfFull {
    /// Wait for room, for as long as the kernel allows by default. The
    /// item being worked on keeps its seat until the send goes through.
    #[default]
    Wait,
    /// Wait for room, for at most this long.
    WaitFor(Duration),
    /// Do not wait. The send is refused when the activation commits, and
    /// the node is told by a `send.undelivered` message.
    Refuse,
}

/// Why a send could not be made.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum SendDenied {
    #[error(transparent)]
    Emit(#[from] EmitDenied),
    #[error(
        "node `{node}` does not accept `send.undelivered`, so it could not be told that a send was refused"
    )]
    CannotBeTold { node: String },
}

/// Why an ask to be told of a full queue was not taken.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum FullAskError {
    #[error(
        "node `{node}` does not accept `{message_type}`, so the notice could not be delivered"
    )]
    NoticeNotAccepted { node: String, message_type: String },
    #[error("node `{node}` does not fund `{queue}`, and a node is told only of queues it funds")]
    NotFunded { node: String, queue: String },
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
    /// What each emitted message does if its target is full, in the same
    /// order as `emitted`.
    pub if_full: Vec<IfFull>,
    /// Whether the handler asked to hold the item it is working on.
    pub hold: bool,
    /// How long the handler said the hold may last, if it said.
    pub hold_ms: Option<u64>,
    /// Held items the handler asked to release.
    pub released: Vec<MessageId>,
    /// Asks to be told when a queue the node funds has stayed full.
    pub full_asks: Vec<FullAsk>,
    /// Timers the handler asked to cancel, by the id of their effect.
    pub cancelled_timers: Vec<EffectId>,
    /// Suspended nodes the handler asked to have resumed.
    pub resumed: Vec<String>,
    pub effects: Vec<EffectIntent>,
    pub blocked: Vec<BlockedEmit>,
    pub change_requests: Vec<ChangeRequest>,
    /// Scores, with the structures their subjects ran under still to be
    /// filled in by the kernel when the activation commits.
    pub scores: Vec<Score>,
    pub refused_scores: Vec<RefusedScore>,
}

/// The kernel's settings that a handler's asks fall back on.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Defaults {
    /// How long an effect may take when neither the handler nor the
    /// adapter says.
    pub effect_deadline_ms: u64,
    /// How long a hold lasts when the handler does not say.
    pub hold_ms: u64,
}

pub struct ActivationCtx<'a> {
    defaults: Defaults,
    node: &'a NodeSpec,
    structure: &'a Structure,
    adapters: &'a EffectAdapterRegistry,
    input: &'a DurableMessage,
    /// The work message this activation is part of: its input, or the
    /// item whose answer its input is.
    item: Option<MessageId>,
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
        item: Option<MessageId>,
        state: BTreeMap<String, serde_json::Value>,
        defaults: Defaults,
    ) -> Self {
        Self {
            defaults,
            node,
            structure,
            adapters,
            input,
            item,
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
    /// A recipient that is full makes the send wait for room: see
    /// [`ActivationCtx::emit_with`].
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
            self.send(to, message_type, payload.clone(), IfFull::Wait);
        }
        Ok(count)
    }

    fn send(
        &mut self,
        to: String,
        message_type: &str,
        payload: serde_json::Value,
        if_full: IfFull,
    ) -> MessageId {
        let message = self.outgoing(to, message_type, payload);
        let id = message.id.clone();
        self.output.emitted.push(message);
        self.output.if_full.push(if_full);
        id
    }

    /// Asking to be refused at once only makes sense for a node that can
    /// be told it was.
    fn check_can_be_told(&self, if_full: IfFull) -> Result<(), SendDenied> {
        if if_full == IfFull::Refuse && !self.node.contract.accepts.contains(SEND_UNDELIVERED) {
            return Err(SendDenied::CannotBeTold {
                node: self.node.id.clone(),
            });
        }
        Ok(())
    }

    /// Like [`ActivationCtx::emit`], saying what each send does if its
    /// recipient is full when this activation commits.
    ///
    /// The handler is not told here whether a recipient is full: that is
    /// known only when the activation commits. A send that is refused at
    /// once, or given up after waiting, comes back as a
    /// `send.undelivered` message.
    pub fn emit_with(
        &mut self,
        message_type: &str,
        payload: serde_json::Value,
        if_full: IfFull,
    ) -> Result<usize, SendDenied> {
        self.check_can_be_told(if_full)?;
        let recipients = match self.structure.recipients(&self.node.id, message_type) {
            Ok(recipients) => recipients,
            Err(denied) => return Err(self.block(None, message_type, denied).into()),
        };
        let count = recipients.len();
        for to in recipients {
            self.send(to, message_type, payload.clone(), if_full);
        }
        Ok(count)
    }

    /// Like [`ActivationCtx::emit_to`], saying what the send does if its
    /// target is full. Returns the id the message has, which is the id a
    /// `send.undelivered` message names.
    pub fn emit_to_with(
        &mut self,
        target: &str,
        message_type: &str,
        payload: serde_json::Value,
        if_full: IfFull,
    ) -> Result<MessageId, SendDenied> {
        self.check_can_be_told(if_full)?;
        if let Err(denied) = self
            .structure
            .check_emit_to(&self.node.id, target, message_type)
        {
            return Err(self.block(Some(target), message_type, denied).into());
        }
        Ok(self.send(target.to_owned(), message_type, payload, if_full))
    }

    /// The work message this activation is part of: the message being
    /// handled, or the one whose effect or request this message answers.
    /// `None` where the node has no seat for it any more.
    #[must_use]
    pub fn item(&self) -> Option<&MessageId> {
        self.item.as_ref()
    }

    /// Hold the item this activation is part of. It keeps its seat, with
    /// nothing outstanding, until a later activation of this node
    /// releases it by id, and its run stays open meanwhile.
    ///
    /// The kernel refuses a hold, and records that it did, when it would
    /// take the node's last free seat while nothing of the node is
    /// outstanding: nothing could then run the node again to release it.
    ///
    /// Every hold has a deadline: the kernel's, ten minutes unless set
    /// otherwise, or the handler's own with [`Self::hold_for`]. Past it
    /// the item is held no longer and the node is told, by a message of
    /// the fixed type `hold.expired`. A node whose contract does not
    /// accept that type cannot hold: its hold is refused when the
    /// activation commits, and the refusal is recorded.
    pub fn hold(&mut self) {
        self.output.hold = true;
    }

    /// Hold the item this activation is part of, for at most this long.
    /// See [`Self::hold`].
    pub fn hold_for(&mut self, deadline: Duration) {
        self.output.hold = true;
        self.output.hold_ms = Some(u64::try_from(deadline.as_millis()).unwrap_or(u64::MAX));
    }

    /// Release an item this node is holding, by the id of its message.
    pub fn release(&mut self, item: MessageId) {
        self.output.released.push(item);
    }

    /// Ask to be told when the queue of a node this one funds has stayed
    /// full for `after`. The notice is a message of `notice_type`, which
    /// starts a run of its own. The ask stands until this node asks again
    /// about the same queue, or stops funding it.
    pub fn tell_me_when_full(
        &mut self,
        queue: &str,
        after: Duration,
        notice_type: &str,
    ) -> Result<(), FullAskError> {
        if !self.node.contract.accepts.contains(notice_type) {
            return Err(FullAskError::NoticeNotAccepted {
                node: self.node.id.clone(),
                message_type: notice_type.to_owned(),
            });
        }
        self.check_funds(queue)?;
        self.output.full_asks.push(FullAsk {
            queue: queue.to_owned(),
            after_ms: Some(u64::try_from(after.as_millis()).unwrap_or(u64::MAX)),
            notice_type: notice_type.to_owned(),
        });
        Ok(())
    }

    /// Withdraw an ask made with [`ActivationCtx::tell_me_when_full`].
    pub fn stop_telling_me(&mut self, queue: &str) {
        self.output.full_asks.push(FullAsk {
            queue: queue.to_owned(),
            after_ms: None,
            notice_type: String::new(),
        });
    }

    fn check_funds(&self, queue: &str) -> Result<(), FullAskError> {
        let funds = self
            .structure
            .nodes
            .get(queue)
            .is_some_and(|spec| spec.funder.as_deref() == Some(self.node.id.as_str()));
        if funds {
            Ok(())
        } else {
            Err(FullAskError::NotFunded {
                node: self.node.id.clone(),
                queue: queue.to_owned(),
            })
        }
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
        self.send(target.to_owned(), message_type, payload, IfFull::Wait);
        Ok(())
    }

    /// Ask for outside work that must come back within `deadline`. Past
    /// that, measured from when the call is dispatched, the kernel
    /// settles the effect as timed out: the node receives the request's
    /// error type with the kind `timed_out`, and whatever the call
    /// returns later is discarded.
    pub fn effect_within(
        &mut self,
        request: EffectRequest,
        deadline: Duration,
    ) -> Result<EffectId, EffectRequestError> {
        self.effect_with(request, EffectTerms::default().within(deadline))
    }

    /// Ask for outside work, saying how long each attempt may take and
    /// whether a failed attempt is followed by another.
    ///
    /// With retries, an attempt that fails, or does not come back
    /// within the deadline, is followed by the next after the wait,
    /// until one succeeds or the attempts run out. The node is told
    /// once: of the success, or of the last failure. Each attempt is a
    /// dispatch, so each is a step of the run and is metered. The wait
    /// goes by the clock, and time with no process running counts
    /// toward it.
    ///
    /// Only an effect that is safe to repeat is tried again. Whether it
    /// is, is its adapter's word, which a handler does not know. A
    /// request for retries on an effect that is not safe to repeat is
    /// taken, recorded as one attempt, and made once.
    ///
    /// A failure that the adapter reports as final is not followed by
    /// another attempt, however many were asked for. The node is given
    /// it by the request's error type, with the kind `final_failure`.
    pub fn effect_with(
        &mut self,
        request: EffectRequest,
        terms: EffectTerms,
    ) -> Result<EffectId, EffectRequestError> {
        let id = self.effect(request)?;
        if let Some(intent) = self.output.effects.last_mut() {
            if let Some(deadline) = terms.deadline {
                intent.deadline_ms = Some(u64::try_from(deadline.as_millis()).unwrap_or(u64::MAX));
            }
            if let Some(retry) = terms.retry {
                if intent.replay_policy == ReplayPolicy::Idempotent {
                    intent.max_attempts = retry.attempts.max(1);
                    intent.retry_wait_ms =
                        u64::try_from(retry.wait.as_millis()).unwrap_or(u64::MAX);
                }
            }
        }
        Ok(id)
    }

    /// Ask to be answered after `delay`, by a message of `message_type`
    /// from the kernel's own clock. The delay is counted from the moment
    /// this activation commits.
    ///
    /// A timer is an effect: it keeps the item's seat and its run open
    /// until it fires, and its firing is recorded, so a replay reuses
    /// it without waiting. Time with no process running counts toward
    /// it: one that came due while the kernel was down fires when the
    /// kernel next starts. It has no deadline, since when it is due is
    /// its bound. The id it returns cancels it: see [`Self::cancel_timer`].
    ///
    /// A handler cannot read a clock and stay the same on a replay, so
    /// it asks for a delay, not for a time of day.
    pub fn timer_after(
        &mut self,
        key: impl Into<String>,
        delay: Duration,
        message_type: impl Into<String>,
    ) -> Result<EffectId, EffectRequestError> {
        let delay = u64::try_from(delay.as_millis()).unwrap_or(u64::MAX);
        self.timer(
            key.into(),
            "after",
            serde_json::json!({ "after_ms": delay }),
            message_type.into(),
        )
    }

    /// Ask to be answered at a time, in milliseconds since 1970: for a
    /// handler that was given one in its message or keeps one in its
    /// state. A time already past fires at once. See [`Self::timer_after`].
    pub fn timer_at(
        &mut self,
        key: impl Into<String>,
        at_unix_ms: u64,
        message_type: impl Into<String>,
    ) -> Result<EffectId, EffectRequestError> {
        self.timer(
            key.into(),
            "at",
            serde_json::json!({ "at_ms": at_unix_ms }),
            message_type.into(),
        )
    }

    fn timer(
        &mut self,
        key: String,
        operation: &str,
        input: serde_json::Value,
        message_type: String,
    ) -> Result<EffectId, EffectRequestError> {
        if key.trim().is_empty() {
            return Err(EffectRequestError::EmptyKey);
        }
        if !self.node.contract.accepts.contains(&message_type) {
            return Err(EffectRequestError::ResultNotAccepted {
                node: self.node.id.clone(),
                message_type,
            });
        }
        if !self.effect_keys.insert(key.clone()) {
            return Err(EffectRequestError::DuplicateKey(key));
        }
        let id = EffectId::derived(
            "effect",
            &[
                self.input.id.as_str(),
                &self.output.effects.len().to_string(),
            ],
        );
        self.output.effects.push(EffectIntent {
            // When it is due is its bound.
            deadline_ms: None,
            max_attempts: 1,
            retry_wait_ms: 0,
            id: id.clone(),
            key,
            run_id: self.input.run_id.clone(),
            attempt_id: self.input.attempt_id.clone(),
            node_id: self.node.id.clone(),
            adapter: CLOCK.to_owned(),
            operation: operation.to_owned(),
            input,
            result_type: message_type.clone(),
            // A timer has no failure of its own to report.
            error_type: message_type,
            replay_policy: ReplayPolicy::Idempotent,
        });
        Ok(id)
    }

    /// Cancel a timer of this node that has not fired, by the id it was
    /// given when asked for. A cancelled timer never fires, and its item
    /// gives up its seat if nothing else is outstanding on it.
    ///
    /// Whether the cancel came in time is settled when this activation
    /// commits. A cancel of a timer that has already fired, or of
    /// anything that is not a timer of this node, is recorded as refused
    /// and changes nothing.
    pub fn cancel_timer(&mut self, timer: EffectId) {
        self.output.cancelled_timers.push(timer);
    }

    /// Ask for a suspended node that this node funds to be resumed. It
    /// works again when this activation commits, and its count of
    /// failures starts afresh.
    ///
    /// Whether the ask is taken is settled when the activation commits.
    /// One for a node that is not suspended, or that this node does not
    /// fund directly, is recorded as refused and changes nothing. The
    /// other thing a funder can do about a suspended node is replace
    /// it, with [`Self::request_change`].
    pub fn resume_node(&mut self, node: &str) {
        self.output.resumed.push(node.to_owned());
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
        // No effect waits for ever. One given no deadline takes its
        // adapter's own, and failing that the kernel's. Which it was is
        // settled here and recorded with the request, so a replay under
        // other defaults shows the difference.
        let deadline = adapter
            .default_deadline()
            .map_or(self.defaults.effect_deadline_ms, |deadline| {
                u64::try_from(deadline.as_millis()).unwrap_or(u64::MAX)
            });
        self.output.effects.push(EffectIntent {
            deadline_ms: Some(deadline),
            max_attempts: 1,
            retry_wait_ms: 0,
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
