//! The structures the lab sets up, and how a plan states one.
//!
//! Five shapes, each ending in a collector:
//!
//! - **solo**: a solver.
//! - **solver and reviewer**: the solver's draft goes to a reviewer,
//!   whose outcome is the task's. A reply of the solver's that could
//!   not be read, and a call that failed, go to the collector as they
//!   are.
//! - **solver and gate**: the solver's draft goes to a gate. A draft
//!   that fails is handed back to the solver, once.
//! - **selector**: a desk hands the task to three solvers, and a
//!   selector names one of their answers.
//! - **selecting gate**: a desk hands the task to three solvers, and a
//!   selecting gate takes the first of their answers that passes the
//!   gate's check, with no model.
//!
//! In the last two the solvers' answers may be handed in and not asked
//! for: each solver's place is then taken by a node that emits the
//! outcome a solver gave to the task in a recorded store, which the
//! host puts in the task's message.
//!
//! A plan names the model of each node. A solver may be given more
//! room, in one of two ways, each with a cap of its own on what it
//! writes: it is told to plan before it writes its code, which any
//! model can be; or it is allowed to think, which only a model that can
//! think can be.
//!
//! A structure is also what a recorded store is grown into: see
//! [`growth`], which gives the changes that turn a solver and a
//! collector into one of the other shapes.

use std::collections::BTreeMap;

use graphreact_kernel::{Changeset, Components, EdgeSpec, NodeSpec, Op, Structure};
use serde::{Deserialize, Serialize};

use crate::chat::{ModelIdentity, Sampling};
use crate::gate::{gate, gate_version, GateProps, GATE};
use crate::review::{reviewer, reviewer_version, ReadsVerdict, REVIEWER};
use crate::seed::Seeds;
use crate::select::{desk, selector, SelectorPrompt, SelectorProps, DESK, DESK_VERSION, SELECTOR};
use crate::selecting::{
    first_answer, recorded, selecting_gate, selecting_gate_version, FirstAnswerProps,
    RecordedProps, SelectingGateProps, FIRST_ANSWER, FIRST_ANSWER_VERSION, RECORDED,
    RECORDED_VERSION, SELECTING_GATE,
};
use crate::solver::{
    carrying_version, collector, collector_node, outcomes_edge, role_node, solver,
    solver_that_carries, Prompt, SolverProps, ANSWER, COLLECTOR, NO_ANSWER, OUTCOMES, RETURNED,
    SOLVER, TASK, UNUSABLE,
};
use crate::task::Limits;

/// The solver node of every structure that has one solver, and the
/// collector every structure's outcomes go to.
pub const SOLVER_NODE: &str = "solver";
pub const COLLECTOR_NODE: &str = "answers";
/// The other nodes.
pub const REVIEWER_NODE: &str = "reviewer";
pub const GATE_NODE: &str = "gate";
pub const SELECTOR_NODE: &str = "selector";
pub const SELECTING_GATE_NODE: &str = "selecting-gate";
pub const FIRST_ANSWER_NODE: &str = "first-answer";
/// The kind a plan gives the structure whose taker takes the first
/// answer.
pub const FIRST_ANSWER_KIND: &str = "first_answer";
pub const DESK_NODE: &str = "desk";

/// How many solvers a selector chooses between, and a selecting gate
/// or a node that takes the first answer takes an answer from.
pub const SOLVERS_TO_SELECT_FROM: usize = 3;

/// The room in the queue of each node on a way back: the solver and the
/// gate of a structure where a draft can be handed back.
///
/// A send into a full queue waits, and two nodes that send to each
/// other can then wait on each other. A task is in each of the two
/// queues twice at most, so with room for this many no send into either
/// ever waits, as long as a store holds no more than
/// [`MOST_TASKS_ON_A_WAY_BACK`] tasks.
pub const WAY_BACK_ROOM: u32 = 100_000;
/// The most tasks a store may hold where its structure has a way back.
pub const MOST_TASKS_ON_A_WAY_BACK: usize = 50_000;

/// More room for a solver, of one of two kinds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Room {
    /// It is told to plan before it writes its code: another prompt,
    /// under the cap the plan states for planning.
    Plan,
    /// It is allowed to think: the solver's own prompt, with the word
    /// that lets its model think, under the cap the plan states for
    /// thinking.
    Think,
}

/// A solver, as a plan states it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SolverSpec {
    /// The name of one of the plan's models.
    pub model: String,
    /// Whether it has more room, and of which kind.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub room: Option<Room>,
}

impl SolverSpec {
    /// A solver with no more room than the plan's own settings give.
    #[must_use]
    pub fn plain(model: impl Into<String>) -> Self {
        Self {
            model: model.into(),
            room: None,
        }
    }

    /// A solver with more room of this kind.
    #[must_use]
    pub fn with_room(model: impl Into<String>, room: Room) -> Self {
        Self {
            model: model.into(),
            room: Some(room),
        }
    }
}

/// A node that asks a model and is no solver, as a plan states it.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CallerSpec {
    /// The name of one of the plan's models. Left out, it is the model
    /// of the structure's solver, or of the first of them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
}

/// A structure, as a plan states it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum StructureSpec {
    Solo {
        solver: SolverSpec,
    },
    SolverReviewer {
        solver: SolverSpec,
        #[serde(default)]
        reviewer: CallerSpec,
    },
    SolverGate {
        solver: SolverSpec,
    },
    Selector {
        solvers: Vec<SolverSpec>,
        #[serde(default)]
        selector: CallerSpec,
    },
    SelectingGate {
        solvers: Vec<SolverSpec>,
    },
    /// A selecting gate's structure with a node in the gate's place
    /// that makes no check and takes the first answer, in the same
    /// order. It is what a selecting gate is set against.
    FirstAnswer {
        solvers: Vec<SolverSpec>,
    },
}

impl StructureSpec {
    /// The node a task is sent to.
    #[must_use]
    pub fn entry(&self) -> &'static str {
        if self.begins_with_a_desk() {
            DESK_NODE
        } else {
            SOLVER_NODE
        }
    }

    /// Whether a desk hands its task to several solvers. Only then can
    /// the solvers' answers be handed in.
    #[must_use]
    pub fn begins_with_a_desk(&self) -> bool {
        matches!(
            self,
            Self::Selector { .. } | Self::SelectingGate { .. } | Self::FirstAnswer { .. }
        )
    }

    /// Whether a draft can be handed back in it.
    #[must_use]
    pub fn has_a_way_back(&self) -> bool {
        matches!(self, Self::SolverGate { .. })
    }

    /// Whether a node of it makes the gate's check, which is made in
    /// one image.
    #[must_use]
    pub fn checks_by_code(&self) -> bool {
        matches!(self, Self::SolverGate { .. } | Self::SelectingGate { .. })
    }

    /// Its solvers, each with the node it is.
    #[must_use]
    pub fn solvers(&self) -> Vec<(String, &SolverSpec)> {
        match self {
            Self::Solo { solver }
            | Self::SolverReviewer { solver, .. }
            | Self::SolverGate { solver } => vec![(SOLVER_NODE.to_owned(), solver)],
            Self::Selector { solvers, .. }
            | Self::SelectingGate { solvers }
            | Self::FirstAnswer { solvers } => solvers
                .iter()
                .enumerate()
                .map(|(at, solver)| (format!("{SOLVER_NODE}-{}", at + 1), solver))
                .collect(),
        }
    }

    /// The model of each node that asks one, by the node's name.
    #[must_use]
    pub fn models(&self) -> BTreeMap<String, String> {
        let mut models: BTreeMap<String, String> = self
            .solvers()
            .into_iter()
            .map(|(node, solver)| (node, solver.model.clone()))
            .collect();
        let first = self
            .solvers()
            .first()
            .map(|(_, solver)| solver.model.clone())
            .unwrap_or_default();
        match self {
            Self::SolverReviewer { reviewer, .. } => {
                models.insert(
                    REVIEWER_NODE.to_owned(),
                    reviewer.model.clone().unwrap_or(first),
                );
            }
            Self::Selector { selector, .. } => {
                models.insert(
                    SELECTOR_NODE.to_owned(),
                    selector.model.clone().unwrap_or(first),
                );
            }
            Self::Solo { .. }
            | Self::SolverGate { .. }
            | Self::SelectingGate { .. }
            | Self::FirstAnswer { .. } => {}
        }
        models
    }

    /// The same structure with another model for its one solver. `None`
    /// for a structure with several.
    #[must_use]
    pub fn with_solver_model(&self, model: &str) -> Option<Self> {
        let mut changed = self.clone();
        match &mut changed {
            Self::Solo { solver }
            | Self::SolverReviewer { solver, .. }
            | Self::SolverGate { solver } => model.clone_into(&mut solver.model),
            Self::Selector { .. } | Self::SelectingGate { .. } | Self::FirstAnswer { .. } => {
                return None
            }
        }
        Some(changed)
    }
}

/// A model, as building a structure needs it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelRoom {
    pub identity: ModelIdentity,
    /// The word that lets it think, if it can.
    pub thinking: Option<String>,
}

/// Everything of a plan that a structure is built from.
#[derive(Debug, Clone)]
pub struct Parts {
    /// The plan's models, by name.
    pub models: BTreeMap<String, ModelRoom>,
    /// The solver's prompt.
    pub prompt: Prompt,
    /// The solver's prompt where it has more room and its model cannot
    /// think.
    pub plan_first: Option<Prompt>,
    /// How a draft that was handed back is put to the solver again.
    pub second_try: Option<Prompt>,
    /// The reviewer's prompt, and how its verdict is read.
    pub reviewer: Option<(Prompt, ReadsVerdict)>,
    pub selector: Option<SelectorPrompt>,
    /// Every node's settings, but for what more room changes.
    pub settings: Sampling,
    /// The cap on all the tokens a solver writes in one reply where it
    /// is told to plan, and where it is allowed to think.
    pub plan_cap: Option<u32>,
    pub think_cap: Option<u32>,
    pub attempts: u32,
    pub retry_wait_ms: u64,
    pub call_limit_ms: u64,
    /// The image a gate's checks run in.
    pub gate_image: Option<String>,
}

/// Why a structure could not be built from a plan.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ShapeError {
    #[error("the structure names model `{0}`, which is none of the plan's")]
    NoSuchModel(String),
    #[error(
        "the structure has a {role}, and the plan states no prompt for one, under `prompts.{word}`"
    )]
    NoPrompt {
        role: &'static str,
        word: &'static str,
    },
    #[error(
        "a solver has more room, and the plan states no cap on what it may write, under `more_room.{0}`"
    )]
    NoCap(&'static str),
    #[error(
        "a solver is allowed to think, and the plan gives its model `{0}` no word to think by, under the model's `thinking`"
    )]
    CannotThink(String),
    #[error(
        "one answer is taken from those of {SOLVERS_TO_SELECT_FROM} solvers, and the structure names {0}"
    )]
    NotThreeSolvers(usize),
    #[error(
        "recorded answers are handed in where a desk hands a task to several solvers, and this structure has one solver, which is asked"
    )]
    NoDeskToHandIn,
    #[error(
        "the structure has {solvers} solvers, and answers are handed in for {handed_in}: one recorded store for each solver, in their order"
    )]
    NotOneForEachSolver { solvers: usize, handed_in: usize },
    #[error(
        "a solver whose answers are handed in is given no more room: its answers are as they were recorded"
    )]
    RoomForARecordedAnswer,
    #[error(
        "the structure has a gate, and the plan's task sets name {0} images: a gate checks in one"
    )]
    NotOneImage(usize),
    #[error("the recorded store cannot be grown into this structure: {0}")]
    CannotGrow(String),
}

impl Parts {
    fn model(&self, name: &str) -> Result<&ModelRoom, ShapeError> {
        self.models
            .get(name)
            .ok_or_else(|| ShapeError::NoSuchModel(name.to_owned()))
    }

    fn caller(&self, model: &str, settings: Sampling) -> Result<SolverProps, ShapeError> {
        Ok(SolverProps {
            model: self.model(model)?.identity.clone(),
            settings,
            attempts: self.attempts,
            retry_wait_ms: self.retry_wait_ms,
            call_limit_ms: self.call_limit_ms,
        })
    }

    /// The prompt and the settings of a solver: the plan's own, or, with
    /// more room, the cap for that kind of room, and either the prompt
    /// that asks for a plan or the word that lets its model think.
    fn solver(&self, spec: &SolverSpec) -> Result<(&Prompt, SolverProps), ShapeError> {
        let (prompt, settings) = match spec.room {
            None => (&self.prompt, self.settings.clone()),
            Some(Room::Plan) => {
                let cap = self.plan_cap.ok_or(ShapeError::NoCap("plan"))?;
                let prompt = self.plan_first.as_ref().ok_or(ShapeError::NoPrompt {
                    role: "solver that is to plan before it writes",
                    word: "plan_first",
                })?;
                let settings = Sampling {
                    max_tokens: cap,
                    ..self.settings.clone()
                };
                (prompt, settings)
            }
            Some(Room::Think) => {
                let cap = self.think_cap.ok_or(ShapeError::NoCap("think"))?;
                let word = self
                    .model(&spec.model)?
                    .thinking
                    .clone()
                    .ok_or_else(|| ShapeError::CannotThink(spec.model.clone()))?;
                let settings = Sampling {
                    max_tokens: cap,
                    reasoning_effort: word,
                    ..self.settings.clone()
                };
                (&self.prompt, settings)
            }
        };
        Ok((prompt, self.caller(&spec.model, settings)?))
    }

    /// The components a store of this plan may need, under its offset:
    /// the solver under every prompt and in both revisions, and each
    /// other role the plan has a prompt for.
    #[must_use]
    pub fn components(&self, offset: u64) -> Components {
        let seeds = Seeds::with_offset(offset);
        let mut components = Components::new()
            .register(COLLECTOR, collector())
            .register(DESK, desk())
            .register(GATE, gate())
            .register(SELECTING_GATE, selecting_gate())
            .register(FIRST_ANSWER, first_answer())
            .register(RECORDED, recorded());
        for prompt in std::iter::once(&self.prompt).chain(&self.plan_first) {
            components = components
                .register(SOLVER, solver(prompt.clone(), seeds))
                .register(SOLVER, solver_that_carries(prompt.clone(), None, seeds));
            if let Some(second) = &self.second_try {
                components = components.register(
                    SOLVER,
                    solver_that_carries(prompt.clone(), Some(second.clone()), seeds),
                );
            }
        }
        if let Some((prompt, verdict)) = &self.reviewer {
            components = components.register(REVIEWER, reviewer(prompt.clone(), *verdict, seeds));
        }
        if let Some(prompt) = &self.selector {
            components = components.register(SELECTOR, selector(prompt.clone(), seeds));
        }
        components
    }

    /// The structure of the first two experiments: a solver of the
    /// first revision, and a collector.
    pub fn bare(&self, model: &str) -> Result<Structure, ShapeError> {
        let components = self.components(0);
        let props = self.caller(model, self.settings.clone())?;
        Ok(Structure::new()
            .with_node(
                role_node(
                    &components,
                    SOLVER_NODE,
                    SOLVER,
                    &self.prompt.version(),
                    &props,
                )
                .expect("the solver is registered under its prompt"),
            )
            .with_node(
                collector_node(&components, COLLECTOR_NODE).expect("the collector is registered"),
            )
            .with_edge(outcomes_edge(SOLVER_NODE, COLLECTOR_NODE)))
    }

    /// A solver node of the revision that carries its task. Its props
    /// are `recorded`, where it is to ask what a recorded solver asked,
    /// and otherwise what the plan gives it.
    fn carrying_solver(
        &self,
        components: &Components,
        id: &str,
        spec: &SolverSpec,
        tries_again: bool,
        recorded: Option<&NodeSpec>,
    ) -> Result<NodeSpec, ShapeError> {
        let (prompt, props) = self.solver(spec)?;
        let second = if tries_again {
            Some(self.second_try.as_ref().ok_or(ShapeError::NoPrompt {
                role: "gate, which hands a draft back to its solver",
                word: "second_try",
            })?)
        } else {
            None
        };
        let version = carrying_version(prompt, second);
        let mut node = role_node(components, id, SOLVER, &version, &props)
            .expect("the solver is registered under its prompts");
        if let Some(recorded) = recorded {
            node.props = recorded.props.clone();
        }
        Ok(node)
    }

    /// Build the structure a plan states.
    ///
    /// `recorded` is the solver of a recorded store that this structure
    /// is to be grown from: its solver then has that solver's props, so
    /// that it asks what was asked before and the recorded answer is
    /// reused.
    pub fn build(
        &self,
        spec: &StructureSpec,
        recorded: Option<&NodeSpec>,
    ) -> Result<Structure, ShapeError> {
        self.build_around(spec, recorded, None)
    }

    /// Build the structure a plan states with its solvers' answers
    /// handed in: each solver's place is taken by a node that asks
    /// nothing and emits the outcome recorded for it, `handed_in` in
    /// the order the structure names its solvers.
    pub fn build_handed_in(
        &self,
        spec: &StructureSpec,
        handed_in: &[RecordedProps],
    ) -> Result<Structure, ShapeError> {
        if !spec.begins_with_a_desk() {
            return Err(ShapeError::NoDeskToHandIn);
        }
        let solvers = spec.solvers();
        if solvers.len() != handed_in.len() {
            return Err(ShapeError::NotOneForEachSolver {
                solvers: solvers.len(),
                handed_in: handed_in.len(),
            });
        }
        if solvers.iter().any(|(_, solver)| solver.room.is_some()) {
            return Err(ShapeError::RoomForARecordedAnswer);
        }
        self.build_around(spec, None, Some(handed_in))
    }

    /// A desk, the nodes it hands a task to, and the node that takes
    /// one of their answers, which goes to the collector. Each of the
    /// nodes is a solver, or, where answers are handed in, the node
    /// that hands in a recorded one.
    fn fan(
        &self,
        components: &Components,
        spec: &StructureSpec,
        taker: NodeSpec,
        handed_in: Option<&[RecordedProps]>,
    ) -> Result<Structure, ShapeError> {
        let solvers = spec.solvers();
        if solvers.len() != SOLVERS_TO_SELECT_FROM {
            return Err(ShapeError::NotThreeSolvers(solvers.len()));
        }
        let taker_id = taker.id.clone();
        let mut structure = Structure::new()
            .with_node(
                components
                    .node_at(DESK_NODE, DESK, DESK_VERSION)
                    .expect("the desk is registered"),
            )
            .with_node(taker)
            .with_node(
                collector_node(components, COLLECTOR_NODE).expect("the collector is registered"),
            )
            .with_edge(outcomes_edge(&taker_id, COLLECTOR_NODE));
        for (at, (node, solver)) in solvers.iter().enumerate() {
            let asked_or_handed_in = match handed_in {
                Some(handed_in) => role_node(
                    components,
                    node.as_str(),
                    RECORDED,
                    RECORDED_VERSION,
                    &handed_in[at],
                )
                .expect("the node that hands in a recorded answer is registered"),
                None => self.carrying_solver(components, node, solver, false, None)?,
            };
            structure = structure
                .with_node(asked_or_handed_in)
                .with_edge(EdgeSpec::new(DESK_NODE, node, "tasks").carrying([TASK]))
                .with_edge(EdgeSpec::new(node, &taker_id, "answers").carrying(OUTCOMES));
        }
        Ok(structure)
    }

    fn build_around(
        &self,
        spec: &StructureSpec,
        recorded: Option<&NodeSpec>,
        handed_in: Option<&[RecordedProps]>,
    ) -> Result<Structure, ShapeError> {
        let components = self.components(0);
        let collector =
            collector_node(&components, COLLECTOR_NODE).expect("the collector is registered");
        let models = spec.models();
        let unanswered = |from: &str| {
            EdgeSpec::new(from, COLLECTOR_NODE, "unanswered").carrying([UNUSABLE, NO_ANSWER])
        };
        Ok(match spec {
            StructureSpec::Solo { solver } => Structure::new()
                .with_node(self.carrying_solver(
                    &components,
                    SOLVER_NODE,
                    solver,
                    false,
                    recorded,
                )?)
                .with_node(collector)
                .with_edge(outcomes_edge(SOLVER_NODE, COLLECTOR_NODE)),
            StructureSpec::SolverReviewer { solver, .. } => {
                let (prompt, verdict) = self.reviewer.as_ref().ok_or(ShapeError::NoPrompt {
                    role: "reviewer",
                    word: "reviewer",
                })?;
                let props = self.caller(&models[REVIEWER_NODE], self.settings.clone())?;
                let reviewer = role_node(
                    &components,
                    REVIEWER_NODE,
                    REVIEWER,
                    &reviewer_version(prompt, *verdict),
                    &props,
                )
                .expect("the reviewer is registered under its prompt");
                Structure::new()
                    .with_node(self.carrying_solver(
                        &components,
                        SOLVER_NODE,
                        solver,
                        false,
                        recorded,
                    )?)
                    .with_node(reviewer)
                    .with_node(collector)
                    .with_edge(
                        EdgeSpec::new(SOLVER_NODE, REVIEWER_NODE, "drafts").carrying([ANSWER]),
                    )
                    .with_edge(unanswered(SOLVER_NODE))
                    // A reviewer's outcome is an answer, or word that
                    // its call failed: a review that cannot be read
                    // leaves the draft as the answer.
                    .with_edge(
                        EdgeSpec::new(REVIEWER_NODE, COLLECTOR_NODE, "outcomes")
                            .carrying([ANSWER, NO_ANSWER]),
                    )
            }
            StructureSpec::SolverGate { solver } => {
                let image = self.gate_image.clone().ok_or(ShapeError::NotOneImage(0))?;
                let gate = role_node(
                    &components,
                    GATE_NODE,
                    GATE,
                    &gate_version(),
                    &GateProps::new(image),
                )
                .expect("the gate is registered");
                Structure::new()
                    .with_node(
                        self.carrying_solver(&components, SOLVER_NODE, solver, true, recorded)?
                            .with_queue_limit(WAY_BACK_ROOM),
                    )
                    .with_node(gate.with_queue_limit(WAY_BACK_ROOM))
                    .with_node(collector)
                    .with_edge(EdgeSpec::new(SOLVER_NODE, GATE_NODE, "drafts").carrying([ANSWER]))
                    .with_edge(unanswered(SOLVER_NODE))
                    .with_edge(
                        EdgeSpec::new(GATE_NODE, COLLECTOR_NODE, "outcomes")
                            .carrying([ANSWER, NO_ANSWER]),
                    )
                    .with_edge(EdgeSpec::new(GATE_NODE, SOLVER_NODE, "back").carrying([RETURNED]))
            }
            StructureSpec::Selector { solvers, .. } => {
                if solvers.len() != SOLVERS_TO_SELECT_FROM {
                    return Err(ShapeError::NotThreeSolvers(solvers.len()));
                }
                let prompt = self.selector.as_ref().ok_or(ShapeError::NoPrompt {
                    role: "selector",
                    word: "selector",
                })?;
                let props = SelectorProps {
                    call: self.caller(&models[SELECTOR_NODE], self.settings.clone())?,
                    solvers: spec.solvers().into_iter().map(|(node, _)| node).collect(),
                };
                let selector = role_node(
                    &components,
                    SELECTOR_NODE,
                    SELECTOR,
                    &prompt.version(),
                    &props,
                )
                .expect("the selector is registered under its prompt");
                self.fan(&components, spec, selector, handed_in)?
            }
            StructureSpec::SelectingGate { solvers } => {
                if solvers.len() != SOLVERS_TO_SELECT_FROM {
                    return Err(ShapeError::NotThreeSolvers(solvers.len()));
                }
                let props = SelectingGateProps {
                    image: self.gate_image.clone().ok_or(ShapeError::NotOneImage(0))?,
                    limits: Limits::default(),
                    solvers: spec.solvers().into_iter().map(|(node, _)| node).collect(),
                };
                let taker = role_node(
                    &components,
                    SELECTING_GATE_NODE,
                    SELECTING_GATE,
                    &selecting_gate_version(),
                    &props,
                )
                .expect("the selecting gate is registered");
                self.fan(&components, spec, taker, handed_in)?
            }
            StructureSpec::FirstAnswer { .. } => {
                // `fan` refuses any number of solvers but three.
                let props = FirstAnswerProps {
                    solvers: spec.solvers().into_iter().map(|(node, _)| node).collect(),
                };
                let taker = role_node(
                    &components,
                    FIRST_ANSWER_NODE,
                    FIRST_ANSWER,
                    FIRST_ANSWER_VERSION,
                    &props,
                )
                .expect("the node that takes the first answer is registered");
                self.fan(&components, spec, taker, handed_in)?
            }
        })
    }
}

/// The changes that grow `recorded` into `wanted`: nodes added, a node
/// moved to another version of its component or given more room in its
/// queue, and edges taken away and put in.
///
/// Nothing is taken out of a recorded structure but an edge, and no
/// node's props are changed: the kernel has no operation for that, and
/// a solver that asked otherwise would not be the recorded one.
pub fn growth(recorded: &Structure, wanted: &Structure) -> Result<Changeset, ShapeError> {
    let cannot = |why: String| Err(ShapeError::CannotGrow(why));
    let mut ops = Vec::new();
    for id in recorded.nodes.keys() {
        if !wanted.nodes.contains_key(id) {
            return cannot(format!("it has a node `{id}` that the structure has not"));
        }
    }
    for (id, node) in &wanted.nodes {
        let Some(was) = recorded.nodes.get(id) else {
            ops.push(Op::AddNode { node: node.clone() });
            continue;
        };
        if was.component != node.component {
            return cannot(format!(
                "its node `{id}` is a {}, and the structure's is a {}",
                was.component, node.component
            ));
        }
        if was.props != node.props {
            return cannot(format!(
                "its node `{id}` has other props than the structure gives it"
            ));
        }
        if was.capacity != node.capacity {
            return cannot(format!(
                "its node `{id}` has {} seats, and the structure's has {}",
                was.capacity, node.capacity
            ));
        }
        if was.version != node.version {
            ops.push(Op::ChangeVersion {
                id: id.clone(),
                version: node.version.clone(),
                contract: node.contract.clone(),
                judge: node.judge,
            });
        }
        if was.queue_limit != node.queue_limit {
            ops.push(Op::SetQueueLimit {
                id: id.clone(),
                limit: node.queue_limit,
            });
        }
    }
    let same = |one: &EdgeSpec, other: &EdgeSpec| {
        (&one.source, &one.target, &one.kind) == (&other.source, &other.target, &other.kind)
    };
    for edge in &recorded.edges {
        match wanted.edges.iter().find(|other| same(edge, other)) {
            None => ops.push(Op::RemoveEdge { edge: edge.clone() }),
            Some(other) if other.carries != edge.carries => {
                return cannot(format!(
                    "its edge from `{}` to `{}` carries other messages than the structure's of the same name",
                    edge.source, edge.target
                ));
            }
            Some(_) => {}
        }
    }
    for edge in &wanted.edges {
        if !recorded.edges.iter().any(|other| same(edge, other)) {
            ops.push(Op::AddEdge { edge: edge.clone() });
        }
    }
    Ok(Changeset { ops })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::review::review_prompt;
    use crate::solver::{DRAFT_SLOT, ERROR_SLOT, TASK_SLOT};

    fn settings() -> Sampling {
        Sampling {
            temperature: 0.0,
            top_p: 1.0,
            max_tokens: 64,
            stop: Vec::new(),
            frequency_penalty: 0.0,
            presence_penalty: 0.0,
            reasoning_effort: "none".into(),
            context_length: 4096,
        }
    }

    fn parts() -> Parts {
        let model = |name: &str, thinking: Option<&str>| {
            (
                name.to_owned(),
                ModelRoom {
                    identity: ModelIdentity::named(name),
                    thinking: thinking.map(str::to_owned),
                },
            )
        };
        Parts {
            models: [
                model("thinks", Some("medium")),
                model("plans", None),
                model("third", None),
            ]
            .into(),
            prompt: Prompt::new("plain", "Solve:\n{task}").unwrap(),
            plan_first: Some(Prompt::new("plan", "Plan, then solve:\n{task}").unwrap()),
            second_try: Some(
                Prompt::with_slots(
                    "again",
                    "{task}\n{draft}\n{error}",
                    &[TASK_SLOT, DRAFT_SLOT, ERROR_SLOT],
                )
                .unwrap(),
            ),
            reviewer: Some((
                review_prompt("review", None, "{task}\n{draft}").unwrap(),
                ReadsVerdict::LastLine,
            )),
            selector: Some(
                SelectorPrompt::new("pick", None, "{task}\n{answers}", "{n}: {answer}\n").unwrap(),
            ),
            settings: settings(),
            plan_cap: Some(256),
            think_cap: Some(512),
            attempts: 1,
            retry_wait_ms: 0,
            call_limit_ms: 60_000,
            gate_image: Some("python@sha256:0".into()),
        }
    }

    fn props(structure: &Structure, node: &str) -> SolverProps {
        serde_json::from_value(structure.nodes[node].props.clone()).unwrap()
    }

    fn edges(structure: &Structure) -> Vec<(String, String, String)> {
        structure
            .edges
            .iter()
            .map(|edge| {
                (
                    edge.source.clone(),
                    edge.target.clone(),
                    edge.carries.iter().cloned().collect::<Vec<_>>().join("+"),
                )
            })
            .collect()
    }

    fn edge(from: &str, to: &str, carries: &str) -> (String, String, String) {
        (from.to_owned(), to.to_owned(), carries.to_owned())
    }

    #[test]
    fn a_plan_states_a_structure_by_its_kind_and_the_model_of_each_node() {
        let spec: StructureSpec = serde_json::from_value(serde_json::json!({
            "kind": "solver_reviewer",
            "solver": {"model": "plans"},
            "reviewer": {"model": "thinks"},
        }))
        .unwrap();
        assert_eq!(
            spec.models(),
            [
                ("reviewer".to_owned(), "thinks".to_owned()),
                ("solver".to_owned(), "plans".to_owned())
            ]
            .into()
        );
        // A node that is no solver has the solver's model where the
        // plan names none.
        let same: StructureSpec = serde_json::from_value(serde_json::json!({
            "kind": "solver_reviewer",
            "solver": {"model": "plans"},
        }))
        .unwrap();
        assert_eq!(same.models()["reviewer"], "plans");
        let three: StructureSpec = serde_json::from_value(serde_json::json!({
            "kind": "selector",
            "solvers": [{"model": "thinks"}, {"model": "plans"}, {"model": "third"}],
        }))
        .unwrap();
        assert_eq!(three.entry(), "desk");
        assert_eq!(three.models()["solver-2"], "plans");
        assert_eq!(three.models()["selector"], "thinks");
        // A word a structure has no use for is refused.
        assert!(serde_json::from_value::<StructureSpec>(serde_json::json!({
            "kind": "solo",
            "solver": {"model": "plans"},
            "reviewer": {},
        }))
        .is_err());
        assert!(serde_json::from_value::<StructureSpec>(
            serde_json::json!({"kind": "committee", "solver": {"model": "plans"}})
        )
        .is_err());
    }

    #[test]
    fn a_solo_structure_is_a_solver_that_carries_its_task_and_a_collector() {
        let parts = parts();
        let solo = parts
            .build(
                &StructureSpec::Solo {
                    solver: SolverSpec::plain("plans"),
                },
                None,
            )
            .unwrap();
        assert_eq!(solo.nodes.keys().collect::<Vec<_>>(), ["answers", "solver"]);
        assert_eq!(
            solo.nodes["solver"].version,
            carrying_version(&parts.prompt, None)
        );
        assert_eq!(props(&solo, "solver").settings, settings());
        // The first two experiments keep the solver they always had.
        let bare = parts.bare("plans").unwrap();
        assert_eq!(bare.nodes["solver"].version, parts.prompt.version());
        assert_ne!(bare.digest(), solo.digest());
        assert_eq!(edges(&bare), edges(&solo));
    }

    #[test]
    fn more_room_is_a_plan_first_under_one_cap_or_thinking_under_another() {
        let parts = parts();
        let roomy = |model: &str, room: Room| {
            parts.build(
                &StructureSpec::Solo {
                    solver: SolverSpec::with_room(model, room),
                },
                None,
            )
        };
        // Told to plan: the prompt that asks for a plan, under the cap
        // for planning, with thinking as the plan has it. Any model can
        // be told to, one that can think among them.
        for model in ["plans", "thinks"] {
            let planned = roomy(model, Room::Plan).unwrap();
            assert_eq!(
                planned.nodes["solver"].version,
                carrying_version(parts.plan_first.as_ref().unwrap(), None),
                "{model}"
            );
            let settings_of = props(&planned, "solver").settings;
            assert_eq!(
                (
                    settings_of.max_tokens,
                    settings_of.reasoning_effort.as_str()
                ),
                (256, "none"),
                "{model}"
            );
            // Nothing else of the settings is another.
            assert_eq!(
                Sampling {
                    max_tokens: 64,
                    ..settings_of
                },
                settings()
            );
        }
        // Allowed to think: the solver's own prompt, the model's own
        // word for thinking, under the cap for thinking.
        let thinks = roomy("thinks", Room::Think).unwrap();
        assert_eq!(
            thinks.nodes["solver"].version,
            carrying_version(&parts.prompt, None)
        );
        let settings_of = props(&thinks, "solver").settings;
        assert_eq!(
            (
                settings_of.max_tokens,
                settings_of.reasoning_effort.as_str()
            ),
            (512, "medium")
        );
        // A model the plan gives no word to think by cannot be allowed
        // to.
        assert_eq!(
            roomy("plans", Room::Think),
            Err(ShapeError::CannotThink("plans".into()))
        );
        // With no cap stated for the kind of room, or no prompt that
        // asks for a plan, there is none to give.
        let mut capless = parts.clone();
        capless.plan_cap = None;
        let spec = StructureSpec::Solo {
            solver: SolverSpec::with_room("plans", Room::Plan),
        };
        assert_eq!(capless.build(&spec, None), Err(ShapeError::NoCap("plan")));
        // The other cap does not stand in for it.
        assert!(capless.think_cap.is_some());
        let mut thinkless = parts.clone();
        thinkless.think_cap = None;
        assert_eq!(
            thinkless.build(
                &StructureSpec::Solo {
                    solver: SolverSpec::with_room("thinks", Room::Think),
                },
                None
            ),
            Err(ShapeError::NoCap("think"))
        );
        let mut planless = parts.clone();
        planless.plan_first = None;
        assert!(matches!(
            planless.build(&spec, None),
            Err(ShapeError::NoPrompt {
                word: "plan_first",
                ..
            })
        ));
        // A plan states the kind by a word, and a solver with none has
        // none written out.
        assert_eq!(
            serde_json::to_value(SolverSpec::with_room("m", Room::Plan)).unwrap(),
            serde_json::json!({"model": "m", "room": "plan"})
        );
        assert_eq!(
            serde_json::to_value(SolverSpec::plain("m")).unwrap(),
            serde_json::json!({"model": "m"})
        );
        assert_eq!(
            serde_json::from_value::<SolverSpec>(
                serde_json::json!({"model": "m", "room": "think"})
            )
            .unwrap(),
            SolverSpec::with_room("m", Room::Think)
        );
    }

    #[test]
    fn a_reviewer_is_shown_drafts_and_what_is_no_draft_goes_past_it() {
        let parts = parts();
        let structure = parts
            .build(
                &StructureSpec::SolverReviewer {
                    solver: SolverSpec::plain("plans"),
                    reviewer: CallerSpec {
                        model: Some("thinks".into()),
                    },
                },
                None,
            )
            .unwrap();
        assert_eq!(
            edges(&structure),
            [
                edge("reviewer", "answers", "answer+no_answer"),
                edge("solver", "answers", "no_answer+unusable"),
                edge("solver", "reviewer", "answer"),
            ]
        );
        // Each node asks the model the plan gives it.
        assert_eq!(props(&structure, "solver").model.name, "plans");
        assert_eq!(props(&structure, "reviewer").model.name, "thinks");
        assert_eq!(
            structure.nodes["reviewer"].version,
            reviewer_version(&parts.reviewer.as_ref().unwrap().0, ReadsVerdict::LastLine)
        );
        let mut without = parts.clone();
        without.reviewer = None;
        assert!(matches!(
            without.build(
                &StructureSpec::SolverReviewer {
                    solver: SolverSpec::plain("plans"),
                    reviewer: CallerSpec::default(),
                },
                None
            ),
            Err(ShapeError::NoPrompt {
                word: "reviewer",
                ..
            })
        ));
    }

    #[test]
    fn a_gate_has_a_way_back_and_both_ends_of_it_have_room() {
        let parts = parts();
        let spec = StructureSpec::SolverGate {
            solver: SolverSpec::plain("plans"),
        };
        let structure = parts.build(&spec, None).unwrap();
        assert!(spec.has_a_way_back());
        assert_eq!(
            edges(&structure),
            [
                edge("gate", "answers", "answer+no_answer"),
                edge("gate", "solver", "returned"),
                edge("solver", "answers", "no_answer+unusable"),
                edge("solver", "gate", "answer"),
            ]
        );
        assert_eq!(structure.nodes["solver"].queue_limit, WAY_BACK_ROOM);
        assert_eq!(structure.nodes["gate"].queue_limit, WAY_BACK_ROOM);
        // Each task is in each queue twice at most.
        assert!(MOST_TASKS_ON_A_WAY_BACK * 2 <= WAY_BACK_ROOM as usize);
        // The solver is the one that can be handed a draft back.
        assert_eq!(
            structure.nodes["solver"].version,
            carrying_version(&parts.prompt, parts.second_try.as_ref())
        );
        assert!(structure.nodes["solver"]
            .contract
            .accepts
            .contains(RETURNED));
        // The gate checks in the image it was given, under the judge's
        // limits.
        let gate: GateProps =
            serde_json::from_value(structure.nodes["gate"].props.clone()).unwrap();
        assert_eq!(gate, GateProps::new("python@sha256:0"));
        let mut imageless = parts.clone();
        imageless.gate_image = None;
        assert_eq!(
            imageless.build(&spec, None),
            Err(ShapeError::NotOneImage(0))
        );
        let mut promptless = parts.clone();
        promptless.second_try = None;
        assert!(matches!(
            promptless.build(&spec, None),
            Err(ShapeError::NoPrompt {
                word: "second_try",
                ..
            })
        ));
    }

    #[test]
    fn a_selector_has_a_desk_three_solvers_and_knows_them_in_order() {
        let parts = parts();
        let spec = StructureSpec::Selector {
            solvers: vec![
                SolverSpec::plain("thinks"),
                SolverSpec::plain("plans"),
                SolverSpec::plain("third"),
            ],
            selector: CallerSpec {
                model: Some("third".into()),
            },
        };
        let structure = parts.build(&spec, None).unwrap();
        assert_eq!(
            structure.nodes.keys().collect::<Vec<_>>(),
            ["answers", "desk", "selector", "solver-1", "solver-2", "solver-3"]
        );
        let selector: SelectorProps =
            serde_json::from_value(structure.nodes["selector"].props.clone()).unwrap();
        assert_eq!(selector.solvers, ["solver-1", "solver-2", "solver-3"]);
        assert_eq!(selector.call.model.name, "third");
        assert_eq!(props(&structure, "solver-2").model.name, "plans");
        assert!(edges(&structure).contains(&edge("desk", "solver-3", "task")));
        assert!(edges(&structure).contains(&edge(
            "solver-1",
            "selector",
            "answer+no_answer+unusable"
        )));
        // Three, and no other number.
        let StructureSpec::Selector {
            mut solvers,
            selector,
        } = spec
        else {
            unreachable!()
        };
        solvers.pop();
        assert_eq!(
            parts.build(&StructureSpec::Selector { solvers, selector }, None),
            Err(ShapeError::NotThreeSolvers(2))
        );
    }

    fn three() -> Vec<SolverSpec> {
        vec![
            SolverSpec::plain("thinks"),
            SolverSpec::plain("plans"),
            SolverSpec::plain("third"),
        ]
    }

    #[test]
    fn a_selecting_gate_has_a_desk_three_solvers_and_no_model_of_its_own() {
        let parts = parts();
        let spec = StructureSpec::SelectingGate { solvers: three() };
        assert_eq!(spec.entry(), "desk");
        assert!(spec.begins_with_a_desk() && spec.checks_by_code());
        assert!(!spec.has_a_way_back());
        // The only nodes that ask a model are its solvers.
        assert_eq!(
            spec.models().into_keys().collect::<Vec<_>>(),
            ["solver-1", "solver-2", "solver-3"]
        );
        assert_eq!(spec.with_solver_model("plans"), None);
        let structure = parts.build(&spec, None).unwrap();
        assert_eq!(
            structure.nodes.keys().collect::<Vec<_>>(),
            [
                "answers",
                "desk",
                "selecting-gate",
                "solver-1",
                "solver-2",
                "solver-3"
            ]
        );
        let taker = &structure.nodes["selecting-gate"];
        assert_eq!(taker.component, SELECTING_GATE);
        assert_eq!(taker.version, selecting_gate_version());
        // It checks in the image it was given, under the judge's
        // limits, and knows its solvers in order.
        assert_eq!(
            serde_json::from_value::<SelectingGateProps>(taker.props.clone()).unwrap(),
            SelectingGateProps {
                image: "python@sha256:0".into(),
                limits: Limits::default(),
                solvers: vec!["solver-1".into(), "solver-2".into(), "solver-3".into()],
            }
        );
        assert_eq!(props(&structure, "solver-2").model.name, "plans");
        assert_eq!(
            edges(&structure),
            [
                edge("desk", "solver-1", "task"),
                edge("desk", "solver-2", "task"),
                edge("desk", "solver-3", "task"),
                edge("selecting-gate", "answers", "answer+no_answer+unusable"),
                edge("solver-1", "selecting-gate", "answer+no_answer+unusable"),
                edge("solver-2", "selecting-gate", "answer+no_answer+unusable"),
                edge("solver-3", "selecting-gate", "answer+no_answer+unusable"),
            ]
        );
        // Three, and no other number. And an image to check in.
        let mut two = three();
        two.pop();
        assert_eq!(
            parts.build(&StructureSpec::SelectingGate { solvers: two }, None),
            Err(ShapeError::NotThreeSolvers(2))
        );
        let mut imageless = parts.clone();
        imageless.gate_image = None;
        assert_eq!(
            imageless.build(&spec, None),
            Err(ShapeError::NotOneImage(0))
        );
        // The other structures neither begin with a desk nor, but for
        // the gate's, check by code.
        let solo = StructureSpec::Solo {
            solver: SolverSpec::plain("plans"),
        };
        assert!(!solo.begins_with_a_desk() && !solo.checks_by_code());
        let gated = StructureSpec::SolverGate {
            solver: SolverSpec::plain("plans"),
        };
        assert!(!gated.begins_with_a_desk() && gated.checks_by_code());
        let selector = StructureSpec::Selector {
            solvers: three(),
            selector: CallerSpec::default(),
        };
        assert!(selector.begins_with_a_desk() && !selector.checks_by_code());
    }

    fn handed_in() -> Vec<RecordedProps> {
        ["thinks", "plans", "third"]
            .iter()
            .enumerate()
            .map(|(at, model)| RecordedProps {
                experiment: format!("solo-{at}"),
                store: format!("model-0-{model}"),
                model: ModelIdentity::named(*model),
                answers: crate::selecting::HandedInAs::AsRecorded,
                left_out: false,
            })
            .collect()
    }

    #[test]
    fn a_first_answer_structure_is_a_selecting_gates_with_a_taker_that_checks_nothing() {
        let parts = parts();
        let spec = StructureSpec::FirstAnswer { solvers: three() };
        assert_eq!(spec.entry(), "desk");
        assert!(spec.begins_with_a_desk());
        assert!(!spec.checks_by_code() && !spec.has_a_way_back());
        // The only nodes that ask a model are its solvers.
        assert_eq!(
            spec.models().into_keys().collect::<Vec<_>>(),
            ["solver-1", "solver-2", "solver-3"]
        );
        assert_eq!(spec.with_solver_model("plans"), None);
        // A plan names it by its kind, and is read back as it.
        let stated = serde_json::to_value(&spec).unwrap();
        assert_eq!(stated["kind"], FIRST_ANSWER_KIND);
        assert_eq!(
            serde_json::from_value::<StructureSpec>(stated).unwrap(),
            spec
        );
        let structure = parts.build(&spec, None).unwrap();
        assert_eq!(
            structure.nodes.keys().collect::<Vec<_>>(),
            [
                "answers",
                "desk",
                "first-answer",
                "solver-1",
                "solver-2",
                "solver-3"
            ]
        );
        let taker = &structure.nodes[FIRST_ANSWER_NODE];
        assert_eq!(taker.component, FIRST_ANSWER);
        assert_eq!(taker.version, FIRST_ANSWER_VERSION);
        // It knows its solvers in order, and nothing else: no image and
        // no limits, for it checks nothing.
        assert_eq!(
            taker.props,
            serde_json::json!({ "solvers": ["solver-1", "solver-2", "solver-3"] })
        );
        // The edges of a selecting gate's structure, with the taker in
        // the gate's place.
        assert_eq!(
            edges(&structure),
            [
                edge("desk", "solver-1", "task"),
                edge("desk", "solver-2", "task"),
                edge("desk", "solver-3", "task"),
                edge("first-answer", "answers", "answer+no_answer+unusable"),
                edge("solver-1", "first-answer", "answer+no_answer+unusable"),
                edge("solver-2", "first-answer", "answer+no_answer+unusable"),
                edge("solver-3", "first-answer", "answer+no_answer+unusable"),
            ]
        );
        let gate = parts
            .build(&StructureSpec::SelectingGate { solvers: three() }, None)
            .unwrap();
        let in_the_gates_place: Vec<(String, String, String)> = edges(&gate)
            .into_iter()
            .map(|(from, to, carries)| {
                let named = |node: String| {
                    if node == SELECTING_GATE_NODE {
                        FIRST_ANSWER_NODE.to_owned()
                    } else {
                        node
                    }
                };
                (named(from), named(to), carries)
            })
            .collect();
        let mut sorted = in_the_gates_place;
        sorted.sort();
        assert_eq!(edges(&structure), sorted);
        // Three, and no other number. It needs no image to check in.
        let mut two = three();
        two.pop();
        assert_eq!(
            parts.build(&StructureSpec::FirstAnswer { solvers: two }, None),
            Err(ShapeError::NotThreeSolvers(2))
        );
        let mut imageless = parts.clone();
        imageless.gate_image = None;
        assert!(imageless.build(&spec, None).is_ok());
        // Recorded answers are handed in to it as to a selecting gate,
        // and a node whose store is left out says so in its props.
        let mut of = handed_in();
        of[1].left_out = true;
        let handed = parts.build_handed_in(&spec, &of).unwrap();
        assert_eq!(handed.nodes["solver-2"].component, RECORDED);
        assert_eq!(handed.nodes["solver-2"].props["left_out"], true);
        assert!(handed.nodes["solver-1"].props.get("left_out").is_none());
        assert_eq!(
            handed.nodes[FIRST_ANSWER_NODE],
            structure.nodes[FIRST_ANSWER_NODE]
        );
    }

    #[test]
    fn where_answers_are_handed_in_a_node_that_asks_nothing_stands_in_each_solvers_place() {
        let parts = parts();
        let shapes = [
            StructureSpec::SelectingGate { solvers: three() },
            StructureSpec::Selector {
                solvers: three(),
                selector: CallerSpec {
                    model: Some("third".into()),
                },
            },
        ];
        for spec in shapes {
            let asked = parts.build(&spec, None).unwrap();
            let handed = parts.build_handed_in(&spec, &handed_in()).unwrap();
            // The same nodes and the same edges: the three solvers are
            // other nodes, and nothing else is.
            assert_eq!(
                handed.nodes.keys().collect::<Vec<_>>(),
                asked.nodes.keys().collect::<Vec<_>>()
            );
            assert_eq!(edges(&handed), edges(&asked));
            for (id, node) in &handed.nodes {
                if !id.starts_with("solver-") {
                    assert_eq!(node, &asked.nodes[id], "{id}");
                    continue;
                }
                assert_eq!(node.component, RECORDED, "{id}");
                assert_eq!(node.version, RECORDED_VERSION, "{id}");
                // It takes a task and emits an outcome, and takes no
                // reply of a model's: there is none it could ask for.
                assert!(node.contract.accepts.contains(TASK), "{id}");
                assert!(!node.contract.accepts.contains("model.answer"), "{id}");
            }
            // Each says whose answers it hands in, in the order the
            // structure names its solvers.
            assert_eq!(
                serde_json::from_value::<RecordedProps>(handed.nodes["solver-2"].props.clone())
                    .unwrap(),
                handed_in()[1]
            );
            assert_ne!(handed.digest().0, asked.digest().0);
        }
        let gate = StructureSpec::SelectingGate { solvers: three() };
        // One store for each solver.
        assert_eq!(
            parts.build_handed_in(&gate, &handed_in()[..2]),
            Err(ShapeError::NotOneForEachSolver {
                solvers: 3,
                handed_in: 2
            })
        );
        // Only where a desk hands the task to several solvers.
        for one_solver in [
            StructureSpec::Solo {
                solver: SolverSpec::plain("plans"),
            },
            StructureSpec::SolverGate {
                solver: SolverSpec::plain("plans"),
            },
            StructureSpec::SolverReviewer {
                solver: SolverSpec::plain("plans"),
                reviewer: CallerSpec::default(),
            },
        ] {
            assert_eq!(
                parts.build_handed_in(&one_solver, &handed_in()[..1]),
                Err(ShapeError::NoDeskToHandIn)
            );
        }
        // An answer that was recorded cannot be given more room.
        let mut roomy = three();
        roomy[1] = SolverSpec::with_room("plans", Room::Plan);
        assert_eq!(
            parts.build_handed_in(
                &StructureSpec::SelectingGate { solvers: roomy },
                &handed_in()
            ),
            Err(ShapeError::RoomForARecordedAnswer)
        );
        // A selecting gate with its answers handed in needs no model of
        // the plan's at all, and a selector needs its own.
        let mut modelless = parts.clone();
        modelless.models.clear();
        assert!(modelless.build_handed_in(&gate, &handed_in()).is_ok());
        assert_eq!(
            modelless.build(&gate, None),
            Err(ShapeError::NoSuchModel("thinks".into()))
        );
    }

    #[test]
    fn a_structure_that_names_a_model_the_plan_has_not_is_refused() {
        assert_eq!(
            parts().build(
                &StructureSpec::Solo {
                    solver: SolverSpec::plain("unknown"),
                },
                None
            ),
            Err(ShapeError::NoSuchModel("unknown".into()))
        );
    }

    #[test]
    fn a_recorded_solo_store_is_grown_by_adding_nodes_and_moving_its_solver_on() {
        let parts = parts();
        let recorded = parts.bare("plans").unwrap();
        let solver = &recorded.nodes["solver"];
        // A reviewer: the solver is moved to the version that carries
        // its task, its one edge is taken away, and three are put in.
        let wanted = parts
            .build(
                &StructureSpec::SolverReviewer {
                    solver: SolverSpec::plain("plans"),
                    reviewer: CallerSpec::default(),
                },
                Some(solver),
            )
            .unwrap();
        let changes = growth(&recorded, &wanted).unwrap();
        let said: Vec<String> = changes
            .ops
            .iter()
            .map(|op| match op {
                Op::AddNode { node } => format!("add {}", node.id),
                Op::ChangeVersion { id, version, .. } => format!("move {id} to {version}"),
                Op::SetQueueLimit { id, limit } => format!("room {id} {limit}"),
                Op::RemoveEdge { edge } => format!("cut {}>{}", edge.source, edge.target),
                Op::AddEdge { edge } => format!("join {}>{}", edge.source, edge.target),
                other => format!("{other:?}"),
            })
            .collect();
        assert_eq!(
            said,
            [
                "add reviewer".to_owned(),
                format!("move solver to {}", carrying_version(&parts.prompt, None)),
                "cut solver>answers".to_owned(),
                "join reviewer>answers".to_owned(),
                "join solver>answers".to_owned(),
                "join solver>reviewer".to_owned(),
            ]
        );
        // The changes applied to the recorded structure give the one
        // that was wanted.
        let planned = graphreact_kernel::plan(&recorded, 0, &changes);
        assert!(planned.is_ok(), "{:?}", planned.errors);
        assert_eq!(planned.warnings, Vec::new());
        assert_eq!(planned.target.digest(), wanted.digest());
        // A gate: the solver is given room as well, for the way back.
        let gated = parts
            .build(
                &StructureSpec::SolverGate {
                    solver: SolverSpec::plain("plans"),
                },
                Some(solver),
            )
            .unwrap();
        let changes = growth(&recorded, &gated).unwrap();
        assert!(changes.ops.contains(&Op::SetQueueLimit {
            id: "solver".into(),
            limit: WAY_BACK_ROOM
        }));
        let planned = graphreact_kernel::plan(&recorded, 0, &changes);
        assert!(planned.is_ok(), "{:?}", planned.errors);
        assert_eq!(planned.warnings, Vec::new());
        assert_eq!(planned.target.digest(), gated.digest());
        // Grown into what it already is, there is nothing to change.
        assert_eq!(growth(&wanted, &wanted).unwrap().ops, Vec::new());
    }

    #[test]
    fn a_grown_solver_asks_what_the_recorded_one_asked_whatever_the_plan_now_says() {
        let parts = parts();
        let recorded = parts.bare("plans").unwrap();
        // The plan has since been given other settings and another
        // model for its solver.
        let mut changed = parts.clone();
        changed.settings.temperature = 0.8;
        changed.attempts = 3;
        let wanted = changed
            .build(
                &StructureSpec::SolverReviewer {
                    solver: SolverSpec::plain("third"),
                    reviewer: CallerSpec::default(),
                },
                Some(&recorded.nodes["solver"]),
            )
            .unwrap();
        assert_eq!(wanted.nodes["solver"].props, recorded.nodes["solver"].props);
        // The reviewer is the plan's.
        assert!((props(&wanted, "reviewer").settings.temperature - 0.8).abs() < f64::EPSILON);
        assert!(growth(&recorded, &wanted).is_ok());
    }

    #[test]
    fn a_recorded_store_that_is_not_part_of_the_structure_cannot_be_grown_into_it() {
        let parts = parts();
        let recorded = parts.bare("plans").unwrap();
        let three = parts
            .build(
                &StructureSpec::Selector {
                    solvers: vec![
                        SolverSpec::plain("thinks"),
                        SolverSpec::plain("plans"),
                        SolverSpec::plain("third"),
                    ],
                    selector: CallerSpec::default(),
                },
                None,
            )
            .unwrap();
        // The recorded solver is no node of a selector's structure.
        let Err(ShapeError::CannotGrow(why)) = growth(&recorded, &three) else {
            panic!("a solo store was grown into a selector's structure");
        };
        assert!(why.contains("`solver`"), "{why}");
        // A solver under other props is not the recorded one.
        let other = parts
            .build(
                &StructureSpec::SolverReviewer {
                    solver: SolverSpec::plain("thinks"),
                    reviewer: CallerSpec::default(),
                },
                None,
            )
            .unwrap();
        let Err(ShapeError::CannotGrow(why)) = growth(&recorded, &other) else {
            panic!("a solver under other props was taken for the recorded one");
        };
        assert!(why.contains("props"), "{why}");
    }
}
