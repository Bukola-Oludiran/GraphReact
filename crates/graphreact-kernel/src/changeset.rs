//! Changesets: what a structural change asks for, and the plan that checks it.
//!
//! Everything here is a pure function of a structure and a changeset. The
//! change door calls [`plan`] before committing; recovery calls
//! [`apply_ops`] on the operations stored in the log. Both go through the
//! same code, so a rebuilt version cannot differ from the one that was live.

use std::collections::BTreeSet;

use graphreact_persistence::DeploymentDigest;
use serde::{Deserialize, Serialize};

use crate::structure::{EdgeSpec, NodeSpec, Structure, ValidationError, ValidationWarning};

/// One structural operation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum Op {
    AddNode {
        node: NodeSpec,
    },
    RemoveNode {
        id: String,
    },
    AddEdge {
        edge: EdgeSpec,
    },
    /// The edge is found by its source, target and kind. What it carries
    /// need not be restated; the plan fills it in from the base.
    RemoveEdge {
        edge: EdgeSpec,
    },
}

impl Op {
    /// Position in the fixed apply order: remove edges, remove nodes, add
    /// nodes, add edges.
    fn rank(&self) -> u8 {
        match self {
            Self::RemoveEdge { .. } => 0,
            Self::RemoveNode { .. } => 1,
            Self::AddNode { .. } => 2,
            Self::AddEdge { .. } => 3,
        }
    }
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

    #[must_use]
    pub fn remove_node(mut self, id: impl Into<String>) -> Self {
        self.ops.push(Op::RemoveNode { id: id.into() });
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

    /// The changeset that turns `from` into `to`. A node that differs
    /// between the two is removed and added again.
    #[must_use]
    pub fn between(from: &Structure, to: &Structure) -> Self {
        let mut changeset = Self::new();
        let mut replaced = BTreeSet::new();
        for (id, node) in &from.nodes {
            match to.nodes.get(id) {
                Some(same) if same == node => {}
                Some(_) => {
                    replaced.insert(id.as_str());
                    changeset.ops.push(Op::RemoveNode { id: id.clone() });
                }
                None => changeset.ops.push(Op::RemoveNode { id: id.clone() }),
            }
        }
        for (id, node) in &to.nodes {
            if !from.nodes.contains_key(id) || replaced.contains(id.as_str()) {
                changeset.ops.push(Op::AddNode { node: node.clone() });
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

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum PlanError {
    #[error("the changeset changes nothing")]
    Empty,
    #[error("node `{0}` already exists")]
    NodeExists(String),
    #[error("node `{0}` does not exist")]
    NodeNotFound(String),
    #[error("edge {} -> {} ({}) already exists", .0.source, .0.target, .0.kind)]
    EdgeExists(EdgeSpec),
    #[error("edge {} -> {} ({}) does not exist", .0.source, .0.target, .0.kind)]
    EdgeNotFound(EdgeSpec),
    #[error("node `{node}` uses component `{component}`, which is not registered")]
    UnknownComponent { node: String, component: String },
    #[error("node `{node}` declares a contract that differs from component `{component}`")]
    ContractMismatch { node: String, component: String },
    #[error(transparent)]
    Invalid(#[from] ValidationError),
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
    /// removing a node removes its edges.
    pub cascaded: Vec<Op>,
    /// The changeset that undoes this one, captured from the base.
    pub inverse: Changeset,
    /// Nodes whose mailboxes must be held while this change commits.
    pub touched: BTreeSet<String>,
    /// Nodes this change removes.
    pub removed_nodes: BTreeSet<String>,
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

/// Apply operations that are already in apply order. Stops at the first
/// operation that does not fit.
pub fn apply_ops(base: &Structure, ops: &[Op]) -> Result<Structure, PlanError> {
    let mut structure = base.clone();
    for op in ops {
        apply_one(&mut structure, op)?;
    }
    Ok(structure)
}

fn apply_one(structure: &mut Structure, op: &Op) -> Result<(), PlanError> {
    match op {
        Op::RemoveEdge { edge } => {
            let Some(found) = structure
                .find_edge(&edge.source, &edge.target, &edge.kind)
                .cloned()
            else {
                return Err(PlanError::EdgeNotFound(edge.clone()));
            };
            structure.edges.remove(&found);
        }
        Op::RemoveNode { id } => {
            if structure.nodes.remove(id).is_none() {
                return Err(PlanError::NodeNotFound(id.clone()));
            }
        }
        Op::AddNode { node } => {
            if structure.nodes.contains_key(&node.id) {
                return Err(PlanError::NodeExists(node.id.clone()));
            }
            structure.nodes.insert(node.id.clone(), node.clone());
        }
        Op::AddEdge { edge } => {
            if structure
                .find_edge(&edge.source, &edge.target, &edge.kind)
                .is_some()
            {
                return Err(PlanError::EdgeExists(edge.clone()));
            }
            structure.edges.insert(edge.clone());
        }
    }
    Ok(())
}

/// Check `changeset` against `base` and work out what committing it would do.
#[must_use]
pub fn plan(base: &Structure, base_version: u64, changeset: &Changeset) -> Plan {
    let mut errors = Vec::new();

    // Deduplicate, then put into apply order. The sort is stable, so
    // operations of one kind keep the order they were listed in.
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

    // Removing a node removes every edge that touches it.
    let mut cascaded = Vec::new();
    for op in &changeset.ops {
        let Op::RemoveNode { id } = op else { continue };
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
    ops.sort_by_key(Op::rank);

    let mut target = base.clone();
    let mut inverse_ops = Vec::new();
    let mut touched = BTreeSet::new();
    let mut removed_nodes = BTreeSet::new();
    for op in &ops {
        // Capture what the inverse needs before the operation destroys it.
        let inverse = match op {
            Op::RemoveEdge { edge } => Op::AddEdge { edge: edge.clone() },
            Op::AddEdge { edge } => Op::RemoveEdge { edge: edge.clone() },
            Op::AddNode { node } => Op::RemoveNode {
                id: node.id.clone(),
            },
            Op::RemoveNode { id } => match target.nodes.get(id) {
                Some(node) => Op::AddNode { node: node.clone() },
                None => {
                    errors.push(PlanError::NodeNotFound(id.clone()));
                    continue;
                }
            },
        };
        match apply_one(&mut target, op) {
            Ok(()) => {
                inverse_ops.push(inverse);
                match op {
                    Op::RemoveEdge { edge } | Op::AddEdge { edge } => {
                        touched.insert(edge.source.clone());
                        touched.insert(edge.target.clone());
                    }
                    Op::AddNode { node } => {
                        touched.insert(node.id.clone());
                    }
                    Op::RemoveNode { id } => {
                        touched.insert(id.clone());
                        removed_nodes.insert(id.clone());
                    }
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

    #[test]
    fn reviewer_changeset_plans_cleanly_whatever_order_it_is_listed_in() {
        let base = pipeline();
        let plan = plan(&base, 1, &insert_reviewer());
        assert_eq!(plan.errors, Vec::new());
        assert_eq!(plan.warnings, Vec::new());
        assert_eq!(plan.base_version, 1);
        assert_eq!(plan.base_digest, base.digest());
        assert_eq!(
            plan.ops.iter().map(Op::rank).collect::<Vec<_>>(),
            vec![0, 2, 3, 3],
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
}
