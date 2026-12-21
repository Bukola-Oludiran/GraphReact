//! Changesets: what a structural change asks for, and the plan that checks it.
//!
//! Everything here is a pure function of a structure and a changeset. The
//! change door calls [`plan`] before committing; recovery calls
//! [`apply_ops`] on the operations stored in the log. Both go through the
//! same code, so a rebuilt version cannot differ from the one that was live.
//!
//! A plan also works out what the change costs. A node is paid for by its
//! funder, one unit plus the node's starting budget, and that comes back
//! when the node is removed.

use std::collections::{BTreeMap, BTreeSet};

use graphreact_persistence::{BudgetEntry, BudgetEntryKind, DeploymentDigest, Party};
use serde::{Deserialize, Serialize};

use crate::structure::{
    Contract, EdgeSpec, NodeSpec, ScheduleSpec, Structure, ValidationError, ValidationWarning,
};

/// What happens to the nodes a removed node funded.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Funded {
    /// They are removed too, and so on down. The default.
    #[default]
    Cascade,
    /// They are handed to the removed node's funder, with their budgets.
    HandOver,
}

/// One structural operation.
///
/// Adding a node carries the whole node, which is far larger than the
/// other operations. A changeset is a handful of operations that live for
/// one change, so the node is kept in place, not behind a pointer.
#[allow(clippy::large_enum_variant)]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum Op {
    AddNode {
        node: NodeSpec,
    },
    RemoveNode {
        id: String,
        #[serde(default)]
        funded: Funded,
    },
    AddEdge {
        edge: EdgeSpec,
    },
    /// The edge is found by its source, target and kind. What it carries
    /// need not be restated; the plan fills it in from the base.
    RemoveEdge {
        edge: EdgeSpec,
    },
    /// Move a node to a new funder, or to the host with `None`. The node
    /// keeps its mail and its state. The new funder pays the old one what
    /// the node cost.
    ChangeFunder {
        id: String,
        funder: Option<String>,
    },
    /// Give a node more seats or fewer. Its funder pays a unit for each
    /// seat added and gets one back for each given up. The node keeps
    /// its mail and its state, and nothing it has in hand is put out.
    SetCapacity {
        id: String,
        capacity: u32,
    },
    /// Change how many messages may wait in a node's queue. It costs
    /// nothing, and nothing already waiting is put out.
    SetQueueLimit {
        id: String,
        limit: u32,
    },
    /// Give a node a schedule, or change the one it has under this name.
    /// A new one costs the node's funder a unit. Either way its slots
    /// are counted afresh from this change.
    SetSchedule {
        id: String,
        name: String,
        schedule: ScheduleSpec,
    },
    /// Take a schedule from a node. Its funder gets the unit back.
    RemoveSchedule {
        id: String,
        name: String,
    },
    /// Move a node to another version of its component. The node keeps
    /// its id, its state, its mail and its seats, and the new version's
    /// code handles everything from the node's next activation. It
    /// costs nothing.
    ///
    /// The operation carries what the new version declares, because the
    /// structure holds each node's contract and nothing that reads the
    /// log has a registry to look one up in.
    ChangeVersion {
        id: String,
        version: String,
        contract: Contract,
        judge: bool,
    },
}

/// A set of operations submitted as one change. Order does not matter;
/// they are applied in a fixed order.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Changeset {
    pub ops: Vec<Op>,
}

impl Changeset {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    #[must_use]
    pub fn add_node(mut self, node: NodeSpec) -> Self {
        self.ops.push(Op::AddNode { node });
        self
    }

    /// Remove a node and, by cascade, every node it funded.
    #[must_use]
    pub fn remove_node(mut self, id: impl Into<String>) -> Self {
        self.ops.push(Op::RemoveNode {
            id: id.into(),
            funded: Funded::Cascade,
        });
        self
    }

    /// Remove a node and hand the nodes it funded to its own funder.
    #[must_use]
    pub fn remove_node_handing_over(mut self, id: impl Into<String>) -> Self {
        self.ops.push(Op::RemoveNode {
            id: id.into(),
            funded: Funded::HandOver,
        });
        self
    }

    #[must_use]
    pub fn add_edge(mut self, edge: EdgeSpec) -> Self {
        self.ops.push(Op::AddEdge { edge });
        self
    }

    #[must_use]
    pub fn remove_edge(mut self, edge: EdgeSpec) -> Self {
        self.ops.push(Op::RemoveEdge { edge });
        self
    }

    /// Move a node to a new funder, or to the host with `None`.
    #[must_use]
    pub fn change_funder(mut self, id: impl Into<String>, funder: Option<&str>) -> Self {
        self.ops.push(Op::ChangeFunder {
            id: id.into(),
            funder: funder.map(str::to_owned),
        });
        self
    }

    /// Give a node this many seats.
    #[must_use]
    pub fn set_capacity(mut self, id: impl Into<String>, capacity: u32) -> Self {
        self.ops.push(Op::SetCapacity {
            id: id.into(),
            capacity,
        });
        self
    }

    /// Give a node a schedule under this name, or change the one it has.
    #[must_use]
    pub fn set_schedule(
        mut self,
        id: impl Into<String>,
        name: impl Into<String>,
        schedule: ScheduleSpec,
    ) -> Self {
        self.ops.push(Op::SetSchedule {
            id: id.into(),
            name: name.into(),
            schedule,
        });
        self
    }

    /// Take the schedule of this name from a node.
    #[must_use]
    pub fn remove_schedule(mut self, id: impl Into<String>, name: impl Into<String>) -> Self {
        self.ops.push(Op::RemoveSchedule {
            id: id.into(),
            name: name.into(),
        });
        self
    }

    /// Move a node to another version of its component, which declares
    /// this contract and is or is not a judge. The node keeps its state,
    /// its mail and its seats. See [`Op::ChangeVersion`].
    ///
    /// The change is refused while the node has anything, in hand, in its
    /// queue, waiting to get in, or still to come back to it, of a type
    /// the new contract does not accept. The way to move a busy node is
    /// to drain it first: once it is empty it stays closed, the change
    /// goes through, and it is resumed.
    #[must_use]
    pub fn change_version(
        mut self,
        id: impl Into<String>,
        version: impl Into<String>,
        contract: Contract,
        judge: bool,
    ) -> Self {
        self.ops.push(Op::ChangeVersion {
            id: id.into(),
            version: version.into(),
            contract,
            judge,
        });
        self
    }

    /// Let this many messages wait in a node's queue.
    #[must_use]
    pub fn set_queue_limit(mut self, id: impl Into<String>, limit: u32) -> Self {
        self.ops.push(Op::SetQueueLimit {
            id: id.into(),
            limit,
        });
        self
    }

    /// The changeset that turns `from` into `to`.
    ///
    /// A node that differs only in its funder, its seats or its queue
    /// limit is moved or resized, and keeps its mail and state. A node
    /// that differs in any other way is removed and added again, which
    /// loses both; the nodes it funds are handed over and then moved
    /// back. That goes for a node at another version of its component
    /// too: this never asks for a change of version, which keeps a
    /// node's mail and state and has to be asked for by name.
    #[must_use]
    pub fn between(from: &Structure, to: &Structure) -> Self {
        let mut changeset = Self::new();
        let mut replaced = BTreeSet::new();
        for (id, node) in &from.nodes {
            match to.nodes.get(id) {
                Some(same) if same == node => {}
                Some(kept) if same_node_resized_or_moved(node, kept) => {
                    if kept.funder != node.funder {
                        changeset.ops.push(Op::ChangeFunder {
                            id: id.clone(),
                            funder: kept.funder.clone(),
                        });
                    }
                    if kept.capacity != node.capacity {
                        changeset.ops.push(Op::SetCapacity {
                            id: id.clone(),
                            capacity: kept.capacity,
                        });
                    }
                    if kept.queue_limit != node.queue_limit {
                        changeset.ops.push(Op::SetQueueLimit {
                            id: id.clone(),
                            limit: kept.queue_limit,
                        });
                    }
                    for name in node.schedules.keys() {
                        if !kept.schedules.contains_key(name) {
                            changeset.ops.push(Op::RemoveSchedule {
                                id: id.clone(),
                                name: name.clone(),
                            });
                        }
                    }
                    for (name, schedule) in &kept.schedules {
                        if node.schedules.get(name) != Some(schedule) {
                            changeset.ops.push(Op::SetSchedule {
                                id: id.clone(),
                                name: name.clone(),
                                schedule: schedule.clone(),
                            });
                        }
                    }
                }
                Some(_) => {
                    replaced.insert(id.as_str());
                    changeset.ops.push(Op::RemoveNode {
                        id: id.clone(),
                        funded: Funded::HandOver,
                    });
                }
                None => changeset.ops.push(Op::RemoveNode {
                    id: id.clone(),
                    funded: Funded::HandOver,
                }),
            }
        }
        for (id, node) in &to.nodes {
            if !from.nodes.contains_key(id) || replaced.contains(id.as_str()) {
                changeset.ops.push(Op::AddNode { node: node.clone() });
            }
        }
        // A replaced node's funded nodes were handed over when it was
        // removed. Give back the ones that are still its own.
        for (id, node) in &to.nodes {
            let Some(funder) = node.funder.as_deref() else {
                continue;
            };
            if replaced.contains(funder) && from.nodes.get(id) == Some(node) {
                changeset.ops.push(Op::ChangeFunder {
                    id: id.clone(),
                    funder: Some(funder.to_owned()),
                });
            }
        }
        let touches_replaced = |edge: &EdgeSpec| {
            replaced.contains(edge.source.as_str()) || replaced.contains(edge.target.as_str())
        };
        for edge in &from.edges {
            if !to.edges.contains(edge) {
                changeset.ops.push(Op::RemoveEdge { edge: edge.clone() });
            }
        }
        for edge in &to.edges {
            // Removing a replaced node takes its edges with it, so they
            // must be added back even when both structures have them.
            if !from.edges.contains(edge) || touches_replaced(edge) {
                changeset.ops.push(Op::AddEdge { edge: edge.clone() });
            }
        }
        changeset
    }
}

/// Whether two specs are one node whose funder, seats, queue limit or
/// schedules changed, and nothing else: what the operations that keep a
/// node's mail and state can do.
fn same_node_resized_or_moved(a: &NodeSpec, b: &NodeSpec) -> bool {
    a.component == b.component
        && a.version == b.version
        && a.judge == b.judge
        && a.contract == b.contract
        && a.props == b.props
        && a.budget == b.budget
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum PlanError {
    #[error("the changeset changes nothing")]
    Empty,
    #[error("node `{0}` already has that many seats")]
    CapacityUnchanged(String),
    #[error("node `{0}` already has that queue limit")]
    QueueLimitUnchanged(String),
    #[error("node `{node}` already has exactly that schedule under `{name}`")]
    ScheduleUnchanged { node: String, name: String },
    #[error("node `{node}` has no schedule `{name}`")]
    ScheduleNotFound { node: String, name: String },
    #[error("node `{0}` is already at that version, with that contract")]
    VersionUnchanged(String),
    #[error("node `{0}` already exists")]
    NodeExists(String),
    #[error("node `{0}` does not exist")]
    NodeNotFound(String),
    #[error("edge {} -> {} ({}) already exists", .0.source, .0.target, .0.kind)]
    EdgeExists(EdgeSpec),
    #[error("edge {} -> {} ({}) does not exist", .0.source, .0.target, .0.kind)]
    EdgeNotFound(EdgeSpec),
    #[error("node `{node}` still funds `{funded}` and cannot be removed before it")]
    StillFunds { node: String, funded: String },
    #[error("node `{0}` already has that funder")]
    FunderUnchanged(String),
    #[error("node `{node}` uses component `{component}`, which is not registered")]
    UnknownComponent { node: String, component: String },
    #[error("node `{node}` declares a contract that differs from component `{component}`")]
    ContractMismatch { node: String, component: String },
    #[error("node `{node}` uses version `{version}` of component `{component}`, which is not registered")]
    UnknownVersion {
        node: String,
        component: String,
        version: String,
    },
    #[error("node `{node}` and component `{component}` disagree about whether it is a judge")]
    JudgeMismatch { node: String, component: String },
    #[error(transparent)]
    Invalid(#[from] ValidationError),
}

/// The nodes and edges a set of operations touches: every node it adds,
/// removes or moves, every edge it adds or removes, and both ends of each
/// of those edges.
///
/// This is what makes a node's request stale: if a change committed after
/// the node asked touched any of the same things, the node asked about a
/// structure that is no longer there.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Touched {
    pub nodes: BTreeSet<String>,
    /// Edges by source, target and kind.
    pub edges: BTreeSet<(String, String, String)>,
}

impl Touched {
    #[must_use]
    pub fn of(ops: &[Op]) -> Self {
        let mut touched = Self::default();
        for op in ops {
            match op {
                Op::AddNode { node } => {
                    touched.nodes.insert(node.id.clone());
                }
                Op::RemoveNode { id, .. }
                | Op::ChangeFunder { id, .. }
                | Op::SetCapacity { id, .. }
                | Op::SetQueueLimit { id, .. }
                | Op::SetSchedule { id, .. }
                | Op::RemoveSchedule { id, .. }
                | Op::ChangeVersion { id, .. } => {
                    touched.nodes.insert(id.clone());
                }
                Op::AddEdge { edge } | Op::RemoveEdge { edge } => {
                    touched.nodes.insert(edge.source.clone());
                    touched.nodes.insert(edge.target.clone());
                    touched.edges.insert((
                        edge.source.clone(),
                        edge.target.clone(),
                        edge.kind.clone(),
                    ));
                }
            }
        }
        touched
    }

    /// Something both touch, described, or `None` if they touch nothing
    /// in common.
    #[must_use]
    pub fn overlap(&self, other: &Self) -> Option<String> {
        if let Some((source, target, kind)) = self.edges.intersection(&other.edges).next() {
            return Some(format!("the edge {source} -> {target} ({kind})"));
        }
        self.nodes
            .intersection(&other.nodes)
            .next()
            .map(|node| format!("node `{node}`"))
    }
}

/// The result of checking a changeset against a version without touching
/// anything. A plan with errors cannot be committed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plan {
    pub base_version: u64,
    pub base_digest: DeploymentDigest,
    pub target_digest: DeploymentDigest,
    /// Every operation, cascades included, in the order they apply.
    pub ops: Vec<Op>,
    /// Operations the changeset did not list but that follow from it:
    /// removing a node removes its edges and, by cascade, the nodes it
    /// funded, or hands those nodes to its funder.
    pub cascaded: Vec<Op>,
    /// The changeset that undoes this one, captured from the base.
    pub inverse: Changeset,
    /// Nodes whose mailboxes must be held while this change commits.
    pub touched: BTreeSet<String>,
    /// Nodes this change removes, cascades included.
    pub removed_nodes: BTreeSet<String>,
    /// Who pays what for this change, and what is returned to whom.
    pub charges: Vec<BudgetEntry>,
    pub target: Structure,
    pub errors: Vec<PlanError>,
    /// Things the change would newly allow that are probably not wanted,
    /// such as an emitted type left with no recipient. They do not stop
    /// the change.
    pub warnings: Vec<ValidationWarning>,
}

impl Plan {
    #[must_use]
    pub fn is_ok(&self) -> bool {
        self.errors.is_empty()
    }
}

/// What applying one operation did, beyond changing the structure.
struct Done {
    /// The operation that undoes it, captured before it was applied.
    inverse: Op,
    charges: Vec<BudgetEntry>,
}

fn account(funder: Option<&String>) -> Party {
    funder.map_or(Party::Host, |id| Party::Node(id.clone()))
}

fn entry(funder: Option<&String>, delta: i64, node: &str, kind: BudgetEntryKind) -> BudgetEntry {
    BudgetEntry {
        account: account(funder),
        delta,
        node: node.to_owned(),
        kind,
    }
}

fn cost(node: &NodeSpec) -> i64 {
    i64::try_from(Structure::cost(node)).unwrap_or(i64::MAX)
}

/// Apply operations that are already in apply order. Stops at the first
/// operation that does not fit.
pub fn apply_ops(base: &Structure, ops: &[Op]) -> Result<Structure, PlanError> {
    let mut structure = base.clone();
    for op in ops {
        apply_one(&mut structure, op)?;
    }
    Ok(structure)
}

fn apply_one(structure: &mut Structure, op: &Op) -> Result<Done, PlanError> {
    match op {
        Op::RemoveEdge { edge } => {
            let Some(found) = structure
                .find_edge(&edge.source, &edge.target, &edge.kind)
                .cloned()
            else {
                return Err(PlanError::EdgeNotFound(edge.clone()));
            };
            structure.edges.remove(&found);
            Ok(Done {
                inverse: Op::AddEdge { edge: found },
                charges: Vec::new(),
            })
        }
        Op::ChangeFunder { id, funder } => {
            let Some(node) = structure.nodes.get(id).cloned() else {
                return Err(PlanError::NodeNotFound(id.clone()));
            };
            if node.funder == *funder {
                return Err(PlanError::FunderUnchanged(id.clone()));
            }
            if let Some(new) = funder {
                if !structure.nodes.contains_key(new) {
                    return Err(PlanError::NodeNotFound(new.clone()));
                }
            }
            if let Some(moved) = structure.nodes.get_mut(id) {
                moved.funder.clone_from(funder);
            }
            // The new funder pays the old one what the node cost.
            let price = cost(&node);
            Ok(Done {
                inverse: Op::ChangeFunder {
                    id: id.clone(),
                    funder: node.funder.clone(),
                },
                charges: vec![
                    entry(funder.as_ref(), -price, id, BudgetEntryKind::FunderChanged),
                    entry(
                        node.funder.as_ref(),
                        price,
                        id,
                        BudgetEntryKind::FunderChanged,
                    ),
                ],
            })
        }
        Op::SetCapacity { id, capacity } => {
            let Some(node) = structure.nodes.get_mut(id) else {
                return Err(PlanError::NodeNotFound(id.clone()));
            };
            if node.capacity == *capacity {
                return Err(PlanError::CapacityUnchanged(id.clone()));
            }
            let before = node.capacity;
            node.capacity = *capacity;
            // A seat is a unit. The funder pays for each one added and
            // gets one back for each given up.
            let price = i64::from(*capacity) - i64::from(before);
            let funder = node.funder.clone();
            Ok(Done {
                inverse: Op::SetCapacity {
                    id: id.clone(),
                    capacity: before,
                },
                charges: vec![entry(
                    funder.as_ref(),
                    -price,
                    id,
                    BudgetEntryKind::CapacityChanged,
                )],
            })
        }
        Op::SetQueueLimit { id, limit } => {
            let Some(node) = structure.nodes.get_mut(id) else {
                return Err(PlanError::NodeNotFound(id.clone()));
            };
            if node.queue_limit == *limit {
                return Err(PlanError::QueueLimitUnchanged(id.clone()));
            }
            let before = node.queue_limit;
            node.queue_limit = *limit;
            Ok(Done {
                inverse: Op::SetQueueLimit {
                    id: id.clone(),
                    limit: before,
                },
                charges: Vec::new(),
            })
        }
        Op::SetSchedule { id, name, schedule } => {
            let Some(node) = structure.nodes.get_mut(id) else {
                return Err(PlanError::NodeNotFound(id.clone()));
            };
            if node.schedules.get(name) == Some(schedule) {
                return Err(PlanError::ScheduleUnchanged {
                    node: id.clone(),
                    name: name.clone(),
                });
            }
            let before = node.schedules.insert(name.clone(), schedule.clone());
            // A schedule is a unit, as a seat is. A new one is paid for
            // by the node's funder; changing one costs nothing. There is
            // one entry either way, so the entries line up with the
            // operations.
            let price = i64::from(before.is_none());
            let funder = node.funder.clone();
            Ok(Done {
                inverse: match before {
                    Some(schedule) => Op::SetSchedule {
                        id: id.clone(),
                        name: name.clone(),
                        schedule,
                    },
                    None => Op::RemoveSchedule {
                        id: id.clone(),
                        name: name.clone(),
                    },
                },
                charges: vec![entry(
                    funder.as_ref(),
                    -price,
                    id,
                    BudgetEntryKind::ScheduleChanged,
                )],
            })
        }
        Op::RemoveSchedule { id, name } => {
            let Some(node) = structure.nodes.get_mut(id) else {
                return Err(PlanError::NodeNotFound(id.clone()));
            };
            let Some(schedule) = node.schedules.remove(name) else {
                return Err(PlanError::ScheduleNotFound {
                    node: id.clone(),
                    name: name.clone(),
                });
            };
            let funder = node.funder.clone();
            Ok(Done {
                inverse: Op::SetSchedule {
                    id: id.clone(),
                    name: name.clone(),
                    schedule,
                },
                charges: vec![entry(
                    funder.as_ref(),
                    1,
                    id,
                    BudgetEntryKind::ScheduleChanged,
                )],
            })
        }
        Op::ChangeVersion {
            id,
            version,
            contract,
            judge,
        } => {
            let Some(node) = structure.nodes.get_mut(id) else {
                return Err(PlanError::NodeNotFound(id.clone()));
            };
            if node.version == *version && node.contract == *contract && node.judge == *judge {
                return Err(PlanError::VersionUnchanged(id.clone()));
            }
            // Taking it back is a change of version the other way.
            let inverse = Op::ChangeVersion {
                id: id.clone(),
                version: node.version.clone(),
                contract: node.contract.clone(),
                judge: node.judge,
            };
            node.version.clone_from(version);
            node.contract.clone_from(contract);
            node.judge = *judge;
            Ok(Done {
                inverse,
                charges: Vec::new(),
            })
        }
        Op::RemoveNode { id, .. } => {
            let Some(node) = structure.nodes.get(id).cloned() else {
                return Err(PlanError::NodeNotFound(id.clone()));
            };
            if let Some(funded) = structure.funded_by(id).next() {
                return Err(PlanError::StillFunds {
                    node: id.clone(),
                    funded: funded.id.clone(),
                });
            }
            structure.nodes.remove(id);
            // It funds nothing now, so its unspent budget is all of its
            // budget. Its unit and that budget go back to its funder.
            let refund = cost(&node);
            let funder = node.funder.clone();
            Ok(Done {
                inverse: Op::AddNode { node },
                charges: vec![entry(
                    funder.as_ref(),
                    refund,
                    id,
                    BudgetEntryKind::NodeRemoved,
                )],
            })
        }
        Op::AddNode { node } => {
            if structure.nodes.contains_key(&node.id) {
                return Err(PlanError::NodeExists(node.id.clone()));
            }
            structure.nodes.insert(node.id.clone(), node.clone());
            Ok(Done {
                inverse: Op::RemoveNode {
                    id: node.id.clone(),
                    funded: Funded::Cascade,
                },
                charges: vec![entry(
                    node.funder.as_ref(),
                    -cost(node),
                    &node.id,
                    BudgetEntryKind::NodeCreated,
                )],
            })
        }
        Op::AddEdge { edge } => {
            if structure
                .find_edge(&edge.source, &edge.target, &edge.kind)
                .is_some()
            {
                return Err(PlanError::EdgeExists(edge.clone()));
            }
            structure.edges.insert(edge.clone());
            Ok(Done {
                inverse: Op::RemoveEdge { edge: edge.clone() },
                charges: Vec::new(),
            })
        }
    }
}

fn removes(ops: &[Op], node: &str) -> bool {
    ops.iter()
        .any(|op| matches!(op, Op::RemoveNode { id, .. } if id == node))
}

/// Work out everything a changeset implies. Returns every operation, and
/// separately the ones the changeset did not list itself.
fn expand(base: &Structure, changeset: &Changeset) -> (Vec<Op>, Vec<Op>) {
    let mut ops: Vec<Op> = Vec::new();
    for op in &changeset.ops {
        // A removal names an edge by source, target and kind. Record the
        // whole edge, so the log shows what was removed.
        let op = match op {
            Op::RemoveEdge { edge } => Op::RemoveEdge {
                edge: base
                    .find_edge(&edge.source, &edge.target, &edge.kind)
                    .unwrap_or(edge)
                    .clone(),
            },
            other => other.clone(),
        };
        if !ops.contains(&op) {
            ops.push(op);
        }
    }

    let mut cascaded = Vec::new();
    let requested: Vec<(String, Funded)> = ops
        .iter()
        .filter_map(|op| match op {
            Op::RemoveNode { id, funded } => Some((id.clone(), *funded)),
            _ => None,
        })
        .collect();
    for (id, funded) in &requested {
        match funded {
            // The nodes it funded go too, and the nodes they funded.
            Funded::Cascade => {
                for below in base.funded_below(id) {
                    if !removes(&ops, &below) {
                        let op = Op::RemoveNode {
                            id: below,
                            funded: Funded::Cascade,
                        };
                        ops.push(op.clone());
                        cascaded.push(op);
                    }
                }
            }
            // The nodes it funded go to its own funder, unless the
            // changeset removes them or moves them elsewhere itself. A
            // move back to this same node, re-added by the changeset,
            // still needs the hand-over first.
            Funded::HandOver => {
                let heir = base.nodes.get(id).and_then(|node| node.funder.clone());
                let handed: Vec<String> = base.funded_by(id).map(|node| node.id.clone()).collect();
                for child in handed {
                    let dealt_with = removes(&ops, &child)
                        || ops.iter().any(|op| {
                            matches!(op, Op::ChangeFunder { id: moved, funder }
                                if *moved == child && funder.as_ref() != Some(id))
                        });
                    if !dealt_with {
                        let op = Op::ChangeFunder {
                            id: child,
                            funder: heir.clone(),
                        };
                        ops.push(op.clone());
                        cascaded.push(op);
                    }
                }
            }
        }
    }

    // Removing a node removes every edge that touches it.
    let removed: Vec<String> = ops
        .iter()
        .filter_map(|op| match op {
            Op::RemoveNode { id, .. } => Some(id.clone()),
            _ => None,
        })
        .collect();
    for id in &removed {
        for edge in &base.edges {
            if edge.source != *id && edge.target != *id {
                continue;
            }
            let removal = Op::RemoveEdge { edge: edge.clone() };
            if !ops.contains(&removal) {
                ops.push(removal.clone());
                cascaded.push(removal);
            }
        }
    }
    (ops, cascaded)
}

/// Put operations into the fixed apply order: remove edges; hand nodes
/// away from a funder that is going; remove nodes, funded before funder;
/// add nodes, funder before funded; move other nodes; add edges.
fn order(base: &Structure, ops: &mut [Op]) {
    let removed: BTreeSet<String> = ops
        .iter()
        .filter_map(|op| match op {
            Op::RemoveNode { id, .. } => Some(id.clone()),
            _ => None,
        })
        .collect();
    let added: BTreeMap<String, Option<String>> = ops
        .iter()
        .filter_map(|op| match op {
            Op::AddNode { node } => Some((node.id.clone(), node.funder.clone())),
            _ => None,
        })
        .collect();
    // How far below the top a node sits in the base, by funder.
    let depth_in_base = |id: &str| {
        let mut depth = 0_usize;
        let mut current = base.nodes.get(id).and_then(|node| node.funder.as_deref());
        while let Some(funder) = current {
            depth += 1;
            if depth > base.nodes.len() {
                break;
            }
            current = base
                .nodes
                .get(funder)
                .and_then(|node| node.funder.as_deref());
        }
        depth
    };
    // How many of a new node's funders are themselves new.
    let depth_among_added = |id: &str| {
        let mut depth = 0_usize;
        let mut current = added.get(id).and_then(Option::as_deref);
        while let Some(funder) = current {
            if !added.contains_key(funder) || depth > added.len() {
                break;
            }
            depth += 1;
            current = added.get(funder).and_then(Option::as_deref);
        }
        depth
    };
    // The sort is stable, so operations that rank equal keep the order
    // they were listed in.
    ops.sort_by_key(|op| match op {
        Op::RemoveEdge { .. } => (0, 0),
        Op::ChangeFunder { id, funder } => {
            // A move away from a funder that is going has to happen before
            // that funder is removed. A move to a node this change adds
            // has to wait until it is there.
            let old_funder_is_going = base
                .nodes
                .get(id)
                .and_then(|node| node.funder.as_ref())
                .is_some_and(|funder| removed.contains(funder));
            let new_funder_is_coming = funder
                .as_ref()
                .is_some_and(|funder| added.contains_key(funder));
            if old_funder_is_going && !new_funder_is_coming {
                (1, 0)
            } else {
                (4, 0)
            }
        }
        Op::RemoveNode { id, .. } => (2, usize::MAX - depth_in_base(id)),
        Op::AddNode { node } => (3, depth_among_added(&node.id)),
        // A node is resized where it stands, once every node is in place,
        // and its schedules are set there too. A schedule is taken away
        // before one is given, so that one changeset can do both under
        // the same name.
        Op::SetCapacity { .. } | Op::SetQueueLimit { .. } => (4, 1),
        Op::RemoveSchedule { .. } => (4, 2),
        Op::SetSchedule { .. } => (4, 3),
        // A node changes version where it stands, after the edges that
        // go have gone and before the edges that come are added. That
        // is the order the operations are recorded in, and are applied
        // in by whoever reads the record. It is not what lets one
        // changeset take away an edge the new contract would break, or
        // add one that only the new contract allows: whether a changeset
        // fits is judged on the structure it comes to, all of it applied.
        Op::ChangeVersion { .. } => (4, 4),
        Op::AddEdge { .. } => (5, 0),
    });
}

/// Check `changeset` against `base` and work out what committing it would do.
#[must_use]
pub fn plan(base: &Structure, base_version: u64, changeset: &Changeset) -> Plan {
    let mut errors = Vec::new();
    let (mut ops, cascaded) = expand(base, changeset);
    order(base, &mut ops);

    let mut target = base.clone();
    let mut inverse_ops = Vec::new();
    let mut charges = Vec::new();
    let mut touched = BTreeSet::new();
    let mut removed_nodes = BTreeSet::new();
    for op in &ops {
        match apply_one(&mut target, op) {
            Ok(done) => {
                inverse_ops.push(done.inverse);
                charges.extend(done.charges);
                match op {
                    Op::RemoveEdge { edge } | Op::AddEdge { edge } => {
                        touched.insert(edge.source.clone());
                        touched.insert(edge.target.clone());
                    }
                    Op::AddNode { node } => {
                        touched.insert(node.id.clone());
                    }
                    Op::RemoveNode { id, .. } => {
                        touched.insert(id.clone());
                        removed_nodes.insert(id.clone());
                    }
                    // Its seats or its queue change, so the node is held
                    // while they do. So is a node whose version changes:
                    // the code that handles its mail changes, and nothing
                    // of it is running when it does.
                    Op::SetCapacity { id, .. }
                    | Op::SetQueueLimit { id, .. }
                    | Op::SetSchedule { id, .. }
                    | Op::RemoveSchedule { id, .. }
                    | Op::ChangeVersion { id, .. } => {
                        touched.insert(id.clone());
                    }
                    // Who funds a node does not affect its mail, so a
                    // move holds nothing.
                    Op::ChangeFunder { .. } => {}
                }
            }
            Err(error) => errors.push(error),
        }
    }

    // A node removed and re-added under the same id is still removed as
    // far as its mail and state are concerned.
    if ops.is_empty() || (errors.is_empty() && target == *base) {
        errors.push(PlanError::Empty);
    }
    // This is also where a funder that cannot pay is caught: the target
    // would leave it with less than nothing.
    errors.extend(target.validate().into_iter().map(PlanError::Invalid));
    let already = base.warnings();
    let warnings = target
        .warnings()
        .into_iter()
        .filter(|warning| !already.contains(warning))
        .collect();

    inverse_ops.reverse();
    Plan {
        base_version,
        base_digest: base.digest(),
        target_digest: target.digest(),
        ops,
        cascaded,
        inverse: Changeset { ops: inverse_ops },
        touched,
        removed_nodes,
        charges,
        target,
        errors,
        warnings,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::structure::fixtures::*;
    use crate::structure::Contract;

    /// Put a reviewer between builder and shipper.
    pub fn insert_reviewer() -> Changeset {
        Changeset::new()
            .add_edge(drafts("reviewer", "shipper", "handoff"))
            .add_node(reviewer())
            .remove_edge(EdgeSpec::new("builder", "shipper", "handoff"))
            .add_edge(drafts("builder", "reviewer", "review"))
    }

    fn names(ops: &[Op]) -> Vec<String> {
        ops.iter()
            .map(|op| match op {
                Op::AddNode { node } => format!("add {}", node.id),
                Op::RemoveNode { id, .. } => format!("remove {id}"),
                Op::AddEdge { edge } => format!("connect {}>{}", edge.source, edge.target),
                Op::RemoveEdge { edge } => format!("cut {}>{}", edge.source, edge.target),
                Op::ChangeFunder { id, funder } => {
                    format!("move {id} to {}", funder.as_deref().unwrap_or("host"))
                }
                Op::SetCapacity { id, capacity } => format!("seat {id} {capacity}"),
                Op::SetQueueLimit { id, limit } => format!("queue {id} {limit}"),
                Op::SetSchedule { id, name, .. } => format!("schedule {id} {name}"),
                Op::RemoveSchedule { id, name } => format!("unschedule {id} {name}"),
                Op::ChangeVersion { id, version, .. } => format!("version {id} {version}"),
            })
            .collect()
    }

    /// The sum of every entry on a node's account.
    fn net(charges: &[BudgetEntry], node: &str) -> i64 {
        charges
            .iter()
            .filter(|entry| entry.account == Party::Node(node.to_owned()))
            .map(|entry| entry.delta)
            .sum()
    }

    /// Every node's balance in the target equals its balance in the base,
    /// or its starting budget if it is new, plus the plan's entries.
    fn charges_account_for_every_balance(base: &Structure, planned: &Plan) {
        for id in planned.target.nodes.keys() {
            let before = base
                .balance(id)
                .unwrap_or_else(|| i128::from(planned.target.nodes[id].budget));
            assert_eq!(
                planned.target.balance(id),
                Some(before + i128::from(net(&planned.charges, id))),
                "balance of {id}"
            );
        }
    }

    #[test]
    fn reviewer_changeset_plans_cleanly_whatever_order_it_is_listed_in() {
        let base = pipeline();
        let plan = plan(&base, 1, &insert_reviewer());
        assert_eq!(plan.errors, Vec::new());
        assert_eq!(plan.warnings, Vec::new());
        assert_eq!(plan.base_version, 1);
        assert_eq!(plan.base_digest, base.digest());
        assert_eq!(
            names(&plan.ops),
            vec![
                "cut builder>shipper",
                "add reviewer",
                "connect reviewer>shipper",
                "connect builder>reviewer"
            ],
            "remove edges, then add nodes, then add edges"
        );
        // The removal named the edge by source, target and kind; the plan
        // records what it carried.
        assert_eq!(
            plan.ops[0],
            Op::RemoveEdge {
                edge: drafts("builder", "shipper", "handoff")
            }
        );
        assert_eq!(
            plan.touched,
            BTreeSet::from(["builder".into(), "reviewer".into(), "shipper".into()])
        );
        assert!(plan.removed_nodes.is_empty());
        assert_eq!(
            plan.target.recipients("builder", "draft").unwrap(),
            vec!["reviewer".to_owned()]
        );
        assert_eq!(plan.target_digest, plan.target.digest());
    }

    #[test]
    fn inverse_restores_the_base_digest() {
        let base = pipeline();
        let forward = plan(&base, 1, &insert_reviewer());
        let back = plan(&forward.target, 2, &forward.inverse);
        assert_eq!(back.errors, Vec::new());
        assert_eq!(back.target, base);
        assert_eq!(back.target_digest, base.digest());
        assert_eq!(back.removed_nodes, BTreeSet::from(["reviewer".into()]));
        // And the inverse of the inverse is the original change.
        let again = plan(&back.target, 3, &back.inverse);
        assert_eq!(again.target_digest, forward.target_digest);
    }

    #[test]
    fn stored_ops_replay_to_the_same_structure() {
        let base = pipeline();
        let planned = plan(&base, 1, &insert_reviewer());
        let json = serde_json::to_value(&planned.ops).unwrap();
        let ops: Vec<Op> = serde_json::from_value(json).unwrap();
        assert_eq!(apply_ops(&base, &ops).unwrap(), planned.target);
    }

    #[test]
    fn removing_a_node_cascades_to_its_edges_and_the_inverse_restores_them() {
        let with_reviewer = plan(&pipeline(), 1, &insert_reviewer()).target;
        let change = Changeset::new()
            .remove_node("reviewer")
            .add_edge(drafts("builder", "shipper", "handoff"));
        let planned = plan(&with_reviewer, 2, &change);
        assert_eq!(planned.errors, Vec::new());
        assert_eq!(planned.cascaded.len(), 2);
        assert_eq!(planned.target, pipeline());
        let restored = plan(&planned.target, 3, &planned.inverse);
        assert_eq!(restored.errors, Vec::new());
        assert_eq!(restored.target, with_reviewer);
    }

    #[test]
    fn a_change_that_leaves_a_required_input_without_a_source_is_rejected() {
        // Adding the reviewer without rerouting leaves it with no source,
        // which is an error, and leaves its output with nowhere to go,
        // which is only a warning.
        let planned = plan(&pipeline(), 1, &Changeset::new().add_node(reviewer()));
        assert_eq!(
            planned.errors,
            vec![PlanError::Invalid(
                ValidationError::RequiredInputWithoutSource {
                    node: "reviewer".into(),
                    message_type: "draft".into()
                }
            )]
        );
        assert_eq!(
            planned.warnings,
            vec![ValidationWarning::EmitWithoutRecipient {
                node: "reviewer".into(),
                message_type: "draft".into()
            }]
        );
        assert!(!planned.is_ok());
    }

    #[test]
    fn a_change_that_leaves_an_emit_without_a_recipient_plans_with_a_warning() {
        // A listener that accepts drafts without requiring them.
        let listener = node("listener", "Listener", Contract::new().accepts(["draft"]));
        let base = Structure::new()
            .with_node(builder())
            .with_node(listener)
            .with_edge(drafts("builder", "listener", "handoff"));
        assert_eq!(base.warnings(), Vec::new());

        let planned = plan(
            &base,
            1,
            &Changeset::new().remove_edge(EdgeSpec::new("builder", "listener", "handoff")),
        );
        assert!(planned.is_ok(), "{:?}", planned.errors);
        assert_eq!(
            planned.warnings,
            vec![ValidationWarning::EmitWithoutRecipient {
                node: "builder".into(),
                message_type: "draft".into()
            }]
        );

        // A warning the base already had is not reported again.
        let unrelated = plan(
            &planned.target,
            2,
            &Changeset::new().add_node(node("spare", "Spare", Contract::new())),
        );
        assert!(unrelated.is_ok());
        assert_eq!(unrelated.warnings, Vec::new());
    }

    #[test]
    fn operations_that_do_not_fit_the_base_are_reported() {
        let base = pipeline();
        let planned = plan(
            &base,
            1,
            &Changeset::new()
                .add_node(builder())
                .remove_node("ghost")
                .remove_edge(EdgeSpec::new("builder", "shipper", "review"))
                .add_edge(drafts("builder", "shipper", "handoff")),
        );
        assert!(planned
            .errors
            .contains(&PlanError::NodeExists("builder".into())));
        assert!(planned
            .errors
            .contains(&PlanError::NodeNotFound("ghost".into())));
        assert!(planned
            .errors
            .contains(&PlanError::EdgeNotFound(EdgeSpec::new(
                "builder", "shipper", "review"
            ))));
        assert!(planned.errors.contains(&PlanError::EdgeExists(drafts(
            "builder", "shipper", "handoff"
        ))));
    }

    #[test]
    fn an_edge_with_the_same_ends_and_kind_cannot_be_added_twice_whatever_it_carries() {
        let mut base = pipeline();
        base.nodes
            .get_mut("builder")
            .unwrap()
            .contract
            .emits
            .insert("memo".into());
        base.nodes
            .get_mut("shipper")
            .unwrap()
            .contract
            .accepts
            .insert("memo".into());
        let memos = EdgeSpec::new("builder", "shipper", "handoff").carrying(["memo"]);
        let planned = plan(&base, 1, &Changeset::new().add_edge(memos.clone()));
        assert_eq!(planned.errors, vec![PlanError::EdgeExists(memos.clone())]);

        // Changing what an edge carries is a removal and an addition.
        let both = EdgeSpec::new("builder", "shipper", "handoff").carrying(["draft", "memo"]);
        let planned = plan(
            &base,
            1,
            &Changeset::new()
                .remove_edge(EdgeSpec::new("builder", "shipper", "handoff"))
                .add_edge(both.clone()),
        );
        assert_eq!(planned.errors, Vec::new());
        assert_eq!(planned.target.edges, BTreeSet::from([both]));
        assert_eq!(
            plan(&planned.target, 2, &planned.inverse).target,
            base,
            "the inverse puts back the edge as it was"
        );
    }

    #[test]
    fn an_empty_changeset_is_rejected() {
        assert_eq!(
            plan(&pipeline(), 1, &Changeset::new()).errors,
            vec![PlanError::Empty]
        );
    }

    #[test]
    fn a_new_node_costs_its_funder_a_unit_plus_its_budget() {
        let base = funded_tree(10);
        assert_eq!(base.balance("top"), Some(3));
        let planned = plan(
            &base,
            1,
            &Changeset::new().add_node(plain("extra").funded_by("top").with_budget(2)),
        );
        assert_eq!(planned.errors, Vec::new());
        assert_eq!(
            planned.charges,
            vec![BudgetEntry {
                account: Party::Node("top".into()),
                delta: -3,
                node: "extra".into(),
                kind: BudgetEntryKind::NodeCreated,
            }]
        );
        assert_eq!(planned.target.balance("top"), Some(0));
        assert_eq!(planned.target.balance("extra"), Some(2));
        charges_account_for_every_balance(&base, &planned);

        // One more unit than it has, and the change is refused.
        let too_much = plan(
            &base,
            1,
            &Changeset::new().add_node(plain("extra").funded_by("top").with_budget(3)),
        );
        assert_eq!(
            too_much.errors,
            vec![PlanError::Invalid(ValidationError::CannotPay {
                node: "top".into(),
                short_by: 1
            })]
        );

        // The host is unlimited. Its payment is listed and counts for nothing.
        let hosted = plan(
            &base,
            1,
            &Changeset::new().add_node(plain("free").with_budget(1_000)),
        );
        assert_eq!(hosted.errors, Vec::new());
        assert_eq!(hosted.charges[0].account, Party::Host);
        assert_eq!(hosted.charges[0].delta, -1_001);
    }

    #[test]
    fn a_seat_is_a_unit_its_funder_pays_for_and_gets_back() {
        // top has 10 and has paid 4 for mid and 3 for side.
        let base = funded_tree(10);
        assert_eq!(base.balance("top"), Some(3));

        // Two more seats for mid cost top two units.
        let raised = plan(&base, 1, &Changeset::new().set_capacity("mid", 3));
        assert_eq!(raised.errors, Vec::new());
        assert_eq!(
            raised.charges,
            vec![BudgetEntry {
                account: Party::Node("top".into()),
                delta: -2,
                node: "mid".into(),
                kind: BudgetEntryKind::CapacityChanged,
            }]
        );
        assert_eq!(raised.target.balance("top"), Some(1));
        assert_eq!(
            raised.target.balance("mid"),
            Some(2),
            "mid's own budget is untouched"
        );
        assert!(
            raised.touched.contains("mid"),
            "the node is held while its seats change"
        );
        charges_account_for_every_balance(&base, &raised);

        // The inverse gives the seats up, and the units come back.
        let lowered = plan(&raised.target, 2, &raised.inverse);
        assert_eq!(lowered.errors, Vec::new());
        assert_eq!(net(&lowered.charges, "top"), 2);
        assert_eq!(lowered.target.digest(), base.digest());
        charges_account_for_every_balance(&raised.target, &lowered);

        // One seat more than top can pay for.
        let too_many = plan(&base, 1, &Changeset::new().set_capacity("mid", 5));
        assert_eq!(
            too_many.errors,
            vec![PlanError::Invalid(ValidationError::CannotPay {
                node: "top".into(),
                short_by: 1
            })]
        );

        // A node needs at least one seat, and a change must change something.
        let none = plan(&base, 1, &Changeset::new().set_capacity("mid", 0));
        assert_eq!(
            none.errors,
            vec![PlanError::Invalid(ValidationError::NoSeats {
                node: "mid".into()
            })]
        );
        let same = plan(&base, 1, &Changeset::new().set_capacity("mid", 1));
        assert!(same
            .errors
            .contains(&PlanError::CapacityUnchanged("mid".into())));
        let missing = plan(&base, 1, &Changeset::new().set_capacity("nobody", 2));
        assert!(missing
            .errors
            .contains(&PlanError::NodeNotFound("nobody".into())));
    }

    #[test]
    fn a_queue_limit_costs_nothing_and_its_inverse_puts_it_back() {
        let base = funded_tree(10);
        let planned = plan(&base, 1, &Changeset::new().set_queue_limit("mid", 4));
        assert_eq!(planned.errors, Vec::new());
        assert_eq!(planned.charges, Vec::new());
        assert_eq!(planned.target.nodes["mid"].queue_limit, 4);
        assert_eq!(planned.target.balance("top"), base.balance("top"));
        assert!(planned.touched.contains("mid"));
        // A queue may have no room at all: mail is then taken only when a
        // seat is free.
        let none = plan(&base, 1, &Changeset::new().set_queue_limit("mid", 0));
        assert_eq!(none.errors, Vec::new());
        let back = plan(&planned.target, 2, &planned.inverse);
        assert_eq!(back.errors, Vec::new());
        assert_eq!(back.target.digest(), base.digest());
        let same = plan(
            &base,
            1,
            &Changeset::new().set_queue_limit("mid", crate::structure::DEFAULT_QUEUE_LIMIT),
        );
        assert!(same
            .errors
            .contains(&PlanError::QueueLimitUnchanged("mid".into())));
    }

    #[test]
    fn a_new_node_costs_a_unit_for_each_of_its_seats() {
        let base = funded_tree(10);
        let planned = plan(
            &base,
            1,
            &Changeset::new().add_node(plain("wide").funded_by("top").with_capacity(3)),
        );
        assert_eq!(planned.errors, Vec::new());
        assert_eq!(net(&planned.charges, "top"), -3);
        assert_eq!(planned.target.balance("top"), Some(0));
        // Removing it returns all three.
        let removed = plan(&planned.target, 2, &Changeset::new().remove_node("wide"));
        assert_eq!(net(&removed.charges, "top"), 3);
    }

    #[test]
    fn between_resizes_a_node_whose_seats_or_queue_alone_changed() {
        let base = funded_tree(10);
        let mut target = base.clone();
        if let Some(mid) = target.nodes.get_mut("mid") {
            mid.capacity = 2;
            mid.queue_limit = 7;
        }
        let changeset = Changeset::between(&base, &target);
        assert_eq!(names(&changeset.ops), ["seat mid 2", "queue mid 7"]);
        let planned = plan(&base, 1, &changeset);
        assert_eq!(planned.errors, Vec::new());
        assert_eq!(planned.target.digest(), target.digest());
        assert!(
            planned.removed_nodes.is_empty(),
            "the node keeps its mail and state"
        );
    }

    /// The funded tree, with a mid that takes `tick` from outside.
    fn ticking_tree(top_budget: u64) -> Structure {
        let mut base = funded_tree(top_budget);
        if let Some(mid) = base.nodes.get_mut("mid") {
            mid.contract.accepts_external.insert("tick".into());
        }
        base
    }

    fn every(seconds: u64) -> ScheduleSpec {
        ScheduleSpec::every(
            std::time::Duration::from_secs(seconds),
            "tick",
            serde_json::json!({}),
        )
    }

    #[test]
    fn a_schedule_is_a_unit_its_funder_pays_for_and_gets_back() {
        // top has 10 and has paid 4 for mid and 3 for side.
        let base = ticking_tree(10);
        assert_eq!(base.balance("top"), Some(3));

        // A schedule for mid costs top one unit, and makes a new structure.
        let added = plan(
            &base,
            1,
            &Changeset::new().set_schedule("mid", "hourly", every(3_600)),
        );
        assert_eq!(added.errors, Vec::new());
        assert_eq!(
            added.charges,
            vec![BudgetEntry {
                account: Party::Node("top".into()),
                delta: -1,
                node: "mid".into(),
                kind: BudgetEntryKind::ScheduleChanged,
            }]
        );
        assert_eq!(added.target.balance("top"), Some(2));
        assert_eq!(added.target.nodes["mid"].schedules["hourly"], every(3_600));
        assert_ne!(added.target.digest(), base.digest());
        assert!(added.touched.contains("mid"));
        assert_eq!(
            Structure::cost(&added.target.nodes["mid"]),
            Structure::cost(&base.nodes["mid"]) + 1
        );
        charges_account_for_every_balance(&base, &added);

        // Changing it costs nothing, and is still a change with an entry.
        let changed = plan(
            &added.target,
            2,
            &Changeset::new().set_schedule("mid", "hourly", every(60)),
        );
        assert_eq!(changed.errors, Vec::new());
        assert_eq!(changed.charges.len(), 1);
        assert_eq!(changed.charges[0].delta, 0);
        assert_eq!(changed.target.balance("top"), Some(2));
        assert_ne!(changed.target.digest(), added.target.digest());
        // Its inverse puts the first one back.
        let back = plan(&changed.target, 3, &changed.inverse);
        assert_eq!(back.target.digest(), added.target.digest());

        // The inverse of adding takes it away, and the unit comes back.
        assert_eq!(names(&added.inverse.ops), ["unschedule mid hourly"]);
        let removed = plan(&added.target, 2, &added.inverse);
        assert_eq!(removed.errors, Vec::new());
        assert_eq!(net(&removed.charges, "top"), 1);
        assert_eq!(removed.target.digest(), base.digest());
        charges_account_for_every_balance(&added.target, &removed);
        // And the inverse of removing gives it again.
        assert_eq!(names(&removed.inverse.ops), ["schedule mid hourly"]);

        // A change must change something, and name what is there.
        let same = plan(
            &added.target,
            2,
            &Changeset::new().set_schedule("mid", "hourly", every(3_600)),
        );
        assert!(same.errors.contains(&PlanError::ScheduleUnchanged {
            node: "mid".into(),
            name: "hourly".into()
        }));
        let missing = plan(&base, 1, &Changeset::new().remove_schedule("mid", "hourly"));
        assert!(missing.errors.contains(&PlanError::ScheduleNotFound {
            node: "mid".into(),
            name: "hourly".into()
        }));
        let nobody = plan(
            &base,
            1,
            &Changeset::new().set_schedule("nobody", "hourly", every(60)),
        );
        assert!(nobody
            .errors
            .contains(&PlanError::NodeNotFound("nobody".into())));

        // A scheduled message comes from outside: the node must take its
        // type from outside, and no oftener than once a second.
        let unwanted = plan(
            &base,
            1,
            &Changeset::new().set_schedule("side", "hourly", every(3_600)),
        );
        assert_eq!(
            unwanted.errors,
            vec![PlanError::Invalid(ValidationError::ScheduleNotAccepted {
                node: "side".into(),
                schedule: "hourly".into(),
                message_type: "tick".into()
            })]
        );
        let mut hasty = every(1);
        hasty.every_ms = 999;
        let too_often = plan(
            &base,
            1,
            &Changeset::new().set_schedule("mid", "hasty", hasty),
        );
        assert_eq!(
            too_often.errors,
            vec![PlanError::Invalid(ValidationError::ScheduleTooOften {
                node: "mid".into(),
                schedule: "hasty".into(),
                every_ms: 999
            })]
        );
        // One more unit than top has left.
        let poor = ticking_tree(7);
        assert_eq!(poor.balance("top"), Some(0));
        let unpaid = plan(
            &poor,
            1,
            &Changeset::new().set_schedule("mid", "hourly", every(3_600)),
        );
        assert_eq!(
            unpaid.errors,
            vec![PlanError::Invalid(ValidationError::CannotPay {
                node: "top".into(),
                short_by: 1
            })]
        );
    }

    #[test]
    fn between_sets_and_removes_schedules_where_they_alone_changed() {
        let mut base = ticking_tree(10);
        if let Some(mid) = base.nodes.get_mut("mid") {
            mid.schedules.insert("old".into(), every(60));
            mid.schedules.insert("kept".into(), every(120));
            mid.schedules.insert("slower".into(), every(5));
        }
        let mut target = base.clone();
        if let Some(mid) = target.nodes.get_mut("mid") {
            mid.schedules.remove("old");
            mid.schedules.insert("slower".into(), every(50));
            mid.schedules.insert("new".into(), every(3_600));
        }
        let changeset = Changeset::between(&base, &target);
        assert_eq!(
            names(&changeset.ops),
            [
                "unschedule mid old",
                "schedule mid new",
                "schedule mid slower"
            ]
        );
        let planned = plan(&base, 1, &changeset);
        assert_eq!(planned.errors, Vec::new());
        assert_eq!(planned.target.digest(), target.digest());
        assert!(
            planned.removed_nodes.is_empty(),
            "the node keeps its mail and state"
        );
        // One taken away and one added: nobody is out of pocket.
        assert_eq!(net(&planned.charges, "top"), 0);
    }

    #[test]
    fn removing_a_node_returns_its_unit_and_its_unspent_budget() {
        let base = funded_tree(10);
        // mid has spent 1 of its 3 on leaf. Removing leaf gives that back.
        let planned = plan(&base, 1, &Changeset::new().remove_node("leaf"));
        assert_eq!(planned.errors, Vec::new());
        assert_eq!(net(&planned.charges, "mid"), 1);
        assert_eq!(planned.target.balance("mid"), Some(3));
        assert_eq!(planned.target.balance("top"), Some(3), "top is untouched");
        charges_account_for_every_balance(&base, &planned);
    }

    #[test]
    fn removal_cascades_to_funded_nodes_deepest_first_and_everything_comes_back() {
        let base = funded_tree(10);
        let planned = plan(&base, 1, &Changeset::new().remove_node("mid"));
        assert_eq!(planned.errors, Vec::new());
        assert_eq!(names(&planned.ops), vec!["remove leaf", "remove mid"]);
        assert_eq!(names(&planned.cascaded), vec!["remove leaf"]);
        assert_eq!(
            planned.removed_nodes,
            BTreeSet::from(["leaf".into(), "mid".into()])
        );
        // leaf's unit goes back to mid, and mid's unit and whole budget to top.
        assert_eq!(net(&planned.charges, "mid"), 1);
        assert_eq!(net(&planned.charges, "top"), 4);
        assert_eq!(planned.target.balance("top"), Some(7));
        charges_account_for_every_balance(&base, &planned);

        // The revert puts both back, funder first, and charges for both.
        let back = plan(&planned.target, 2, &planned.inverse);
        assert_eq!(back.errors, Vec::new());
        assert_eq!(names(&back.ops), vec!["add mid", "add leaf"]);
        assert_eq!(back.target, base);
        assert_eq!(net(&back.charges, "top"), -4);
        assert_eq!(net(&back.charges, "mid"), -1);
        charges_account_for_every_balance(&planned.target, &back);
    }

    #[test]
    fn a_hand_over_gives_funded_nodes_to_the_funder_at_no_new_charge_and_reverts_exactly() {
        let base = funded_tree(10);
        let planned = plan(&base, 1, &Changeset::new().remove_node_handing_over("mid"));
        assert_eq!(planned.errors, Vec::new());
        assert_eq!(names(&planned.ops), vec!["move leaf to top", "remove mid"]);
        assert_eq!(names(&planned.cascaded), vec!["move leaf to top"]);
        assert_eq!(planned.removed_nodes, BTreeSet::from(["mid".into()]));
        assert_eq!(planned.target.nodes["leaf"].funder.as_deref(), Some("top"));
        // top pays mid 1 for leaf, then gets mid's unit and whole budget
        // back: 4. Net 3, which is what mid had left. No new charge.
        assert_eq!(net(&planned.charges, "top"), 3);
        assert_eq!(planned.target.balance("top"), Some(6));
        assert_eq!(
            planned.target.balance("leaf"),
            Some(0),
            "leaf keeps its budget"
        );
        charges_account_for_every_balance(&base, &planned);
        // The move holds nothing: who funds a node does not affect its mail.
        assert_eq!(planned.touched, BTreeSet::from(["mid".into()]));

        // The revert restores mid at full charge and moves leaf back, for
        // which mid pays top. Every balance is exactly as it started.
        let back = plan(&planned.target, 2, &planned.inverse);
        assert_eq!(back.errors, Vec::new());
        assert_eq!(names(&back.ops), vec!["add mid", "move leaf to mid"]);
        assert_eq!(back.target, base);
        assert_eq!(back.target_digest, base.digest());
        for id in ["top", "mid", "side", "leaf", "outsider"] {
            assert_eq!(back.target.balance(id), base.balance(id), "balance of {id}");
        }
        charges_account_for_every_balance(&planned.target, &back);
    }

    #[test]
    fn changing_a_funder_costs_the_new_one_and_repays_the_old_one() {
        let base = funded_tree(10);
        // side cost 3. The outsider has 1.
        let poor = plan(
            &base,
            1,
            &Changeset::new().change_funder("side", Some("outsider")),
        );
        assert_eq!(
            poor.errors,
            vec![PlanError::Invalid(ValidationError::CannotPay {
                node: "outsider".into(),
                short_by: 2
            })]
        );

        let mut richer = base.clone();
        richer.nodes.get_mut("outsider").unwrap().budget = 5;
        let planned = plan(
            &richer,
            1,
            &Changeset::new().change_funder("side", Some("outsider")),
        );
        assert_eq!(planned.errors, Vec::new());
        assert_eq!(net(&planned.charges, "outsider"), -3);
        assert_eq!(net(&planned.charges, "top"), 3);
        assert_eq!(planned.target.balance("outsider"), Some(2));
        assert_eq!(planned.target.balance("top"), Some(6));
        assert!(planned.touched.is_empty());
        charges_account_for_every_balance(&richer, &planned);

        // To the host, and back.
        let to_host = plan(&base, 1, &Changeset::new().change_funder("side", None));
        assert_eq!(to_host.errors, Vec::new());
        assert_eq!(to_host.target.nodes["side"].funder, None);
        assert_eq!(to_host.target.balance("top"), Some(6));
        assert_eq!(plan(&to_host.target, 2, &to_host.inverse).target, base);

        // Nothing to do, an unknown funder, and a circle.
        assert_eq!(
            plan(
                &base,
                1,
                &Changeset::new().change_funder("side", Some("top"))
            )
            .errors,
            vec![PlanError::FunderUnchanged("side".into())]
        );
        assert!(plan(
            &base,
            1,
            &Changeset::new().change_funder("side", Some("ghost"))
        )
        .errors
        .contains(&PlanError::NodeNotFound("ghost".into())));
        let circle = plan(
            &base,
            1,
            &Changeset::new().change_funder("top", Some("leaf")),
        );
        assert!(circle.errors.iter().any(|error| matches!(
            error,
            PlanError::Invalid(ValidationError::FunderCycle { .. })
        )));
    }

    #[test]
    fn new_nodes_are_added_funder_first_whatever_order_they_are_listed_in() {
        let base = funded_tree(10);
        let planned = plan(
            &base,
            1,
            &Changeset::new()
                .add_node(plain("grandchild").funded_by("child"))
                .add_node(plain("child").funded_by("outsider").with_budget(0)),
        );
        // The outsider has 1: enough for the child, whose budget of 0
        // cannot pay for a grandchild.
        assert_eq!(names(&planned.ops), vec!["add child", "add grandchild"]);
        assert_eq!(
            planned.errors,
            vec![PlanError::Invalid(ValidationError::CannotPay {
                node: "child".into(),
                short_by: 1
            })]
        );
    }

    #[test]
    fn what_a_change_touches_is_its_nodes_its_edges_and_their_ends() {
        let insert = plan(&pipeline(), 1, &insert_reviewer());
        let touched = Touched::of(&insert.ops);
        assert_eq!(
            touched.nodes,
            BTreeSet::from(["builder".into(), "reviewer".into(), "shipper".into()])
        );
        assert_eq!(touched.edges.len(), 3, "one removed and two added");

        // A second reviewer beside the first shares the builder and the
        // shipper with it, though no node or edge of its own.
        let beside = Touched::of(
            &Changeset::new()
                .add_node(node("second", "Reviewer", reviewer().contract))
                .add_edge(drafts("builder", "second", "review"))
                .add_edge(drafts("second", "shipper", "handoff"))
                .ops,
        );
        assert_eq!(beside.overlap(&touched), Some("node `builder`".to_owned()));

        // The same edge is reported as the edge.
        let cut = Touched::of(
            &Changeset::new()
                .remove_edge(EdgeSpec::new("builder", "shipper", "handoff"))
                .ops,
        );
        assert_eq!(
            cut.overlap(&touched),
            Some("the edge builder -> shipper (handoff)".to_owned())
        );

        // A node of its own, and a move, touch only themselves.
        let alone = Touched::of(&Changeset::new().add_node(plain("spare")).ops);
        assert_eq!(alone.overlap(&touched), None);
        let moved = Touched::of(&Changeset::new().change_funder("reviewer", None).ops);
        assert_eq!(moved.nodes, BTreeSet::from(["reviewer".into()]));
        assert_eq!(moved.overlap(&touched), Some("node `reviewer`".to_owned()));
    }

    #[test]
    fn stored_operations_replay_strictly() {
        let base = funded_tree(10);
        let cascade = plan(&base, 1, &Changeset::new().remove_node("mid"));
        assert_eq!(apply_ops(&base, &cascade.ops).unwrap(), cascade.target);
        let hand_over = plan(&base, 1, &Changeset::new().remove_node_handing_over("mid"));
        assert_eq!(apply_ops(&base, &hand_over.ops).unwrap(), hand_over.target);

        // Replay does not expand anything. A removal on its own, with the
        // funded node still there, does not apply.
        let alone = [Op::RemoveNode {
            id: "mid".into(),
            funded: Funded::Cascade,
        }];
        assert_eq!(
            apply_ops(&base, &alone),
            Err(PlanError::StillFunds {
                node: "mid".into(),
                funded: "leaf".into()
            })
        );

        // A removal that does not say what happens to funded nodes cascades.
        let op: Op =
            serde_json::from_value(serde_json::json!({"op": "remove_node", "id": "x"})).unwrap();
        assert_eq!(
            op,
            Op::RemoveNode {
                id: "x".into(),
                funded: Funded::Cascade
            }
        );
    }

    #[test]
    fn between_two_structures_gives_the_changeset_that_joins_them() {
        let base = pipeline();
        let target = plan(&base, 1, &insert_reviewer()).target;
        let forward = Changeset::between(&base, &target);
        assert_eq!(plan(&base, 1, &forward).target, target);
        let back = Changeset::between(&target, &base);
        assert_eq!(plan(&target, 2, &back).target, base);
        assert!(Changeset::between(&base, &base).ops.is_empty());
    }

    #[test]
    fn between_replaces_a_node_whose_definition_changed() {
        let base = pipeline();
        let mut target = base.clone();
        target.nodes.get_mut("shipper").unwrap().props = serde_json::json!({"dock": 4});
        let planned = plan(&base, 1, &Changeset::between(&base, &target));
        assert_eq!(planned.errors, Vec::new());
        assert_eq!(planned.target, target);
        assert_eq!(planned.removed_nodes, BTreeSet::from(["shipper".into()]));
    }

    #[test]
    fn between_moves_a_node_whose_funder_alone_changed_and_keeps_a_replaced_funders_nodes() {
        let base = funded_tree(10);
        let mut moved = base.clone();
        moved.nodes.get_mut("side").unwrap().funder = None;
        let diff = Changeset::between(&base, &moved);
        assert_eq!(names(&diff.ops), vec!["move side to host"]);
        let planned = plan(&base, 1, &diff);
        assert_eq!(planned.errors, Vec::new());
        assert_eq!(planned.target, moved);
        assert!(planned.removed_nodes.is_empty(), "side keeps its mail");

        // mid's props change, so mid is replaced. leaf is still its own.
        let mut replaced = base.clone();
        replaced.nodes.get_mut("mid").unwrap().props = serde_json::json!({"shift": "night"});
        let planned = plan(&base, 1, &Changeset::between(&base, &replaced));
        assert_eq!(planned.errors, Vec::new());
        assert_eq!(planned.target, replaced);
        assert_eq!(planned.removed_nodes, BTreeSet::from(["mid".into()]));
    }
    #[test]
    fn a_change_of_version_keeps_the_node_and_its_inverse_is_a_change_back() {
        let base = pipeline();
        let wider = Contract::new()
            .accepts_external(["brief", "note"])
            .emits(["draft"]);
        let changeset = Changeset::new().change_version("builder", "2", wider.clone(), false);
        let planned = plan(&base, 1, &changeset);
        assert_eq!(planned.errors, Vec::new());
        // The node is the node it was but for what the version declares.
        let before = &base.nodes["builder"];
        let after = &planned.target.nodes["builder"];
        assert_eq!((after.version.as_str(), &after.contract), ("2", &wider));
        assert_eq!(
            (
                &after.component,
                after.capacity,
                after.queue_limit,
                &after.funder,
                &after.props
            ),
            (
                &before.component,
                before.capacity,
                before.queue_limit,
                &before.funder,
                &before.props
            )
        );
        assert_ne!(planned.target_digest, planned.base_digest);
        // It removes nothing, costs nothing, and holds the one node.
        assert!(planned.removed_nodes.is_empty());
        assert_eq!(planned.charges, Vec::new());
        assert_eq!(planned.touched, BTreeSet::from(["builder".to_owned()]));
        assert_eq!(
            Touched::of(&planned.ops).nodes,
            BTreeSet::from(["builder".to_owned()])
        );
        // The inverse is a change of version back, with the contract the
        // node had, and applying it gives the base again.
        assert_eq!(
            planned.inverse.ops,
            [Op::ChangeVersion {
                id: "builder".into(),
                version: before.version.clone(),
                contract: before.contract.clone(),
                judge: false,
            }]
        );
        assert_eq!(
            apply_ops(&planned.target, &planned.inverse.ops).unwrap(),
            base
        );

        // To the version and contract it has is no change, and a node
        // that is not there cannot be moved.
        let same = Changeset::new().change_version(
            "builder",
            before.version.clone(),
            before.contract.clone(),
            false,
        );
        assert!(plan(&base, 1, &same)
            .errors
            .contains(&PlanError::VersionUnchanged("builder".into())));
        let nobody = Changeset::new().change_version("nobody", "2", wider.clone(), false);
        assert!(plan(&base, 1, &nobody)
            .errors
            .contains(&PlanError::NodeNotFound("nobody".into())));

        // A version that no longer emits what an edge of the node
        // carries breaks that edge, and the plan says so.
        let silent = Contract::new().accepts_external(["brief"]);
        let breaks = Changeset::new().change_version("builder", "3", silent.clone(), false);
        assert!(plan(&base, 1, &breaks).errors.iter().any(|error| matches!(
            error,
            PlanError::Invalid(ValidationError::CarriesNotEmitted { source_id, .. })
                if source_id == "builder"
        )));
        // With the edge taken away by the same changeset it fits: edges
        // that go, go first.
        let both = Changeset::new()
            .change_version("builder", "3", silent, false)
            .remove_edge(EdgeSpec::new("builder", "shipper", "handoff"));
        let planned = plan(&base, 1, &both);
        assert!(matches!(planned.ops[0], Op::RemoveEdge { .. }));
        // And edges that come, come after. However a changeset lists
        // them, the operations are recorded in one order: an edge goes,
        // the version changes, an edge comes.
        let notes = EdgeSpec::new("builder", "shipper", "notes").carrying(["draft"]);
        let listed_backwards = Changeset::new()
            .add_edge(notes)
            .change_version("builder", "2", wider.clone(), false)
            .remove_edge(EdgeSpec::new("builder", "shipper", "handoff"));
        let planned = plan(&base, 1, &listed_backwards);
        assert_eq!(planned.errors, Vec::new());
        let order: Vec<&str> = planned
            .ops
            .iter()
            .map(|op| match op {
                Op::RemoveEdge { .. } => "an edge goes",
                Op::ChangeVersion { .. } => "the version changes",
                Op::AddEdge { .. } => "an edge comes",
                _ => "something else",
            })
            .collect();
        assert_eq!(
            order,
            ["an edge goes", "the version changes", "an edge comes"]
        );
        // The shipper still requires a draft from somewhere, which is
        // another matter, and is all that is wrong with it.
        assert!(planned.errors.iter().all(|error| matches!(
            error,
            PlanError::Invalid(ValidationError::RequiredInputWithoutSource { node, .. })
                if node == "shipper"
        )));
    }

    #[test]
    fn between_never_asks_for_a_change_of_version() {
        // Two structures that differ only in the version of one node.
        let from = pipeline();
        let mut to = from.clone();
        to.nodes.get_mut("builder").unwrap().version = "2".into();
        let changeset = Changeset::between(&from, &to);
        assert!(!changeset
            .ops
            .iter()
            .any(|op| matches!(op, Op::ChangeVersion { .. })));
        // It replaces the node, which loses its mail and state.
        assert!(changeset.ops.contains(&Op::RemoveNode {
            id: "builder".into(),
            funded: Funded::HandOver
        }));
        assert!(changeset.ops.iter().any(
            |op| matches!(op, Op::AddNode { node } if node.id == "builder" && node.version == "2")
        ));
        assert_eq!(
            apply_ops(&from, &plan(&from, 1, &changeset).ops).unwrap(),
            to
        );
    }
}
