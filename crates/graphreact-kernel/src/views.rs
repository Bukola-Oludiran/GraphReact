//! Views of flow: who has what in hand, what is queued, and what is
//! waiting to leave, by node and by run.
//!
//! A view is read from a store and nothing else. It opens nothing for
//! writing and takes no lock, so it never changes the store and can be
//! taken while a kernel is running on it. It says how things stood at
//! the last record it read.

use std::collections::BTreeMap;

use graphreact_persistence::{
    DeadLetterCause, DeploymentDigest, MessageId, RunId, RuntimeRecordV1,
};

use crate::kernel::{genesis_of, read_model, KernelError};
use crate::model::{HostHold, Model};
use crate::replay::run_of;
use crate::snapshot::StorePlace;

/// How one node stands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NodeFlow {
    /// Messages waiting in its queue for a seat.
    pub queue_depth: usize,
    pub queue_limit: u32,
    /// Work it has in hand.
    pub seats_in_use: usize,
    pub capacity: u32,
    /// Of the seats in use, those the node is holding with nothing
    /// outstanding.
    pub held: usize,
    /// Messages it has sent that are still waiting to get into their
    /// target's queue.
    pub sends_waiting: usize,
    /// How many messages have been given a seat here. The two waits are
    /// taken over these.
    pub seated: u64,
    /// The average time from a message arriving here to its getting a
    /// seat, over the messages that have got one.
    pub average_wait_ms: Option<u64>,
    /// The longest such wait.
    pub longest_wait_ms: Option<u64>,
    /// How many of the messages it has sent have got into their
    /// target's queue or a seat, or have stopped waiting to: given up,
    /// or dropped with their target or their run. The two waits to
    /// leave are taken over these. A send that is still waiting is in
    /// `sends_waiting` and not here.
    pub sent: u64,
    /// The average time a send spent waiting to leave this node, over
    /// those sends. One that found room at once waited nought.
    pub average_send_wait_ms: Option<u64>,
    /// The longest such wait.
    pub longest_send_wait_ms: Option<u64>,
    /// Whether the host has paused it: it handles nothing.
    pub paused: bool,
    /// Whether the host is draining it: it takes in nothing new.
    pub draining: bool,
    /// How many times in a row its handler has failed.
    pub failures_in_a_row: u32,
    /// Why it takes no work, if it is suspended.
    pub suspended: Option<Suspended>,
}

/// A suspended node, as a view shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Suspended {
    /// Since when: the stamp of the failure that suspended it.
    pub since_ms: u64,
    /// How many times in a row its handler had failed by then.
    pub failures: u32,
    /// The node that funds it, which may resume or replace it. `None`
    /// for a node the host funds: it is the host's to see to.
    pub funder: Option<String>,
    /// Whether the funder has been sent word. Always false for a node
    /// the host funds, and for one whose funder does not take such
    /// word.
    pub funder_told: bool,
}

/// Where a message of a run is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Standing {
    /// In a node's queue, waiting for a seat.
    Queued,
    /// In a node's hand: seated, whether or not it has been handled yet.
    InHand,
    /// Still with its sender, waiting for room in its target's queue.
    WaitingToBeSent,
}

/// One message of a run that is not finished with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MessageStanding {
    pub message_id: MessageId,
    /// The node it is at: the node whose queue or hand it is in, or the
    /// sender it has not yet left.
    pub at: String,
    /// The node it is for. The same as `at` unless it is waiting to be
    /// sent.
    pub to: String,
    pub standing: Standing,
    /// Since when it has stood there: the stamp of the record that put
    /// it there.
    pub since_ms: u64,
    /// For a message in hand, whether its node is holding it.
    pub held: bool,
}

/// How a store's flow stood at its last record.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FlowView {
    /// The stamp of the last record read.
    pub as_of_ms: u64,
    pub nodes: BTreeMap<String, NodeFlow>,
    /// Every message queued, in hand or waiting to be sent, by run. A
    /// run with none is not listed.
    pub runs: BTreeMap<RunId, Vec<MessageStanding>>,
}

impl FlowView {
    /// The view of a model that has already been read.
    #[must_use]
    pub fn of(model: &Model) -> Self {
        let structure = model.structure();
        let mut nodes: BTreeMap<String, NodeFlow> = structure
            .nodes
            .iter()
            .map(|(id, spec)| {
                let seats = model.seats(id);
                (
                    id.clone(),
                    NodeFlow {
                        queue_depth: model.queue(id).count(),
                        queue_limit: spec.queue_limit,
                        seats_in_use: seats.len(),
                        capacity: spec.capacity,
                        held: seats.iter().filter(|seat| seat.held).count(),
                        sends_waiting: 0,
                        seated: 0,
                        average_wait_ms: None,
                        longest_wait_ms: None,
                        sent: 0,
                        average_send_wait_ms: None,
                        longest_send_wait_ms: None,
                        paused: model.host_hold(id) == HostHold::Paused,
                        draining: model.host_hold(id) == HostHold::Draining,
                        failures_in_a_row: model.failures_in_a_row(id),
                        suspended: model.suspension(id).map(|suspension| Suspended {
                            since_ms: suspension.since_ms,
                            failures: suspension.failures,
                            funder: spec.funder.clone(),
                            funder_told: suspension.told,
                        }),
                    },
                )
            })
            .collect();
        for sent in model.waiting_sends() {
            if let Some(node) = nodes.get_mut(&sent.message.from) {
                node.sends_waiting += 1;
            }
        }
        // The wait of every message that has got a seat at a node that
        // is still there, and the wait to leave of every send from one.
        let mut waits: BTreeMap<&str, Vec<u64>> = BTreeMap::new();
        let mut waits_to_leave: BTreeMap<&str, Vec<u64>> = BTreeMap::new();
        for passage in model.passages().values() {
            if let (Some(arrived), Some(seated)) = (passage.arrived_at_ms, passage.seated_at_ms) {
                waits
                    .entry(passage.node.as_str())
                    .or_default()
                    .push(seated.saturating_sub(arrived));
            }
            let waited_to_leave = match (
                passage.sent_at_ms,
                passage.arrived_at_ms,
                passage.stopped_waiting_at_ms,
            ) {
                // It found room at once.
                (None, Some(_), _) => Some(0),
                // It waited, and then got in, or stopped waiting.
                (Some(sent), Some(ended), _) | (Some(sent), None, Some(ended)) => {
                    Some(ended.saturating_sub(sent))
                }
                // It is waiting still, or was for a node that is gone.
                _ => None,
            };
            if let Some(waited) = waited_to_leave {
                waits_to_leave
                    .entry(passage.from.as_str())
                    .or_default()
                    .push(waited);
            }
        }
        for (node, waits) in waits {
            let Some(view) = nodes.get_mut(node) else {
                continue;
            };
            let count = waits.len() as u64;
            view.seated = count;
            view.average_wait_ms = Some(waits.iter().sum::<u64>() / count.max(1));
            view.longest_wait_ms = waits.iter().max().copied();
        }
        // A message from outside, or a notice, was sent by no node and
        // is in nobody's figures.
        for (node, waits) in waits_to_leave {
            let Some(view) = nodes.get_mut(node) else {
                continue;
            };
            let count = waits.len() as u64;
            view.sent = count;
            view.average_send_wait_ms = Some(waits.iter().sum::<u64>() / count.max(1));
            view.longest_send_wait_ms = waits.iter().max().copied();
        }

        let mut runs: BTreeMap<RunId, Vec<MessageStanding>> = BTreeMap::new();
        for id in structure.nodes.keys() {
            for seat in model.seats(id) {
                runs.entry(seat.run_id.clone())
                    .or_default()
                    .push(MessageStanding {
                        message_id: seat.item.clone(),
                        at: id.clone(),
                        to: id.clone(),
                        standing: Standing::InHand,
                        since_ms: seat.seated_at_ms,
                        held: seat.held,
                    });
            }
            for message in model.queue(id) {
                let since_ms = model
                    .passage(&message.id)
                    .and_then(|passage| passage.arrived_at_ms)
                    .unwrap_or_default();
                runs.entry(message.run_id.clone())
                    .or_default()
                    .push(MessageStanding {
                        message_id: message.id.clone(),
                        at: id.clone(),
                        to: id.clone(),
                        standing: Standing::Queued,
                        since_ms,
                        held: false,
                    });
            }
        }
        for sent in model.waiting_sends() {
            runs.entry(sent.message.run_id.clone())
                .or_default()
                .push(MessageStanding {
                    message_id: sent.message.id.clone(),
                    at: sent.message.from.clone(),
                    to: sent.message.to.clone(),
                    standing: Standing::WaitingToBeSent,
                    since_ms: sent.since_ms,
                    held: false,
                });
        }
        for standing in runs.values_mut() {
            standing.sort_by(|a, b| (a.since_ms, &a.message_id).cmp(&(b.since_ms, &b.message_id)));
        }
        Self {
            as_of_ms: model.now_ms(),
            nodes,
            runs,
        }
    }
}

/// Read a store and say how its flow stands. The store is not changed,
/// and a kernel may be running on it.
pub fn flow_view(store: impl Into<StorePlace>) -> Result<FlowView, KernelError> {
    Ok(FlowView::of(&read_model(store)?))
}

/// One node that took part in a run, as the code it then was.
///
/// A node that was replaced under its id while the run was going, or
/// moved to another version of its component, is two participants: the
/// run was handled by two different pieces of code.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Participant {
    pub node_id: String,
    pub component: String,
    pub version: String,
    pub judge: bool,
    /// The structures it took part under, in the order they came.
    pub digests: Vec<DeploymentDigest>,
    /// Messages of the run it handled.
    pub activations: u64,
    /// Messages of the run its handler failed on.
    pub failed_activations: u64,
    /// Dispatches of effects it asked for in the run, each attempt one.
    pub effect_dispatches: u64,
}

/// Who took part in a run: every node that handled one of its messages,
/// failed on one, or had an effect of it dispatched, with the component
/// and version each was at the time. In the order they first took part.
///
/// This is read from the store's records from the first, so that it can
/// be worked out for a run however old: the archived segments are read
/// too. A store whose archive was moved away is named with where it
/// went. `None` if the store knows no such run.
pub fn run_participants(
    store: impl Into<StorePlace>,
    run: &RunId,
) -> Result<Option<Vec<Participant>>, KernelError> {
    let place: StorePlace = store.into();
    let reader = place.reader()?;
    let log = reader.read_log()?;
    if log.first_sequence != 0 {
        return Err(KernelError::LogIncomplete {
            first_available: log.first_sequence,
            passed_over: Vec::new(),
        });
    }
    let mut model = Model::genesis(genesis_of(&reader)?);
    let mut found: Vec<Participant> = Vec::new();
    for record in &log.records {
        // Which run the record is of, and at which node, has to be read
        // before it is applied: applying it takes the message out of
        // its mailbox, and the effect out of those that are pending.
        let of_this_run = run_of(record, |effect| {
            model
                .pending_effects()
                .get(effect)
                .map(|pending| pending.intent.run_id.clone())
        })
        .is_some_and(|of| of == *run);
        let part = match record {
            _ if !of_this_run => None,
            RuntimeRecordV1::ActivationCommitted(commit) => model
                .place_of(&commit.input_message_id)
                .map(|(node, _)| (node.to_owned(), Part::Handled)),
            RuntimeRecordV1::MessageDeadLettered {
                node_id,
                cause: DeadLetterCause::HandlerFailed,
                ..
            } => Some((node_id.clone(), Part::Failed)),
            RuntimeRecordV1::EffectDispatched { effect_id, .. } => model
                .pending_effects()
                .get(effect_id)
                // An effect whose node has been removed is not that
                // node's doing any longer, whatever has its id now.
                .filter(|pending| pending.orphaned_in.is_none())
                .map(|pending| (pending.intent.node_id.clone(), Part::Dispatched)),
            _ => None,
        };
        if let Some((node_id, part)) = part {
            if let Some(spec) = model.structure().nodes.get(&node_id) {
                let digest = model.digest();
                let index = found
                    .iter()
                    .position(|known| {
                        known.node_id == node_id
                            && known.component == spec.component
                            && known.version == spec.version
                            && known.judge == spec.judge
                    })
                    .unwrap_or_else(|| {
                        found.push(Participant {
                            node_id: node_id.clone(),
                            component: spec.component.clone(),
                            version: spec.version.clone(),
                            judge: spec.judge,
                            digests: Vec::new(),
                            activations: 0,
                            failed_activations: 0,
                            effect_dispatches: 0,
                        });
                        found.len() - 1
                    });
                let participant = &mut found[index];
                if participant.digests.last() != Some(&digest) {
                    participant.digests.push(digest);
                }
                match part {
                    Part::Handled => participant.activations += 1,
                    Part::Failed => participant.failed_activations += 1,
                    Part::Dispatched => participant.effect_dispatches += 1,
                }
            }
        }
        model.apply(record)?;
    }
    Ok(model.run_status(run).map(|_| found))
}

/// What a node did in a run, by one record.
#[derive(Clone, Copy)]
enum Part {
    Handled,
    Failed,
    Dispatched,
}
