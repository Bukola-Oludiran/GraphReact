//! The structure: nodes, their contracts, and directed, typed edges.
//!
//! A structure is plain data with its own digest. It says nothing about
//! what a node's code does; a node names a component, and the component's
//! behaviour is registered with the kernel separately.

use std::collections::{BTreeMap, BTreeSet};

use graphreact_grx_parser::ir::EdgeKind;
use graphreact_grx_parser::GrxIr;
use graphreact_persistence::{
    canonical_json_bytes, DeploymentBundle, DeploymentDigest, DeploymentId, Party, NODE_SUSPENDED,
};
use serde::{Deserialize, Serialize};

const BUNDLE_KIND: &str = "graphreact-kernel/structure";
/// Format 2 added a node's funder and starting budget, the message types
/// an edge carries, and consent in the contract. Format 3 lets accept by
/// rule name a list of components where it named one. All of it is in the
/// digest, and a bundle in an earlier format is refused. Format 4 added a
/// node's component version and whether it is a judge. Format 5 added a
/// node's capacity and the limit on its queue.
const BUNDLE_FORMAT_VERSION: u64 = 6;

/// How many work messages a node may have in hand unless its structure
/// says otherwise.
pub const DEFAULT_CAPACITY: u32 = 1;

/// How many messages may wait in a node's queue unless its structure
/// says otherwise.
///
/// A guess, like the cap on steps. A burst the host sends in a loop
/// should not be refused by a node that is keeping up, and a node this
/// far behind is plainly behind: at a second an item it is over a minute
/// and a half of backlog, and at thirty seconds a model call it is fifty
/// minutes. A structure whose nodes make model calls should set less.
pub const DEFAULT_QUEUE_LIMIT: u32 = 100;

/// The shortest interval a schedule may have, in milliseconds: one
/// second. Each firing is a message from outside with a run of its own,
/// and a record synced to disk.
pub const MIN_SCHEDULE_INTERVAL_MS: u64 = 1_000;

/// The version a component has when it is registered without one.
pub const DEFAULT_COMPONENT_VERSION: &str = "1";

/// A node's standing answer to an edge that would bring a type in or take
/// a type out. Given per message type and per end, in the contract.
///
/// A field this version does not know is an error, not something to skip:
/// a rule read with its restriction dropped would accept more than it says.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Consent {
    /// No such edge without authority over this node. The default.
    #[default]
    Refuse,
    /// Decide case by case, in a live handshake.
    AskMe,
    /// Accept by rule, with no messages. If components are named, only
    /// when the node at the other end is of one of them.
    Accept {
        components: Option<BTreeSet<String>>,
    },
}

impl Consent {
    /// Accept by rule, whatever is at the other end.
    #[must_use]
    pub fn accept_any() -> Self {
        Self::Accept { components: None }
    }

    /// Accept by rule, only when the node at the other end is of one of
    /// these components.
    #[must_use]
    pub fn accept_from<I, S>(components: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        Self::Accept {
            components: Some(components.into_iter().map(Into::into).collect()),
        }
    }
}

/// The message types a node deals in.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Contract {
    /// Types the node handles, from an edge or as an effect result.
    pub accepts: BTreeSet<String>,
    /// Types the node may send along its outgoing edges.
    pub emits: BTreeSet<String>,
    /// Types the node handles when they arrive from outside the system.
    pub accepts_external: BTreeSet<String>,
    /// Accepted types that must have a source: some incoming edge from a
    /// node that emits the type. Effect results are not listed here.
    pub requires: BTreeSet<String>,
    /// Consent to an edge that brings a type in, per accepted type. A type
    /// not listed is refused.
    pub consent_to_accept: BTreeMap<String, Consent>,
    /// Consent to an edge that takes a type out, per emitted type. A type
    /// not listed is refused.
    pub consent_to_emit: BTreeMap<String, Consent>,
}

impl Contract {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    #[must_use]
    pub fn accepts<I, S>(mut self, types: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.accepts.extend(types.into_iter().map(Into::into));
        self
    }

    #[must_use]
    pub fn emits<I, S>(mut self, types: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.emits.extend(types.into_iter().map(Into::into));
        self
    }

    #[must_use]
    pub fn accepts_external<I, S>(mut self, types: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.accepts_external
            .extend(types.into_iter().map(Into::into));
        self
    }

    /// Accept these types and require each to have a source.
    #[must_use]
    pub fn requires<I, S>(mut self, types: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        for message_type in types {
            let message_type = message_type.into();
            self.accepts.insert(message_type.clone());
            self.requires.insert(message_type);
        }
        self
    }

    /// State this node's consent to an edge that brings `message_type` in.
    #[must_use]
    pub fn consent_to_accept(mut self, message_type: impl Into<String>, consent: Consent) -> Self {
        self.consent_to_accept.insert(message_type.into(), consent);
        self
    }

    /// State this node's consent to an edge that takes `message_type` out.
    #[must_use]
    pub fn consent_to_emit(mut self, message_type: impl Into<String>, consent: Consent) -> Self {
        self.consent_to_emit.insert(message_type.into(), consent);
        self
    }
}

/// What a component declares about itself: everything about it that goes
/// into a node, and so into the structure and its digest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Declared {
    pub version: String,
    pub judge: bool,
    pub contract: Contract,
}

impl Declared {
    pub(crate) fn of(component: &crate::kernel::Component) -> Self {
        Self {
            version: component.version.clone(),
            judge: component.judge,
            contract: component.contract.clone(),
        }
    }
}

/// A contract alone declares the default version and no judge.
impl From<Contract> for Declared {
    fn from(contract: Contract) -> Self {
        Self {
            version: DEFAULT_COMPONENT_VERSION.to_owned(),
            judge: false,
            contract,
        }
    }
}

/// A message sent to a node at a fixed interval, as part of the
/// structure. Each firing is a message from outside, with a run of its
/// own. A schedule belongs to its node and goes when the node goes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScheduleSpec {
    /// The type of the message. The node must accept it from outside.
    pub message_type: String,
    pub payload: serde_json::Value,
    /// The interval, in milliseconds. Slots are counted from the stamp
    /// of the change that added the schedule or last changed it.
    pub every_ms: u64,
}

impl ScheduleSpec {
    /// Send a message of this type, with this payload, every `interval`.
    #[must_use]
    pub fn every(
        interval: std::time::Duration,
        message_type: impl Into<String>,
        payload: serde_json::Value,
    ) -> Self {
        Self {
            message_type: message_type.into(),
            payload,
            every_ms: u64::try_from(interval.as_millis()).unwrap_or(u64::MAX),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NodeSpec {
    pub id: String,
    /// Name of the registered component that supplies this node's behaviour.
    pub component: String,
    /// The version of that component. A component's code is named by its
    /// name and version together, and both are in the structure's digest,
    /// so a digest says exactly which code every node runs.
    pub version: String,
    /// Whether the component is a judge. A judge may score, sends only to
    /// other judges, and may not ask for structural changes.
    pub judge: bool,
    pub contract: Contract,
    pub props: serde_json::Value,
    /// The node that paid for this one, or `None` for the host.
    pub funder: Option<String>,
    /// The structure budget the node starts with: how many units it may
    /// spend on nodes of its own.
    pub budget: u64,
    /// How many work messages the node may have in hand at once: its
    /// seats. Each seat costs the node's funder one unit.
    pub capacity: u32,
    /// How many messages may wait in the node's queue for a seat.
    pub queue_limit: u32,
    /// The node's schedules, by name. Each costs the node's funder one
    /// unit, as a seat does.
    pub schedules: BTreeMap<String, ScheduleSpec>,
}

impl NodeSpec {
    #[must_use]
    pub fn funded_by(mut self, funder: impl Into<String>) -> Self {
        self.funder = Some(funder.into());
        self
    }

    #[must_use]
    pub fn with_budget(mut self, budget: u64) -> Self {
        self.budget = budget;
        self
    }

    #[must_use]
    pub fn with_capacity(mut self, capacity: u32) -> Self {
        self.capacity = capacity;
        self
    }

    #[must_use]
    pub fn with_queue_limit(mut self, limit: u32) -> Self {
        self.queue_limit = limit;
        self
    }

    /// Give the node a schedule under this name.
    #[must_use]
    pub fn with_schedule(mut self, name: impl Into<String>, schedule: ScheduleSpec) -> Self {
        self.schedules.insert(name.into(), schedule);
        self
    }
}

/// A directed edge. Messages travel from `source` to `target` only.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct EdgeSpec {
    pub source: String,
    pub target: String,
    /// A label, such as `handoff` or `review`. It does not limit what the
    /// edge carries.
    pub kind: String,
    /// The message types that may travel on this edge.
    pub carries: BTreeSet<String>,
}

impl EdgeSpec {
    pub fn new(
        source: impl Into<String>,
        target: impl Into<String>,
        kind: impl Into<String>,
    ) -> Self {
        Self {
            source: source.into(),
            target: target.into(),
            kind: kind.into(),
            carries: BTreeSet::new(),
        }
    }

    /// List the message types this edge carries.
    #[must_use]
    pub fn carrying<I, S>(mut self, types: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.carries.extend(types.into_iter().map(Into::into));
        self
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Structure {
    pub nodes: BTreeMap<String, NodeSpec>,
    pub edges: BTreeSet<EdgeSpec>,
}

/// Why a structure is not allowed to become a version.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ValidationError {
    #[error("edge {source_id} -> {target} ({kind}) names unknown node `{missing}`")]
    UnknownEndpoint {
        source_id: String,
        target: String,
        kind: String,
        missing: String,
    },
    #[error("edge {source_id} -> {target} ({kind}) lists no message types")]
    EdgeCarriesNothing {
        source_id: String,
        target: String,
        kind: String,
    },
    #[error(
        "edge {source_id} -> {target} ({kind}) lists `{message_type}`, which `{source_id}` does not emit"
    )]
    CarriesNotEmitted {
        source_id: String,
        target: String,
        kind: String,
        message_type: String,
    },
    #[error(
        "edge {source_id} -> {target} ({kind}) lists `{message_type}`, which `{target}` does not accept"
    )]
    CarriesNotAccepted {
        source_id: String,
        target: String,
        kind: String,
        message_type: String,
    },
    #[error("there is more than one edge {source_id} -> {target} ({kind})")]
    DuplicateEdge {
        source_id: String,
        target: String,
        kind: String,
    },
    #[error(
        "node `{node}` requires `{message_type}` but no incoming edge carries it from a node that emits it"
    )]
    RequiredInputWithoutSource { node: String, message_type: String },
    #[error("node `{node}` requires `{message_type}` without accepting it")]
    RequiredButNotAccepted { node: String, message_type: String },
    #[error("node `{node}` names funder `{funder}`, which does not exist")]
    UnknownFunder { node: String, funder: String },
    #[error("node `{node}` funds itself, directly or through the nodes it funds")]
    FunderCycle { node: String },
    #[error("node `{node}` cannot pay for the nodes it funds: it is short by {short_by}")]
    CannotPay { node: String, short_by: u64 },
    #[error("node `{node}` has no seats: a node needs a capacity of at least one")]
    NoSeats { node: String },
    #[error(
        "schedule `{schedule}` sends `{message_type}` to node `{node}`, which does not accept that type from outside"
    )]
    ScheduleNotAccepted {
        node: String,
        schedule: String,
        message_type: String,
    },
    #[error(
        "schedule `{schedule}` on node `{node}` fires every {every_ms} ms: the shortest interval is {MIN_SCHEDULE_INTERVAL_MS} ms"
    )]
    ScheduleTooOften {
        node: String,
        schedule: String,
        every_ms: u64,
    },
    #[error(
        "edge {source_id} -> {target} ({kind}) leads from a judge to a node that is not a judge"
    )]
    JudgeFeedsWorker {
        source_id: String,
        target: String,
        kind: String,
    },
}

/// Something a structure allows that is probably not wanted. A warning
/// does not stop a change.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ValidationWarning {
    #[error(
        "node `{node}` emits `{message_type}` but no outgoing edge carries it; the send will be blocked"
    )]
    EmitWithoutRecipient { node: String, message_type: String },
    #[error(
        "`{funder}` funds `{node}` and does not accept `node.suspended`; it would not be told if `{node}` were suspended"
    )]
    FunderWouldNotBeTold { funder: String, node: String },
}

/// Why an emit is not allowed. The text is what gets recorded.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum EmitDenied {
    #[error("`{from}` does not declare that it emits `{message_type}`")]
    NotDeclared { from: String, message_type: String },
    #[error("no edge from `{from}` to `{to}`")]
    NoEdge { from: String, to: String },
    #[error("no edge from `{from}` to `{to}` carries `{message_type}`")]
    NotCarried {
        from: String,
        to: String,
        message_type: String,
    },
    #[error("`{to}` does not accept `{message_type}`")]
    NotAccepted { to: String, message_type: String },
    #[error("no edge from `{from}` carries `{message_type}`")]
    NoRecipient { from: String, message_type: String },
}

#[derive(Debug, thiserror::Error)]
pub enum StructureError {
    #[error("node `{node}` uses component `{component}`, which has no contract in the catalog")]
    UnknownComponent { node: String, component: String },
    #[error("bundle is not a kernel structure: {0}")]
    NotAStructure(String),
}

impl Structure {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    #[must_use]
    pub fn with_node(mut self, node: NodeSpec) -> Self {
        self.nodes.insert(node.id.clone(), node);
        self
    }

    #[must_use]
    pub fn with_edge(mut self, edge: EdgeSpec) -> Self {
        self.edges.insert(edge);
        self
    }

    /// Build a structure from parsed `.grx` markup.
    ///
    /// What each component declares comes from `catalog`, keyed by
    /// component name: its contract, its version, and whether it is a
    /// judge. Markup cannot name a version. An edge's
    /// kind is its `kind` attribute, or `structural` for nesting and
    /// `explicit` for an `<edge>` tag without one. Direction is as written:
    /// source to target, and parent to child for nesting.
    ///
    /// How markup states what an edge carries, who funds a node and what
    /// its budget is has not been decided. Until it is, an edge carries
    /// its `filter` attribute if it has one, the list the old runtime used
    /// for the same purpose, and otherwise every type its source emits and
    /// its target accepts; every node is funded by the host with no budget.
    pub fn from_ir(
        ir: &GrxIr,
        catalog: &BTreeMap<String, Declared>,
    ) -> Result<Self, StructureError> {
        let mut structure = Self::new();
        for node in &ir.nodes {
            let declared =
                catalog
                    .get(&node.component)
                    .ok_or_else(|| StructureError::UnknownComponent {
                        node: node.id.clone(),
                        component: node.component.clone(),
                    })?;
            structure.nodes.insert(
                node.id.clone(),
                NodeSpec {
                    capacity: crate::structure::DEFAULT_CAPACITY,
                    queue_limit: crate::structure::DEFAULT_QUEUE_LIMIT,
                    schedules: std::collections::BTreeMap::new(),
                    id: node.id.clone(),
                    component: node.component.clone(),
                    version: declared.version.clone(),
                    judge: declared.judge,
                    contract: declared.contract.clone(),
                    props: serde_json::Value::Object(node.attrs.clone()),
                    funder: None,
                    budget: 0,
                },
            );
        }
        for edge in &ir.edges {
            let kind = edge
                .attrs
                .get("kind")
                .and_then(serde_json::Value::as_str)
                .map_or_else(
                    || match edge.kind {
                        EdgeKind::Structural => "structural".to_owned(),
                        EdgeKind::Explicit => "explicit".to_owned(),
                    },
                    str::to_owned,
                );
            let listed = edge
                .attrs
                .get("filter")
                .and_then(serde_json::Value::as_array)
                .map(|types| {
                    types
                        .iter()
                        .filter_map(|value| value.as_str().map(str::to_owned))
                        .collect::<BTreeSet<_>>()
                });
            let carries = listed.unwrap_or_else(|| {
                let emitted = structure
                    .nodes
                    .get(&edge.source)
                    .map(|node| &node.contract.emits);
                let accepted = structure
                    .nodes
                    .get(&edge.target)
                    .map(|node| &node.contract.accepts);
                match (emitted, accepted) {
                    (Some(emitted), Some(accepted)) => {
                        emitted.intersection(accepted).cloned().collect()
                    }
                    _ => BTreeSet::new(),
                }
            });
            structure.edges.insert(EdgeSpec {
                source: edge.source.clone(),
                target: edge.target.clone(),
                kind,
                carries,
            });
        }
        Ok(structure)
    }

    fn bundle_parts(&self) -> (serde_json::Value, Vec<u8>) {
        let manifest = serde_json::json!({
            "kind": BUNDLE_KIND,
            "format_version": BUNDLE_FORMAT_VERSION,
        });
        let value = serde_json::to_value(self).expect("a structure is always valid JSON");
        (manifest, canonical_json_bytes(&value))
    }

    /// The structure's digest: the digest of the bundle that stores it.
    /// Two structures with the same nodes and edges share a digest.
    #[must_use]
    pub fn digest(&self) -> DeploymentDigest {
        let (manifest, payload) = self.bundle_parts();
        let mut bytes = canonical_json_bytes(&manifest);
        bytes.extend_from_slice(&payload);
        DeploymentDigest::of(&bytes)
    }

    #[must_use]
    pub fn to_bundle(&self, deployment_id: DeploymentId) -> DeploymentBundle {
        let (manifest, payload) = self.bundle_parts();
        DeploymentBundle::new(deployment_id, manifest, payload)
    }

    pub fn from_bundle(bundle: &DeploymentBundle) -> Result<Self, StructureError> {
        if bundle
            .manifest
            .get("kind")
            .and_then(serde_json::Value::as_str)
            != Some(BUNDLE_KIND)
        {
            return Err(StructureError::NotAStructure(
                "manifest kind does not match".into(),
            ));
        }
        let format = bundle.manifest.get("format_version");
        if format.and_then(serde_json::Value::as_u64) != Some(BUNDLE_FORMAT_VERSION) {
            return Err(StructureError::NotAStructure(format!(
                "bundle format {} is not supported; this kernel reads format {BUNDLE_FORMAT_VERSION}",
                format.map_or_else(|| "(none)".to_owned(), ToString::to_string)
            )));
        }
        if !bundle.verify_digest() {
            return Err(StructureError::NotAStructure(
                "bundle digest does not match its contents".into(),
            ));
        }
        serde_json::from_slice(&bundle.payload)
            .map_err(|error| StructureError::NotAStructure(error.to_string()))
    }

    /// What a node costs its funder: one unit for each of its seats and
    /// for each of its schedules, plus the budget it starts with.
    #[must_use]
    pub fn cost(node: &NodeSpec) -> u64 {
        node.budget
            .saturating_add(u64::from(node.capacity))
            .saturating_add(node.schedules.len() as u64)
    }

    /// The nodes `funder` paid for directly.
    pub fn funded_by<'a>(&'a self, funder: &'a str) -> impl Iterator<Item = &'a NodeSpec> + 'a {
        self.nodes
            .values()
            .filter(move |node| node.funder.as_deref() == Some(funder))
    }

    /// Every node `id` funded, directly or further down, deepest first, so
    /// that each comes before the node that funded it.
    #[must_use]
    pub fn funded_below(&self, id: &str) -> Vec<String> {
        let mut found = Vec::new();
        let mut frontier = vec![id.to_owned()];
        // The bound stops a walk round a funder cycle, which validation
        // reports separately.
        while let Some(current) = frontier.pop() {
            for node in self.funded_by(&current) {
                if node.id != id && !found.contains(&node.id) {
                    found.push(node.id.clone());
                    frontier.push(node.id.clone());
                }
            }
        }
        found.reverse();
        found
    }

    /// Whether `party` has authority over `node`. The host has it over
    /// everything. A node has it over itself and over everything it
    /// funded, directly or further down.
    #[must_use]
    pub fn has_authority(&self, party: &Party, node: &str) -> bool {
        let Party::Node(holder) = party else {
            return true;
        };
        let mut current = Some(node);
        for _ in 0..=self.nodes.len() {
            match current {
                Some(id) if id == holder => return true,
                Some(id) => {
                    current = self.nodes.get(id).and_then(|node| node.funder.as_deref());
                }
                None => return false,
            }
        }
        false
    }

    /// What `id` has left of its budget: its starting budget less what it
    /// has paid for the nodes it funds. Negative means it cannot pay.
    ///
    /// Every budget movement keeps this true, so the balances kept from
    /// the log and this figure always agree.
    #[must_use]
    pub fn balance(&self, id: &str) -> Option<i128> {
        let node = self.nodes.get(id)?;
        let spent: i128 = self
            .funded_by(id)
            .map(|funded| i128::from(Self::cost(funded)))
            .sum();
        Some(i128::from(node.budget) - spent)
    }

    /// The edge with this source, target and kind, whatever it carries.
    /// There is at most one.
    #[must_use]
    pub fn find_edge(&self, source: &str, target: &str, kind: &str) -> Option<&EdgeSpec> {
        self.edges
            .iter()
            .find(|edge| edge.source == source && edge.target == target && edge.kind == kind)
    }

    fn accepts(&self, node: &str, message_type: &str) -> bool {
        self.nodes
            .get(node)
            .is_some_and(|node| node.contract.accepts.contains(message_type))
    }

    /// Nodes that would receive `message_type` emitted by `from` without a
    /// named target: the target of every outgoing edge that carries the
    /// type. Each node appears once however many edges lead to it.
    pub fn recipients(&self, from: &str, message_type: &str) -> Result<Vec<String>, EmitDenied> {
        self.check_declared(from, message_type)?;
        let recipients: BTreeSet<&str> = self
            .edges
            .iter()
            .filter(|edge| edge.source == from && edge.carries.contains(message_type))
            .filter(|edge| self.accepts(&edge.target, message_type))
            .map(|edge| edge.target.as_str())
            .collect();
        if recipients.is_empty() {
            return Err(EmitDenied::NoRecipient {
                from: from.to_owned(),
                message_type: message_type.to_owned(),
            });
        }
        Ok(recipients.into_iter().map(str::to_owned).collect())
    }

    /// Whether `from` may send `message_type` to `to`: some edge between
    /// them must carry it.
    pub fn check_emit_to(
        &self,
        from: &str,
        to: &str,
        message_type: &str,
    ) -> Result<(), EmitDenied> {
        self.check_declared(from, message_type)?;
        let mut between = self
            .edges
            .iter()
            .filter(|edge| edge.source == from && edge.target == to)
            .peekable();
        if between.peek().is_none() {
            return Err(EmitDenied::NoEdge {
                from: from.to_owned(),
                to: to.to_owned(),
            });
        }
        if !between.any(|edge| edge.carries.contains(message_type)) {
            return Err(EmitDenied::NotCarried {
                from: from.to_owned(),
                to: to.to_owned(),
                message_type: message_type.to_owned(),
            });
        }
        if !self.accepts(to, message_type) {
            return Err(EmitDenied::NotAccepted {
                to: to.to_owned(),
                message_type: message_type.to_owned(),
            });
        }
        Ok(())
    }

    fn check_declared(&self, from: &str, message_type: &str) -> Result<(), EmitDenied> {
        let declared = self
            .nodes
            .get(from)
            .is_some_and(|node| node.contract.emits.contains(message_type));
        if declared {
            Ok(())
        } else {
            Err(EmitDenied::NotDeclared {
                from: from.to_owned(),
                message_type: message_type.to_owned(),
            })
        }
    }

    /// Everything wrong with this structure as a whole. Empty means it may
    /// become a version.
    #[must_use]
    pub fn validate(&self) -> Vec<ValidationError> {
        let mut errors = Vec::new();
        let mut seen = BTreeSet::new();
        for edge in &self.edges {
            let (source_id, target, kind) =
                (edge.source.clone(), edge.target.clone(), edge.kind.clone());
            if !seen.insert((&edge.source, &edge.target, &edge.kind)) {
                errors.push(ValidationError::DuplicateEdge {
                    source_id: source_id.clone(),
                    target: target.clone(),
                    kind: kind.clone(),
                });
            }
            let source = self.nodes.get(&edge.source);
            let target_node = self.nodes.get(&edge.target);
            for (endpoint, found) in [(&edge.source, source), (&edge.target, target_node)] {
                if found.is_none() {
                    errors.push(ValidationError::UnknownEndpoint {
                        source_id: source_id.clone(),
                        target: target.clone(),
                        kind: kind.clone(),
                        missing: endpoint.clone(),
                    });
                }
            }
            if edge.carries.is_empty() {
                errors.push(ValidationError::EdgeCarriesNothing {
                    source_id: source_id.clone(),
                    target: target.clone(),
                    kind: kind.clone(),
                });
            }
            let (Some(source), Some(target_node)) = (source, target_node) else {
                continue;
            };
            // What a judge says must not reach the nodes it judges. A
            // judge sends only to other judges.
            if source.judge && !target_node.judge {
                errors.push(ValidationError::JudgeFeedsWorker {
                    source_id: source_id.clone(),
                    target: target.clone(),
                    kind: kind.clone(),
                });
            }
            for message_type in &edge.carries {
                if !source.contract.emits.contains(message_type) {
                    errors.push(ValidationError::CarriesNotEmitted {
                        source_id: source_id.clone(),
                        target: target.clone(),
                        kind: kind.clone(),
                        message_type: message_type.clone(),
                    });
                }
                if !target_node.contract.accepts.contains(message_type) {
                    errors.push(ValidationError::CarriesNotAccepted {
                        source_id: source_id.clone(),
                        target: target.clone(),
                        kind: kind.clone(),
                        message_type: message_type.clone(),
                    });
                }
            }
        }
        for node in self.nodes.values() {
            for message_type in &node.contract.requires {
                if !node.contract.accepts.contains(message_type) {
                    errors.push(ValidationError::RequiredButNotAccepted {
                        node: node.id.clone(),
                        message_type: message_type.clone(),
                    });
                    continue;
                }
                let has_source = self.edges.iter().any(|edge| {
                    edge.target == node.id
                        && edge.carries.contains(message_type)
                        && self
                            .nodes
                            .get(&edge.source)
                            .is_some_and(|source| source.contract.emits.contains(message_type))
                });
                if !has_source {
                    errors.push(ValidationError::RequiredInputWithoutSource {
                        node: node.id.clone(),
                        message_type: message_type.clone(),
                    });
                }
            }
        }
        self.validate_funding(&mut errors);
        errors
    }

    fn validate_funding(&self, errors: &mut Vec<ValidationError>) {
        for node in self.nodes.values() {
            // A node with no seat could never take work.
            if node.capacity == 0 {
                errors.push(ValidationError::NoSeats {
                    node: node.id.clone(),
                });
            }
            // A scheduled message comes from outside, like the host's.
            for (name, schedule) in &node.schedules {
                if !node
                    .contract
                    .accepts_external
                    .contains(&schedule.message_type)
                {
                    errors.push(ValidationError::ScheduleNotAccepted {
                        node: node.id.clone(),
                        schedule: name.clone(),
                        message_type: schedule.message_type.clone(),
                    });
                }
                if schedule.every_ms < MIN_SCHEDULE_INTERVAL_MS {
                    errors.push(ValidationError::ScheduleTooOften {
                        node: node.id.clone(),
                        schedule: name.clone(),
                        every_ms: schedule.every_ms,
                    });
                }
            }
            if let Some(funder) = &node.funder {
                if !self.nodes.contains_key(funder) {
                    errors.push(ValidationError::UnknownFunder {
                        node: node.id.clone(),
                        funder: funder.clone(),
                    });
                }
            }
            // Walk up from the node. Coming back to it means a cycle.
            let mut current = node.funder.as_deref();
            for _ in 0..self.nodes.len() {
                match current {
                    Some(id) if id == node.id => {
                        errors.push(ValidationError::FunderCycle {
                            node: node.id.clone(),
                        });
                        break;
                    }
                    Some(id) => {
                        current = self.nodes.get(id).and_then(|up| up.funder.as_deref());
                    }
                    None => break,
                }
            }
            if let Some(balance) = self.balance(&node.id) {
                if balance < 0 {
                    errors.push(ValidationError::CannotPay {
                        node: node.id.clone(),
                        short_by: u64::try_from(-balance).unwrap_or(u64::MAX),
                    });
                }
            }
        }
    }

    /// Things this structure allows that are probably not wanted. They do
    /// not stop it becoming a version. A warning is a function of the
    /// structure, so it is never stored.
    #[must_use]
    pub fn warnings(&self) -> Vec<ValidationWarning> {
        let mut warnings = Vec::new();
        for node in self.nodes.values() {
            for message_type in &node.contract.emits {
                if self.recipients(&node.id, message_type).is_err() {
                    warnings.push(ValidationWarning::EmitWithoutRecipient {
                        node: node.id.clone(),
                        message_type: message_type.clone(),
                    });
                }
            }
        }
        // A node that fails too often is suspended, and the node that
        // funds it is told, if it takes such word. One that does not is
        // not told, and that is allowed.
        for node in self.nodes.values() {
            let funder = node.funder.as_ref().and_then(|id| self.nodes.get(id));
            if let Some(funder) = funder {
                if !funder.contract.accepts.contains(NODE_SUSPENDED) {
                    warnings.push(ValidationWarning::FunderWouldNotBeTold {
                        funder: funder.id.clone(),
                        node: node.id.clone(),
                    });
                }
            }
        }
        warnings
    }
}

#[cfg(test)]
pub(crate) mod fixtures {
    use super::*;

    pub fn node(id: &str, component: &str, contract: Contract) -> NodeSpec {
        NodeSpec {
            capacity: crate::structure::DEFAULT_CAPACITY,
            queue_limit: crate::structure::DEFAULT_QUEUE_LIMIT,
            schedules: std::collections::BTreeMap::new(),
            id: id.into(),
            component: component.into(),
            version: "1".into(),
            judge: false,
            contract,
            props: serde_json::json!({}),
            funder: None,
            budget: 0,
        }
    }

    pub fn builder() -> NodeSpec {
        node(
            "builder",
            "Builder",
            Contract::new().accepts_external(["brief"]).emits(["draft"]),
        )
    }

    pub fn reviewer() -> NodeSpec {
        node(
            "reviewer",
            "Reviewer",
            Contract::new().requires(["draft"]).emits(["draft"]),
        )
    }

    pub fn shipper() -> NodeSpec {
        node("shipper", "Shipper", Contract::new().requires(["draft"]))
    }

    /// An edge that carries drafts.
    pub fn drafts(source: &str, target: &str, kind: &str) -> EdgeSpec {
        EdgeSpec::new(source, target, kind).carrying(["draft"])
    }

    /// A node with no message types at all.
    pub fn plain(id: &str) -> NodeSpec {
        node(id, "Plain", Contract::new())
    }

    /// top funds mid (budget 3) and side (budget 2); mid funds leaf. An
    /// outsider with a budget of 1 stands apart.
    pub fn funded_tree(top_budget: u64) -> Structure {
        Structure::new()
            .with_node(plain("top").with_budget(top_budget))
            .with_node(plain("mid").funded_by("top").with_budget(3))
            .with_node(plain("side").funded_by("top").with_budget(2))
            .with_node(plain("leaf").funded_by("mid"))
            .with_node(plain("outsider").with_budget(1))
    }

    /// builder -> shipper
    pub fn pipeline() -> Structure {
        Structure::new()
            .with_node(builder())
            .with_node(shipper())
            .with_edge(drafts("builder", "shipper", "handoff"))
    }

    /// The same, with a builder that may have two items in hand at once.
    pub fn two_seat_pipeline() -> Structure {
        Structure::new()
            .with_node(builder().with_capacity(2))
            .with_node(shipper())
            .with_edge(drafts("builder", "shipper", "handoff"))
    }
}

#[cfg(test)]
mod tests {
    use super::fixtures::*;
    use super::*;

    #[test]
    fn digest_depends_on_content_not_on_construction_order() {
        let one = pipeline();
        let two = Structure::new()
            .with_edge(drafts("builder", "shipper", "handoff"))
            .with_node(shipper())
            .with_node(builder());
        assert_eq!(one.digest(), two.digest());
        let other = pipeline().with_node(reviewer());
        assert_ne!(one.digest(), other.digest());
    }

    #[test]
    fn bundle_round_trips_and_carries_the_structure_digest() {
        let structure = pipeline();
        let bundle = structure.to_bundle(DeploymentId::new());
        assert_eq!(bundle.digest, structure.digest());
        assert_eq!(Structure::from_bundle(&bundle).unwrap(), structure);

        let foreign = DeploymentBundle::new(
            DeploymentId::new(),
            serde_json::json!({"kind": "something-else"}),
            Vec::new(),
        );
        assert!(Structure::from_bundle(&foreign).is_err());

        // A bundle written in an earlier format is refused, not misread.
        for earlier in [1, 2] {
            let old = DeploymentBundle::new(
                DeploymentId::new(),
                serde_json::json!({"kind": BUNDLE_KIND, "format_version": earlier}),
                bundle.payload.clone(),
            );
            let error = Structure::from_bundle(&old).unwrap_err().to_string();
            assert!(
                error.contains(&format!("format {earlier} is not supported")),
                "{error}"
            );
        }
    }

    #[test]
    fn a_consent_rule_in_the_earlier_shape_is_an_error_not_a_wider_rule() {
        // Format 2 wrote one component under `component`. Skipping that
        // field would turn "only reviewers" into "anyone".
        let earlier = serde_json::json!({"accept": {"component": "Reviewer"}});
        assert!(serde_json::from_value::<Consent>(earlier).is_err());

        let listed = Consent::accept_from(["Reviewer", "Editor"]);
        let json = serde_json::to_value(&listed).unwrap();
        assert_eq!(
            json,
            serde_json::json!({"accept": {"components": ["Editor", "Reviewer"]}})
        );
        assert_eq!(serde_json::from_value::<Consent>(json).unwrap(), listed);
        assert_eq!(
            serde_json::to_value(Consent::accept_any()).unwrap(),
            serde_json::json!({"accept": {"components": null}})
        );
    }

    #[test]
    fn funder_budget_carried_types_and_consent_are_all_in_the_digest() {
        let base = pipeline();
        let mut funded = base.clone();
        funded.nodes.get_mut("shipper").unwrap().funder = Some("builder".into());
        let mut budgeted = base.clone();
        budgeted.nodes.get_mut("builder").unwrap().budget = 3;
        let untyped = Structure::new()
            .with_node(builder())
            .with_node(shipper())
            .with_edge(EdgeSpec::new("builder", "shipper", "handoff"));
        let mut consenting = base.clone();
        consenting.nodes.get_mut("shipper").unwrap().contract = shipper()
            .contract
            .consent_to_accept("draft", Consent::accept_any());
        let digests: BTreeSet<_> = [&base, &funded, &budgeted, &untyped, &consenting]
            .iter()
            .map(|structure| structure.digest().0)
            .collect();
        assert_eq!(digests.len(), 5, "each field changes the digest");
        for structure in [&funded, &budgeted, &untyped, &consenting] {
            let bundle = structure.to_bundle(DeploymentId::new());
            assert_eq!(&Structure::from_bundle(&bundle).unwrap(), structure);
        }
    }

    #[test]
    fn edges_are_directed() {
        let structure = pipeline();
        assert_eq!(
            structure.recipients("builder", "draft").unwrap(),
            vec!["shipper".to_owned()]
        );
        assert!(structure
            .check_emit_to("builder", "shipper", "draft")
            .is_ok());
        // The edge does not run backwards, and shipper declares no emits.
        assert_eq!(
            structure.check_emit_to("shipper", "builder", "draft"),
            Err(EmitDenied::NotDeclared {
                from: "shipper".into(),
                message_type: "draft".into()
            })
        );
    }

    /// A builder that also emits memos, and a shipper that would accept
    /// them, joined by an edge that carries drafts only.
    fn drafts_only() -> Structure {
        let mut structure = pipeline();
        let builder = structure.nodes.get_mut("builder").unwrap();
        builder.contract.emits.insert("memo".into());
        let shipper = structure.nodes.get_mut("shipper").unwrap();
        shipper.contract.accepts.insert("memo".into());
        structure
    }

    #[test]
    fn an_edge_carries_only_the_types_it_lists() {
        let structure = drafts_only();
        assert!(structure
            .check_emit_to("builder", "shipper", "draft")
            .is_ok());
        // Both ends could exchange a memo, but the edge does not list it.
        assert_eq!(
            structure.check_emit_to("builder", "shipper", "memo"),
            Err(EmitDenied::NotCarried {
                from: "builder".into(),
                to: "shipper".into(),
                message_type: "memo".into()
            })
        );
        assert_eq!(
            structure.recipients("builder", "memo"),
            Err(EmitDenied::NoRecipient {
                from: "builder".into(),
                message_type: "memo".into()
            })
        );

        // A second edge of another kind can carry it; the kind is only a label.
        let with_memos =
            structure.with_edge(EdgeSpec::new("builder", "shipper", "anything").carrying(["memo"]));
        assert!(with_memos
            .check_emit_to("builder", "shipper", "memo")
            .is_ok());
        assert_eq!(
            with_memos.recipients("builder", "memo").unwrap(),
            vec!["shipper".to_owned()]
        );
        assert_eq!(with_memos.validate(), Vec::new());
    }

    #[test]
    fn emit_is_denied_without_an_edge() {
        let structure = pipeline().with_node(reviewer());
        assert_eq!(
            structure.check_emit_to("builder", "reviewer", "draft"),
            Err(EmitDenied::NoEdge {
                from: "builder".into(),
                to: "reviewer".into()
            })
        );
        assert_eq!(
            structure.check_emit_to("builder", "shipper", "brief"),
            Err(EmitDenied::NotDeclared {
                from: "builder".into(),
                message_type: "brief".into()
            })
        );
    }

    #[test]
    fn valid_pipeline_has_no_errors_and_no_warnings() {
        assert_eq!(pipeline().validate(), Vec::new());
        assert_eq!(pipeline().warnings(), Vec::new());
    }

    #[test]
    fn a_required_input_without_a_source_is_an_error_and_an_emit_without_a_recipient_a_warning() {
        let no_edge = Structure::new().with_node(builder()).with_node(shipper());
        assert_eq!(
            no_edge.validate(),
            vec![ValidationError::RequiredInputWithoutSource {
                node: "shipper".into(),
                message_type: "draft".into()
            }]
        );
        assert_eq!(
            no_edge.warnings(),
            vec![ValidationWarning::EmitWithoutRecipient {
                node: "builder".into(),
                message_type: "draft".into()
            }]
        );

        // An edge that does not carry the required type is not a source.
        let mut wrong_type = drafts_only();
        wrong_type.edges.clear();
        let wrong_type =
            wrong_type.with_edge(EdgeSpec::new("builder", "shipper", "handoff").carrying(["memo"]));
        assert_eq!(
            wrong_type.validate(),
            vec![ValidationError::RequiredInputWithoutSource {
                node: "shipper".into(),
                message_type: "draft".into()
            }]
        );
    }

    #[test]
    fn validation_finds_edges_that_cannot_work() {
        let dangling = pipeline().with_edge(drafts("builder", "ghost", "handoff"));
        assert!(dangling
            .validate()
            .contains(&ValidationError::UnknownEndpoint {
                source_id: "builder".into(),
                target: "ghost".into(),
                kind: "handoff".into(),
                missing: "ghost".into(),
            }));

        let empty = pipeline().with_edge(EdgeSpec::new("builder", "shipper", "empty"));
        assert!(empty
            .validate()
            .contains(&ValidationError::EdgeCarriesNothing {
                source_id: "builder".into(),
                target: "shipper".into(),
                kind: "empty".into(),
            }));

        // Backwards: the shipper does not emit drafts and the builder does
        // not accept them.
        let backwards = pipeline().with_edge(drafts("shipper", "builder", "handoff"));
        let errors = backwards.validate();
        assert!(errors.contains(&ValidationError::CarriesNotEmitted {
            source_id: "shipper".into(),
            target: "builder".into(),
            kind: "handoff".into(),
            message_type: "draft".into(),
        }));
        assert!(errors.contains(&ValidationError::CarriesNotAccepted {
            source_id: "shipper".into(),
            target: "builder".into(),
            kind: "handoff".into(),
            message_type: "draft".into(),
        }));

        // The same source, target and kind twice, carrying different things.
        let twice = drafts_only()
            .with_edge(EdgeSpec::new("builder", "shipper", "handoff").carrying(["memo"]));
        assert!(twice.validate().contains(&ValidationError::DuplicateEdge {
            source_id: "builder".into(),
            target: "shipper".into(),
            kind: "handoff".into(),
        }));
    }

    #[test]
    fn structure_is_built_from_grx_markup_with_direction_kind_and_types() {
        let ir = graphreact_grx_parser::ir::parse_to_ir(
            r#"<Graph id="shop">
  <Builder id="builder" />
  <Shipper id="shipper" />
  <edge source="builder" target="shipper" kind="handoff" />
</Graph>"#,
        )
        .unwrap();
        let catalog = BTreeMap::from([
            ("Builder".to_owned(), builder().contract.into()),
            ("Shipper".to_owned(), shipper().contract.into()),
        ]);
        let structure = Structure::from_ir(&ir, &catalog).unwrap();
        // With no list in the markup the edge carries what both ends share.
        assert_eq!(
            structure.edges,
            BTreeSet::from([drafts("builder", "shipper", "handoff")])
        );
        assert_eq!(structure.nodes["builder"].component, "Builder");
        assert_eq!(structure.nodes["builder"].funder, None);
        assert_eq!(structure.validate(), Vec::new());

        let missing = Structure::from_ir(&ir, &BTreeMap::<String, Declared>::new());
        assert!(matches!(
            missing,
            Err(StructureError::UnknownComponent { .. })
        ));
    }

    #[test]
    fn markup_can_list_what_an_edge_carries() {
        let ir = graphreact_grx_parser::ir::parse_to_ir(
            r#"<Graph id="shop">
  <Builder id="builder" />
  <Shipper id="shipper" />
  <edge source="builder" target="shipper" filter={["memo"]} />
</Graph>"#,
        )
        .unwrap();
        let mut memo_builder = builder().contract;
        memo_builder.emits.insert("memo".into());
        let mut memo_shipper = Contract::new().accepts(["draft", "memo"]);
        memo_shipper.requires.clear();
        let catalog = BTreeMap::from([
            ("Builder".to_owned(), memo_builder.into()),
            ("Shipper".to_owned(), memo_shipper.into()),
        ]);
        let structure = Structure::from_ir(&ir, &catalog).unwrap();
        assert_eq!(
            structure.edges,
            BTreeSet::from([EdgeSpec::new("builder", "shipper", "explicit").carrying(["memo"])])
        );
    }

    #[test]
    fn a_node_has_authority_over_itself_and_what_it_funded_and_the_host_over_everything() {
        let tree = funded_tree(10);
        let node = |id: &str| Party::Node(id.to_owned());
        for id in ["top", "mid", "side", "leaf", "outsider"] {
            assert!(tree.has_authority(&Party::Host, id));
            assert!(tree.has_authority(&node(id), id), "{id} over itself");
        }
        // Directly, and further down.
        assert!(tree.has_authority(&node("top"), "mid"));
        assert!(tree.has_authority(&node("top"), "leaf"));
        assert!(tree.has_authority(&node("mid"), "leaf"));
        // Not upwards, not sideways, not over a stranger.
        assert!(!tree.has_authority(&node("mid"), "top"));
        assert!(!tree.has_authority(&node("leaf"), "mid"));
        assert!(!tree.has_authority(&node("side"), "leaf"));
        assert!(!tree.has_authority(&node("top"), "outsider"));
        assert!(!tree.has_authority(&node("outsider"), "top"));
        // A node that does not exist is under nobody but the host.
        assert!(!tree.has_authority(&node("top"), "ghost"));

        // Deepest first: a funded node always comes before its funder.
        assert_eq!(tree.funded_below("top"), vec!["leaf", "side", "mid"]);
        assert_eq!(tree.funded_below("mid"), vec!["leaf"]);
        assert!(tree.funded_below("leaf").is_empty());
    }

    #[test]
    fn a_balance_is_the_starting_budget_less_what_the_node_paid_for() {
        let tree = funded_tree(10);
        assert_eq!(tree.validate(), Vec::new());
        // top paid 1 + 3 for mid and 1 + 2 for side.
        assert_eq!(tree.balance("top"), Some(3));
        // mid paid 1 + 0 for leaf.
        assert_eq!(tree.balance("mid"), Some(2));
        assert_eq!(tree.balance("side"), Some(2));
        assert_eq!(tree.balance("leaf"), Some(0));
        assert_eq!(tree.balance("outsider"), Some(1));
        assert_eq!(tree.balance("ghost"), None);
    }

    #[test]
    fn a_structure_a_funder_cannot_pay_for_is_refused() {
        // top needs 7 for the two nodes it funds.
        assert_eq!(funded_tree(7).validate(), Vec::new());
        assert_eq!(
            funded_tree(6).validate(),
            vec![ValidationError::CannotPay {
                node: "top".into(),
                short_by: 1
            }]
        );
        assert_eq!(
            funded_tree(0).validate(),
            vec![ValidationError::CannotPay {
                node: "top".into(),
                short_by: 7
            }]
        );
    }

    #[test]
    fn a_funder_must_exist_and_funding_cannot_go_in_a_circle() {
        let orphan = Structure::new().with_node(plain("a").funded_by("ghost"));
        assert_eq!(
            orphan.validate(),
            vec![ValidationError::UnknownFunder {
                node: "a".into(),
                funder: "ghost".into()
            }]
        );

        let circle = Structure::new()
            .with_node(plain("a").funded_by("b").with_budget(5))
            .with_node(plain("b").funded_by("a").with_budget(5));
        let errors = circle.validate();
        assert!(errors.contains(&ValidationError::FunderCycle { node: "a".into() }));
        assert!(errors.contains(&ValidationError::FunderCycle { node: "b".into() }));
        // Walking a circle still ends.
        assert_eq!(circle.funded_below("a"), vec!["b"]);
        assert!(!circle.has_authority(&Party::Node("ghost".into()), "a"));

        let selfish = Structure::new().with_node(plain("a").funded_by("a").with_budget(5));
        assert!(selfish
            .validate()
            .contains(&ValidationError::FunderCycle { node: "a".into() }));
    }

    fn judge(id: &str) -> NodeSpec {
        let mut judge = node(
            id,
            "Judge",
            Contract::new()
                .accepts(["draft", "verdict"])
                .emits(["verdict"]),
        );
        judge.judge = true;
        judge
    }

    #[test]
    fn a_judge_sends_only_to_other_judges() {
        let worker = node(
            "worker",
            "Worker",
            Contract::new().accepts(["verdict"]).emits(["draft"]),
        );
        // A worker may send to a judge, and a judge to another judge.
        let court = Structure::new()
            .with_node(judge("first"))
            .with_node(judge("second"))
            .with_node(worker)
            .with_edge(EdgeSpec::new("worker", "first", "work").carrying(["draft"]))
            .with_edge(EdgeSpec::new("first", "second", "appeal").carrying(["verdict"]));
        assert_eq!(court.validate(), vec![]);

        // A judge may not send back to a worker, even where the worker
        // would accept what it sends.
        let leaking =
            court.with_edge(EdgeSpec::new("second", "worker", "feedback").carrying(["verdict"]));
        assert_eq!(
            leaking.validate(),
            vec![ValidationError::JudgeFeedsWorker {
                source_id: "second".into(),
                target: "worker".into(),
                kind: "feedback".into(),
            }]
        );
    }

    #[test]
    fn a_components_version_and_whether_it_is_a_judge_are_in_the_digest() {
        let base = Structure::new().with_node(plain("a"));
        let mut newer = plain("a");
        newer.version = "2".into();
        let newer = Structure::new().with_node(newer);
        let mut judging = plain("a");
        judging.judge = true;
        let judging = Structure::new().with_node(judging);

        assert_eq!(plain("a").version, DEFAULT_COMPONENT_VERSION);
        assert_ne!(base.digest(), newer.digest());
        assert_ne!(base.digest(), judging.digest());
        assert_ne!(newer.digest(), judging.digest());

        // Both survive the bundle that stores the structure.
        for structure in [newer, judging] {
            let bundle = structure.to_bundle(DeploymentId::new());
            assert_eq!(Structure::from_bundle(&bundle).unwrap(), structure);
        }
    }
}
