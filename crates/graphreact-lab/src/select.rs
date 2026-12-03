//! The selector: a node that is shown a task and the answers several
//! solvers gave to it, and names one. And the desk, which hands a task
//! to each of those solvers.
//!
//! A selector takes an outcome from each solver its props name, and
//! keeps them in the node's state, under the run, until the last is in.
//! Then, in that one activation, it asks its model once at most. The
//! next activation takes the reply and emits the outcome.
//!
//! - It is shown the answers that can be used, in the order its props
//!   name their solvers, each text once. The order they arrived in
//!   decides nothing.
//! - With two or more to choose between it asks, and the first whole
//!   number in the reply names the answer. No number, or one that names
//!   no answer, is an unusable outcome.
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

use crate::chat::{ChatAnswer, ChatMessage};
use crate::seed::Seeds;
use crate::solver::{
    ask, failure_of, fill, props_of, role_version, take_kept, task_of, Prompt, PromptError,
    SolverProps, TaskMessage, Why, ANSWER, MODEL_ANSWER, MODEL_FAILED, NO_ANSWER, OUTCOMES, TASK,
    TASK_SLOT, UNUSABLE,
};

/// The component a selector node names.
pub const SELECTOR: &str = "Selector";
/// The component a desk node names.
pub const DESK: &str = "Desk";
/// The one version of the desk.
pub const DESK_VERSION: &str = "1";

/// The revision of the selector: how it lays answers out and reads a
/// reply. It is part of the component's version.
pub const SELECTOR_REVISION: &str = "selector/1";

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

/// Read a selector's reply: which of `of` answers it names, counting
/// from nought.
///
/// A reply that did not end of its own accord is cut off. Otherwise the
/// first whole number in it names the answer, counting from one. A
/// reply with no number, or with a first number that names no answer,
/// makes no choice.
pub fn read_choice(answer: &ChatAnswer, of: usize) -> Result<usize, Why> {
    if answer.finish_reason != "stop" {
        return Err(Why::CutOff);
    }
    let number: String = answer
        .content
        .chars()
        .skip_while(|c| !c.is_ascii_digit())
        .take_while(char::is_ascii_digit)
        .collect();
    match number.parse::<usize>() {
        Ok(named) if (1..=of).contains(&named) => Ok(named - 1),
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
    /// Once its model has been asked: the task, and the answers it was
    /// shown, in the order they were shown.
    #[serde(default)]
    asked: Option<(TaskMessage, Vec<String>)>,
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
        // The answers that can be used, in the order the props name
        // their solvers, each text once. An outcome that holds a text
        // is an answer: the other two kinds hold none.
        let mut answers: Vec<String> = Vec::new();
        for solver in &props.solvers {
            let Some(text) = got
                .get(solver)
                .and_then(|got| got.payload.get("text"))
                .and_then(Value::as_str)
            else {
                continue;
            };
            if !answers.iter().any(|answer| answer == text) {
                answers.push(text.to_owned());
            }
        }
        match answers.len() {
            0 => {
                ctx.set_state(key, Value::Null);
                ctx.emit(
                    UNUSABLE,
                    json!({
                        "why": Why::NoneUsable.as_str(),
                        "reply": "",
                        "finish_reason": "",
                        "task": task,
                    }),
                )?;
            }
            1 => {
                ctx.set_state(key, Value::Null);
                ctx.emit(
                    ANSWER,
                    json!({
                        "text": answers[0],
                        "task": task,
                        "chosen": 1,
                        "of": 1,
                        "asked": false,
                    }),
                )?;
            }
            _ => {
                let messages = self.prompt.messages(&task.prompt, &answers);
                // The seed is that of the first-named solver's outcome,
                // whichever message is in hand.
                let message = MessageId::parse(first.message.clone())
                    .map_err(|error| format!("a kept message id is not one: {error}"))?;
                let seed = self.seeds.seed_of(&message);
                ctx.set_state(
                    key,
                    serde_json::to_value(Kept {
                        got: BTreeMap::new(),
                        asked: Some((task, answers)),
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
                let (task, answers) = kept
                    .asked
                    .ok_or("a selector was answered and had not asked")?;
                let answer = ChatAnswer::from_result(&message.payload)?;
                match read_choice(&answer, answers.len()) {
                    Ok(chosen) => ctx.emit(
                        ANSWER,
                        json!({
                            "text": answers[chosen],
                            "task": task,
                            "chosen": chosen + 1,
                            "of": answers.len(),
                            "asked": true,
                        }),
                    )?,
                    Err(why) => ctx.emit(
                        UNUSABLE,
                        json!({
                            "why": why.as_str(),
                            "reply": answer.content,
                            "finish_reason": answer.finish_reason,
                            "task": task,
                        }),
                    )?,
                };
            }
            MODEL_FAILED => {
                let kept: Kept = take_kept(ctx, &key)?;
                let (task, _) = kept
                    .asked
                    .ok_or("a selector's call failed and it had not asked")?;
                let mut outcome = failure_of(message);
                outcome["task"] = serde_json::to_value(task).expect("valid JSON");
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
    fn the_first_whole_number_in_a_reply_names_the_answer() {
        for (content, chosen) in [
            ("2", 1),
            ("Answer 3", 2),
            ("  1.", 0),
            ("I would take number 2, since 1 fails on the empty list.", 1),
            ("**3**", 2),
        ] {
            assert_eq!(
                read_choice(&reply(content, "stop"), 3),
                Ok(chosen),
                "{content:?}"
            );
        }
    }

    #[test]
    fn a_reply_with_no_number_or_one_that_names_no_answer_makes_no_choice() {
        for content in [
            "",
            "the second one",
            "0",
            "4",
            "12",
            "-",
            "99999999999999999999999",
        ] {
            assert_eq!(
                read_choice(&reply(content, "stop"), 3),
                Err(Why::NoChoice),
                "{content:?}"
            );
        }
        // The first number is the one read, and no later one.
        assert_eq!(
            read_choice(&reply("Of the 5 I was promised, 2", "stop"), 3),
            Err(Why::NoChoice)
        );
        assert_eq!(read_choice(&reply("2", "length"), 3), Err(Why::CutOff));
        assert_eq!(read_choice(&reply("2", ""), 3), Err(Why::CutOff));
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
