//! The selector: a node that is shown a task and the answers several
//! solvers gave to it, and names one. And the desk, which hands a task
//! to each of those solvers.
//!
//! A selector takes an outcome from each solver its props name, and
//! keeps them in the node's state, under the run, until the last is in.
//! Then, in that one activation, it asks its model once at most. The
//! next activation takes the reply and emits the outcome.
//!
//! - It is shown the answers that can be used, each text once, in the
//!   order its props name their solvers, turned by the task: for one
//!   task the first-named solver's answer is shown first, for another
//!   the second's. How far the order is turned is worked out from the
//!   task's name, so it is the same wherever the task is run, and the
//!   outcome says how far and which solvers' answers were shown in
//!   which order. The order they arrived in decides nothing.
//! - With two or more to choose between it asks. The model may reason
//!   first: the choice is the last line of its reply, outside any block
//!   of code, that is a whole number and nothing else but marks around
//!   it. No such line, or one that names no answer, is an unusable
//!   outcome.
//! - With one, that is the answer, and no call is made.
//! - With none, the outcome is unusable, and no call is made.
//!
//! The seed of its call is made from the outcome of the first solver its
//! props name, whichever outcome arrived last: the request is then the
//! same whatever order the solvers answered in.

use std::collections::BTreeMap;

use graphreact_kernel::{ActivationCtx, Component, Contract, HandlerError, Incoming, NodeBehavior};
use graphreact_persistence::MessageId;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

use crate::chat::{ChatAnswer, ChatMessage};
use crate::seed::Seeds;
use crate::solver::{
    ask, failure_of, fill, lines_outside_blocks, props_of, role_version, take_kept, task_of,
    Prompt, PromptError, SolverProps, TaskMessage, Why, ANSWER, MODEL_ANSWER, MODEL_FAILED,
    NO_ANSWER, OUTCOMES, TASK, TASK_SLOT, UNUSABLE,
};

/// The component a selector node names.
pub const SELECTOR: &str = "Selector";
/// The component a desk node names.
pub const DESK: &str = "Desk";
/// The one version of the desk.
pub const DESK_VERSION: &str = "1";

/// The revision of the selector: how it lays answers out and reads a
/// reply. It is part of the component's version.
pub const SELECTOR_REVISION: &str = "selector/2";

/// What stands in a selector's prompt for the answers it is shown.
pub const ANSWERS_SLOT: &str = "{answers}";
/// What stands, in the words each answer is shown in, for its number.
pub const NUMBER_SLOT: &str = "{n}";
/// And for its text.
pub const ANSWER_SLOT: &str = "{answer}";

/// A selector's prompt: what the model is told, with the task and the
/// answers in it, and the words each answer is shown in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SelectorPrompt {
    prompt: Prompt,
    each: String,
}

impl SelectorPrompt {
    /// `user` must hold [`TASK_SLOT`] and [`ANSWERS_SLOT`]. `each` is
    /// how one answer is shown, and must hold [`NUMBER_SLOT`] and
    /// [`ANSWER_SLOT`]. The answers are shown one after another, as
    /// `each` has them, with nothing put between.
    pub fn new(
        label: impl Into<String>,
        system: Option<&str>,
        user: impl Into<String>,
        each: impl Into<String>,
    ) -> Result<Self, PromptError> {
        let prompt = Prompt::with_slots(label, user, &[TASK_SLOT, ANSWERS_SLOT])?;
        let each = each.into();
        if let Some(slot) = [NUMBER_SLOT, ANSWER_SLOT]
            .iter()
            .find(|slot| !each.contains(**slot))
        {
            return Err(PromptError::Missing {
                label: prompt.label().to_owned(),
                slot: (*slot).to_owned(),
            });
        }
        Ok(Self {
            prompt: match system {
                Some(system) => prompt.with_system(system),
                None => prompt,
            },
            each,
        })
    }

    /// The version of the selector under this prompt.
    #[must_use]
    pub fn version(&self) -> String {
        role_version(SELECTOR_REVISION, &[&self.prompt], &[&self.each])
    }

    /// The answers as the model is shown them, numbered from one.
    #[must_use]
    pub fn laid_out(&self, answers: &[String]) -> String {
        answers
            .iter()
            .enumerate()
            .map(|(at, answer)| {
                fill(
                    &self.each,
                    &[
                        (NUMBER_SLOT, &(at + 1).to_string()),
                        (ANSWER_SLOT, answer.as_str()),
                    ],
                )
            })
            .collect()
    }

    /// The messages that put a task and its answers to a model.
    #[must_use]
    pub fn messages(&self, task: &str, answers: &[String]) -> Vec<ChatMessage> {
        self.prompt
            .filled(&[(TASK_SLOT, task), (ANSWERS_SLOT, &self.laid_out(answers))])
    }
}

/// What a selector node is told by its props: which model it asks and
/// how, as a solver is told, and which solvers it waits for, in the
/// order their answers are shown.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SelectorProps {
    #[serde(flatten)]
    pub call: SolverProps,
    pub solvers: Vec<String>,
}

/// How far the order of a task's answers is turned, of `solvers`
/// solvers: the first eight bytes of the SHA-256 of the task's name,
/// as a number, less every whole turn. Turned by nought, the
/// first-named solver's answer is shown first; by one, the second's.
///
/// It is worked out from the name alone, so a task's answers are shown
/// in the same order wherever and whenever the task is run.
#[must_use]
pub fn turn_of(task: &str, solvers: usize) -> usize {
    let hash = Sha256::digest(task.as_bytes());
    let mut first = [0_u8; 8];
    first.copy_from_slice(&hash[..8]);
    let turns = u64::from_be_bytes(first) % u64::try_from(solvers.max(1)).unwrap_or(1);
    usize::try_from(turns).unwrap_or(0)
}

/// The answers among the outcomes of `solvers` to a task, in the order
/// they are shown or tried: each text once, in the order the solvers
/// are named, turned by the task as [`turn_of`] says. Each comes with
/// the solver whose answer it is: the first to give that text, in that
/// order. With them, how far the order was turned.
///
/// `text_of` gives a solver's answer, and nothing for a solver whose
/// outcome holds none.
pub(crate) fn answers_in_turn<'a>(
    solvers: &[String],
    task: &str,
    text_of: impl Fn(&str) -> Option<&'a str>,
) -> (usize, Vec<(String, String)>) {
    let turn = turn_of(task, solvers.len());
    let mut answers: Vec<(String, String)> = Vec::new();
    for solver in solvers.iter().cycle().skip(turn).take(solvers.len()) {
        let Some(text) = text_of(solver) else {
            continue;
        };
        if !answers.iter().any(|(_, answer)| answer == text) {
            answers.push((solver.clone(), text.to_owned()));
        }
    }
    (turn, answers)
}

/// Read a selector's reply: which of `of` answers it names, counting
/// from nought.
///
/// A reply that did not end of its own accord is cut off. Otherwise the
/// choice is the last line, outside any block of code, that is a whole
/// number and nothing else but marks around it, counting from one. A
/// reply with no such line, or whose last such line names no answer,
/// makes no choice.
pub fn read_choice(answer: &ChatAnswer, of: usize) -> Result<usize, Why> {
    if answer.finish_reason != "stop" {
        return Err(Why::CutOff);
    }
    let number = lines_outside_blocks(&answer.content)
        .into_iter()
        .rev()
        .map(|line| line.trim_matches(|c: char| !c.is_alphanumeric()))
        .find(|line| !line.is_empty() && line.chars().all(|c| c.is_ascii_digit()));
    match number.map(str::parse::<usize>) {
        Some(Ok(named)) if (1..=of).contains(&named) => Ok(named - 1),
        _ => Err(Why::NoChoice),
    }
}

/// One solver's outcome, as a selector keeps it until the rest are in.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Got {
    message: String,
    message_type: String,
    payload: Value,
}

/// What a selector keeps of a run.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
struct Kept {
    /// The outcomes that are in, by the solver that sent each.
    #[serde(default)]
    got: BTreeMap<String, Got>,
    /// Once its model has been asked: what it was shown.
    #[serde(default)]
    asked: Option<Shown>,
}

/// What a selector's model was shown of a task.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Shown {
    task: TaskMessage,
    /// How far the order of the answers was turned.
    turn: usize,
    /// The answers in the order they were shown, each with the solver
    /// whose answer it is: the first to give that text, in that order.
    answers: Vec<(String, String)>,
}

impl Shown {
    /// What an outcome says of how the answers were shown.
    fn said(&self, outcome: &mut Value, chosen: usize, asked: bool) {
        let solvers: Vec<&str> = self
            .answers
            .iter()
            .map(|(solver, _)| solver.as_str())
            .collect();
        outcome["text"] = json!(self.answers[chosen].1);
        outcome["task"] = serde_json::to_value(&self.task).expect("valid JSON");
        outcome["chosen"] = json!(chosen + 1);
        outcome["chosen_from"] = json!(solvers[chosen]);
        outcome["of"] = json!(solvers.len());
        outcome["asked"] = json!(asked);
        outcome["turn"] = json!(self.turn);
        outcome["shown"] = json!(solvers);
    }
}

struct Selector {
    prompt: SelectorPrompt,
    seeds: Seeds,
}

impl Selector {
    /// Every solver has answered: choose, or ask.
    fn decide(
        &self,
        ctx: &mut ActivationCtx<'_>,
        props: SelectorProps,
        key: String,
        got: &BTreeMap<String, Got>,
    ) -> Result<(), HandlerError> {
        let first = props
            .solvers
            .first()
            .and_then(|solver| got.get(solver))
            .ok_or("a selector with no solver to wait for")?;
        let task = task_of(&first.payload)?;
        // The answers that can be used, each text once, in the order
        // the props name their solvers, turned by the task. An outcome
        // that holds a text is an answer: the other two kinds hold
        // none.
        let (turn, answers) = answers_in_turn(&props.solvers, &task.task, |solver| {
            got.get(solver)
                .and_then(|got| got.payload.get("text"))
                .and_then(Value::as_str)
        });
        let shown = Shown {
            task,
            turn,
            answers,
        };
        match shown.answers.len() {
            0 => {
                ctx.set_state(key, Value::Null);
                ctx.emit(
                    UNUSABLE,
                    json!({
                        "why": Why::NoneUsable.as_str(),
                        "reply": "",
                        "finish_reason": "",
                        "task": shown.task,
                    }),
                )?;
            }
            1 => {
                ctx.set_state(key, Value::Null);
                let mut outcome = json!({});
                shown.said(&mut outcome, 0, false);
                ctx.emit(ANSWER, outcome)?;
            }
            _ => {
                let texts: Vec<String> =
                    shown.answers.iter().map(|(_, text)| text.clone()).collect();
                let messages = self.prompt.messages(&shown.task.prompt, &texts);
                // The seed is that of the first-named solver's outcome,
                // whichever message is in hand and however the answers
                // are turned.
                let message = MessageId::parse(first.message.clone())
                    .map_err(|error| format!("a kept message id is not one: {error}"))?;
                let seed = self.seeds.seed_of(&message);
                ctx.set_state(
                    key,
                    serde_json::to_value(Kept {
                        got: BTreeMap::new(),
                        asked: Some(shown),
                    })
                    .expect("valid JSON"),
                );
                ask(ctx, props.call, messages, seed)?;
            }
        }
        Ok(())
    }
}

impl NodeBehavior for Selector {
    fn handle(&self, ctx: &mut ActivationCtx<'_>, message: &Incoming) -> Result<(), HandlerError> {
        let key = format!("run/{}", message.run_id);
        match message.message_type.as_str() {
            MODEL_ANSWER => {
                let kept: Kept = take_kept(ctx, &key)?;
                let shown = kept
                    .asked
                    .ok_or("a selector was answered and had not asked")?;
                let answer = ChatAnswer::from_result(&message.payload)?;
                match read_choice(&answer, shown.answers.len()) {
                    Ok(chosen) => {
                        let mut outcome = json!({});
                        shown.said(&mut outcome, chosen, true);
                        ctx.emit(ANSWER, outcome)?
                    }
                    Err(why) => ctx.emit(
                        UNUSABLE,
                        json!({
                            "why": why.as_str(),
                            "reply": answer.content,
                            "finish_reason": answer.finish_reason,
                            "task": shown.task,
                            "turn": shown.turn,
                        }),
                    )?,
                };
            }
            MODEL_FAILED => {
                let kept: Kept = take_kept(ctx, &key)?;
                let shown = kept
                    .asked
                    .ok_or("a selector's call failed and it had not asked")?;
                let mut outcome = failure_of(message);
                outcome["task"] = serde_json::to_value(shown.task).expect("valid JSON");
                ctx.emit(NO_ANSWER, outcome)?;
            }
            outcome if OUTCOMES.contains(&outcome) => {
                let props: SelectorProps = props_of(ctx, "selector")?;
                if !props.solvers.contains(&message.from) {
                    return Err(format!(
                        "a selector was sent an outcome by `{}`, which is none of its solvers",
                        message.from
                    )
                    .into());
                }
                let mut kept: Kept = match ctx.state(&key).filter(|kept| !kept.is_null()) {
                    Some(kept) => serde_json::from_value(kept.clone())
                        .map_err(|error| format!("a selector's state is not its own: {error}"))?,
                    None => Kept::default(),
                };
                kept.got.insert(
                    message.from.clone(),
                    Got {
                        message: message.id.to_string(),
                        message_type: message.message_type.clone(),
                        payload: message.payload.clone(),
                    },
                );
                if props
                    .solvers
                    .iter()
                    .all(|solver| kept.got.contains_key(solver))
                {
                    self.decide(ctx, props, key, &kept.got)?;
                } else {
                    ctx.set_state(key, serde_json::to_value(kept).expect("valid JSON"));
                }
            }
            other => return Err(format!("a selector has nothing to do with `{other}`").into()),
        }
        Ok(())
    }
}

/// The selector under one prompt, with the store's seeds.
///
/// Register it under [`SELECTOR`]. Its version is
/// [`SelectorPrompt::version`].
#[must_use]
pub fn selector(prompt: SelectorPrompt, seeds: Seeds) -> Component {
    let version = prompt.version();
    let mut accepts = OUTCOMES.to_vec();
    accepts.extend([MODEL_ANSWER, MODEL_FAILED]);
    Component::new(
        Contract::new().accepts(accepts).emits(OUTCOMES),
        Selector { prompt, seeds },
    )
    .version(version)
}

/// The desk: a node that takes a task from outside and hands it to
/// every node it has an edge to that takes tasks.
///
/// The kernel gives a message from outside to one node. A structure
/// with several solvers begins with a desk, so that one task reaches
/// each of them, as a message of its own.
#[must_use]
pub fn desk() -> Component {
    Component::new(
        Contract::new()
            .accepts_external([TASK])
            .accepts([TASK])
            .emits([TASK]),
        |ctx: &mut ActivationCtx<'_>, message: &Incoming| -> Result<(), HandlerError> {
            ctx.emit(TASK, message.payload.clone())?;
            Ok(())
        },
    )
    .version(DESK_VERSION)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reply(content: &str, finish_reason: &str) -> ChatAnswer {
        ChatAnswer {
            content: content.to_owned(),
            thinking: String::new(),
            finish_reason: finish_reason.to_owned(),
            usage: None,
        }
    }

    fn prompt() -> SelectorPrompt {
        SelectorPrompt::new(
            "pick",
            None,
            "Task:\n{task}\n\n{answers}Which is right? Give its number.",
            "Answer {n}:\n```python\n{answer}```\n\n",
        )
        .unwrap()
    }

    #[test]
    fn the_last_line_that_is_a_number_alone_names_the_answer() {
        for (content, chosen) in [
            ("2", 1),
            (
                "Answer 1 fails on the empty list. Answer 3 is the same as 1.\n\n2",
                1,
            ),
            ("The first is right.\n\n**1**", 0),
            ("3.", 2),
            // It changed its mind: the last such line is the choice.
            ("1\nNo, that one loops for ever.\n3\n", 2),
            // A number inside a block of code is no choice.
            ("2\n```python\n3\n```", 1),
        ] {
            assert_eq!(
                read_choice(&reply(content, "stop"), 3),
                Ok(chosen),
                "{content:?}"
            );
        }
    }

    #[test]
    fn a_reply_with_no_number_on_a_line_of_its_own_or_one_that_names_no_answer_makes_no_choice() {
        for content in [
            "",
            "the second one",
            "Answer 2",
            "I would take number 2, since 1 fails on the empty list.",
            "0",
            "4",
            "2.5",
            "99999999999999999999999",
            "```\n2\n```",
        ] {
            assert_eq!(
                read_choice(&reply(content, "stop"), 3),
                Err(Why::NoChoice),
                "{content:?}"
            );
        }
        // The last such line is the one read, and no earlier one.
        assert_eq!(
            read_choice(&reply("2\nOr rather:\n5", "stop"), 3),
            Err(Why::NoChoice)
        );
        assert_eq!(read_choice(&reply("2", "length"), 3), Err(Why::CutOff));
        assert_eq!(read_choice(&reply("2", ""), 3), Err(Why::CutOff));
    }

    #[test]
    fn how_far_a_tasks_answers_are_turned_is_worked_out_from_its_name_alone() {
        // The same name, the same turn, every time.
        assert_eq!(turn_of("set/one", 3), turn_of("set/one", 3));
        // Always less than a whole turn, and over many tasks every turn
        // comes up, about as often as any other.
        let mut counts = [0_usize; 3];
        for at in 0..300 {
            let turn = turn_of(&format!("set/{at:03}"), 3);
            assert!(turn < 3);
            counts[turn] += 1;
        }
        assert!(
            counts.iter().all(|count| (70..=130).contains(count)),
            "{counts:?}"
        );
        // One solver cannot be turned, and none is no reason to fail.
        assert_eq!(turn_of("set/one", 1), 0);
        assert_eq!(turn_of("set/one", 0), 0);
        // It is these bytes of this hash.
        let hash = Sha256::digest(b"set/one");
        let mut first = [0_u8; 8];
        first.copy_from_slice(&hash[..8]);
        assert_eq!(
            u64::try_from(turn_of("set/one", 3)).unwrap(),
            u64::from_be_bytes(first) % 3
        );
    }

    #[test]
    fn answers_stand_in_the_order_their_solvers_are_named_turned_by_the_task_each_text_once() {
        const SOLVERS: [&str; 3] = ["a", "b", "c"];
        let solvers: Vec<String> = SOLVERS.map(str::to_owned).to_vec();
        let in_turn = |task: &str, texts: [Option<&'static str>; 3]| {
            answers_in_turn(&solvers, task, |solver| {
                texts[SOLVERS.iter().position(|one| *one == solver).unwrap()]
            })
        };
        // A task for each turn there is.
        let task_turned = |turn: usize| {
            (0..1000)
                .map(|at| format!("set/{at}"))
                .find(|task| turn_of(task, 3) == turn)
                .unwrap()
        };
        let named = |answers: &[(String, String)]| -> Vec<String> {
            answers.iter().map(|(solver, _)| solver.clone()).collect()
        };
        let all = [Some("x = 1\n"), Some("x = 2\n"), Some("x = 3\n")];
        for (turn, order) in [
            (0, ["a", "b", "c"]),
            (1, ["b", "c", "a"]),
            (2, ["c", "a", "b"]),
        ] {
            let (turned, answers) = in_turn(&task_turned(turn), all);
            assert_eq!(turned, turn);
            assert_eq!(named(&answers), order, "{turn}");
        }
        // A solver with no answer has no place, and the rest keep
        // their order.
        let (_, answers) = in_turn(&task_turned(1), [Some("x = 1\n"), None, Some("x = 3\n")]);
        assert_eq!(named(&answers), ["c", "a"]);
        // A text two solvers gave stands once, as the answer of the
        // first of them in the order turned.
        let (_, answers) = in_turn(
            &task_turned(2),
            [Some("same\n"), Some("other\n"), Some("same\n")],
        );
        assert_eq!(
            answers,
            [
                ("c".to_owned(), "same\n".to_owned()),
                ("b".to_owned(), "other\n".to_owned())
            ]
        );
        // None at all.
        let (_, answers) = in_turn("set/one", [None, None, None]);
        assert!(answers.is_empty());
    }

    #[test]
    fn the_answers_are_laid_out_in_order_numbered_from_one() {
        let answers = vec!["a = 1\n".to_owned(), "b = {n}\n".to_owned()];
        assert_eq!(
            prompt().laid_out(&answers),
            "Answer 1:\n```python\na = 1\n```\n\nAnswer 2:\n```python\nb = {n}\n```\n\n"
        );
        let messages = prompt().messages("Add two numbers.", &answers);
        assert_eq!(messages.len(), 1);
        assert_eq!(
            messages[0].content,
            "Task:\nAdd two numbers.\n\nAnswer 1:\n```python\na = 1\n```\n\nAnswer 2:\n```python\nb = {n}\n```\n\nWhich is right? Give its number."
        );
    }

    #[test]
    fn a_selectors_prompt_must_hold_all_four_of_its_slots() {
        let missing = |user: &str, each: &str| {
            let Err(PromptError::Missing { slot, .. }) =
                SelectorPrompt::new("pick", None, user, each)
            else {
                panic!("a prompt with a slot missing was taken");
            };
            slot
        };
        assert_eq!(missing("{answers}", "{n} {answer}"), TASK_SLOT);
        assert_eq!(missing("{task}", "{n} {answer}"), ANSWERS_SLOT);
        assert_eq!(missing("{task} {answers}", "{answer}"), NUMBER_SLOT);
        assert_eq!(missing("{task} {answers}", "{n}"), ANSWER_SLOT);
    }

    #[test]
    fn a_selectors_version_is_made_from_both_its_texts() {
        let other_each = SelectorPrompt::new(
            "pick",
            None,
            "Task:\n{task}\n\n{answers}Which is right? Give its number.",
            "Candidate {n}:\n```python\n{answer}```\n\n",
        )
        .unwrap();
        assert_eq!(prompt().version(), prompt().version());
        assert_ne!(prompt().version(), other_each.version());
        assert!(prompt().version().starts_with("pick-"));
    }

    #[test]
    fn a_selectors_props_are_a_callers_with_its_solvers_beside_them() {
        let props = SelectorProps {
            call: SolverProps::new(
                crate::chat::ModelIdentity::named("m"),
                crate::chat::Sampling {
                    temperature: 0.0,
                    top_p: 1.0,
                    max_tokens: 16,
                    stop: Vec::new(),
                    frequency_penalty: 0.0,
                    presence_penalty: 0.0,
                    reasoning_effort: "none".into(),
                    context_length: 4096,
                },
            ),
            solvers: vec!["a".into(), "b".into()],
        };
        let value = serde_json::to_value(&props).unwrap();
        assert_eq!(value["model"]["name"], "m");
        assert_eq!(value["solvers"], json!(["a", "b"]));
        assert_eq!(
            serde_json::from_value::<SelectorProps>(value).unwrap(),
            props
        );
    }
}
