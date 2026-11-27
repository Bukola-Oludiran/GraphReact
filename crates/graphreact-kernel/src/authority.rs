//! Who may make a change.
//!
//! Authority comes from funding: a node has it over itself and over
//! everything it funded, and the host has it over everything. Where the
//! requester has no authority over one end of a new edge, that end's
//! contract has to consent, per message type.
//!
//! [`authorize`] is a pure function of the base structure, the plan and
//! who is asking. The door calls it for every submission.

use graphreact_persistence::{ConsentGround, EdgeEnd, EdgeGround, Party, RefusalKind};

use crate::changeset::{Op, Plan};
use crate::structure::{Consent, EdgeSpec, NodeSpec, Structure};

/// Why a change is not allowed, however valid it is.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{detail}")]
pub struct Refusal {
    pub kind: RefusalKind,
    pub detail: String,
}

impl Refusal {
    fn new(kind: RefusalKind, detail: String) -> Self {
        Self { kind, detail }
    }
}

/// Whether one end of `edge` consents to it, by the rules in its contract.
///
/// `end` is the node being asked and `other` the node at the other end.
/// Every type the edge carries has to be consented to.
fn consent(
    edge: &EdgeSpec,
    which: EdgeEnd,
    end: &NodeSpec,
    other: &NodeSpec,
) -> Result<(), Vec<Refusal>> {
    let (declared, doing) = match which {
        EdgeEnd::Source => (&end.contract.consent_to_emit, "emitting"),
        EdgeEnd::Target => (&end.contract.consent_to_accept, "accepting"),
    };
    let mut refusals = Vec::new();
    for message_type in &edge.carries {
        match declared.get(message_type).unwrap_or(&Consent::Refuse) {
            Consent::Accept { components: None } => {}
            Consent::Accept {
                components: Some(named),
            } if named.contains(&other.component) => {}
            Consent::Accept {
                components: Some(named),
            } => {
                let listed = named
                    .iter()
                    .map(|component| format!("`{component}`"))
                    .collect::<Vec<_>>()
                    .join(", ");
                let only_with = match named.len() {
                    0 => "with no component at all".to_owned(),
                    1 => format!("only with component {listed}"),
                    _ => format!("only with components {listed}"),
                };
                refusals.push(Refusal::new(
                    RefusalKind::ConsentRefused,
                    format!(
                        "`{}` consents to {doing} `{message_type}` {only_with}; `{}` is a `{}`",
                        end.id, other.id, other.component
                    ),
                ));
            }
            Consent::AskMe => refusals.push(Refusal::new(
                RefusalKind::NeedsHandshake,
                format!(
                    "`{}` asks to be consulted before {doing} `{message_type}`, and the handshake that would ask it is not built",
                    end.id
                ),
            )),
            Consent::Refuse => refusals.push(Refusal::new(
                RefusalKind::ConsentRefused,
                format!(
                    "`{}` does not consent to {doing} `{message_type}` on an edge with `{}`",
                    end.id, other.id
                ),
            )),
        }
    }
    if refusals.is_empty() {
        Ok(())
    } else {
        Err(refusals)
    }
}

/// Check that `requester` may make the planned change.
///
/// `restoring` is true for a revert, where a node being added back keeps
/// the funder recorded for it.
///
/// On success, returns why each end of each added edge was allowed.
pub fn authorize(
    base: &Structure,
    planned: &Plan,
    requester: &Party,
    restoring: bool,
) -> Result<Vec<EdgeGround>, Vec<Refusal>> {
    let mut grounds = Vec::new();
    let mut refusals = Vec::new();
    let no_authority = |detail: String| Refusal::new(RefusalKind::NoAuthority, detail);

    for op in &planned.ops {
        match op {
            Op::AddNode { node } => {
                // A new node is funded by whoever asks for it.
                let expected = match requester {
                    Party::Host => None,
                    Party::Node(id) => Some(id.as_str()),
                };
                if !restoring && node.funder.as_deref() != expected {
                    refusals.push(no_authority(format!(
                        "a new node is funded by whoever asks for it: `{}` names {} as its funder, and {requester} is asking",
                        node.id,
                        node.funder
                            .as_ref()
                            .map_or_else(|| "the host".to_owned(), |id| format!("`{id}`")),
                    )));
                }
            }
            Op::RemoveNode { id, .. } => {
                if !base.has_authority(requester, id) {
                    refusals.push(no_authority(format!(
                        "{requester} has no authority over `{id}` and cannot remove it"
                    )));
                }
            }
            Op::ChangeFunder { id, .. } => {
                // The host may move any node. A node's request moves one
                // only as part of a hand-over, where the plan works out the
                // move itself and authority over the removed funder covers
                // the nodes it funded.
                if *requester != Party::Host && !planned.cascaded.contains(op) {
                    refusals.push(no_authority(format!(
                        "only the host changes a node's funder directly; {requester} asked to move `{id}`"
                    )));
                }
            }
            Op::SetCapacity { id, capacity } => {
                // More seats are charged to the node's funder. Every
                // other charge falls on whoever asked, so a node may not
                // ask for more seats for itself: its own authority over
                // itself does not count for a raise. Its funder, anything
                // above that, and the host may. Fewer seats cost nobody
                // anything, and ordinary authority is enough.
                let raises = base
                    .nodes
                    .get(id)
                    .is_some_and(|node| *capacity > node.capacity);
                let asks_for_itself = matches!(requester, Party::Node(asker) if asker == id);
                if !base.has_authority(requester, id) {
                    refusals.push(no_authority(format!(
                        "{requester} has no authority over `{id}` and cannot change its seats"
                    )));
                } else if raises && asks_for_itself {
                    refusals.push(no_authority(format!(
                        "`{id}` cannot give itself more seats: they are charged to its funder, so its funder, anything above it, or the host must ask"
                    )));
                }
            }
            Op::SetQueueLimit { id, .. } => {
                if !base.has_authority(requester, id) {
                    refusals.push(no_authority(format!(
                        "{requester} has no authority over `{id}` and cannot change its queue limit"
                    )));
                }
            }
            Op::SetSchedule { id, name, schedule } => {
                // A new schedule is charged to the node's funder, as a
                // seat is, so the same rule holds: a node may not give
                // itself one. Nor may it make one it has fire more
                // often, which makes more work as a new one does. Making
                // one fire less often, or changing what it sends, needs
                // only ordinary authority.
                let current = base.nodes.get(id).map(|node| node.schedules.get(name));
                let adds = current == Some(None);
                let quickens = current
                    .flatten()
                    .is_some_and(|current| schedule.every_ms < current.every_ms);
                let asks_for_itself = matches!(requester, Party::Node(asker) if asker == id);
                if !base.has_authority(requester, id) {
                    refusals.push(no_authority(format!(
                        "{requester} has no authority over `{id}` and cannot set its schedules"
                    )));
                } else if adds && asks_for_itself {
                    refusals.push(no_authority(format!(
                        "`{id}` cannot give itself a schedule: it is charged to its funder, so its funder, anything above it, or the host must ask"
                    )));
                } else if quickens && asks_for_itself {
                    refusals.push(no_authority(format!(
                        "`{id}` cannot make its own schedule `{name}` fire more often: that needs what a new schedule needs, so its funder, anything above it, or the host must ask"
                    )));
                }
            }
            Op::ChangeVersion { id, .. } => {
                // The host, and a node with authority over the node, may
                // move it to another version. The node itself may not:
                // what code a node runs is for whoever answers for it to
                // say.
                let asks_for_itself = matches!(requester, Party::Node(asker) if asker == id);
                if !base.has_authority(requester, id) {
                    refusals.push(no_authority(format!(
                        "{requester} has no authority over `{id}` and cannot change its version"
                    )));
                } else if asks_for_itself {
                    refusals.push(no_authority(format!(
                        "`{id}` cannot change its own version: its funder, anything above it, or the host must ask"
                    )));
                }
            }
            Op::RemoveSchedule { id, .. } => {
                if !base.has_authority(requester, id) {
                    refusals.push(no_authority(format!(
                        "{requester} has no authority over `{id}` and cannot remove its schedules"
                    )));
                }
            }
            Op::RemoveEdge { edge } => {
                // Authority over either end is enough. Each end has it
                // over itself.
                if !base.has_authority(requester, &edge.source)
                    && !base.has_authority(requester, &edge.target)
                {
                    refusals.push(no_authority(format!(
                        "{requester} has no authority over either end of the edge {} -> {} ({})",
                        edge.source, edge.target, edge.kind
                    )));
                }
            }
            Op::AddEdge { edge } => {
                // Each end needs the requester's authority over it, or its
                // own consent. A node added by this change is looked up in
                // the target, where its funder is known.
                let ends = [
                    (EdgeEnd::Source, &edge.source, &edge.target),
                    (EdgeEnd::Target, &edge.target, &edge.source),
                ];
                for (which, end_id, other_id) in ends {
                    let ground = if planned.target.has_authority(requester, end_id) {
                        ConsentGround::Authority
                    } else {
                        let (Some(end), Some(other)) = (
                            planned.target.nodes.get(end_id),
                            planned.target.nodes.get(other_id),
                        ) else {
                            // The plan already reports the missing node.
                            continue;
                        };
                        match consent(edge, which, end, other) {
                            Ok(()) => ConsentGround::Rule,
                            Err(refused) => {
                                refusals.extend(refused);
                                continue;
                            }
                        }
                    };
                    grounds.push(EdgeGround {
                        source: edge.source.clone(),
                        target: edge.target.clone(),
                        kind: edge.kind.clone(),
                        end: which,
                        ground,
                    });
                }
            }
        }
    }
    if refusals.is_empty() {
        Ok(grounds)
    } else {
        Err(refusals)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::changeset::{plan, Changeset};
    use crate::structure::fixtures::*;
    use crate::structure::Contract;

    fn node_party(id: &str) -> Party {
        Party::Node(id.to_owned())
    }

    /// The shipper, with a given answer to an edge that brings drafts in.
    fn shipper_consenting(consent: Consent) -> NodeSpec {
        let mut shipper = shipper();
        shipper.contract = shipper.contract.consent_to_accept("draft", consent);
        shipper
    }

    fn shop(shipper: NodeSpec) -> Structure {
        Structure::new()
            .with_node(builder().with_budget(5))
            .with_node(shipper)
            .with_edge(drafts("builder", "shipper", "handoff"))
    }

    /// The builder puts a reviewer it funds between itself and the shipper.
    fn insert_reviewer() -> Changeset {
        Changeset::new()
            .add_node(reviewer().funded_by("builder"))
            .remove_edge(EdgeSpec::new("builder", "shipper", "handoff"))
            .add_edge(drafts("builder", "reviewer", "review"))
            .add_edge(drafts("reviewer", "shipper", "handoff"))
    }

    fn check(
        base: &Structure,
        changeset: &Changeset,
        requester: &Party,
    ) -> Result<Vec<EdgeGround>, Vec<Refusal>> {
        let planned = plan(base, 1, changeset);
        assert_eq!(planned.errors, Vec::new(), "the change itself is valid");
        authorize(base, &planned, requester, false)
    }

    fn kinds(result: Result<Vec<EdgeGround>, Vec<Refusal>>) -> Vec<RefusalKind> {
        result
            .unwrap_err()
            .into_iter()
            .map(|refusal| refusal.kind)
            .collect()
    }

    #[test]
    fn the_host_may_do_anything_and_every_end_is_by_authority() {
        let base = shop(shipper());
        let host_version = Changeset::new()
            .add_node(reviewer())
            .remove_edge(EdgeSpec::new("builder", "shipper", "handoff"))
            .add_edge(drafts("builder", "reviewer", "review"))
            .add_edge(drafts("reviewer", "shipper", "handoff"));
        let grounds = check(&base, &host_version, &Party::Host).unwrap();
        assert_eq!(grounds.len(), 4, "two ends for each of two edges");
        assert!(grounds
            .iter()
            .all(|ground| ground.ground == ConsentGround::Authority));
    }

    #[test]
    fn a_builder_inserts_a_reviewer_when_the_shipper_accepts_drafts_by_rule() {
        let base = shop(shipper_consenting(Consent::accept_any()));
        let grounds = check(&base, &insert_reviewer(), &node_party("builder")).unwrap();
        let ground_of = |source: &str, end: EdgeEnd| {
            grounds
                .iter()
                .find(|ground| ground.source == source && ground.end == end)
                .map(|ground| ground.ground.clone())
        };
        // Its own end, and both ends of the reviewer it funds: authority.
        assert_eq!(
            ground_of("builder", EdgeEnd::Source),
            Some(ConsentGround::Authority)
        );
        assert_eq!(
            ground_of("builder", EdgeEnd::Target),
            Some(ConsentGround::Authority)
        );
        assert_eq!(
            ground_of("reviewer", EdgeEnd::Source),
            Some(ConsentGround::Authority)
        );
        // The shipper's end: its rule.
        assert_eq!(
            ground_of("reviewer", EdgeEnd::Target),
            Some(ConsentGround::Rule)
        );
    }

    #[test]
    fn a_rule_that_names_a_component_admits_only_that_component() {
        let only_reviewers = shipper_consenting(Consent::accept_from(["Reviewer"]));
        // The reviewer may be wired to it.
        let base = shop(only_reviewers.clone());
        assert!(check(&base, &insert_reviewer(), &node_party("builder")).is_ok());

        // A builder may not wire itself to it directly.
        let apart = Structure::new()
            .with_node(builder())
            .with_node(node("feeder", "Feeder", Contract::new().emits(["draft"])))
            .with_node(only_reviewers)
            .with_edge(drafts("feeder", "shipper", "handoff"));
        let direct = Changeset::new().add_edge(drafts("builder", "shipper", "direct"));
        let refused = check(&apart, &direct, &node_party("builder")).unwrap_err();
        assert_eq!(refused.len(), 1);
        assert_eq!(refused[0].kind, RefusalKind::ConsentRefused);
        assert_eq!(
            refused[0].detail,
            "`shipper` consents to accepting `draft` only with component `Reviewer`; `builder` is a `Builder`"
        );
    }

    #[test]
    fn a_rule_can_name_several_components() {
        // A shipper that takes drafts from reviewers and from editors, a
        // feeder that keeps it supplied, and three would-be sources.
        let shipper = shipper_consenting(Consent::accept_from(["Reviewer", "Editor"]));
        let source =
            |id: &str, component: &str| node(id, component, Contract::new().emits(["draft"]));
        let base = Structure::new()
            .with_node(source("feeder", "Feeder"))
            .with_node(source("reviewer", "Reviewer"))
            .with_node(source("editor", "Editor"))
            .with_node(source("intern", "Intern"))
            .with_node(shipper)
            .with_edge(drafts("feeder", "shipper", "handoff"));
        let wire = |from: &str| Changeset::new().add_edge(drafts(from, "shipper", "direct"));

        for allowed in ["reviewer", "editor"] {
            let grounds = check(&base, &wire(allowed), &node_party(allowed)).unwrap();
            assert_eq!(grounds[1].ground, ConsentGround::Rule, "{allowed}");
        }
        let refused = check(&base, &wire("intern"), &node_party("intern")).unwrap_err();
        assert_eq!(refused[0].kind, RefusalKind::ConsentRefused);
        assert_eq!(
            refused[0].detail,
            "`shipper` consents to accepting `draft` only with components `Editor`, `Reviewer`; `intern` is a `Intern`"
        );

        // A rule that names nobody admits nobody.
        let nobody = Structure::new()
            .with_node(source("feeder", "Feeder"))
            .with_node(source("reviewer", "Reviewer"))
            .with_node(shipper_consenting(Consent::accept_from(
                Vec::<String>::new(),
            )))
            .with_edge(drafts("feeder", "shipper", "handoff"));
        let refused = check(&nobody, &wire("reviewer"), &node_party("reviewer")).unwrap_err();
        assert!(
            refused[0].detail.contains("with no component at all"),
            "{}",
            refused[0].detail
        );
    }

    #[test]
    fn silence_refuses_and_ask_me_cannot_be_satisfied_yet() {
        let silent = shop(shipper());
        assert_eq!(
            kinds(check(&silent, &insert_reviewer(), &node_party("builder"))),
            vec![RefusalKind::ConsentRefused]
        );

        let asking = shop(shipper_consenting(Consent::AskMe));
        let refused = check(&asking, &insert_reviewer(), &node_party("builder")).unwrap_err();
        assert_eq!(refused[0].kind, RefusalKind::NeedsHandshake);
        assert!(
            refused[0]
                .detail
                .contains("handshake that would ask it is not built"),
            "{}",
            refused[0].detail
        );

        let explicit = shop(shipper_consenting(Consent::Refuse));
        assert_eq!(
            kinds(check(&explicit, &insert_reviewer(), &node_party("builder"))),
            vec![RefusalKind::ConsentRefused]
        );
    }

    #[test]
    fn every_type_an_edge_carries_needs_consent() {
        let mut shipper = shipper_consenting(Consent::accept_any());
        shipper.contract.accepts.insert("memo".into());
        let mut builder = builder();
        builder.contract.emits.insert("memo".into());
        let apart = Structure::new()
            .with_node(builder)
            .with_node(node("feeder", "Feeder", Contract::new().emits(["draft"])))
            .with_node(shipper)
            .with_edge(drafts("feeder", "shipper", "handoff"));
        let drafts_only = Changeset::new().add_edge(drafts("builder", "shipper", "direct"));
        assert!(check(&apart, &drafts_only, &node_party("builder")).is_ok());
        // The shipper accepts memos, but has not consented to an edge for them.
        let both = Changeset::new()
            .add_edge(EdgeSpec::new("builder", "shipper", "direct").carrying(["draft", "memo"]));
        let refused = check(&apart, &both, &node_party("builder")).unwrap_err();
        assert_eq!(refused.len(), 1);
        assert!(
            refused[0].detail.contains("`memo`"),
            "{}",
            refused[0].detail
        );
    }

    #[test]
    fn consent_is_asked_of_a_source_too_and_of_both_ends_when_a_stranger_asks() {
        // A listener that wants the builder's drafts asks for the edge.
        let listener = node("listener", "Listener", Contract::new().accepts(["draft"]));
        let closed = Structure::new()
            .with_node(builder())
            .with_node(shipper())
            .with_node(listener.clone())
            .with_edge(drafts("builder", "shipper", "handoff"));
        let pull = Changeset::new().add_edge(drafts("builder", "listener", "tap"));
        let refused = check(&closed, &pull, &node_party("listener")).unwrap_err();
        assert_eq!(
            refused[0].detail,
            "`builder` does not consent to emitting `draft` on an edge with `listener`"
        );

        let mut open_builder = builder();
        open_builder.contract = open_builder
            .contract
            .consent_to_emit("draft", Consent::accept_any());
        let open = Structure::new()
            .with_node(open_builder)
            .with_node(shipper())
            .with_node(listener)
            .with_edge(drafts("builder", "shipper", "handoff"));
        let grounds = check(&open, &pull, &node_party("listener")).unwrap();
        assert_eq!(grounds[0].end, EdgeEnd::Source);
        assert_eq!(grounds[0].ground, ConsentGround::Rule);
        assert_eq!(grounds[1].ground, ConsentGround::Authority);

        // The shipper has authority over neither end. The builder consents
        // to emitting; the listener has not consented to accepting.
        let refused = check(&open, &pull, &node_party("shipper")).unwrap_err();
        assert_eq!(refused.len(), 1);
        assert_eq!(
            refused[0].detail,
            "`listener` does not consent to accepting `draft` on an edge with `builder`"
        );
    }

    #[test]
    fn removing_an_edge_needs_authority_over_either_end() {
        let base = shop(shipper()).with_node(node("stranger", "Stranger", Contract::new()));
        let cut = Changeset::new()
            .remove_edge(EdgeSpec::new("builder", "shipper", "handoff"))
            // Keep the shipper fed, so the change stays valid.
            .add_node(node("feeder", "Feeder", Contract::new().emits(["draft"])))
            .add_edge(drafts("feeder", "shipper", "handoff"));
        let planned = plan(&base, 1, &cut);
        assert_eq!(planned.errors, Vec::new());
        let removal_refused = |requester: &Party| {
            authorize(&base, &planned, requester, false)
                .err()
                .unwrap_or_default()
                .iter()
                .any(|refusal| refusal.detail.contains("no authority over either end"))
        };
        assert!(!removal_refused(&Party::Host));
        assert!(!removal_refused(&node_party("builder")), "the source end");
        assert!(!removal_refused(&node_party("shipper")), "the target end");
        assert!(removal_refused(&node_party("stranger")));
    }

    #[test]
    fn removing_a_node_needs_authority_over_it() {
        let base = Structure::new()
            .with_node(plain("top").with_budget(4))
            .with_node(plain("mid").funded_by("top").with_budget(1))
            .with_node(plain("leaf").funded_by("mid"))
            .with_node(plain("stranger"));
        let remove_leaf = plan(&base, 1, &Changeset::new().remove_node("leaf"));
        assert_eq!(remove_leaf.errors, Vec::new());
        for allowed in [
            Party::Host,
            node_party("leaf"),
            node_party("mid"),
            node_party("top"),
        ] {
            assert!(
                authorize(&base, &remove_leaf, &allowed, false).is_ok(),
                "{allowed} may remove leaf"
            );
        }
        assert_eq!(
            kinds(authorize(
                &base,
                &remove_leaf,
                &node_party("stranger"),
                false
            )),
            vec![RefusalKind::NoAuthority]
        );
    }

    #[test]
    fn a_new_node_is_funded_by_whoever_asks_and_a_restored_one_by_its_recorded_funder() {
        let base = shop(shipper());
        let spare = |funder: Option<&str>| {
            let mut spare = node("spare", "Spare", Contract::new());
            spare.funder = funder.map(str::to_owned);
            Changeset::new().add_node(spare)
        };
        // A node asks: it must be the funder.
        assert!(check(&base, &spare(Some("builder")), &node_party("builder")).is_ok());
        assert_eq!(
            kinds(check(&base, &spare(None), &node_party("builder"))),
            vec![RefusalKind::NoAuthority]
        );
        // The host asks: the host is the funder.
        assert!(check(&base, &spare(None), &Party::Host).is_ok());
        let refused = check(&base, &spare(Some("builder")), &Party::Host).unwrap_err();
        assert_eq!(refused[0].kind, RefusalKind::NoAuthority);
        // Unless the node is being restored by a revert.
        let planned = plan(&base, 1, &spare(Some("builder")));
        assert!(authorize(&base, &planned, &Party::Host, true).is_ok());
    }

    #[test]
    fn a_node_hands_over_what_it_removes_but_does_not_move_nodes_directly() {
        let base = funded_tree(10);
        // top removes mid and takes over leaf: the move follows from the removal.
        let hand_over = plan(&base, 1, &Changeset::new().remove_node_handing_over("mid"));
        assert_eq!(hand_over.errors, Vec::new());
        assert!(authorize(&base, &hand_over, &node_party("top"), false).is_ok());
        // mid may remove itself the same way.
        assert!(authorize(&base, &hand_over, &node_party("mid"), false).is_ok());
        // A cascade is covered by authority over the node at the top of it.
        let cascade = plan(&base, 1, &Changeset::new().remove_node("mid"));
        assert!(authorize(&base, &cascade, &node_party("top"), false).is_ok());
        assert_eq!(
            kinds(authorize(&base, &cascade, &node_party("side"), false)),
            vec![RefusalKind::NoAuthority, RefusalKind::NoAuthority],
            "no authority over mid, nor over leaf"
        );

        // Asked for directly, a move is the host's alone, even over a node
        // the requester funds.
        let direct = plan(
            &base,
            1,
            &Changeset::new().change_funder("leaf", Some("top")),
        );
        assert_eq!(direct.errors, Vec::new());
        let refused = authorize(&base, &direct, &node_party("top"), false).unwrap_err();
        assert_eq!(refused[0].kind, RefusalKind::NoAuthority);
        assert!(authorize(&base, &direct, &Party::Host, false).is_ok());
    }

    #[test]
    fn more_seats_must_be_asked_for_by_someone_above_the_node() {
        let base = funded_tree(10);
        let raise = plan(&base, 1, &Changeset::new().set_capacity("mid", 2));
        assert_eq!(raise.errors, Vec::new());
        // The seats are charged to top, so top may ask, and so may the host.
        assert!(authorize(&base, &raise, &node_party("top"), false).is_ok());
        assert!(authorize(&base, &raise, &Party::Host, false).is_ok());
        // mid has authority over itself, but not to spend top's budget.
        let refused = authorize(&base, &raise, &node_party("mid"), false).unwrap_err();
        assert_eq!(refused[0].kind, RefusalKind::NoAuthority);
        assert!(refused[0].detail.contains("cannot give itself more seats"));
        // A node with no authority over mid at all.
        assert_eq!(
            kinds(authorize(&base, &raise, &node_party("side"), false)),
            vec![RefusalKind::NoAuthority]
        );
        // Further up counts too: top funded mid, which funded leaf.
        let deep = plan(&base, 1, &Changeset::new().set_capacity("leaf", 2));
        assert!(authorize(&base, &deep, &node_party("top"), false).is_ok());
        assert!(authorize(&base, &deep, &node_party("mid"), false).is_ok());
        assert!(authorize(&base, &deep, &node_party("leaf"), false).is_err());
    }

    #[test]
    fn a_new_schedule_must_be_asked_for_by_someone_above_the_node() {
        let mut base = funded_tree(10);
        if let Some(mid) = base.nodes.get_mut("mid") {
            mid.contract.accepts_external.insert("tick".into());
        }
        let hourly = |seconds| {
            crate::structure::ScheduleSpec::every(
                std::time::Duration::from_secs(seconds),
                "tick",
                serde_json::json!({}),
            )
        };
        let add = plan(
            &base,
            1,
            &Changeset::new().set_schedule("mid", "hourly", hourly(3_600)),
        );
        assert_eq!(add.errors, Vec::new());
        // The unit is charged to top, so top may ask, and so may the host.
        assert!(authorize(&base, &add, &node_party("top"), false).is_ok());
        assert!(authorize(&base, &add, &Party::Host, false).is_ok());
        // mid has authority over itself, but not to spend top's budget.
        let refused = authorize(&base, &add, &node_party("mid"), false).unwrap_err();
        assert_eq!(refused[0].kind, RefusalKind::NoAuthority);
        assert!(refused[0].detail.contains("cannot give itself a schedule"));
        assert_eq!(
            kinds(authorize(&base, &add, &node_party("side"), false)),
            vec![RefusalKind::NoAuthority]
        );

        // Making one it has fire more often needs what adding one needs:
        // the node may not ask for itself, and its funder and the host
        // may.
        let with = add.target.clone();
        let quicken = plan(
            &with,
            2,
            &Changeset::new().set_schedule("mid", "hourly", hourly(60)),
        );
        assert_eq!(quicken.errors, Vec::new());
        let refused = authorize(&with, &quicken, &node_party("mid"), false).unwrap_err();
        assert_eq!(refused[0].kind, RefusalKind::NoAuthority);
        assert!(refused[0].detail.contains("fire more often"));
        assert!(authorize(&with, &quicken, &node_party("top"), false).is_ok());
        assert!(authorize(&with, &quicken, &Party::Host, false).is_ok());
        assert!(authorize(&with, &quicken, &node_party("side"), false).is_err());

        // Making it fire less often, or changing only what it sends,
        // makes no more work: ordinary authority is enough, the node's
        // own included. So it is for giving one up.
        let slow = plan(
            &with,
            2,
            &Changeset::new().set_schedule("mid", "hourly", hourly(7_200)),
        );
        assert_eq!(slow.errors, Vec::new());
        assert!(authorize(&with, &slow, &node_party("mid"), false).is_ok());
        assert!(authorize(&with, &slow, &node_party("top"), false).is_ok());
        assert!(authorize(&with, &slow, &node_party("side"), false).is_err());
        let other_word = crate::structure::ScheduleSpec::every(
            std::time::Duration::from_secs(3_600),
            "tick",
            serde_json::json!({ "said": "otherwise" }),
        );
        let reword = plan(
            &with,
            2,
            &Changeset::new().set_schedule("mid", "hourly", other_word),
        );
        assert_eq!(reword.errors, Vec::new());
        assert!(authorize(&with, &reword, &node_party("mid"), false).is_ok());
        let remove = plan(&with, 2, &Changeset::new().remove_schedule("mid", "hourly"));
        assert_eq!(remove.errors, Vec::new());
        assert!(authorize(&with, &remove, &node_party("mid"), false).is_ok());
        assert_eq!(
            kinds(authorize(&with, &remove, &node_party("side"), false)),
            vec![RefusalKind::NoAuthority]
        );
    }

    #[test]
    fn fewer_seats_and_a_queue_limit_need_ordinary_authority() {
        let wide = Structure::new()
            .with_node(plain("top").with_budget(10))
            .with_node(plain("mid").funded_by("top").with_capacity(3))
            .with_node(plain("side").funded_by("top"));
        // Giving seats up returns units to the funder, so the node may.
        let lower = plan(&wide, 1, &Changeset::new().set_capacity("mid", 1));
        assert_eq!(lower.errors, Vec::new());
        assert!(authorize(&wide, &lower, &node_party("mid"), false).is_ok());
        assert!(authorize(&wide, &lower, &node_party("top"), false).is_ok());
        assert!(authorize(&wide, &lower, &node_party("side"), false).is_err());
        // A queue limit costs nothing.
        let queue = plan(&wide, 1, &Changeset::new().set_queue_limit("mid", 5));
        assert!(authorize(&wide, &queue, &node_party("mid"), false).is_ok());
        assert!(authorize(&wide, &queue, &node_party("top"), false).is_ok());
        assert_eq!(
            kinds(authorize(&wide, &queue, &node_party("side"), false)),
            vec![RefusalKind::NoAuthority]
        );
    }
    #[test]
    fn a_nodes_version_is_changed_by_whoever_answers_for_it_and_never_by_itself() {
        let base = funded_tree(9);
        let other = Contract::new().accepts(["anything"]);
        let to_two = |id: &str| Changeset::new().change_version(id, "2", other.clone(), false);
        // The host, the node's funder, and whatever funds that.
        assert!(check(&base, &to_two("leaf"), &Party::Host).is_ok());
        assert!(check(&base, &to_two("leaf"), &node_party("mid")).is_ok());
        assert!(check(&base, &to_two("leaf"), &node_party("top")).is_ok());
        // Not the node itself, though it has authority over itself for
        // other things, and says why.
        let refused = check(&base, &to_two("leaf"), &node_party("leaf")).unwrap_err();
        assert_eq!(refused.len(), 1);
        assert_eq!(refused[0].kind, RefusalKind::NoAuthority);
        assert!(refused[0].detail.contains("cannot change its own version"));
        // Nor a node with no authority over it.
        for stranger in ["side", "outsider"] {
            let refused = check(&base, &to_two("leaf"), &node_party(stranger)).unwrap_err();
            assert_eq!(refused[0].kind, RefusalKind::NoAuthority);
            assert!(refused[0].detail.contains("has no authority over `leaf`"));
        }
        // It gives no edge a ground: none is added.
        assert_eq!(
            check(&base, &to_two("leaf"), &Party::Host).unwrap(),
            Vec::new()
        );
    }
}
