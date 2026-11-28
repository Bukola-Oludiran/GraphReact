//! The change door: the one way the structure changes.
//!
//! Every change is the same thing, a [`Submission`], through the same
//! call, [`ChangeDoor::submit`]. [`ChangeDoor::revert`] is a convenience
//! that builds a submission from a stored inverse and goes through
//! `submit`.
//!
//! A submission carries who is asking. That is set by the kernel, never by
//! the caller: a submission made through this public handle is the host's,
//! and the host has authority over everything. Nodes never hold a handle.
//! A node's request is an output of its activation, and the kernel submits
//! it here on the node's behalf once that activation has committed.
//!
//! # A `ChangeDoor` is host authority
//!
//! Whatever holds a [`ChangeDoor`] can change anything, unlimited: no
//! budget, no consent, no authority check applies to the host. So:
//!
//! - A handler must never capture one. A node asks with
//!   [`ActivationCtx::request_change`](crate::ActivationCtx::request_change),
//!   and is then checked as itself.
//! - One must never be among the things offered to a node written in
//!   another language, or to a node driven by a model: not as a tool, not
//!   as a host function, not through anything that reaches one.
//!
//! [`ChangeDoor::submit`] and [`ChangeDoor::revert`] refuse, with
//! [`ChangeError::CalledFromHandler`], when called on a thread that is
//! running a handler. That guard catches accidents. It does not catch a
//! handler that starts a thread of its own and calls from there, and it
//! cannot: nothing ties that thread to the handler. Keeping the handle out
//! of a handler's reach is the host's job.
//!
//! A change pauses only the nodes it touches. The door holds their
//! mailboxes, waits for the activation each is in to finish, appends one
//! record, and releases them. Every other node keeps running throughout.

use std::sync::Arc;
use std::time::{Duration, Instant};

use graphreact_persistence::{
    BudgetEntry, BudgetEntryKind, ChangeCause, DeploymentDigest, DurableMessage, EdgeGround,
    EffectId, MessageId, Party, PersistenceEngine, RefusalKind, ReplacedState, RuntimeRecordV1,
    StructureChange,
};

use crate::activation::correlation_for;
use crate::authority::{authorize, Refusal};
use crate::changeset::{plan, Changeset, Op, Plan, PlanError, Touched};
use crate::kernel::{in_handler, unix_time_ms, Inner, KernelError, NodeState, Shared, DOOR};
use crate::model::{Model, PendingRequest, GENESIS_VERSION};
use crate::structure::{ValidationError, ValidationWarning};

/// A request to change the structure.
#[derive(Debug, Clone)]
pub struct Submission {
    pub changeset: Changeset,
    /// A free-text label for who is asking. It decides nothing.
    pub author: String,
    pub reason: String,
    /// If set, the change is refused unless this is the current version.
    pub base_version: Option<u64>,
    /// How long to wait for touched nodes to finish their current
    /// activation. Defaults to the kernel's setting.
    pub wait_timeout: Option<Duration>,
    /// The version this change takes back, if it is a revert. Set only
    /// by [`ChangeDoor::revert`].
    pub(crate) reverts: Option<u64>,
    /// Who is asking. Set by the kernel; a submission built by a caller
    /// is the host's.
    pub(crate) requester: Party,
}

impl Submission {
    pub fn new(changeset: Changeset, author: impl Into<String>, reason: impl Into<String>) -> Self {
        Self {
            changeset,
            author: author.into(),
            reason: reason.into(),
            base_version: None,
            wait_timeout: None,
            reverts: None,
            requester: Party::Host,
        }
    }

    /// Who is asking.
    #[must_use]
    pub fn requester(&self) -> &Party {
        &self.requester
    }

    /// The version this submission takes back, if it is a revert.
    #[must_use]
    pub fn reverts(&self) -> Option<u64> {
        self.reverts
    }

    #[must_use]
    pub fn with_base_version(mut self, version: u64) -> Self {
        self.base_version = Some(version);
        self
    }

    #[must_use]
    pub fn with_wait_timeout(mut self, timeout: Duration) -> Self {
        self.wait_timeout = Some(timeout);
        self
    }
}

/// What a committed change did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChangeReceipt {
    pub version: u64,
    pub digest_before: DeploymentDigest,
    pub digest: DeploymentDigest,
    /// Messages that were for a node the change removed, and are lost.
    pub dead_lettered: Vec<MessageId>,
    /// Sends that were still waiting to get into a removed node's queue,
    /// and whose senders have been told they were not delivered.
    pub undelivered: Vec<MessageId>,
    /// Timers that a node the change removed had set, by the id of
    /// their effect. They are cancelled: they never fire, and keep no
    /// run open.
    pub cancelled_timers: Vec<EffectId>,
    /// Nodes the change moved to another version of their component
    /// whose state a converter replaced. A node that was moved and is
    /// not here kept its state as it was.
    pub converted: Vec<String>,
    pub reverts: Option<u64>,
    /// Things the change newly allows that are probably not wanted.
    pub warnings: Vec<ValidationWarning>,
}

#[derive(Debug, thiserror::Error)]
pub enum ChangeError {
    #[error("change rejected: {}", .0.iter().map(ToString::to_string).collect::<Vec<_>>().join("; "))]
    Rejected(Vec<PlanError>),
    #[error("change not allowed: {}", .0.iter().map(ToString::to_string).collect::<Vec<_>>().join("; "))]
    Refused(Vec<Refusal>),
    #[error(
        "change was planned against version {expected} but the structure is at version {current}"
    )]
    StaleBase { expected: u64, current: u64 },
    #[error("gave up after {waited:?} waiting for {} to finish an activation; nothing was changed", .waiting_on.join(", "))]
    Timeout {
        waiting_on: Vec<String>,
        waited: Duration,
    },
    #[error("version {0} cannot be reverted: it is the first structure or does not exist")]
    NotRevertible(u64),
    #[error("node `{0}` asked for this change and no longer exists")]
    RequesterGone(String),
    #[error("the request could not be read: {0}")]
    Unreadable(String),
    #[error(
        "the run that asked for this change was stopped: at its cap, or cancelled by the host"
    )]
    RunStopped,
    #[error("node `{0}` is a judge, and a judge may not ask for structural changes")]
    JudgeMayNotAsk(String),
    #[error(
        "the change door was called from inside a node's handler; a door is the host's authority and a handler must never hold one: a node asks with `request_change` and the kernel submits for it"
    )]
    CalledFromHandler,
    #[error(
        "node `{node}` cannot be moved to version `{version}` now: it has {}, which that version does not accept. Drain the node first: it finishes what it has and takes in nothing new, and the change goes through once it is empty",
        .not_accepted.join("; and ")
    )]
    WouldStrand {
        node: String,
        version: String,
        /// What the node has, or has still to come back to it, that the
        /// new version does not accept.
        not_accepted: Vec<String>,
    },
    #[error(
        "the converter for the state of `{node}`, from version `{from}` to version `{to}`, refused it: {detail}; nothing was changed"
    )]
    ConverterFailed {
        node: String,
        from: String,
        to: String,
        detail: String,
    },
    #[error(
        "the state of `{node}` is not the state its converter was given: it changed while the converter ran, so what the converter gave is not a conversion of the state the node has; nothing was changed"
    )]
    StateMoved { node: String },
    #[error(
        "the request was made under version {asked_under}, and version {changed_in} has since changed {what}, which it touches; ask again"
    )]
    Stale {
        asked_under: u64,
        changed_in: u64,
        what: String,
    },
    #[error(transparent)]
    Kernel(#[from] KernelError),
}

/// The plan's budget entries, as they go into the change record. A node
/// brought back by a revert is recorded as restored, not as new.
fn charges_for(planned: &Plan, restoring: bool) -> Vec<BudgetEntry> {
    planned
        .charges
        .iter()
        .cloned()
        .map(|mut entry| {
            if restoring && entry.kind == BudgetEntryKind::NodeCreated {
                entry.kind = BudgetEntryKind::NodeRestored;
            }
            entry
        })
        .collect()
}

/// How a refused request is classified in its `ChangeRefused` record.
fn refusal_kind(error: &ChangeError) -> RefusalKind {
    match error {
        ChangeError::Rejected(errors) => {
            let cannot_pay = errors.iter().any(|error| {
                matches!(error, PlanError::Invalid(ValidationError::CannotPay { .. }))
            });
            if cannot_pay {
                RefusalKind::CannotPay
            } else {
                RefusalKind::Invalid
            }
        }
        ChangeError::Refused(refusals) => refusals
            .first()
            .map_or(RefusalKind::NoAuthority, |refusal| refusal.kind),
        ChangeError::Timeout { .. } => RefusalKind::DoorTimeout,
        ChangeError::RequesterGone(_) => RefusalKind::RequesterGone,
        ChangeError::RunStopped => RefusalKind::RunStopped,
        ChangeError::Stale { .. } => RefusalKind::Stale,
        ChangeError::JudgeMayNotAsk(_) => RefusalKind::JudgeMayNotAsk,
        ChangeError::StaleBase { .. }
        | ChangeError::WouldStrand { .. }
        | ChangeError::ConverterFailed { .. }
        | ChangeError::StateMoved { .. }
        | ChangeError::CalledFromHandler
        | ChangeError::NotRevertible(_)
        | ChangeError::Unreadable(_)
        | ChangeError::Kernel(_) => RefusalKind::Invalid,
    }
}

/// What the converters of a change gave, and what each was given.
#[derive(Default)]
struct Converted {
    /// The state that takes the place of each node's, for the record.
    replaced: Vec<ReplacedState>,
    /// The state each converter was given, by node.
    given: Vec<(String, NodeState)>,
}

/// The message that tells a node what became of its request. It travels on
/// a system route, like an effect's result, in the run that asked.
fn outcome_message(
    pending: &PendingRequest,
    message_type: &str,
    payload: serde_json::Value,
) -> DurableMessage {
    DurableMessage {
        // A request has one outcome, so the request's id gives its id.
        id: MessageId::derived("outcome", &[pending.request.id.as_str()]),
        run_id: pending.run_id.clone(),
        attempt_id: pending.attempt_id.clone(),
        correlation_id: correlation_for(&pending.run_id),
        from: DOOR.to_owned(),
        to: pending.node_id.clone(),
        message_type: message_type.to_owned(),
        payload,
        ttl: 0,
        created_at_ms: unix_time_ms(),
        direct: false,
    }
}

/// A handle on the change door. Cheap to clone and safe to share.
#[derive(Clone)]
pub struct ChangeDoor {
    shared: Arc<Shared>,
}

impl ChangeDoor {
    pub(crate) fn new(shared: Arc<Shared>) -> Self {
        Self { shared }
    }

    fn plan_locked(&self, inner: &Inner, changeset: &Changeset) -> Plan {
        let mut planned = plan(inner.model.structure(), inner.model.version(), changeset);
        for op in &planned.ops {
            match op {
                Op::AddNode { node } => {
                    planned.errors.extend(self.shared.components.check(node));
                }
                // The version a node moves to has to be registered, with
                // the contract the operation carries.
                Op::ChangeVersion { id, .. } => {
                    if let Some(node) = planned.target.nodes.get(id) {
                        planned.errors.extend(self.shared.components.check(node));
                    }
                }
                _ => {}
            }
        }
        planned
    }

    /// Check a changeset against the current version without changing
    /// anything.
    #[must_use]
    pub fn plan(&self, changeset: &Changeset) -> Plan {
        self.plan_locked(&self.shared.inner.lock(), changeset)
    }

    /// Plan, validate and commit a change as one new version.
    ///
    /// A submission made here is the host's. It is refused when called on
    /// a thread that is running a handler; see the module documentation.
    pub fn submit(&self, submission: Submission) -> Result<ChangeReceipt, ChangeError> {
        if in_handler() {
            return Err(ChangeError::CalledFromHandler);
        }
        self.submit_inner(&submission, None)
    }

    /// Submit a node's request on its behalf, and record a refusal if it
    /// is refused. Called by the kernel once the activation that asked has
    /// committed; this is the same door and the same checks as the host's.
    pub(crate) fn submit_for_node(&self, pending: &PendingRequest) {
        let (kind, detail) = match self.try_for_node(pending) {
            // Committed: the change record carries the cause and the
            // outcome. Or the kernel has stopped and nothing more can be
            // written: the request is still in the log and is taken up on
            // recovery. Either way there is no refusal to record.
            Ok(_) | Err(ChangeError::Kernel(_)) => return,
            Err(error) => (refusal_kind(&error), error.to_string()),
        };
        let mut inner = self.shared.inner.lock();
        // Tell the node, if it is still there to be told and its run is
        // still going. A stopped run is sent nothing further.
        let can_be_told = inner.model.structure().nodes.contains_key(&pending.node_id)
            && !inner.model.is_stopped(&pending.run_id);
        let outcome = can_be_told.then(|| {
            outcome_message(
                pending,
                &pending.request.refused_type,
                serde_json::json!({
                    "request": pending.request.id.as_str(),
                    "kind": kind,
                    "detail": detail,
                }),
            )
        });
        // If this fails the kernel has stopped and recorded why.
        let _ = self.shared.commit(
            &mut inner,
            RuntimeRecordV1::ChangeRefused {
                request_id: pending.request.id.clone(),
                node_id: pending.node_id.clone(),
                run_id: pending.run_id.clone(),
                input_message_id: pending.input_message_id.clone(),
                kind,
                detail,
                outcome_message: outcome,
                refused_at_ms: unix_time_ms(),
            },
        );
    }

    fn try_for_node(&self, pending: &PendingRequest) -> Result<ChangeReceipt, ChangeError> {
        let ops: Vec<Op> = serde_json::from_value(pending.request.changeset.clone())
            .map_err(|error| ChangeError::Unreadable(error.to_string()))?;
        // The payer is set here, never by the request: a node a request
        // adds is funded by the node that asked.
        let ops = ops
            .into_iter()
            .map(|op| match op {
                Op::AddNode { mut node } => {
                    node.funder = Some(pending.node_id.clone());
                    Op::AddNode { node }
                }
                other => other,
            })
            .collect();
        let submission = Submission {
            changeset: Changeset { ops },
            author: format!("node {}", pending.node_id),
            reason: pending.request.reason.clone(),
            base_version: None,
            wait_timeout: None,
            reverts: None,
            requester: Party::Node(pending.node_id.clone()),
        };
        self.submit_inner(&submission, Some(pending))
    }

    fn submit_inner(
        &self,
        submission: &Submission,
        asked_by: Option<&PendingRequest>,
    ) -> Result<ChangeReceipt, ChangeError> {
        // One change at a time, so a plan stays valid until it commits.
        let _one_at_a_time = self.shared.door.lock();
        let mut inner = self.shared.inner.lock();
        inner.check_alive()?;
        if let Some(pending) = asked_by {
            let Some(asking) = inner.model.structure().nodes.get(&pending.node_id) else {
                return Err(ChangeError::RequesterGone(pending.node_id.clone()));
            };
            if inner.model.is_stopped(&pending.run_id) {
                return Err(ChangeError::RunStopped);
            }
            // A judge decides nothing about the structure it judges, so
            // whatever it asks for is refused before it is looked at.
            if asking.judge {
                return Err(ChangeError::JudgeMayNotAsk(pending.node_id.clone()));
            }
        }

        let current = inner.model.version();
        if let Some(expected) = submission.base_version {
            if expected != current {
                return Err(ChangeError::StaleBase { expected, current });
            }
        }
        let planned = self.plan_locked(&inner, &submission.changeset);
        // A node asked about the structure as it was when its activation
        // committed. If a change since then touched anything this request
        // touches, the node asked about something that is no longer there,
        // and it is told so before anything else is said about the request.
        // A change made by an earlier request from the same activation
        // does not count: those requests were made together.
        if let Some(pending) = asked_by {
            let wanted = Touched::of(&planned.ops);
            let stale = inner.model.changed_since(
                pending.asked_under,
                &wanted,
                Some(&pending.input_message_id),
            );
            if let Some((changed_in, what)) = stale {
                return Err(ChangeError::Stale {
                    asked_under: pending.asked_under,
                    changed_in,
                    what,
                });
            }
        }
        if !planned.is_ok() {
            return Err(ChangeError::Rejected(planned.errors));
        }
        // Valid is not enough: the requester needs authority, or consent.
        let grounds = authorize(
            inner.model.structure(),
            &planned,
            &submission.requester,
            submission.reverts.is_some(),
        )
        .map_err(ChangeError::Refused)?;

        // Hold the mailboxes of the nodes this change touches. A held node
        // starts no new activation; the one it is in runs to its commit.
        let hold: Vec<String> = planned
            .touched
            .iter()
            .filter(|node| inner.model.structure().nodes.contains_key(*node))
            .cloned()
            .collect();
        for node in &hold {
            inner.held.insert(node.clone());
        }
        let timeout = submission
            .wait_timeout
            .unwrap_or(self.shared.door_wait_timeout);
        let result = self
            .wait_for_held(&mut inner, &hold, timeout)
            .and_then(|()| self.convert_states(&mut inner, &planned))
            .and_then(|converted| {
                self.commit_change(
                    &mut inner, submission, &planned, grounds, asked_by, converted,
                )
            });
        for node in &hold {
            inner.held.remove(node);
            inner.make_ready(node);
        }
        self.shared.changed.notify_all();
        result
    }

    /// Wait for the held nodes to finish the activation each is in.
    fn wait_for_held(
        &self,
        inner: &mut parking_lot::MutexGuard<'_, Inner>,
        hold: &[String],
        timeout: Duration,
    ) -> Result<(), ChangeError> {
        let started = Instant::now();
        let deadline = started + timeout;
        loop {
            inner.check_alive()?;
            let waiting_on: Vec<String> = hold
                .iter()
                .filter(|node| inner.running.contains(*node))
                .cloned()
                .collect();
            if waiting_on.is_empty() {
                break;
            }
            if Instant::now() >= deadline {
                return Err(ChangeError::Timeout {
                    waiting_on,
                    waited: started.elapsed(),
                });
            }
            // Releases the lock while waiting, so the nodes being waited
            // for can commit and every other node keeps working.
            self.shared.changed.wait_until(inner, deadline);
        }
        Ok(())
    }

    /// What each node that the change moves to another version has, or
    /// has still to come back to it, that the new version does not
    /// accept. The first such node refuses the change.
    fn check_nothing_is_stranded(inner: &Inner, planned: &Plan) -> Result<(), ChangeError> {
        for op in &planned.ops {
            let Op::ChangeVersion {
                id,
                version,
                contract,
                ..
            } = op
            else {
                continue;
            };
            let not_accepted = inner.model.not_accepted_under(id, contract);
            if !not_accepted.is_empty() {
                return Err(ChangeError::WouldStrand {
                    node: id.clone(),
                    version: version.clone(),
                    not_accepted,
                });
            }
        }
        Ok(())
    }

    /// Call the converter for each node the change moves to another
    /// version, where the host registered one for that direction, and
    /// give the states that result. A node with no converter is not
    /// here: its state passes as it is.
    ///
    /// The nodes are held, and whatever each was running has committed,
    /// so no node's state changes while its converter runs. The kernel's
    /// lock is let go for the call: a converter is the host's code, and
    /// however long it takes, every other node goes on working.
    fn convert_states(
        &self,
        inner: &mut parking_lot::MutexGuard<'_, Inner>,
        planned: &Plan,
    ) -> Result<Converted, ChangeError> {
        // Not worth converting anything for a change that will be
        // refused. This is looked at again when the change commits.
        Self::check_nothing_is_stranded(inner, planned)?;
        let mut converted = Converted::default();
        for op in &planned.ops {
            let Op::ChangeVersion { id, version, .. } = op else {
                continue;
            };
            let Some(node) = inner.model.structure().nodes.get(id) else {
                continue;
            };
            let (component, from) = (node.component.clone(), node.version.clone());
            let Some(convert) = self.shared.components.converter(&component, &from, version) else {
                continue;
            };
            let state = inner.model.node_state(id);
            // What the converter is given is kept, to be held against
            // the node's state when the change commits.
            converted.given.push((id.clone(), state.clone()));
            let gave = parking_lot::MutexGuard::unlocked(inner, || {
                // Inside the converter this thread may not use the door
                // or the host's controls, as inside a handler.
                let _inside = crate::kernel::HandlerScope::enter();
                std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| convert(state)))
                    .unwrap_or_else(|_| Err("it panicked".to_owned()))
            });
            inner.check_alive()?;
            let state = gave.map_err(|detail| ChangeError::ConverterFailed {
                node: id.clone(),
                from: from.clone(),
                to: version.clone(),
                detail,
            })?;
            converted.replaced.push(ReplacedState {
                node_id: id.clone(),
                state: serde_json::Value::Object(state.into_iter().collect()),
            });
        }
        Ok(converted)
    }

    /// The state each converter was given must be the state its node
    /// has now, as the change commits. What a converter gave takes the
    /// place of the node's state whole, so it is a conversion of that
    /// state only if the state stood still while the converter ran.
    ///
    /// Three things keep it still. The door holds the node: a held node
    /// starts no activation, and the one it was in had committed before
    /// its converter was called. Only a node's own activations write
    /// its state, and a change record. And the door takes one change at
    /// a time, so no other change is made meanwhile. This check relies
    /// on none of them: if the state has moved, by whatever means, the
    /// change is refused and nothing is written.
    fn check_states_stand(model: &Model, given: &[(String, NodeState)]) -> Result<(), ChangeError> {
        match given
            .iter()
            .find(|(node, state)| model.node_state(node) != *state)
        {
            Some((node, _)) => Err(ChangeError::StateMoved { node: node.clone() }),
            None => Ok(()),
        }
    }

    /// Append the one record that makes the change, with everything that
    /// has to happen together with it.
    fn commit_change(
        &self,
        inner: &mut parking_lot::MutexGuard<'_, Inner>,
        submission: &Submission,
        planned: &Plan,
        grounds: Vec<EdgeGround>,
        asked_by: Option<&PendingRequest>,
        converted: Converted,
    ) -> Result<ChangeReceipt, ChangeError> {
        // The run that asked may have been stopped while the door waited.
        if asked_by.is_some_and(|pending| inner.model.is_stopped(&pending.run_id)) {
            return Err(ChangeError::RunStopped);
        }
        // Mail may have come for a held node while a converter ran.
        Self::check_nothing_is_stranded(inner, planned)?;
        // Its state may not have changed.
        Self::check_states_stand(&inner.model, &converted.given)?;
        let replaced_state = converted.replaced;
        // Mail for a node that is going away is dropped by id, inside
        // the change record: what it has in hand, what is queued, and
        // sends still waiting to get into its queue. Nothing can add to
        // these now: every node with an edge to a removed node is held
        // too.
        let dropped: Vec<MessageId> = planned
            .removed_nodes
            .iter()
            .flat_map(|node| inner.model.mail_for(node))
            .map(|message| message.id.clone())
            .collect();
        // A send that never got in is not lost if its sender can be
        // told. The model works that out the same way when it applies
        // the record, which lists every dropped message alike.
        let (undelivered, dead_lettered): (Vec<MessageId>, Vec<MessageId>) =
            dropped.iter().cloned().partition(|id| {
                inner
                    .model
                    .sender_would_be_told(id, &planned.target, &planned.removed_nodes)
            });
        // A removed node's timers are cancelled by the change record.
        // It does not list them: the model works them out when it
        // applies the record, as this does.
        let cancelled_timers: Vec<EffectId> = planned
            .removed_nodes
            .iter()
            .flat_map(|node| inner.model.timers_of(node))
            .collect();

        // Store the new structure before the record that names it, so the
        // log never points at a bundle that is not there.
        let bundle = planned
            .target
            .to_bundle(self.shared.engine.deployment_id().clone());
        futures::executor::block_on(self.shared.engine.put_bundle(&bundle))
            .map_err(KernelError::from)?;

        let version = planned.base_version + 1;
        let converted: Vec<String> = replaced_state
            .iter()
            .map(|replaced| replaced.node_id.clone())
            .collect();
        let to_json = |ops: &[Op]| serde_json::to_value(ops).expect("operations are valid JSON");
        // A node that asked is told, in the same record, unless the change
        // removed it.
        let outcome = asked_by
            .filter(|pending| planned.target.nodes.contains_key(&pending.node_id))
            .map(|pending| {
                outcome_message(
                    pending,
                    &pending.request.committed_type,
                    serde_json::json!({
                        "request": pending.request.id.as_str(),
                        "version": version,
                        "digest": planned.target_digest.hex(),
                    }),
                )
            });
        self.shared.commit(
            inner,
            RuntimeRecordV1::structure_changed(StructureChange {
                version,
                digest_before: planned.base_digest,
                digest_after: planned.target_digest,
                changeset: to_json(&planned.ops),
                inverse: to_json(&planned.inverse.ops),
                author: submission.author.clone(),
                reason: submission.reason.clone(),
                reverts: submission.reverts,
                dead_lettered: dropped,
                committed_at_ms: unix_time_ms(),
                requested_by: submission.requester.clone(),
                cause: asked_by.map(|pending| ChangeCause {
                    request_id: pending.request.id.clone(),
                    run_id: pending.run_id.clone(),
                    input_message_id: pending.input_message_id.clone(),
                }),
                charges: charges_for(planned, submission.reverts.is_some()),
                edge_grounds: grounds,
                outcome_message: outcome,
                replaced_state,
            }),
        )?;
        Ok(ChangeReceipt {
            version,
            digest_before: planned.base_digest,
            digest: planned.target_digest,
            dead_lettered,
            undelivered,
            cancelled_timers,
            converted,
            reverts: submission.reverts,
            warnings: planned.warnings.clone(),
        })
    }

    /// Take back the change that made `version`, as a further version.
    ///
    /// This submits that version's stored inverse. It is refused like any
    /// other change if the inverse no longer fits the current structure,
    /// and like `submit` when called on a thread that is running a handler.
    pub fn revert(
        &self,
        version: u64,
        author: impl Into<String>,
        reason: impl Into<String>,
    ) -> Result<ChangeReceipt, ChangeError> {
        if in_handler() {
            return Err(ChangeError::CalledFromHandler);
        }
        let inverse = {
            let inner = self.shared.inner.lock();
            inner
                .model
                .history()
                .iter()
                .find(|entry| entry.version == version && version != GENESIS_VERSION)
                .map(|entry| entry.inverse.clone())
                .ok_or(ChangeError::NotRevertible(version))?
        };
        let mut submission = Submission::new(inverse, author, reason);
        submission.reverts = Some(version);
        self.submit(submission)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;
    use std::sync::Mutex;

    use graphreact_persistence::{
        ActivationCommit, ActivationFlow, DurableStateWrite, EffectAdapterRegistry, RunStatus,
    };
    use serde_json::json;

    use super::*;
    use crate::{
        ActivationCtx, Component, Components, Contract, HandlerError, Incoming, Kernel,
        KernelConfig, Structure,
    };

    const A_WHILE: Duration = Duration::from_secs(10);

    /// One node, `a`, of a component at two versions. Each message it
    /// handles adds one to `n` in its state. The converter from the
    /// first version to the second says when it has been called, and
    /// then waits to be told to go on.
    fn counters(entered: mpsc::Sender<()>, go_on: mpsc::Receiver<()>) -> Components {
        let counter = |version: &str| {
            Component::new(
                Contract::new().accepts_external(["go"]),
                |ctx: &mut ActivationCtx<'_>, _: &Incoming| -> Result<(), HandlerError> {
                    let n = ctx
                        .state("n")
                        .and_then(serde_json::Value::as_u64)
                        .unwrap_or(0);
                    ctx.set_state("n", json!(n + 1));
                    Ok(())
                },
            )
            .version(version)
        };
        let (entered, go_on) = (Mutex::new(entered), Mutex::new(go_on));
        Components::new()
            .register("Counter", counter("1"))
            .register("Counter", counter("2"))
            .with_converter("Counter", "1", "2", move |mut state| {
                let _ = entered.lock().unwrap().send(());
                let _ = go_on.lock().unwrap().recv_timeout(A_WHILE);
                state.insert("converted".into(), json!(true));
                Ok(state)
            })
    }

    #[test]
    fn a_change_is_refused_if_a_nodes_state_is_not_the_state_its_converter_was_given() {
        let dir = tempfile::tempdir().unwrap();
        let (entered, has_entered) = mpsc::channel();
        let (go_on, may_go_on) = mpsc::channel();
        let components = counters(entered, may_go_on);
        let structure =
            Structure::new().with_node(components.node_at("a", "Counter", "1").unwrap());
        let kernel = Kernel::create(
            &KernelConfig::new(dir.path()),
            components.clone(),
            EffectAdapterRegistry::default(),
            structure,
        )
        .unwrap();
        let run = kernel.send("a", "go", json!({})).unwrap();
        assert!(kernel.wait_until(A_WHILE, |model| {
            model.run_status(&run) == Some(RunStatus::Succeeded)
        }));
        let door = kernel.door();
        let to_second = components.change_to("a", "Counter", "2").unwrap();

        let refused = std::thread::scope(|scope| {
            let changing = scope
                .spawn(|| door.submit(Submission::new(to_second, "test", "the second version")));
            has_entered
                .recv_timeout(A_WHILE)
                .expect("the converter was called");
            // The converter has the node's state, `n` at one, and is
            // running. The door holds the node, so a message that comes
            // for it now is taken into its hand and not handled.
            kernel.send("a", "go", json!({})).unwrap();
            // Nothing in the kernel writes a held node's state. So the
            // test does, as no part of the kernel can: it commits, for
            // the held node, the activation that the hold is keeping
            // from starting, with a write to the node's state.
            {
                let mut inner = door.shared.inner.lock();
                let input = inner
                    .model
                    .mailbox("a")
                    .and_then(|mail| mail.front().cloned())
                    .expect("the message is in the node's hand");
                let behind_the_hold = RuntimeRecordV1::ActivationCommitted(ActivationCommit {
                    run_id: input.run_id.clone(),
                    attempt_id: input.attempt_id.clone(),
                    input_message_id: input.id.clone(),
                    state_writes: vec![DurableStateWrite {
                        node_id: "a".into(),
                        key: "n".into(),
                        value: json!(2),
                    }],
                    emitted_messages: Vec::new(),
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
                    flow: ActivationFlow {
                        committed_at_ms: unix_time_ms(),
                        ..ActivationFlow::default()
                    },
                });
                door.shared.commit(&mut inner, behind_the_hold).unwrap();
                assert_eq!(inner.model.node_state("a")["n"], json!(2));
            }
            go_on.send(()).unwrap();
            changing.join().unwrap()
        });

        // What the converter gave is a conversion of a state the node no
        // longer has. The change is refused, and names the node.
        assert!(
            matches!(&refused, Err(ChangeError::StateMoved { node }) if node == "a"),
            "{refused:?}"
        );
        assert_eq!(refusal_kind(&refused.unwrap_err()), RefusalKind::Invalid);
        // Nothing was changed and no change was written: the node is at
        // its first version, with the state it had, unconverted.
        assert_eq!(kernel.version(), GENESIS_VERSION);
        assert_eq!(kernel.structure().nodes["a"].version, "1");
        assert!(!kernel
            .log()
            .unwrap()
            .iter()
            .any(|record| matches!(record, RuntimeRecordV1::StructureChanged(_))));
        assert_eq!(kernel.state("a", "n"), Some(json!(2)));
        assert_eq!(kernel.state("a", "converted"), None);
        // The node is let go, and works.
        let run = kernel.send("a", "go", json!({})).unwrap();
        assert!(kernel.wait_until(A_WHILE, |model| {
            model.run_status(&run) == Some(RunStatus::Succeeded)
        }));
        assert_eq!(kernel.state("a", "n"), Some(json!(3)));
        assert_eq!(kernel.fault(), None);
    }

    #[test]
    fn states_stand_when_each_is_what_its_converter_was_given() {
        let state = |n: u64| NodeState::from([("n".to_owned(), json!(n))]);
        let model = Model::genesis(crate::structure::fixtures::pipeline());
        // A node with no state has an empty one.
        assert!(ChangeDoor::check_states_stand(&model, &[]).is_ok());
        assert!(
            ChangeDoor::check_states_stand(&model, &[("builder".into(), NodeState::new())]).is_ok()
        );
        // One that is not what was given refuses, and the first is named.
        assert!(matches!(
            ChangeDoor::check_states_stand(
                &model,
                &[
                    ("shipper".into(), NodeState::new()),
                    ("builder".into(), state(1)),
                ]
            ),
            Err(ChangeError::StateMoved { node }) if node == "builder"
        ));
    }
}
