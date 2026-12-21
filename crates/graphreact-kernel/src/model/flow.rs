//! Seats, queues and sends that wait: where every undelivered message is.
//!
//! All of it is worked out from the log, in order. No record says "this
//! message got a seat". The record that freed the seat says it, by being
//! where it is in the log, and the time is that record's stamp. The live
//! kernel and recovery fold the same records, so they agree on who has a
//! seat, who is queued and which send goes in next.

use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};

use graphreact_persistence::{
    ChangeRequestId, DurableMessage, EffectId, MessageId, NodeControl, RunId, SEND_UNDELIVERED,
};
use serde::{Deserialize, Serialize};

use super::{Applied, Model, ModelError};
use crate::kernel::FLOW;
use crate::structure::Structure;

/// Where an undelivered message is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Place {
    /// With its node, to be handled next or soon: a work message in hand,
    /// or the answer to something the node asked for.
    Ready,
    /// In its target's queue, waiting for a seat.
    Queued,
    /// Still with its sender: the target's queue is full.
    WaitingToLeave,
}

/// One item a node has in hand.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Seat {
    /// The work message that took the seat.
    pub item: MessageId,
    pub run_id: RunId,
    pub seated_at_ms: u64,
    /// What is not finished on this item: its own message until it is
    /// handled, each effect and change request the node asked for on it,
    /// each answer not yet handled, and each send waiting to leave.
    pub outstanding: u32,
    /// Whether the node is holding the item: it keeps its seat, with
    /// nothing outstanding, until a later activation releases it or
    /// the hold runs out.
    pub held: bool,
    /// While it is held: since when, and for how long it may be.
    pub hold: Option<HoldTerms>,
    /// How many holds of this item have run out. It tells one word that
    /// a hold expired from the next.
    pub expiries: u32,
}

/// Since when an item has been held, and how long the hold may last.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct HoldTerms {
    pub since_ms: u64,
    pub for_ms: u64,
    /// How much time the store had spent with no process running when
    /// the hold began. Time down does not count toward it.
    pub(super) downtime_before_ms: u64,
}

impl HoldTerms {
    /// How long the item has been held at `now_ms`, not counting time down.
    #[must_use]
    pub fn held_ms(&self, now_ms: u64, downtime_ms: u64) -> u64 {
        now_ms
            .saturating_sub(self.since_ms)
            .saturating_sub(downtime_ms.saturating_sub(self.downtime_before_ms))
    }

    /// The moment the hold runs out, given the time down seen so far.
    #[must_use]
    pub fn due_at_ms(&self, downtime_ms: u64) -> u64 {
        self.since_ms
            .saturating_add(self.for_ms)
            .saturating_add(downtime_ms.saturating_sub(self.downtime_before_ms))
    }
}

/// An item at a node: what a seat is kept for.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ItemRef {
    pub node: String,
    pub item: MessageId,
}

/// A message its sender has committed to and its target has no room for.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WaitingSend {
    pub message: DurableMessage,
    /// The item at the sender that keeps its seat until this goes
    /// through. `None` once the sender has gone.
    pub item: Option<ItemRef>,
    pub since_ms: u64,
    /// How long it may wait before it is given up.
    pub wait_ms: u64,
    /// How much time the store had spent with no process running when
    /// the wait began. Time down does not count toward the wait.
    pub(super) downtime_before_ms: u64,
}

/// When a work message arrived, got a seat and gave it up. Each time is
/// the stamp of the record that caused it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Passage {
    /// The node it was for.
    pub node: String,
    /// Who sent it: a node, or one of the kernel's own names for a
    /// message from outside or a notice.
    pub from: String,
    pub run_id: RunId,
    /// When it began waiting to leave its sender, if it had to.
    pub sent_at_ms: Option<u64>,
    /// When a send that had to wait stopped waiting without getting in:
    /// it was given up, or dropped with its target or its run.
    pub stopped_waiting_at_ms: Option<u64>,
    /// When it reached its target: its queue, or a seat at once.
    pub arrived_at_ms: Option<u64>,
    pub seated_at_ms: Option<u64>,
    pub freed_at_ms: Option<u64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum UndeliveredWhy {
    /// The sender asked to be refused at once, and the target was full.
    RefusedFull,
    /// The send waited for room as long as it may.
    GaveUp,
    /// The send was waiting for room at a node that a change removed.
    TargetRemoved,
}

impl UndeliveredWhy {
    /// The word the sender is given.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::RefusedFull => "refused_full",
            Self::GaveUp => "deadline",
            Self::TargetRemoved => "target_removed",
        }
    }
}

/// The message that tells a node one of its sends was not delivered. It
/// travels on a system route, as an effect's result does.
///
/// Everything in it comes from the send and from `at_ms`, so whoever
/// makes it makes the same message: the kernel when it writes it into a
/// record, and the model when a change record drops a waiting send and
/// carries no message of its own.
pub(crate) fn told_of(message: &DurableMessage, why: UndeliveredWhy, at_ms: u64) -> DurableMessage {
    DurableMessage {
        // A send is refused, given up or dropped once, so its id gives
        // this one's.
        id: MessageId::derived("undelivered", &[message.id.as_str()]),
        run_id: message.run_id.clone(),
        attempt_id: message.attempt_id.clone(),
        correlation_id: message.correlation_id.clone(),
        from: FLOW.to_owned(),
        to: message.from.clone(),
        message_type: SEND_UNDELIVERED.to_owned(),
        payload: serde_json::json!({
            "message_id": message.id.as_str(),
            "to": message.to,
            "message_type": message.message_type,
            "payload": message.payload,
            "why": why.as_str(),
        }),
        ttl: 0,
        created_at_ms: at_ms,
        direct: false,
    }
}

/// A send that did not reach its target and will not.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Undelivered {
    pub message: DurableMessage,
    pub why: UndeliveredWhy,
    /// Whether the sender was told.
    pub told: bool,
    pub at_ms: u64,
}

/// A node's standing ask to be told when a queue it funds stays full.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Watch {
    pub after_ms: u64,
    pub notice_type: String,
}

/// Since when a watched queue has been full without a break.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct FullSince {
    pub since_ms: u64,
    pub(super) downtime_before_ms: u64,
}

/// Where a schedule stands: from when its slots are counted, and the
/// last slot a firing has covered.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScheduleState {
    /// The stamp its slots are counted from: that of the change that
    /// added the schedule or last changed it. For a schedule in the
    /// first structure, which no change added, it is the stamp of the
    /// store's first record, and `None` until there is one.
    pub anchor_ms: Option<u64>,
    /// The last slot fired for, counted from one. Nought before any.
    pub last_slot: u64,
}

/// What the host has done to a node that is not a structural change.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum HostHold {
    /// Nothing. The node takes mail and handles it.
    #[default]
    Open,
    /// Paused: it handles nothing, and still takes mail into its queue
    /// until that is full.
    Paused,
    /// Draining: it handles what it has in hand and in its queue, and
    /// takes in nothing new, as if it were full.
    Draining,
}

/// Why a node takes nothing more just now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoRoom {
    /// Every seat is taken and its queue is at its limit, and nothing
    /// has stopped the node: it will make room as it works.
    Full,
    /// The host is draining it. It takes in nothing new, however much
    /// room it has, until the host resumes it.
    Draining,
    /// The host paused it and its queue has filled. It makes no room
    /// until the host resumes it.
    Paused,
    /// It is suspended and its queue has filled. It makes no room until
    /// it is resumed or replaced.
    Suspended,
}

/// A node that takes no work because its handler failed too many times
/// in a row.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Suspension {
    /// The stamp of the failure that suspended it.
    pub since_ms: u64,
    /// How many times in a row its handler had failed by then.
    pub failures: u32,
    /// What the last of those failures said.
    pub reason: String,
    /// Whether its funder has been sent word. Never, for a node the
    /// host funds or one whose funder does not take such word.
    pub told: bool,
}

/// An effect the kernel settled as timed out, kept so that what its call
/// counts if it comes back late goes to the right meter.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct TimedOut {
    pub node: String,
    pub orphaned_in: Option<u64>,
}

/// A message taken out of wherever it was.
pub(super) struct Removed {
    pub message: DurableMessage,
    pub place: Place,
    /// The item it counted against: the item itself for a work message
    /// in hand, the item an answer belongs to, or the sender's item for
    /// a send that was waiting to leave.
    pub item: Option<ItemRef>,
}

/// Who sent a work message along an edge, and how long it may wait.
pub(super) struct Sender {
    pub item: Option<ItemRef>,
    pub wait_ms: u64,
}

#[derive(Debug, Default, PartialEq, Serialize, Deserialize)]
pub(super) struct Flow {
    /// Work waiting for a seat, per node, oldest first.
    pub queues: BTreeMap<String, VecDeque<DurableMessage>>,
    /// Sends waiting to get into a node's queue, per target, oldest
    /// first across all senders.
    pub waiting: BTreeMap<String, VecDeque<WaitingSend>>,
    pub seats: BTreeMap<String, Vec<Seat>>,
    /// Where each undelivered message is, and at which node.
    pub places: HashMap<MessageId, (String, Place)>,
    /// The item each answer waiting to be handled belongs to.
    pub reply_items: HashMap<MessageId, ItemRef>,
    pub effect_items: HashMap<EffectId, ItemRef>,
    pub request_items: HashMap<ChangeRequestId, ItemRef>,
    pub passages: HashMap<MessageId, Passage>,
    pub undelivered: Vec<Undelivered>,
    /// By the node that asked and the node whose queue it is.
    pub watches: BTreeMap<(String, String), Watch>,
    pub full_since: BTreeMap<String, FullSince>,
    /// Asks already answered for the present spell of fullness.
    pub noticed: BTreeSet<(String, String)>,
    /// Each notice not yet handled, with the ask it answers: the node
    /// that asked, and the node whose queue it is.
    pub notice_of: HashMap<MessageId, (String, String)>,
    pub timed_out: HashMap<EffectId, TimedOut>,
    /// Where each schedule stands, by its node and its name.
    pub schedules: BTreeMap<(String, String), ScheduleState>,
    /// How many times in a row each node's handler has failed. A node
    /// whose last activation committed is not here.
    pub failures: BTreeMap<String, u32>,
    /// The nodes that are suspended.
    pub suspended: BTreeMap<String, Suspension>,
    /// Each word to a funder that is not yet handled, with the
    /// suspended node it is about.
    pub suspension_notices: HashMap<MessageId, String>,
    /// The nodes the host has paused or is draining.
    pub host_holds: BTreeMap<String, HostHold>,
    /// For each set-aside message that was sent again, the runs that
    /// started.
    pub resent: HashMap<MessageId, Vec<RunId>>,
    /// The stamp of the latest record applied.
    pub now_ms: u64,
    /// Time the store has spent with no process running on it, as far
    /// as its `Resumed` records say.
    pub downtime_ms: u64,
}

impl WaitingSend {
    /// How long this has waited at `now_ms`, not counting time down.
    #[must_use]
    pub fn waited_ms(&self, now_ms: u64, downtime_ms: u64) -> u64 {
        now_ms
            .saturating_sub(self.since_ms)
            .saturating_sub(downtime_ms.saturating_sub(self.downtime_before_ms))
    }

    /// The moment its wait runs out, given the time down seen so far.
    #[must_use]
    pub fn due_at_ms(&self, downtime_ms: u64) -> u64 {
        self.since_ms
            .saturating_add(self.wait_ms)
            .saturating_add(downtime_ms.saturating_sub(self.downtime_before_ms))
    }
}

impl FullSince {
    /// How long the queue has been full at `now_ms`, not counting time down.
    #[must_use]
    pub fn full_for_ms(&self, now_ms: u64, downtime_ms: u64) -> u64 {
        now_ms
            .saturating_sub(self.since_ms)
            .saturating_sub(downtime_ms.saturating_sub(self.downtime_before_ms))
    }
}

impl Model {
    fn capacity(&self, node: &str) -> usize {
        self.structure
            .nodes
            .get(node)
            .map_or(0, |spec| spec.capacity as usize)
    }

    fn queue_limit(&self, node: &str) -> usize {
        self.structure
            .nodes
            .get(node)
            .map_or(0, |spec| spec.queue_limit as usize)
    }

    fn seated(&self, node: &str) -> usize {
        self.flow.seats.get(node).map_or(0, Vec::len)
    }

    fn queued(&self, node: &str) -> usize {
        self.flow.queues.get(node).map_or(0, VecDeque::len)
    }

    /// Room at a node for the send at the head of those waiting to get
    /// in: a free seat, if nothing is queued ahead, and what is left of
    /// the queue.
    fn room_behind_waiting(&self, node: &str) -> usize {
        // A node that is being drained takes in nothing new, as if it
        // were full, however much room it has.
        if self.host_hold(node) == HostHold::Draining {
            return 0;
        }
        let queued = self.queued(node);
        let free_seats = if queued == 0 {
            self.capacity(node).saturating_sub(self.seated(node))
        } else {
            0
        };
        free_seats + self.queue_limit(node).saturating_sub(queued)
    }

    /// How many more work messages a node can take now. Nought while
    /// sends are waiting to get in: they are ahead of anything new.
    #[must_use]
    pub fn room(&self, node: &str) -> usize {
        if self
            .flow
            .waiting
            .get(node)
            .is_some_and(|waiting| !waiting.is_empty())
        {
            return 0;
        }
        self.room_behind_waiting(node)
    }

    /// Whether a node takes nothing more just now, for whatever reason:
    /// it has no room, or the host is draining it. [`Self::no_room`]
    /// says which.
    #[must_use]
    pub fn takes_no_more(&self, node: &str) -> bool {
        self.structure.nodes.contains_key(node) && self.room(node) == 0
    }

    /// Why a node takes nothing more just now, if it does not.
    ///
    /// A node is full only when nothing has stopped it. One that the
    /// host is draining takes nothing however much room it has. One
    /// that is paused or suspended takes mail until its queue is at its
    /// limit, and then it is the pause or the suspension that keeps it
    /// so, and that is what is said. Where more than one holds, what the
    /// host did is named before a suspension.
    #[must_use]
    pub fn no_room(&self, node: &str) -> Option<NoRoom> {
        if !self.takes_no_more(node) {
            return None;
        }
        Some(match self.host_hold(node) {
            HostHold::Draining => NoRoom::Draining,
            HostHold::Paused => NoRoom::Paused,
            HostHold::Open if self.flow.suspended.contains_key(node) => NoRoom::Suspended,
            HostHold::Open => NoRoom::Full,
        })
    }

    /// Whether a node is full: every seat is taken and its queue is at
    /// its limit, and nothing but its work keeps it so. A node that is
    /// draining, paused or suspended is not full, though it may take
    /// nothing more: see [`Self::no_room`].
    #[must_use]
    pub fn is_full(&self, node: &str) -> bool {
        self.no_room(node) == Some(NoRoom::Full)
    }

    /// The items a node has in hand, oldest first.
    #[must_use]
    pub fn seats(&self, node: &str) -> &[Seat] {
        self.flow.seats.get(node).map_or(&[], Vec::as_slice)
    }

    /// The work waiting at a node for a seat, oldest first.
    pub fn queue(&self, node: &str) -> impl Iterator<Item = &DurableMessage> {
        self.flow.queues.get(node).into_iter().flatten()
    }

    /// Every send waiting to get into some node's queue.
    pub fn waiting_sends(&self) -> impl Iterator<Item = &WaitingSend> {
        self.flow.waiting.values().flatten()
    }

    #[must_use]
    pub fn has_waiting_sends(&self) -> bool {
        self.flow
            .waiting
            .values()
            .any(|waiting| !waiting.is_empty())
    }

    /// Where an undelivered message is, and at which node. `None` for a
    /// message that has been handled, dropped or never seen.
    #[must_use]
    pub fn place_of(&self, id: &MessageId) -> Option<(&str, Place)> {
        self.flow
            .places
            .get(id)
            .map(|(node, place)| (node.as_str(), *place))
    }

    /// When a work message arrived, got a seat and gave it up.
    #[must_use]
    pub fn passage(&self, id: &MessageId) -> Option<&Passage> {
        self.flow.passages.get(id)
    }

    #[must_use]
    pub fn passages(&self) -> &HashMap<MessageId, Passage> {
        &self.flow.passages
    }

    /// Sends that were refused at once, given up, or dropped while they
    /// waited because their target was removed, in log order.
    #[must_use]
    pub fn undelivered(&self) -> &[Undelivered] {
        &self.flow.undelivered
    }

    /// The stamp of the latest record applied: the store's own idea of
    /// the time.
    #[must_use]
    pub fn now_ms(&self) -> u64 {
        self.flow.now_ms
    }

    /// Time the store has spent with no process running on it.
    #[must_use]
    pub fn downtime_ms(&self) -> u64 {
        self.flow.downtime_ms
    }

    /// Standing asks to be told of a full queue, by the node that asked
    /// and the node whose queue it is.
    #[must_use]
    pub fn watches(&self) -> &BTreeMap<(String, String), Watch> {
        &self.flow.watches
    }

    /// Since when a watched queue has been full without a break.
    #[must_use]
    pub fn full_since(&self, queue: &str) -> Option<FullSince> {
        self.flow.full_since.get(queue).copied()
    }

    /// Whether any watched queue is full and being timed.
    #[must_use]
    pub fn any_queue_timed(&self) -> bool {
        !self.flow.full_since.is_empty()
    }

    /// Whether an ask has already been answered for the present spell
    /// of fullness.
    #[must_use]
    pub fn already_noticed(&self, asker: &str, queue: &str) -> bool {
        self.flow
            .noticed
            .contains(&(asker.to_owned(), queue.to_owned()))
    }

    /// Every item that is held, with the node that holds it.
    pub fn held_items(&self) -> impl Iterator<Item = (&str, &Seat)> {
        self.flow.seats.iter().flat_map(|(node, seats)| {
            seats
                .iter()
                .filter(|seat| seat.held)
                .map(move |seat| (node.as_str(), seat))
        })
    }

    /// Whether any hold is running toward its deadline.
    #[must_use]
    pub fn any_hold_timed(&self) -> bool {
        self.held_items().next().is_some()
    }

    /// Where each schedule stands, by its node and its name.
    #[must_use]
    pub fn schedule_states(&self) -> &BTreeMap<(String, String), ScheduleState> {
        &self.flow.schedules
    }

    /// Whether some schedule has nothing yet to count its slots from.
    #[must_use]
    pub fn any_schedule_unanchored(&self) -> bool {
        self.flow
            .schedules
            .values()
            .any(|state| state.anchor_ms.is_none())
    }

    /// How many times in a row a node's handler has failed. Any
    /// activation of the node that commits starts the count again.
    #[must_use]
    pub fn failures_in_a_row(&self, node: &str) -> u32 {
        self.flow.failures.get(node).copied().unwrap_or(0)
    }

    /// Why a node is suspended, if it is.
    #[must_use]
    pub fn suspension(&self, node: &str) -> Option<&Suspension> {
        self.flow.suspended.get(node)
    }

    /// Every suspended node.
    #[must_use]
    pub fn suspensions(&self) -> &BTreeMap<String, Suspension> {
        &self.flow.suspended
    }

    /// Whether a node handles what it has: it is neither suspended nor
    /// paused by the host. A node that is being drained works.
    #[must_use]
    pub fn works(&self, node: &str) -> bool {
        !self.flow.suspended.contains_key(node) && self.host_hold(node) != HostHold::Paused
    }

    /// What the host has done to a node: paused it, set it draining, or
    /// neither.
    #[must_use]
    pub fn host_hold(&self, node: &str) -> HostHold {
        self.flow.host_holds.get(node).copied().unwrap_or_default()
    }

    /// The runs started by sending a set-aside message again, oldest
    /// first. Empty if it never was.
    #[must_use]
    pub fn resent(&self, original: &MessageId) -> &[RunId] {
        self.flow.resent.get(original).map_or(&[], Vec::as_slice)
    }

    /// The host paused, drained or resumed a node.
    pub(super) fn control_node(&mut self, node: &str, control: NodeControl, applied: &mut Applied) {
        match control {
            NodeControl::Pause => {
                let before = self
                    .flow
                    .host_holds
                    .insert(node.to_owned(), HostHold::Paused);
                // A paused node takes mail, which a draining one did not.
                if before == Some(HostHold::Draining) {
                    self.refill_and_settle(node, applied);
                }
            }
            NodeControl::Drain => {
                let before = self
                    .flow
                    .host_holds
                    .insert(node.to_owned(), HostHold::Draining);
                // A draining node works, which a paused one did not:
                // what it has in its mail may be handled now.
                if before == Some(HostHold::Paused) {
                    self.note_mail_to_handle(node, applied);
                }
            }
            // The host's resume ends whatever stopped the node: its own
            // pause or drain, and a suspension.
            NodeControl::Resume => {
                self.flow.host_holds.remove(node);
                self.refill_and_settle(node, applied);
                self.resume_node(node, applied);
            }
        }
    }

    /// A suspended node works again, and its count of failures starts
    /// afresh. What it has in its mail may be handled.
    pub(super) fn resume_node(&mut self, node: &str, applied: &mut Applied) {
        self.flow.suspended.remove(node);
        self.flow.failures.remove(node);
        self.note_mail_to_handle(node, applied);
    }

    /// A node that was not working may be working now. If it has mail,
    /// say so, so that whoever applied the record looks at the node
    /// again.
    fn note_mail_to_handle(&self, node: &str, applied: &mut Applied) {
        let has_mail = self
            .mailboxes
            .get(node)
            .is_some_and(|mail| !mail.is_empty());
        if has_mail && !applied.delivered_to.iter().any(|ready| ready == node) {
            applied.delivered_to.push(node.to_owned());
        }
    }

    /// Whether the kernel stopped waiting for a call of this effect: it
    /// settled the effect as timed out, or gave up on one attempt at it
    /// and went on to the next. Such a call may still come back.
    #[must_use]
    pub fn timed_out(&self, effect: &EffectId) -> bool {
        self.flow.timed_out.contains_key(effect)
    }

    /// Every message that is somewhere: in hand, queued, or waiting to
    /// leave its sender.
    pub fn undelivered_mail(&self) -> impl Iterator<Item = &DurableMessage> {
        self.mailboxes
            .values()
            .flatten()
            .chain(self.flow.queues.values().flatten())
            .chain(self.waiting_sends().map(|sent| &sent.message))
    }

    /// Every message for a node, wherever it is: in hand, queued, or
    /// still waiting to get into its queue.
    pub fn mail_for(&self, node: &str) -> impl Iterator<Item = &DurableMessage> {
        self.mailboxes
            .get(node)
            .into_iter()
            .flatten()
            .chain(self.flow.queues.get(node).into_iter().flatten())
            .chain(
                self.flow
                    .waiting
                    .get(node)
                    .into_iter()
                    .flatten()
                    .map(|sent| &sent.message),
            )
    }

    /// Whether the sender of a message is told if a change drops it:
    /// the message is a send still waiting to leave, its sender is
    /// still there once the change has been made, and the sender's
    /// contract takes such word.
    ///
    /// `after` is the structure the change leaves and `removed` the
    /// nodes it removes. A node the change removes is not told, even
    /// where the same change puts another node in its place under the
    /// same id: the word would be for a node that never sent anything.
    ///
    /// The door asks this to say what a change will do, and the model
    /// asks it when it applies the record, so the two cannot disagree.
    #[must_use]
    pub fn sender_would_be_told(
        &self,
        id: &MessageId,
        after: &Structure,
        removed: &BTreeSet<String>,
    ) -> bool {
        let Some((target, Place::WaitingToLeave)) = self.place_of(id) else {
            return false;
        };
        let Some(sent) = self
            .flow
            .waiting
            .get(target)
            .and_then(|waiting| waiting.iter().find(|sent| sent.message.id == *id))
        else {
            return false;
        };
        // No item: the sender has gone since it sent this.
        sent.item.is_some()
            && !removed.contains(&sent.message.from)
            && after
                .nodes
                .get(&sent.message.from)
                .is_some_and(|node| node.contract.accepts.contains(SEND_UNDELIVERED))
    }

    /// Whether holding `item` would leave its node with every seat taken
    /// and nothing that will ever run it again: no free seat, and nothing
    /// outstanding on any item it has in hand.
    ///
    /// `outstanding_after` is what the item will have outstanding once
    /// the activation that asks for the hold has committed.
    #[must_use]
    pub fn hold_would_strand(&self, item: &ItemRef, outstanding_after: u32) -> bool {
        if outstanding_after > 0 {
            return false;
        }
        let seats = self.seats(&item.node);
        if seats.len() < self.capacity(&item.node) {
            return false;
        }
        // The activation's own input is still in the node's mail when
        // this is asked. Anything else there will run the node again.
        if self
            .mailboxes
            .get(&item.node)
            .is_some_and(|mail| mail.len() > 1)
        {
            return false;
        }
        seats
            .iter()
            .all(|seat| seat.item == item.item || seat.outstanding == 0)
    }

    /// The item at `node` that a message in its mail counts against: the
    /// message itself if it is work in hand, or the item its answer
    /// belongs to.
    #[must_use]
    pub fn item_of(&self, node: &str, message: &MessageId) -> Option<ItemRef> {
        if let Some(item) = self.flow.reply_items.get(message) {
            return Some(item.clone());
        }
        self.seats(node)
            .iter()
            .any(|seat| seat.item == *message)
            .then(|| ItemRef {
                node: node.to_owned(),
                item: message.clone(),
            })
    }

    /// The seat an item has, if it still has one.
    #[must_use]
    pub fn seat_of(&self, item: &ItemRef) -> Option<&Seat> {
        self.seats(&item.node)
            .iter()
            .find(|seat| seat.item == item.item)
    }

    fn seat_mut(&mut self, item: &ItemRef) -> Option<&mut Seat> {
        self.flow
            .seats
            .get_mut(&item.node)?
            .iter_mut()
            .find(|seat| seat.item == item.item)
    }

    pub(super) fn one_more(&mut self, item: Option<&ItemRef>) {
        if let Some(seat) = item.and_then(|item| self.seat_mut(item)) {
            seat.outstanding = seat.outstanding.saturating_add(1);
        }
    }

    pub(super) fn one_less(&mut self, item: Option<&ItemRef>) {
        if let Some(seat) = item.and_then(|item| self.seat_mut(item)) {
            seat.outstanding = seat.outstanding.saturating_sub(1);
        }
    }

    /// The log has a new message: note its run and the versions it lives
    /// through.
    fn note_message(&mut self, message: &DurableMessage) {
        let version = self.version();
        let span = super::Span {
            first: version,
            last: None,
        };
        self.message_spans.insert(message.id.clone(), span);
        self.message_runs
            .insert(message.id.clone(), message.run_id.clone());
        if !self.run_spans.contains_key(&message.run_id) {
            self.run_spans.insert(message.run_id.clone(), span);
            self.run_order.push(message.run_id.clone());
        }
        self.run_mut(&message.run_id).messages += 1;
    }

    fn make_ready(&mut self, message: DurableMessage, applied: &mut Applied) {
        self.flow
            .places
            .insert(message.id.clone(), (message.to.clone(), Place::Ready));
        if !applied.delivered_to.contains(&message.to) {
            applied.delivered_to.push(message.to.clone());
        }
        self.mailboxes
            .entry(message.to.clone())
            .or_default()
            .push_back(message);
    }

    fn take_seat(&mut self, message: DurableMessage, applied: &mut Applied) {
        let now = self.flow.now_ms;
        if let Some(passage) = self.flow.passages.get_mut(&message.id) {
            passage.seated_at_ms = Some(now);
        }
        self.flow
            .seats
            .entry(message.to.clone())
            .or_default()
            .push(Seat {
                item: message.id.clone(),
                run_id: message.run_id.clone(),
                seated_at_ms: now,
                // Its own message, until that is handled.
                outstanding: 1,
                held: false,
                hold: None,
                expiries: 0,
            });
        self.make_ready(message, applied);
    }

    /// A work message reaches its target: a seat if one is free and
    /// nothing is queued ahead of it, otherwise the queue.
    fn enter(&mut self, message: DurableMessage, applied: &mut Applied) {
        let now = self.flow.now_ms;
        if let Some(passage) = self.flow.passages.get_mut(&message.id) {
            passage.arrived_at_ms.get_or_insert(now);
        }
        let node = message.to.clone();
        if self.queued(&node) == 0 && self.seated(&node) < self.capacity(&node) {
            self.take_seat(message, applied);
        } else {
            self.flow
                .places
                .insert(message.id.clone(), (node.clone(), Place::Queued));
            self.flow.queues.entry(node).or_default().push_back(message);
        }
    }

    /// A work message is in the log. With a sender, it is a send along an
    /// edge: if its target has no room it waits to leave, and the
    /// sender's item keeps its seat meanwhile. Without one it came from
    /// outside or from the kernel, and whoever wrote the record has
    /// already seen to the room.
    pub(super) fn arrive(
        &mut self,
        message: &DurableMessage,
        sender: Option<Sender>,
        applied: &mut Applied,
    ) {
        self.note_message(message);
        let now = self.flow.now_ms;
        self.flow.passages.insert(
            message.id.clone(),
            Passage {
                node: message.to.clone(),
                from: message.from.clone(),
                run_id: message.run_id.clone(),
                sent_at_ms: None,
                stopped_waiting_at_ms: None,
                arrived_at_ms: None,
                seated_at_ms: None,
                freed_at_ms: None,
            },
        );
        // A node that is not there has no seats. Its mail is put where
        // the kernel will find it and dead-letter it.
        if !self.structure.nodes.contains_key(&message.to) {
            self.make_ready(message.clone(), applied);
            return;
        }
        match sender {
            Some(sender) if self.room(&message.to) == 0 => {
                self.one_more(sender.item.as_ref());
                if let Some(passage) = self.flow.passages.get_mut(&message.id) {
                    passage.sent_at_ms = Some(now);
                }
                self.flow.places.insert(
                    message.id.clone(),
                    (message.to.clone(), Place::WaitingToLeave),
                );
                let downtime_before_ms = self.flow.downtime_ms;
                self.flow
                    .waiting
                    .entry(message.to.clone())
                    .or_default()
                    .push_back(WaitingSend {
                        message: message.clone(),
                        item: sender.item,
                        since_ms: now,
                        wait_ms: sender.wait_ms,
                        downtime_before_ms,
                    });
            }
            _ => self.enter(message.clone(), applied),
        }
    }

    /// An answer to something a node asked for: an effect's result, the
    /// outcome of a change request, or word that a send was not
    /// delivered. It needs no seat and no room in the queue, and it
    /// counts against the item that asked until it is handled.
    pub(super) fn deliver_reply(
        &mut self,
        message: &DurableMessage,
        item: Option<&ItemRef>,
        applied: &mut Applied,
    ) {
        self.note_message(message);
        if let Some(item) = item {
            if self.seat_mut(item).is_some() {
                self.one_more(Some(item));
                self.flow
                    .reply_items
                    .insert(message.id.clone(), item.clone());
            }
        }
        self.make_ready(message.clone(), applied);
    }

    /// Take a message out of wherever it is.
    pub(super) fn remove_message(&mut self, id: &MessageId) -> Result<Removed, ModelError> {
        let unknown = || ModelError::UnknownMessage(id.clone());
        self.orphan_mail.remove(id);
        self.flow.notice_of.remove(id);
        self.flow.suspension_notices.remove(id);
        let version = self.version();
        if let Some(span) = self.message_spans.get_mut(id) {
            span.last = Some(version);
        }
        let (node, place) = self.flow.places.remove(id).ok_or_else(unknown)?;
        let (message, item) = match place {
            Place::Ready => {
                let mailbox = self.mailboxes.get_mut(&node).ok_or_else(unknown)?;
                let position = mailbox
                    .iter()
                    .position(|message| message.id == *id)
                    .ok_or_else(unknown)?;
                let message = mailbox.remove(position).ok_or_else(unknown)?;
                // An answer belongs to the item that asked. A work
                // message in hand is its own item.
                let item = self.flow.reply_items.remove(id).or_else(|| {
                    self.seats(&node)
                        .iter()
                        .any(|seat| seat.item == *id)
                        .then(|| ItemRef {
                            node: node.clone(),
                            item: id.clone(),
                        })
                });
                (message, item)
            }
            Place::Queued => {
                let queue = self.flow.queues.get_mut(&node).ok_or_else(unknown)?;
                let position = queue
                    .iter()
                    .position(|message| message.id == *id)
                    .ok_or_else(unknown)?;
                (queue.remove(position).ok_or_else(unknown)?, None)
            }
            Place::WaitingToLeave => {
                let waiting = self.flow.waiting.get_mut(&node).ok_or_else(unknown)?;
                let position = waiting
                    .iter()
                    .position(|sent| sent.message.id == *id)
                    .ok_or_else(unknown)?;
                let sent = waiting.remove(position).ok_or_else(unknown)?;
                // Taken out of the line, it has stopped waiting to
                // leave, and it never got in.
                let now = self.flow.now_ms;
                if let Some(passage) = self.flow.passages.get_mut(id) {
                    passage.stopped_waiting_at_ms = Some(now);
                }
                (sent.message, sent.item)
            }
        };
        let run = self.run_mut(&message.run_id);
        run.messages = run.messages.saturating_sub(1);
        Ok(Removed {
            message,
            place,
            item,
        })
    }

    /// Give seats to what is queued at a node, and let sends that were
    /// waiting to get in take the room that leaves, oldest first. Each
    /// send that gets in is one thing less for its sender's item, which
    /// is added to `pending` to be looked at.
    fn refill(&mut self, node: &str, pending: &mut Vec<ItemRef>, applied: &mut Applied) {
        if !self.structure.nodes.contains_key(node) {
            return;
        }
        while self.seated(node) < self.capacity(node) {
            let Some(next) = self.flow.queues.get_mut(node).and_then(VecDeque::pop_front) else {
                break;
            };
            self.take_seat(next, applied);
        }
        while self.room_behind_waiting(node) > 0 {
            let Some(sent) = self
                .flow
                .waiting
                .get_mut(node)
                .and_then(VecDeque::pop_front)
            else {
                break;
            };
            if let Some(item) = sent.item {
                self.one_less(Some(&item));
                pending.push(item);
            }
            self.enter(sent.message, applied);
        }
    }

    /// Free the seat of each item that has nothing left outstanding and
    /// is not held, and follow what that sets going: the next in the
    /// queue takes the seat, a waiting send takes its place in the
    /// queue, and the item that send was holding up may be done in turn.
    pub(super) fn settle_items(&mut self, mut pending: Vec<ItemRef>, applied: &mut Applied) {
        let now = self.flow.now_ms;
        while let Some(item) = pending.pop() {
            let Some(seats) = self.flow.seats.get_mut(&item.node) else {
                continue;
            };
            let Some(position) = seats
                .iter()
                .position(|seat| seat.item == item.item && seat.outstanding == 0 && !seat.held)
            else {
                continue;
            };
            seats.remove(position);
            if let Some(passage) = self.flow.passages.get_mut(&item.item) {
                passage.freed_at_ms = Some(now);
            }
            self.refill(&item.node, &mut pending, applied);
        }
    }

    /// Room may have appeared at a node for a reason other than one of
    /// its items finishing: a queued message was dropped, or its
    /// capacity or queue limit changed.
    pub(super) fn refill_and_settle(&mut self, node: &str, applied: &mut Applied) {
        let mut pending = Vec::new();
        self.refill(node, &mut pending, applied);
        self.settle_items(pending, applied);
    }

    /// A run has been stopped: whatever it had in hand is in hand no
    /// longer, whatever was still outstanding on it.
    pub(super) fn clear_seats_of_run(&mut self, run: &RunId, applied: &mut Applied) {
        let mut emptied = Vec::new();
        for (node, seats) in &mut self.flow.seats {
            let before = seats.len();
            seats.retain(|seat| seat.run_id != *run);
            if seats.len() != before {
                emptied.push(node.clone());
            }
        }
        for node in emptied {
            self.refill_and_settle(&node, applied);
        }
    }

    /// A node has been removed. Its seats go with it. A run one of them
    /// was held for is no longer kept open by the hold; the runs are
    /// returned so the caller can see whether they have ended.
    pub(super) fn forget_node(&mut self, node: &str) -> Vec<RunId> {
        let mut released = Vec::new();
        for seat in self.flow.seats.remove(node).unwrap_or_default() {
            if seat.held {
                let run = self.run_mut(&seat.run_id);
                run.effects = run.effects.saturating_sub(1);
                released.push(seat.run_id);
            }
        }
        self.flow.queues.remove(node);
        self.flow.waiting.remove(node);
        // A send it left waiting no longer has a seat to keep.
        for sent in self.flow.waiting.values_mut().flatten() {
            if sent.item.as_ref().is_some_and(|item| item.node == node) {
                sent.item = None;
            }
        }
        self.flow.reply_items.retain(|_, item| item.node != node);
        self.flow.effect_items.retain(|_, item| item.node != node);
        self.flow.request_items.retain(|_, item| item.node != node);
        self.flow.full_since.remove(node);
        // A node that replaces it under the same id starts clean.
        self.flow.failures.remove(node);
        self.flow.suspended.remove(node);
        self.flow.host_holds.remove(node);
        released
    }

    /// Keep track of how long each watched queue has been full. Called
    /// after every record.
    pub(super) fn track_fullness(&mut self) {
        let watched: BTreeSet<String> = self
            .flow
            .watches
            .keys()
            .map(|(_, queue)| queue.clone())
            .collect();
        self.flow
            .full_since
            .retain(|queue, _| watched.contains(queue));
        for queue in watched {
            // A queue that takes nothing because the host paused its
            // node, or is draining it, is not a full queue: the spell
            // ends there, and whoever asked is not told of it. A queue
            // that has filled behind a suspended node is still timed.
            let counts = matches!(self.no_room(&queue), Some(NoRoom::Full | NoRoom::Suspended));
            if counts {
                let since = FullSince {
                    since_ms: self.flow.now_ms,
                    downtime_before_ms: self.flow.downtime_ms,
                };
                self.flow.full_since.entry(queue).or_insert(since);
            } else {
                self.flow.full_since.remove(&queue);
                // The spell is over. The next one is told of afresh.
                self.flow.noticed.retain(|(_, noticed)| *noticed != queue);
            }
        }
    }
}
