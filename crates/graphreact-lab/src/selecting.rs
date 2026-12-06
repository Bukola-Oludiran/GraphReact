//! The selecting gate: a node that is handed the answers several
//! solvers gave to a task and takes one of them by code, with no model.
//! And the node that hands in an answer recorded elsewhere.
//!
//! A selecting gate takes an outcome from each solver its props name,
//! and keeps them in the node's state, under the run, until the last is
//! in, as a selector does. It puts the answers that can be used in the
//! order a selector shows them in: each text once, in the order its
//! props name their solvers, turned by the task. Then it puts them to
//! the gate's check one at a time, in that order, and takes the first
//! that passes. If none passes it takes the first of them all.
//!
//! - With one answer there is nothing to choose between, and no check
//!   is made: that answer would be taken whether it passed or not.
//! - With none, the outcome is unusable, and no check is made.
//! - A check that could not be made is a call that gave no answer.
//!
//! The check is the gate's own, [`crate::gate`]: that a draft parses,
//! that it defines the function the task names, and that it passes every
//! example the task itself shows. It is handed the task's text and one
//! answer, and nothing else. One check is asked for in an activation.
//! Its verdict comes back as a message, and the next is asked for then.
//!
//! The outcome says how far the order was turned, which solvers'
//! answers stood in which order, what each check that was made found,
//! and whether the answer taken had passed.
//!
//! A node that hands in a recorded answer, [`recorded`], stands where a
//! solver would. It asks nothing. The host puts, in the message that
//! sends a task in, the outcome a solver gave to that task in another
//! store, for each such node by its name, and the node emits its own as
//! a solver would have: with the task, as a first try. A node whose
//! store a plan leaves out is handed word that it gave no answer, and
//! emits that: its place in the order is kept, and nothing of it is
//! tried or taken.
//!
//! A node that takes the first answer, [`first_answer`], stands where a
//! selecting gate would, and makes no check. It waits for the same
//! outcomes, puts the answers in the same order, and takes the first.
//! It is what a selecting gate is set against to see what its checks
//! add.

use std::collections::BTreeMap;

use graphreact_kernel::{
    ActivationCtx, Component, Contract, EffectRequest, HandlerError, Incoming, NodeBehavior,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

use crate::chat::ModelIdentity;
use crate::gate::{
    script_digest, GateRequest, GateVerdict, CHECK, GATE_ADAPTER, GATE_CHECKED, GATE_FAILED,
    GATE_SCRIPT,
};
use crate::runner::hex;
use crate::select::answers_in_turn;
use crate::solver::{
    failure_of, props_of, task_of, TaskMessage, Why, ANSWER, NO_ANSWER, OUTCOMES, TASK, UNUSABLE,
};
use crate::task::Limits;

/// The component a selecting gate node names.
pub const SELECTING_GATE: &str = "SelectingGate";

/// The revision of the selecting gate: how it orders answers and what
/// it does with a verdict. It is part of the component's version, with
/// the gate's script.
pub const SELECTING_GATE_REVISION: &str = "selecting-gate/1";

/// The component a node that hands in a recorded answer names.
pub const RECORDED: &str = "Recorded";
/// Its one version.
pub const RECORDED_VERSION: &str = "1";
/// The word of a task's message under which the host puts the recorded
/// outcomes, each by the name of the node that is to hand it in.
pub const RECORDED_FIELD: &str = "recorded";
/// What is said of a store a plan leaves out: the kind of the outcome
/// its node is handed, and the word under which that outcome and what
/// the results say of it are marked.
pub const LEFT_OUT: &str = "left_out";

/// The component a node that takes the first answer names.
pub const FIRST_ANSWER: &str = "FirstAnswer";
/// Its one version.
pub const FIRST_ANSWER_VERSION: &str = "first-answer/1";
/// What its outcome says under `took`.
pub const THE_FIRST_SHOWN: &str = "the_first_shown";

/// The version of the selecting gate: made from its revision and the
/// gate's script.
#[must_use]
pub fn selecting_gate_version() -> String {
    let mut hash = Sha256::new();
    hash.update(SELECTING_GATE_REVISION.as_bytes());
    hash.update([0]);
    hash.update(GATE_SCRIPT.as_bytes());
    format!("selecting-gate-{}", &hex(&hash.finalize())[..12])
}

/// What a selecting gate node is told by its props: the image its
/// checks run in and their limits, as a gate is told, and which solvers
/// it waits for, in the order their answers are tried.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SelectingGateProps {
    /// The image, pinned by digest, as a task set names its own.
    pub image: String,
    pub limits: Limits,
    pub solvers: Vec<String>,
}

/// One solver's outcome, as a selecting gate keeps it until the rest
/// are in.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Got {
    message_type: String,
    payload: Value,
}

/// What a selecting gate keeps of a run.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
struct Kept {
    /// The outcomes that are in, by the solver that sent each.
    #[serde(default)]
    got: BTreeMap<String, Got>,
    /// Once the first check has been asked for: the answers, and the
    /// checks made of them so far.
    #[serde(default)]
    checking: Option<Checking>,
}

/// What a check found, as an outcome says it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Found {
    passed: bool,
    stage: String,
    examples: u64,
}

/// The answers to a task in the order they are tried, and the checks
/// made so far: of the first of them, one each.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Checking {
    task: TaskMessage,
    /// How far the order of the answers was turned.
    turn: usize,
    /// The answers in the order they are tried, each with the solver
    /// whose answer it is: the first to give that text, in that order.
    answers: Vec<(String, String)>,
    checked: Vec<Found>,
}

impl Checking {
    /// The check of the next answer that has had none.
    fn next(&self, props: &SelectingGateProps) -> GateRequest {
        GateRequest {
            image: props.image.clone(),
            script: script_digest(),
            limits: props.limits,
            prompt: self.task.prompt.clone(),
            draft: self.answers[self.checked.len()].1.clone(),
        }
    }

    /// The outcome that takes one of the answers. `passed` is whether
    /// the answer taken passed the check, where any check was made.
    fn taking(&self, chosen: usize, passed: Option<bool>) -> Value {
        let solvers: Vec<&str> = self
            .answers
            .iter()
            .map(|(solver, _)| solver.as_str())
            .collect();
        let checked: Vec<Value> = self
            .checked
            .iter()
            .enumerate()
            .map(|(at, found)| {
                json!({
                    "answer": at + 1,
                    "from": solvers[at],
                    "passed": found.passed,
                    "stage": found.stage,
                    "examples": found.examples,
                })
            })
            .collect();
        json!({
            "text": self.answers[chosen].1,
            "task": self.task,
            "chosen": chosen + 1,
            "chosen_from": solvers[chosen],
            "of": solvers.len(),
            "turn": self.turn,
            "shown": solvers,
            "checked": checked,
            "passed_the_gate": passed,
        })
    }
}

/// Ask for one check.
fn check(ctx: &mut ActivationCtx<'_>, request: GateRequest) -> Result<(), HandlerError> {
    ctx.effect(EffectRequest {
        key: CHECK.to_owned(),
        adapter: GATE_ADAPTER.to_owned(),
        operation: CHECK.to_owned(),
        input: serde_json::to_value(request).expect("valid JSON"),
        result_type: GATE_CHECKED.to_owned(),
        error_type: GATE_FAILED.to_owned(),
    })?;
    Ok(())
}

/// What the node keeps of the run in hand.
fn kept_of(ctx: &ActivationCtx<'_>, key: &str) -> Result<Kept, HandlerError> {
    match ctx.state(key).filter(|kept| !kept.is_null()) {
        Some(kept) => serde_json::from_value(kept.clone()).map_err(|error| {
            format!("the state of a node that takes an answer is not its own: {error}").into()
        }),
        None => Ok(Kept::default()),
    }
}

fn keep(ctx: &mut ActivationCtx<'_>, key: String, checking: Checking) {
    ctx.set_state(
        key,
        serde_json::to_value(Kept {
            got: BTreeMap::new(),
            checking: Some(checking),
        })
        .expect("valid JSON"),
    );
}

struct SelectingGate;

impl SelectingGate {
    /// Every solver has answered: take the one answer there is, or ask
    /// for the first check.
    fn decide(
        ctx: &mut ActivationCtx<'_>,
        props: &SelectingGateProps,
        key: String,
        got: &BTreeMap<String, Got>,
    ) -> Result<(), HandlerError> {
        let first = props
            .solvers
            .first()
            .and_then(|solver| got.get(solver))
            .ok_or("a selecting gate with no solver to wait for")?;
        let task = task_of(&first.payload)?;
        // An outcome that holds a text is an answer: the other two
        // kinds hold none.
        let (turn, answers) = answers_in_turn(&props.solvers, &task.task, |solver| {
            got.get(solver)
                .and_then(|got| got.payload.get("text"))
                .and_then(Value::as_str)
        });
        let checking = Checking {
            task,
            turn,
            answers,
            checked: Vec::new(),
        };
        match checking.answers.len() {
            0 => {
                ctx.set_state(key, Value::Null);
                ctx.emit(
                    UNUSABLE,
                    json!({
                        "why": Why::NoneUsable.as_str(),
                        "reply": "",
                        "finish_reason": "",
                        "task": checking.task,
                    }),
                )?;
            }
            1 => {
                ctx.set_state(key, Value::Null);
                ctx.emit(ANSWER, checking.taking(0, None))?;
            }
            _ => {
                let request = checking.next(props);
                keep(ctx, key, checking);
                check(ctx, request)?;
            }
        }
        Ok(())
    }
}

impl NodeBehavior for SelectingGate {
    fn handle(&self, ctx: &mut ActivationCtx<'_>, message: &Incoming) -> Result<(), HandlerError> {
        let key = format!("run/{}", message.run_id);
        match message.message_type.as_str() {
            GATE_CHECKED => {
                let props: SelectingGateProps = props_of(ctx, "selecting gate")?;
                let mut checking = kept_of(ctx, &key)?
                    .checking
                    .ok_or("a selecting gate was given a verdict and had asked for no check")?;
                let verdict: GateVerdict = serde_json::from_value(message.payload.clone())
                    .map_err(|error| format!("the check's result is not a verdict: {error}"))?;
                let passed = verdict.passed;
                checking.checked.push(Found {
                    passed,
                    stage: verdict.stage,
                    examples: verdict.examples,
                });
                if passed {
                    // The first that passes is taken, and the rest are
                    // not checked.
                    ctx.set_state(key, Value::Null);
                    ctx.emit(
                        ANSWER,
                        checking.taking(checking.checked.len() - 1, Some(true)),
                    )?;
                } else if checking.checked.len() < checking.answers.len() {
                    let request = checking.next(&props);
                    keep(ctx, key, checking);
                    check(ctx, request)?;
                } else {
                    // None passed: the first of them all.
                    ctx.set_state(key, Value::Null);
                    ctx.emit(ANSWER, checking.taking(0, Some(false)))?;
                }
            }
            GATE_FAILED => {
                let checking = kept_of(ctx, &key)?
                    .checking
                    .ok_or("a selecting gate's check failed and it had asked for none")?;
                ctx.set_state(key, Value::Null);
                let mut outcome = failure_of(message);
                outcome["task"] = serde_json::to_value(checking.task).expect("valid JSON");
                ctx.emit(NO_ANSWER, outcome)?;
            }
            outcome if OUTCOMES.contains(&outcome) => {
                let props: SelectingGateProps = props_of(ctx, "selecting gate")?;
                let mut kept = kept_of(ctx, &key)?;
                if kept.checking.is_some() {
                    return Err(format!(
                        "a selecting gate was sent an outcome by `{}` after every solver had answered",
                        message.from
                    )
                    .into());
                }
                kept.got.insert(
                    message.from.clone(),
                    Got {
                        message_type: message.message_type.clone(),
                        payload: message.payload.clone(),
                    },
                );
                if props
                    .solvers
                    .iter()
                    .all(|solver| kept.got.contains_key(solver))
                {
                    Self::decide(ctx, &props, key, &kept.got)?;
                } else {
                    ctx.set_state(key, serde_json::to_value(kept).expect("valid JSON"));
                }
            }
            other => {
                return Err(format!("a selecting gate has nothing to do with `{other}`").into())
            }
        }
        Ok(())
    }
}

/// The selecting gate.
///
/// Register it under [`SELECTING_GATE`]. Its version is
/// [`selecting_gate_version`]. Its checks are made by the gate's
/// adapter, [`crate::gate::GateAdapter`], which is to be registered
/// under [`GATE_ADAPTER`].
#[must_use]
pub fn selecting_gate() -> Component {
    let mut accepts = OUTCOMES.to_vec();
    accepts.extend([GATE_CHECKED, GATE_FAILED]);
    Component::new(
        Contract::new().accepts(accepts).emits(OUTCOMES),
        SelectingGate,
    )
    .version(selecting_gate_version())
}

/// What a node that takes the first answer is told by its props: which
/// solvers it waits for, in the order their answers stand in before a
/// task turns them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FirstAnswerProps {
    pub solvers: Vec<String>,
}

/// The outcome that takes the first of `answers`, which stand in the
/// order they are shown in. It says how far the order was turned and
/// whose answers stood in which order, as a selecting gate's does, and
/// that it took the first: no check was made, so it says nothing of
/// one.
fn taking_the_first(task: &TaskMessage, turn: usize, answers: &[(String, String)]) -> Value {
    let solvers: Vec<&str> = answers.iter().map(|(solver, _)| solver.as_str()).collect();
    json!({
        "text": answers[0].1,
        "task": task,
        "chosen": 1,
        "chosen_from": solvers[0],
        "of": solvers.len(),
        "turn": turn,
        "shown": solvers,
        "took": THE_FIRST_SHOWN,
    })
}

struct FirstAnswer;

impl NodeBehavior for FirstAnswer {
    fn handle(&self, ctx: &mut ActivationCtx<'_>, message: &Incoming) -> Result<(), HandlerError> {
        if !OUTCOMES.contains(&message.message_type.as_str()) {
            return Err(format!(
                "a node that takes the first answer has nothing to do with `{}`",
                message.message_type
            )
            .into());
        }
        let key = format!("run/{}", message.run_id);
        let props: FirstAnswerProps = props_of(ctx, "node that takes the first answer")?;
        let mut kept = kept_of(ctx, &key)?;
        kept.got.insert(
            message.from.clone(),
            Got {
                message_type: message.message_type.clone(),
                payload: message.payload.clone(),
            },
        );
        if !props
            .solvers
            .iter()
            .all(|solver| kept.got.contains_key(solver))
        {
            ctx.set_state(key, serde_json::to_value(kept).expect("valid JSON"));
            return Ok(());
        }
        let first = props
            .solvers
            .first()
            .and_then(|solver| kept.got.get(solver))
            .ok_or("a node that takes the first answer with no solver to wait for")?;
        let task = task_of(&first.payload)?;
        let (turn, answers) = answers_in_turn(&props.solvers, &task.task, |solver| {
            kept.got
                .get(solver)
                .and_then(|got| got.payload.get("text"))
                .and_then(Value::as_str)
        });
        ctx.set_state(key, Value::Null);
        if answers.is_empty() {
            ctx.emit(
                UNUSABLE,
                json!({
                    "why": Why::NoneUsable.as_str(),
                    "reply": "",
                    "finish_reason": "",
                    "task": task,
                }),
            )?;
        } else {
            ctx.emit(ANSWER, taking_the_first(&task, turn, &answers))?;
        }
        Ok(())
    }
}

/// The node that takes the first answer.
///
/// Register it under [`FIRST_ANSWER`]. Its version is
/// [`FIRST_ANSWER_VERSION`]. It asks nothing and checks nothing.
#[must_use]
pub fn first_answer() -> Component {
    Component::new(
        Contract::new().accepts(OUTCOMES).emits(OUTCOMES),
        FirstAnswer,
    )
    .version(FIRST_ANSWER_VERSION)
}

/// How a recorded answer is handed in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HandedInAs {
    /// As its store holds it.
    #[default]
    AsRecorded,
    /// Without the test code its model appended after its function, by
    /// the rule of [`crate::appended`]. What the nodes after it see,
    /// and what is judged, is the answer with that taken out.
    WithoutAppendedTests,
}

impl HandedInAs {
    /// Whether it is how a plan is taken to mean where it says nothing.
    #[allow(clippy::trivially_copy_pass_by_ref)]
    #[must_use]
    pub fn as_recorded(&self) -> bool {
        *self == Self::AsRecorded
    }

    /// The rule the answers are taken by, where they are not handed in
    /// as their stores hold them.
    #[must_use]
    pub fn rule(self) -> Option<&'static str> {
        match self {
            Self::AsRecorded => None,
            Self::WithoutAppendedTests => Some(crate::appended::APPENDED_RULE),
        }
    }
}

/// What a node that hands in a recorded answer is told by its props:
/// the experiment and the store the answer was recorded in, the model
/// that gave it, and how it is handed in where that is not as the
/// store holds it. The node asks nothing. Its props are in the
/// structure so that the structure says whose answers it was handed,
/// and how, and whose it was not: a node whose store the plan leaves
/// out says so.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecordedProps {
    pub experiment: String,
    pub store: String,
    pub model: ModelIdentity,
    #[serde(default, skip_serializing_if = "HandedInAs::as_recorded")]
    pub answers: HandedInAs,
    /// Whether the plan leaves the store out: nothing of it is handed
    /// in, and the node says of every task that it gave no answer.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub left_out: bool,
}

/// The outcome a task's message holds for a node, as a solver that
/// carries its task would have emitted it: its type, and its payload
/// with the task and the try.
///
/// The message holds, under [`RECORDED_FIELD`] and the node's name, the
/// type of the outcome under `outcome` and what it said under
/// `payload`.
pub fn handed_in(node: &str, message: &Value) -> Result<(String, Value), String> {
    let task: TaskMessage = serde_json::from_value(message.clone())
        .map_err(|error| format!("the message is not a task: {error}"))?;
    let handed = message
        .get(RECORDED_FIELD)
        .and_then(|recorded| recorded.get(node))
        .ok_or_else(|| {
            format!(
                "task `{}` was sent in with no recorded outcome for node `{node}`",
                task.task
            )
        })?;
    let what = handed
        .get("outcome")
        .and_then(Value::as_str)
        .filter(|what| OUTCOMES.contains(what))
        .ok_or_else(|| {
            format!(
                "what task `{}` holds for node `{node}` is of no kind an outcome is",
                task.task
            )
        })?;
    let mut payload = handed
        .get("payload")
        .filter(|payload| payload.is_object())
        .cloned()
        .ok_or_else(|| {
            format!(
                "the recorded outcome task `{}` holds for node `{node}` says nothing",
                task.task
            )
        })?;
    // The task as a solver carries it: its name and its text, and none
    // of what the host put beside them.
    payload["task"] = json!({ "task": task.task, "prompt": task.prompt });
    payload["try"] = json!(1);
    Ok((what.to_owned(), payload))
}

/// The node that hands in a recorded answer.
///
/// Register it under [`RECORDED`]. Its version is [`RECORDED_VERSION`].
#[must_use]
pub fn recorded() -> Component {
    Component::new(
        Contract::new().accepts([TASK]).emits(OUTCOMES),
        |ctx: &mut ActivationCtx<'_>, message: &Incoming| -> Result<(), HandlerError> {
            let (what, payload) = handed_in(ctx.node_id(), &message.payload)?;
            ctx.emit(&what, payload)?;
            Ok(())
        },
    )
    .version(RECORDED_VERSION)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn checking(answers: &[(&str, &str)], checked: &[bool]) -> Checking {
        Checking {
            task: TaskMessage {
                task: "set/one".into(),
                prompt: "Write `one()`.".into(),
                workspace: None,
            },
            turn: 1,
            answers: answers
                .iter()
                .map(|(solver, text)| ((*solver).to_owned(), (*text).to_owned()))
                .collect(),
            checked: checked
                .iter()
                .map(|passed| Found {
                    passed: *passed,
                    stage: if *passed { "passed" } else { "examples" }.to_owned(),
                    examples: 2,
                })
                .collect(),
        }
    }

    fn props() -> SelectingGateProps {
        SelectingGateProps {
            image: "python@sha256:0".into(),
            limits: Limits::default(),
            solvers: vec!["solver-1".into(), "solver-2".into(), "solver-3".into()],
        }
    }

    #[test]
    fn the_next_check_is_of_the_first_answer_that_has_had_none() {
        let answers = [("solver-2", "b = 2\n"), ("solver-3", "c = 3\n")];
        let first = checking(&answers, &[]).next(&props());
        assert_eq!(first.draft, "b = 2\n");
        assert_eq!(first.prompt, "Write `one()`.");
        assert_eq!(first.image, "python@sha256:0");
        assert_eq!(first.script, script_digest());
        assert_eq!(first.limits, Limits::default());
        let second = checking(&answers, &[false]).next(&props());
        assert_eq!(second.draft, "c = 3\n");
    }

    #[test]
    fn an_outcome_says_which_answer_was_taken_of_which_and_what_each_check_found() {
        let answers = [
            ("solver-2", "b = 2\n"),
            ("solver-3", "c = 3\n"),
            ("solver-1", "a = 1\n"),
        ];
        // The second passed, and the third was not checked.
        let taken = checking(&answers, &[false, true]).taking(1, Some(true));
        assert_eq!(
            taken,
            json!({
                "text": "c = 3\n",
                "task": { "task": "set/one", "prompt": "Write `one()`." },
                "chosen": 2,
                "chosen_from": "solver-3",
                "of": 3,
                "turn": 1,
                "shown": ["solver-2", "solver-3", "solver-1"],
                "checked": [
                    { "answer": 1, "from": "solver-2", "passed": false, "stage": "examples", "examples": 2 },
                    { "answer": 2, "from": "solver-3", "passed": true, "stage": "passed", "examples": 2 },
                ],
                "passed_the_gate": true,
            })
        );
        // None passed: the first of them all, and it is said that it
        // had not passed.
        let first = checking(&answers, &[false, false, false]).taking(0, Some(false));
        assert_eq!(first["text"], "b = 2\n");
        assert_eq!(first["chosen"], 1);
        assert_eq!(first["chosen_from"], "solver-2");
        assert_eq!(first["passed_the_gate"], false);
        assert_eq!(first["checked"].as_array().unwrap().len(), 3);
        // One answer alone is taken with no check, and nothing is said
        // of whether it would have passed.
        let alone = checking(&answers[..1], &[]).taking(0, None);
        assert_eq!(alone["of"], 1);
        assert_eq!(alone["checked"], json!([]));
        assert_eq!(alone["passed_the_gate"], Value::Null);
    }

    #[test]
    fn the_selecting_gates_version_turns_on_its_revision_and_the_gates_script() {
        let version = selecting_gate_version();
        assert!(version.starts_with("selecting-gate-"));
        assert_eq!(version.len(), "selecting-gate-".len() + 12);
        assert_eq!(selecting_gate().version, version);
        // It is no gate's version: the two are made from two revisions.
        assert_ne!(
            version.trim_start_matches("selecting-gate-"),
            crate::gate::gate_version().trim_start_matches("gate-")
        );
        let mut hash = Sha256::new();
        hash.update(b"selecting-gate/1");
        hash.update([0]);
        hash.update(GATE_SCRIPT.as_bytes());
        assert_eq!(
            version,
            format!("selecting-gate-{}", &hex(&hash.finalize())[..12])
        );
    }

    #[test]
    fn a_selecting_gates_props_are_an_image_its_limits_and_its_solvers() {
        let value = serde_json::to_value(props()).unwrap();
        assert_eq!(value["image"], "python@sha256:0");
        assert_eq!(
            value["solvers"],
            json!(["solver-1", "solver-2", "solver-3"])
        );
        assert_eq!(
            serde_json::from_value::<SelectingGateProps>(value).unwrap(),
            props()
        );
    }

    #[test]
    fn the_first_answer_is_taken_with_no_check_and_the_outcome_says_so() {
        let task = TaskMessage {
            task: "set/one".into(),
            prompt: "Write `one()`.".into(),
            workspace: None,
        };
        let answers = vec![
            ("solver-2".to_owned(), "b = 2\n".to_owned()),
            ("solver-3".to_owned(), "c = 3\n".to_owned()),
        ];
        // The first of those shown, whoever gave it. It says the order
        // as a selecting gate does, and nothing of a check.
        assert_eq!(
            taking_the_first(&task, 1, &answers),
            json!({
                "text": "b = 2\n",
                "task": { "task": "set/one", "prompt": "Write `one()`." },
                "chosen": 1,
                "chosen_from": "solver-2",
                "of": 2,
                "turn": 1,
                "shown": ["solver-2", "solver-3"],
                "took": "the_first_shown",
            })
        );
        let alone = taking_the_first(&task, 0, &answers[1..]);
        assert_eq!(
            (&alone["text"], &alone["chosen_from"], &alone["of"]),
            (&json!("c = 3\n"), &json!("solver-3"), &json!(1))
        );
        assert!(alone.get("checked").is_none() && alone.get("passed_the_gate").is_none());
        // The node has one version, and it is no selecting gate's.
        assert_eq!(first_answer().version, FIRST_ANSWER_VERSION);
        assert_ne!(first_answer().version, selecting_gate_version());
        let props = FirstAnswerProps {
            solvers: vec!["solver-1".into(), "solver-2".into(), "solver-3".into()],
        };
        assert_eq!(
            serde_json::to_value(&props).unwrap(),
            json!({ "solvers": ["solver-1", "solver-2", "solver-3"] })
        );
    }

    #[test]
    fn a_node_says_in_its_props_that_its_store_is_left_out_and_says_nothing_where_it_is_not() {
        let props = |left_out: bool| RecordedProps {
            experiment: "solo-c".into(),
            store: "model-0-fam-c".into(),
            model: ModelIdentity::named("fam-c"),
            answers: HandedInAs::AsRecorded,
            left_out,
        };
        let stated = serde_json::to_value(props(false)).unwrap();
        assert!(stated.get("left_out").is_none());
        assert_eq!(
            serde_json::from_value::<RecordedProps>(stated).unwrap(),
            props(false)
        );
        let left_out = serde_json::to_value(props(true)).unwrap();
        assert_eq!(left_out["left_out"], true);
        assert_eq!(
            serde_json::from_value::<RecordedProps>(left_out).unwrap(),
            props(true)
        );
        // What a node whose store is left out is handed, it emits as
        // any outcome: word that it gave no answer.
        let message = sent(json!({
            "solver-3": {
                "outcome": "no_answer",
                "payload": { "kind": LEFT_OUT, "error": "left out", "left_out": true },
                "left_out": true,
            },
        }));
        let (what, payload) = handed_in("solver-3", &message).unwrap();
        assert_eq!(what, "no_answer");
        assert_eq!(payload["kind"], "left_out");
        assert_eq!(payload["left_out"], true);
        assert!(payload.get("text").is_none());
    }

    fn sent(recorded: Value) -> Value {
        json!({ "task": "set/one", "prompt": "Write `one()`.", "recorded": recorded })
    }

    #[test]
    fn a_recorded_outcome_is_handed_in_as_a_solver_that_carries_its_task_would_emit_it() {
        let message = sent(json!({
            "solver-1": { "outcome": "answer", "payload": { "text": "a = 1\n" }, "counted": { "calls": 1 } },
            "solver-2": {
                "outcome": "unusable",
                "payload": { "why": "no_block", "reply": "No.", "finish_reason": "stop" },
            },
            "solver-3": { "outcome": "no_answer", "payload": { "kind": "final_failure", "error": "gone" } },
        }));
        let task = json!({ "task": "set/one", "prompt": "Write `one()`." });
        assert_eq!(
            handed_in("solver-1", &message).unwrap(),
            (
                "answer".to_owned(),
                json!({ "text": "a = 1\n", "task": task, "try": 1 })
            )
        );
        assert_eq!(
            handed_in("solver-2", &message).unwrap(),
            (
                "unusable".to_owned(),
                json!({
                    "why": "no_block",
                    "reply": "No.",
                    "finish_reason": "stop",
                    "task": task,
                    "try": 1,
                })
            )
        );
        assert_eq!(
            handed_in("solver-3", &message).unwrap(),
            (
                "no_answer".to_owned(),
                json!({ "kind": "final_failure", "error": "gone", "task": task, "try": 1 })
            )
        );
        // What the host put beside the task is not carried on with it.
        assert!(handed_in("solver-1", &message).unwrap().1["task"]
            .get("recorded")
            .is_none());
    }

    #[test]
    fn a_task_that_holds_no_outcome_for_a_node_or_none_that_is_one_is_refused() {
        let refused = |node: &str, message: &Value| handed_in(node, message).unwrap_err();
        let none = json!({ "task": "set/one", "prompt": "Write `one()`." });
        assert!(refused("solver-1", &none).contains("no recorded outcome for node `solver-1`"));
        let other = sent(json!({ "solver-2": { "outcome": "answer", "payload": { "text": "" } } }));
        assert!(refused("solver-1", &other).contains("no recorded outcome"));
        let no_kind = sent(json!({ "solver-1": { "outcome": "returned", "payload": {} } }));
        assert!(refused("solver-1", &no_kind).contains("of no kind an outcome is"));
        let nothing = sent(json!({ "solver-1": { "outcome": "answer" } }));
        assert!(refused("solver-1", &nothing).contains("says nothing"));
        let not_a_task = json!({ "recorded": {} });
        assert!(refused("solver-1", &not_a_task).contains("is not a task"));
    }
}
