//! The reviewer: a node that is shown a task and a draft of an answer,
//! and says whether the draft stands.
//!
//! One model call for each activation. The first activation takes the
//! draft and asks for the call; the second takes the model's reply and
//! emits the outcome. The draft is kept in the node's state meanwhile,
//! because a reviewer that approves hands on the draft it was shown,
//! and the reply that says so holds nothing of it.
//!
//! A reply is one of three things, and each is an ordinary outcome:
//!
//! - **approved**: the draft is the answer.
//! - **revised**: the reply holds one block of code, and that is the
//!   answer, whole.
//! - **unusable**: the reply cannot be read as either. The outcome says
//!   why, and the draft is not passed on in its place.
//!
//! The prompt is the component's version, with the reviewer's revision:
//! the words that ask and the rule the reply is read by are both in it.

use graphreact_kernel::{ActivationCtx, Component, Contract, HandlerError, Incoming, NodeBehavior};
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::chat::ChatAnswer;
use crate::seed::Seeds;
use crate::solver::{
    ask, failure_of, fenced_blocks, item_key, props_of, role_version, take_kept, task_of, Prompt,
    PromptError, SolverProps, TaskMessage, Why, ANSWER, DRAFT_SLOT, MODEL_ANSWER, MODEL_FAILED,
    NO_ANSWER, OUTCOMES, TASK_SLOT, UNUSABLE,
};

/// The component a reviewer node names.
pub const REVIEWER: &str = "Reviewer";

/// The revision of the reviewer: how it reads a reply. It is part of the
/// component's version.
pub const REVIEWER_REVISION: &str = "reviewer/1";

/// The word a reply begins with when the draft stands.
pub const APPROVED: &str = "APPROVED";
/// The word a reply begins with when it holds another answer.
pub const REVISED: &str = "REVISED";

/// What a reviewer made of a draft.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Review {
    /// The draft stands.
    Approved,
    /// This is the answer in the draft's place, whole.
    Revised(String),
}

/// The first run of letters in a reply, in capitals: what comes before
/// it, such as a mark of emphasis, is passed over.
fn first_word(reply: &str) -> String {
    reply
        .chars()
        .skip_while(|c| !c.is_alphabetic())
        .take_while(|c| c.is_alphabetic())
        .flat_map(char::to_uppercase)
        .collect()
}

/// Read a reviewer's reply.
///
/// A reply that did not end of its own accord is cut off, whatever it
/// holds. Otherwise it is read by its first word. [`APPROVED`]: the
/// draft stands, whatever follows. [`REVISED`]: the reply must hold
/// exactly one block of code that is not empty. Any other first word is
/// no verdict.
pub fn read_review(answer: &ChatAnswer) -> Result<Review, Why> {
    if answer.finish_reason != "stop" {
        return Err(Why::CutOff);
    }
    match first_word(&answer.content).as_str() {
        APPROVED => Ok(Review::Approved),
        REVISED => {
            let mut blocks = fenced_blocks(&answer.content);
            match blocks.len() {
                0 => Err(Why::NoBlock),
                1 => {
                    let block = blocks.remove(0);
                    if block.trim().is_empty() {
                        Err(Why::NoBlock)
                    } else {
                        Ok(Review::Revised(block))
                    }
                }
                _ => Err(Why::SeveralBlocks),
            }
        }
        _ => Err(Why::NoVerdict),
    }
}

/// What a reviewer keeps while its model is asked.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Shown {
    task: TaskMessage,
    draft: String,
}

struct Reviewer {
    prompt: Prompt,
    seeds: Seeds,
}

impl NodeBehavior for Reviewer {
    fn handle(&self, ctx: &mut ActivationCtx<'_>, message: &Incoming) -> Result<(), HandlerError> {
        match message.message_type.as_str() {
            ANSWER => {
                let props: SolverProps = props_of(ctx, "reviewer")?;
                let task = task_of(&message.payload)?;
                let draft = message
                    .payload
                    .get("text")
                    .and_then(|text| text.as_str())
                    .ok_or("the draft has no text")?
                    .to_owned();
                let messages = self
                    .prompt
                    .filled(&[(TASK_SLOT, task.prompt.as_str()), (DRAFT_SLOT, &draft)]);
                let key = item_key(ctx)?;
                ctx.set_state(
                    key,
                    serde_json::to_value(Shown { task, draft }).expect("valid JSON"),
                );
                ask(ctx, props, messages, self.seeds.seed_for(message))?;
            }
            MODEL_ANSWER => {
                let key = item_key(ctx)?;
                let Shown { task, draft } = take_kept(ctx, &key)?;
                let answer = ChatAnswer::from_result(&message.payload)?;
                match read_review(&answer) {
                    Ok(Review::Approved) => ctx.emit(
                        ANSWER,
                        json!({ "text": draft, "task": task, "review": "approved" }),
                    )?,
                    Ok(Review::Revised(text)) => ctx.emit(
                        ANSWER,
                        json!({ "text": text, "task": task, "review": "revised" }),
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
                let key = item_key(ctx)?;
                let Shown { task, .. } = take_kept(ctx, &key)?;
                let mut outcome = failure_of(message);
                outcome["task"] = serde_json::to_value(task).expect("valid JSON");
                ctx.emit(NO_ANSWER, outcome)?;
            }
            other => return Err(format!("a reviewer has nothing to do with `{other}`").into()),
        }
        Ok(())
    }
}

/// A reviewer's prompt: one that holds [`TASK_SLOT`] and [`DRAFT_SLOT`].
pub fn review_prompt(
    label: impl Into<String>,
    system: Option<&str>,
    user: impl Into<String>,
) -> Result<Prompt, PromptError> {
    let prompt = Prompt::with_slots(label, user, &[TASK_SLOT, DRAFT_SLOT])?;
    Ok(match system {
        Some(system) => prompt.with_system(system),
        None => prompt,
    })
}

/// The version of the reviewer under `prompt`.
#[must_use]
pub fn reviewer_version(prompt: &Prompt) -> String {
    role_version(REVIEWER_REVISION, &[prompt], &[])
}

/// The reviewer under one prompt, with the store's seeds.
///
/// Register it under [`REVIEWER`]. Its version is [`reviewer_version`].
/// The prompt is to be one made by [`review_prompt`].
#[must_use]
pub fn reviewer(prompt: Prompt, seeds: Seeds) -> Component {
    let version = reviewer_version(&prompt);
    Component::new(
        Contract::new()
            .accepts([ANSWER, MODEL_ANSWER, MODEL_FAILED])
            .emits(OUTCOMES),
        Reviewer { prompt, seeds },
    )
    .version(version)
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

    #[test]
    fn a_reply_that_begins_approved_lets_the_draft_stand_whatever_follows() {
        for content in [
            "APPROVED",
            "approved.",
            "**Approved**\n\nThe draft is right.",
            "  APPROVED: it handles the empty list.",
            // A block after the word is not taken: the draft stands.
            "APPROVED\n\n```python\ndef other():\n    pass\n```",
        ] {
            assert_eq!(
                read_review(&reply(content, "stop")),
                Ok(Review::Approved),
                "{content:?}"
            );
        }
    }

    #[test]
    fn a_reply_that_begins_revised_must_hold_one_block_which_is_the_answer() {
        assert_eq!(
            read_review(&reply(
                "REVISED\n\n```python\ndef add(a, b):\n    return a + b\n```\n",
                "stop"
            )),
            Ok(Review::Revised("def add(a, b):\n    return a + b\n".into()))
        );
        // The word, joined to what follows it, is still the word.
        assert_eq!(
            read_review(&reply("Revised:\n```\nx = 1\n```", "stop")),
            Ok(Review::Revised("x = 1\n".into()))
        );
        assert_eq!(
            read_review(&reply("REVISED, but I have no code to give.", "stop")),
            Err(Why::NoBlock)
        );
        assert_eq!(
            read_review(&reply("REVISED\n```python\n\n```", "stop")),
            Err(Why::NoBlock)
        );
        assert_eq!(
            read_review(&reply(
                "REVISED\n```\na = 1\n```\nor\n```\na = 2\n```",
                "stop"
            )),
            Err(Why::SeveralBlocks)
        );
    }

    #[test]
    fn a_reply_that_begins_with_neither_word_is_no_verdict() {
        for content in [
            "",
            "The draft looks right to me. APPROVED",
            "I would say approved.",
            "```python\ndef add(a, b):\n    return a + b\n```",
            "APPROVE",
            "REVISE this",
            "42",
        ] {
            assert_eq!(
                read_review(&reply(content, "stop")),
                Err(Why::NoVerdict),
                "{content:?}"
            );
        }
    }

    #[test]
    fn a_reply_that_was_cut_off_is_cut_off_whatever_it_begins_with() {
        assert_eq!(read_review(&reply("APPROVED", "length")), Err(Why::CutOff));
        assert_eq!(
            read_review(&reply("REVISED\n```python\ndef f():", "length")),
            Err(Why::CutOff)
        );
        assert_eq!(read_review(&reply("APPROVED", "")), Err(Why::CutOff));
    }

    #[test]
    fn a_reviewers_prompt_must_hold_the_task_and_the_draft() {
        assert!(review_prompt("r", None, "{task} and {draft}").is_ok());
        assert_eq!(
            review_prompt("r", None, "{task} alone"),
            Err(PromptError::Missing {
                label: "r".into(),
                slot: DRAFT_SLOT.into()
            })
        );
        assert!(matches!(
            review_prompt("r", None, "{draft} alone"),
            Err(PromptError::Missing { .. })
        ));
    }

    #[test]
    fn a_reviewers_version_is_made_from_its_prompt_and_its_revision() {
        let one = review_prompt("r", None, "Task: {task}\nDraft: {draft}").unwrap();
        let other = review_prompt("r", None, "Task: {task}\nDraft:\n{draft}").unwrap();
        let told = review_prompt("r", Some("Be strict."), "Task: {task}\nDraft: {draft}").unwrap();
        assert_eq!(reviewer_version(&one), reviewer_version(&one.clone()));
        assert_ne!(reviewer_version(&one), reviewer_version(&other));
        assert_ne!(reviewer_version(&one), reviewer_version(&told));
        assert!(reviewer_version(&one).starts_with("r-"));
        // The same words under another role's revision are another
        // version: a prompt cannot pass from one role to another.
        assert_ne!(
            reviewer_version(&one),
            role_version("solver/2", &[&one], &[])
        );
        assert_ne!(reviewer_version(&one), one.version());
    }
}
