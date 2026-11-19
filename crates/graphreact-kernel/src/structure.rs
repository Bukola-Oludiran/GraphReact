//! The structure: nodes, their contracts, and directed, typed edges.
//!
//! A structure is plain data with its own digest. It says nothing about
//! what a node's code does; a node names a component, and the component's
//! behaviour is registered with the kernel separately.

use std::collections::{BTreeMap, BTreeSet};

use graphreact_grx_parser::ir::EdgeKind;
use graphreact_grx_parser::GrxIr;
use graphreact_persistence::{
    canonical_json_bytes, DeploymentBundle, DeploymentDigest, DeploymentId,
};
use serde::{Deserialize, Serialize};

const BUNDLE_KIND: &str = "graphreact-kernel/structure";
/// Format 2 added a node's funder and starting budget, the message types
/// an edge carries, and consent in the contract. All are in the digest.
const BUNDLE_FORMAT_VERSION: u64 = 2;

/// A node's standing answer to an edge that would bring a type in or take
/// a type out. Given per message type and per end, in the contract.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Consent {
    /// No such edge without authority over this node. The default.
    #[default]
    Refuse,
    /// Decide case by case, in a live handshake.
    AskMe,
    /// Accept by rule, with no messages. If a component is named, only
    /// when the node at the other end is of that component.
    Accept { component: Option<String> },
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

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NodeSpec {
    pub id: String,
    /// Name of the registered component that supplies this node's behaviour.
    pub component: String,
    pub contract: Contract,
    pub props: serde_json::Value,
    /// The node that paid for this one, or `None` for the host.
    pub funder: Option<String>,
    /// The structure budget the node starts with: how many units it may
    /// spend on nodes of its own.
    pub budget: u64,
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
    #[error(
        "edge {source_id} -> {target} ({kind}) can carry nothing: `{target}` accepts no type that `{source_id}` emits"
    )]
    EdgeCarriesNothing {
        source_id: String,
        target: String,
        kind: String,
    },
    #[error(
        "node `{node}` emits `{message_type}` but no outgoing edge leads to a node that accepts it"
    )]
    EmitWithoutRecipient { node: String, message_type: String },
    #[error("node `{node}` requires `{message_type}` but no incoming edge comes from a node that emits it")]
    RequiredInputWithoutSource { node: String, message_type: String },
    #[error("node `{node}` requires `{message_type}` without accepting it")]
    RequiredButNotAccepted { node: String, message_type: String },
}

/// Why an emit is not allowed. The text is what gets recorded.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum EmitDenied {
    #[error("`{from}` does not declare that it emits `{message_type}`")]
    NotDeclared { from: String, message_type: String },
    #[error("no edge from `{from}` to `{to}`")]
    NoEdge { from: String, to: String },
    #[error("`{to}` does not accept `{message_type}`")]
    NotAccepted { to: String, message_type: String },
    #[error("no edge from `{from}` leads to a node that accepts `{message_type}`")]
    NoRecipient { from: String, message_type: String },
    #[error("hop limit reached")]
    HopLimit,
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
    /// Contracts come from `catalog`, keyed by component name. An edge's
    /// kind is its `kind` attribute, or `structural` for nesting and
    /// `explicit` for an `<edge>` tag without one. Direction is as written:
    /// source to target, and parent to child for nesting.
    pub fn from_ir(
        ir: &GrxIr,
        catalog: &BTreeMap<String, Contract>,
    ) -> Result<Self, StructureError> {
        let mut structure = Self::new();
        for node in &ir.nodes {
            let contract =
                catalog
                    .get(&node.component)
                    .ok_or_else(|| StructureError::UnknownComponent {
                        node: node.id.clone(),
                        component: node.component.clone(),
                    })?;
            structure.nodes.insert(
                node.id.clone(),
                NodeSpec {
                    id: node.id.clone(),
                    component: node.component.clone(),
                    contract: contract.clone(),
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
            structure
                .edges
                .insert(EdgeSpec::new(&edge.source, &edge.target, kind));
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

    fn has_edge_between(&self, from: &str, to: &str) -> bool {
        self.edges
            .iter()
            .any(|edge| edge.source == from && edge.target == to)
    }

    /// Nodes that would receive `message_type` emitted by `from` without a
    /// named target: every node at the end of an outgoing edge that accepts
    /// the type. Each node appears once however many edges lead to it.
    pub fn recipients(&self, from: &str, message_type: &str) -> Result<Vec<String>, EmitDenied> {
        self.check_declared(from, message_type)?;
        let recipients: BTreeSet<&str> = self
            .edges
            .iter()
            .filter(|edge| edge.source == from)
            .filter(|edge| {
                self.nodes
                    .get(&edge.target)
                    .is_some_and(|node| node.contract.accepts.contains(message_type))
            })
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

    /// Whether `from` may send `message_type` to `to`.
    pub fn check_emit_to(
        &self,
        from: &str,
        to: &str,
        message_type: &str,
    ) -> Result<(), EmitDenied> {
        self.check_declared(from, message_type)?;
        if !self.has_edge_between(from, to) {
            return Err(EmitDenied::NoEdge {
                from: from.to_owned(),
                to: to.to_owned(),
            });
        }
        let accepts = self
            .nodes
            .get(to)
            .is_some_and(|node| node.contract.accepts.contains(message_type));
        if !accepts {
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
        for edge in &self.edges {
            let source = self.nodes.get(&edge.source);
            let target = self.nodes.get(&edge.target);
            for (endpoint, found) in [(&edge.source, source), (&edge.target, target)] {
                if found.is_none() {
                    errors.push(ValidationError::UnknownEndpoint {
                        source_id: edge.source.clone(),
                        target: edge.target.clone(),
                        kind: edge.kind.clone(),
                        missing: endpoint.clone(),
                    });
                }
            }
            if let (Some(source), Some(target)) = (source, target) {
                if source.contract.emits.is_disjoint(&target.contract.accepts) {
                    errors.push(ValidationError::EdgeCarriesNothing {
                        source_id: edge.source.clone(),
                        target: edge.target.clone(),
                        kind: edge.kind.clone(),
                    });
                }
            }
        }
        for node in self.nodes.values() {
            for message_type in &node.contract.emits {
                if self.recipients(&node.id, message_type).is_err() {
                    errors.push(ValidationError::EmitWithoutRecipient {
                        node: node.id.clone(),
                        message_type: message_type.clone(),
                    });
                }
            }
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
        errors
    }
}

#[cfg(test)]
pub(crate) mod fixtures {
    use super::*;

    pub fn node(id: &str, component: &str, contract: Contract) -> NodeSpec {
        NodeSpec {
            id: id.into(),
            component: component.into(),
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

    /// builder -> shipper
    pub fn pipeline() -> Structure {
        Structure::new()
            .with_node(builder())
            .with_node(shipper())
            .with_edge(EdgeSpec::new("builder", "shipper", "handoff"))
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
            .with_edge(EdgeSpec::new("builder", "shipper", "handoff"))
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

        // A bundle written in the first format is refused, not misread.
        let old = DeploymentBundle::new(
            DeploymentId::new(),
            serde_json::json!({"kind": BUNDLE_KIND, "format_version": 1}),
            bundle.payload.clone(),
        );
        let error = Structure::from_bundle(&old).unwrap_err().to_string();
        assert!(error.contains("format 1 is not supported"), "{error}");
    }

    #[test]
    fn funder_budget_carried_types_and_consent_are_all_in_the_digest() {
        let base = pipeline();
        let mut funded = base.clone();
        funded.nodes.get_mut("shipper").unwrap().funder = Some("builder".into());
        let mut budgeted = base.clone();
        budgeted.nodes.get_mut("builder").unwrap().budget = 3;
        let typed = Structure::new()
            .with_node(builder())
            .with_node(shipper())
            .with_edge(EdgeSpec::new("builder", "shipper", "handoff").carrying(["draft"]));
        let mut consenting = base.clone();
        consenting.nodes.get_mut("shipper").unwrap().contract = shipper()
            .contract
            .consent_to_accept("draft", Consent::Accept { component: None });
        let digests: BTreeSet<_> = [&base, &funded, &budgeted, &typed, &consenting]
            .iter()
            .map(|structure| structure.digest().0)
            .collect();
        assert_eq!(digests.len(), 5, "each field changes the digest");
        for structure in [&funded, &budgeted, &typed, &consenting] {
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

    #[test]
    fn emit_is_denied_without_an_edge_or_an_accepting_target() {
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
        let mut loud = pipeline();
        loud.nodes
            .get_mut("builder")
            .unwrap()
            .contract
            .emits
            .insert("gossip".into());
        assert_eq!(
            loud.check_emit_to("builder", "shipper", "gossip"),
            Err(EmitDenied::NotAccepted {
                to: "shipper".into(),
                message_type: "gossip".into()
            })
        );
        assert_eq!(
            loud.recipients("builder", "gossip"),
            Err(EmitDenied::NoRecipient {
                from: "builder".into(),
                message_type: "gossip".into()
            })
        );
    }

    #[test]
    fn valid_pipeline_has_no_errors() {
        assert_eq!(pipeline().validate(), Vec::new());
    }

    #[test]
    fn validation_finds_emits_without_recipient_and_inputs_without_source() {
        let no_edge = Structure::new().with_node(builder()).with_node(shipper());
        assert_eq!(
            no_edge.validate(),
            vec![
                ValidationError::EmitWithoutRecipient {
                    node: "builder".into(),
                    message_type: "draft".into()
                },
                ValidationError::RequiredInputWithoutSource {
                    node: "shipper".into(),
                    message_type: "draft".into()
                },
            ]
        );
    }

    #[test]
    fn validation_finds_dangling_and_useless_edges() {
        let dangling = pipeline().with_edge(EdgeSpec::new("builder", "ghost", "handoff"));
        assert!(dangling
            .validate()
            .contains(&ValidationError::UnknownEndpoint {
                source_id: "builder".into(),
                target: "ghost".into(),
                kind: "handoff".into(),
                missing: "ghost".into(),
            }));

        let backwards = pipeline().with_edge(EdgeSpec::new("shipper", "builder", "handoff"));
        assert!(backwards
            .validate()
            .contains(&ValidationError::EdgeCarriesNothing {
                source_id: "shipper".into(),
                target: "builder".into(),
                kind: "handoff".into(),
            }));
    }

    #[test]
    fn structure_is_built_from_grx_markup_with_direction_and_kind() {
        let ir = graphreact_grx_parser::ir::parse_to_ir(
            r#"<Graph id="shop">
  <Builder id="builder" />
  <Shipper id="shipper" />
  <edge source="builder" target="shipper" kind="handoff" />
</Graph>"#,
        )
        .unwrap();
        let catalog = BTreeMap::from([
            ("Builder".to_owned(), builder().contract),
            ("Shipper".to_owned(), shipper().contract),
        ]);
        let structure = Structure::from_ir(&ir, &catalog).unwrap();
        assert_eq!(
            structure.edges,
            BTreeSet::from([EdgeSpec::new("builder", "shipper", "handoff")])
        );
        assert_eq!(structure.nodes["builder"].component, "Builder");
        assert_eq!(structure.validate(), Vec::new());

        let missing = Structure::from_ir(&ir, &BTreeMap::new());
        assert!(matches!(
            missing,
            Err(StructureError::UnknownComponent { .. })
        ));
    }
}
