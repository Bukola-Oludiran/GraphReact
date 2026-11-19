//! The change door: the one way the structure changes.
//!
//! Every caller submits the same thing through the same call,
//! [`ChangeDoor::submit`]. The host uses it today. A node's change will go
//! through the same call when nodes are allowed to change structure;
//! nothing here knows or cares who is calling. [`ChangeDoor::revert`] is a
//! convenience that builds a submission from a stored inverse and goes
//! through `submit`.
//!
//! A node's request must not be submitted from inside its handler. A change
//! that touches the asking node would wait on the very activation that is
//! making it, and time out. The request is to be an output of the
//! activation, submitted by the kernel once that activation has committed.
//! That is decided but not built: nodes cannot ask for changes yet.
//!
//! A change pauses only the nodes it touches. The door holds their
//! mailboxes, waits for the activation each is in to finish, appends one
//! record, and releases them. Every other node keeps running throughout.

use std::sync::Arc;
use std::time::{Duration, Instant};

use graphreact_persistence::{
    DeploymentDigest, MessageId, Party, PersistenceEngine, RuntimeRecordV1, StructureChange,
};

use crate::changeset::{plan, Changeset, Op, Plan, PlanError};
use crate::kernel::{unix_time_ms, Inner, KernelError, Shared};
use crate::model::GENESIS_VERSION;
use crate::structure::ValidationWarning;

/// A request to change the structure.
#[derive(Debug, Clone)]
pub struct Submission {
    pub changeset: Changeset,
    /// Who is asking. Free text in this slice.
    pub author: String,
    pub reason: String,
    /// If set, the change is refused unless this is the current version.
    pub base_version: Option<u64>,
    /// How long to wait for touched nodes to finish their current
    /// activation. Defaults to the kernel's setting.
    pub wait_timeout: Option<Duration>,
    /// The version this change takes back, if it is a revert.
    pub reverts: Option<u64>,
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
        }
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
    /// Messages that were waiting for a node the change removed.
    pub dead_lettered: Vec<MessageId>,
    pub reverts: Option<u64>,
    /// Things the change newly allows that are probably not wanted.
    pub warnings: Vec<ValidationWarning>,
}

#[derive(Debug, thiserror::Error)]
pub enum ChangeError {
    #[error("change rejected: {}", .0.iter().map(ToString::to_string).collect::<Vec<_>>().join("; "))]
    Rejected(Vec<PlanError>),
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
    #[error(transparent)]
    Kernel(#[from] KernelError),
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
            if let Op::AddNode { node } = op {
                planned.errors.extend(self.shared.components.check(node));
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
    pub fn submit(&self, submission: Submission) -> Result<ChangeReceipt, ChangeError> {
        // One change at a time, so a plan stays valid until it commits.
        let _one_at_a_time = self.shared.door.lock();
        let mut inner = self.shared.inner.lock();
        inner.check_alive()?;

        let current = inner.model.version();
        if let Some(expected) = submission.base_version {
            if expected != current {
                return Err(ChangeError::StaleBase { expected, current });
            }
        }
        let planned = self.plan_locked(&inner, &submission.changeset);
        if !planned.is_ok() {
            return Err(ChangeError::Rejected(planned.errors));
        }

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
        let result = self.commit_held(&mut inner, &submission, &planned, &hold, timeout);
        for node in &hold {
            inner.held.remove(node);
            inner.make_ready(node);
        }
        self.shared.changed.notify_all();
        result
    }

    fn commit_held(
        &self,
        inner: &mut parking_lot::MutexGuard<'_, Inner>,
        submission: &Submission,
        planned: &Plan,
        hold: &[String],
        timeout: Duration,
    ) -> Result<ChangeReceipt, ChangeError> {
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

        // Mail waiting for a node that is going away is dead-lettered by
        // id, inside the change record. Nothing can add to these mailboxes
        // now: every node with an edge to a removed node is held too.
        let dead_lettered: Vec<MessageId> = planned
            .removed_nodes
            .iter()
            .filter_map(|node| inner.model.mailbox(node))
            .flatten()
            .map(|message| message.id.clone())
            .collect();

        // Store the new structure before the record that names it, so the
        // log never points at a bundle that is not there.
        let bundle = planned
            .target
            .to_bundle(self.shared.engine.deployment_id().clone());
        futures::executor::block_on(self.shared.engine.put_bundle(&bundle))
            .map_err(KernelError::from)?;

        let version = planned.base_version + 1;
        let to_json = |ops: &[Op]| serde_json::to_value(ops).expect("operations are valid JSON");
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
                dead_lettered: dead_lettered.clone(),
                committed_at_ms: unix_time_ms(),
                requested_by: Party::Host,
                cause: None,
                charges: Vec::new(),
                edge_grounds: Vec::new(),
                outcome_message: None,
            }),
        )?;
        Ok(ChangeReceipt {
            version,
            digest_before: planned.base_digest,
            digest: planned.target_digest,
            dead_lettered,
            reverts: submission.reverts,
            warnings: planned.warnings.clone(),
        })
    }

    /// Take back the change that made `version`, as a further version.
    ///
    /// This submits that version's stored inverse. It is refused like any
    /// other change if the inverse no longer fits the current structure.
    pub fn revert(
        &self,
        version: u64,
        author: impl Into<String>,
        reason: impl Into<String>,
    ) -> Result<ChangeReceipt, ChangeError> {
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
