//! The reviewer: a node that is shown a task and a draft of an answer,
//! and says whether the draft stands.
//!
//! One model call for each activation. The first activation takes the
//! draft and asks for the call; the second takes the model's reply and
//! emits the outcome. The draft is kept in the node's state meanwhile,
//! because a reviewer that approves hands on the draft it was shown,
//! and the reply that says so holds nothing of it.
//!
//! A reply is one of three things:
//!
//! - **approved**: the draft is the answer.
//! - **revised**: the reply holds one block of code, and that is the
//!   answer, whole.
//! - **it cannot be read** as either. Then the draft is the answer all
//!   the same, and the outcome says that the review could not be read
//!   and why, so that it is counted.
//!
//! A reviewer reads its verdict in one of two ways, [`ReadsVerdict`]: by the
//! first word of the reply, for a reviewer that is asked for its verdict
//! and nothing before it; or by the last line that is a verdict and
//! nothing else, for one that is asked to say what it checked first.
//!
//! The prompt is the component's version, with the reviewer's revision
//! and the way it reads: the words that ask and the rule the reply is
//! read by are both in it.

use graphreact_kernel::{ActivationCtx, Component, Contract, HandlerError, Incoming, NodeBehavior};
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::chat::ChatAnswer;
use crate::seed::Seeds;
use crate::solver::{
    ask, failure_of, fenced_blocks, item_key, lines_outside_blocks, parts_in_order, props_of,
    role_version, take_kept, task_of, Part, Prompt, PromptError, SolverProps, TaskMessage, Why,
    ANSWER, DRAFT_SLOT, MODEL_ANSWER, MODEL_FAILED, NO_ANSWER, TASK_SLOT,
};

/// The component a reviewer node names.
pub const REVIEWER: &str = "Reviewer";

/// The revision of the reviewer: what it does with a reply. It is part
/// of the component's version, with the way the verdict is read.
pub const REVIEWER_REVISION: &str = "reviewer/2";

/// What an outcome says its review was, where the review could not be
/// read and the draft stands in its place.
pub const UNREADABLE: &str = "unreadable";

/// How a reviewer's reply is read for its verdict.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReadsVerdict {
    /// By the first run of letters in the reply.
    #[default]
    FirstWord,
    /// By the last line, outside any block of code, that is one of the
    /// two words and nothing else but marks around it.
    LastLine,
}

impl ReadsVerdict {
    /// The reviewer's revision under this way of reading.
    #[must_use]
    pub fn revision(self) -> String {
        let reads = match self {
            Self::FirstWord => "first_word",
            Self::LastLine => "last_line",
        };
        format!("{REVIEWER_REVISION}/{reads}")
    }
}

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

/// The last line of a reply, outside any block of code, that is one of
/// the two words and nothing else but marks around it, in capitals.
fn last_verdict_line(reply: &str) -> Option<String> {
    lines_outside_blocks(reply)
        .into_iter()
        .rev()
        .map(|line| {
            line.trim_matches(|c: char| !c.is_alphabetic())
                .to_uppercase()
        })
        .find(|word| word == APPROVED || word == REVISED)
}

/// Read a reviewer's reply.
///
/// A reply that did not end of its own accord is cut off, whatever it
/// holds. Otherwise its verdict is read as `verdict` says: its first
/// word, or its last line that is a verdict. [`APPROVED`]: the draft
/// stands, whatever else the reply holds. [`REVISED`]: the reply must
/// hold exactly one block of code that is not empty. Neither word where
/// it is looked for is no verdict.
pub fn read_review(answer: &ChatAnswer, verdict: ReadsVerdict) -> Result<Review, Why> {
    if answer.finish_reason != "stop" {
        return Err(Why::CutOff);
    }
    let word = match verdict {
        ReadsVerdict::FirstWord => Some(first_word(&answer.content)),
        ReadsVerdict::LastLine => last_verdict_line(&answer.content),
    };
    match word.as_deref() {
        Some(APPROVED) => Ok(Review::Approved),
        Some(REVISED) => {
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

/// The looser rule's revision. A judging that reads reviews again by
/// it says which rule it read them by.
pub const LOOSE_RULE: &str = "loosely/1";

/// How far from [`REVISED`] a word may be and still be taken for it
/// misspelt: this many letters put in, left out or changed.
pub const MISSPELT_BY_AT_MOST: usize = 2;

/// The looser form a review was read by, where the reading by its last
/// verdict line could not read it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Loosely {
    /// Its verdict stands alone inside a fence, as if it were code.
    VerdictInAFence,
    /// A word close to [`REVISED`] stands alone on a line, and the
    /// reply's one block of code stands after it.
    MisspeltVerdict,
    /// It gives no verdict, and holds one block of code that is not
    /// the draft.
    CodeWithNoVerdict,
}

impl Loosely {
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::VerdictInAFence => "verdict_in_a_fence",
            Self::MisspeltVerdict => "misspelt_verdict",
            Self::CodeWithNoVerdict => "code_with_no_verdict",
        }
    }
}

/// How many letters must be put in, left out or changed to make one
/// word of another.
fn edits(one: &str, other: &str) -> usize {
    let (one, other): (Vec<char>, Vec<char>) = (one.chars().collect(), other.chars().collect());
    let mut row: Vec<usize> = (0..=other.len()).collect();
    for (at, a) in one.iter().enumerate() {
        let mut before = row[0];
        row[0] = at + 1;
        for (to, b) in other.iter().enumerate() {
            let changed = before + usize::from(a != b);
            before = row[to + 1];
            row[to + 1] = changed.min(row[to] + 1).min(before + 1);
        }
    }
    row[other.len()]
}

/// Read a reviewer's reply by a looser rule than
/// [`ReadsVerdict::LastLine`], [`LOOSE_RULE`]. `draft` is the draft the
/// reviewer was shown.
///
/// A reply that rule reads is read as that rule reads it, and the form
/// is `None`. A reply that was cut off stays cut off. Any other is read
/// in the first of three further forms that fits it:
///
/// - **A verdict inside a fence.** A block that holds one of the two
///   words and nothing else but marks around it is a verdict, and is no
///   block of code. The last verdict of the reply, on a line of its own
///   or in such a block, is then its verdict, and [`REVISED`] must have
///   exactly one block of code that is not empty, as it must by the
///   stricter rule.
/// - **A misspelt verdict followed by code.** The reply holds no
///   verdict, and a line of it is one word that is within
///   [`MISSPELT_BY_AT_MOST`] letters of [`REVISED`]. The reply holds
///   exactly one block, not empty, and it stands after that line: the
///   block is the answer.
/// - **Corrected code with no verdict.** The reply holds no verdict,
///   and exactly one block, not empty, that is not the draft character
///   for character: the block is the answer.
///
/// Whatever fits none of them is as unreadable as it was, for the
/// reason the stricter rule gave.
pub fn read_review_loosely(
    answer: &ChatAnswer,
    draft: &str,
) -> Result<(Review, Option<Loosely>), Why> {
    let why = match read_review(answer, ReadsVerdict::LastLine) {
        Ok(review) => return Ok((review, None)),
        Err(why) => why,
    };
    if why == Why::CutOff {
        return Err(why);
    }
    let bare = |text: &str| {
        text.trim_matches(|c: char| !c.is_alphabetic())
            .to_uppercase()
    };
    let parts = parts_in_order(&answer.content);
    // The last verdict of the reply, wherever it stands: on a line of
    // its own, or alone in a fence. The last line that is REVISED
    // misspelt. And the blocks that are no verdict, each with its place.
    let (mut verdict, mut misspelt) = (None, None);
    let mut code: Vec<(usize, &String)> = Vec::new();
    for (at, part) in parts.iter().enumerate() {
        match part {
            Part::Line(line) => {
                let word = bare(line);
                if word == APPROVED || word == REVISED {
                    verdict = Some(word);
                } else if !word.is_empty()
                    && word.chars().all(char::is_alphabetic)
                    && edits(&word, REVISED) <= MISSPELT_BY_AT_MOST
                {
                    misspelt = Some(at);
                }
            }
            Part::Block(block) => {
                let word = bare(block);
                if word == APPROVED || word == REVISED {
                    verdict = Some(word);
                } else {
                    code.push((at, block));
                }
            }
        }
    }
    // The one block of code, where there is exactly one and it is not
    // empty, and where it stands.
    let one = match code.as_slice() {
        [(at, block)] if !block.trim().is_empty() => Some((*at, (*block).clone())),
        _ => None,
    };
    if let Some(verdict) = verdict {
        // The stricter rule failed, so a verdict stood in a fence: with
        // none there it read this same verdict over these same blocks.
        // The fence that held a verdict was a block to it, and is none
        // here.
        return match (verdict.as_str(), one) {
            (APPROVED, _) => Ok((Review::Approved, Some(Loosely::VerdictInAFence))),
            (_, Some((_, text))) => Ok((Review::Revised(text), Some(Loosely::VerdictInAFence))),
            _ => Err(why),
        };
    }
    match (misspelt, one) {
        (Some(word), Some((block, text))) if block > word => {
            Ok((Review::Revised(text), Some(Loosely::MisspeltVerdict)))
        }
        (_, Some((_, text))) if text != draft => {
            Ok((Review::Revised(text), Some(Loosely::CodeWithNoVerdict)))
        }
        _ => Err(why),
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
    verdict: ReadsVerdict,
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
                match read_review(&answer, self.verdict) {
                    Ok(Review::Approved) => ctx.emit(
                        ANSWER,
                        json!({ "text": draft, "task": task, "review": "approved" }),
                    )?,
                    Ok(Review::Revised(text)) => ctx.emit(
                        ANSWER,
                        json!({ "text": text, "task": task, "review": "revised" }),
                    )?,
                    // A review that cannot be read is no reason to lose
                    // the draft: the draft stands, and the outcome says
                    // that the review could not be read, and why.
                    Err(why) => ctx.emit(
                        ANSWER,
                        json!({
                            "text": draft,
                            "task": task,
                            "review": UNREADABLE,
                            "why": why.as_str(),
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

/// The version of the reviewer under `prompt`, reading its verdict as
/// `verdict` says.
#[must_use]
pub fn reviewer_version(prompt: &Prompt, verdict: ReadsVerdict) -> String {
    role_version(&verdict.revision(), &[prompt], &[])
}

/// The reviewer under one prompt, reading its verdict as `verdict`
/// says, with the store's seeds.
///
/// Register it under [`REVIEWER`]. Its version is [`reviewer_version`].
/// The prompt is to be one made by [`review_prompt`]. Its outcome is an
/// answer, or word that its call failed: a review that cannot be read
/// leaves the draft as the answer.
#[must_use]
pub fn reviewer(prompt: Prompt, verdict: ReadsVerdict, seeds: Seeds) -> Component {
    let version = reviewer_version(&prompt, verdict);
    Component::new(
        Contract::new()
            .accepts([ANSWER, MODEL_ANSWER, MODEL_FAILED])
            .emits([ANSWER, NO_ANSWER]),
        Reviewer {
            prompt,
            verdict,
            seeds,
        },
    )
    .version(version)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn first(answer: &ChatAnswer) -> Result<Review, Why> {
        read_review(answer, ReadsVerdict::FirstWord)
    }

    fn last(answer: &ChatAnswer) -> Result<Review, Why> {
        read_review(answer, ReadsVerdict::LastLine)
    }

    fn reply(content: &str, finish_reason: &str) -> ChatAnswer {
        ChatAnswer {
            content: content.to_owned(),
            thinking: String::new(),
            finish_reason: finish_reason.to_owned(),
            usage: None,
            tool_calls: Vec::new(),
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
                first(&reply(content, "stop")),
                Ok(Review::Approved),
                "{content:?}"
            );
        }
    }

    #[test]
    fn a_reply_that_begins_revised_must_hold_one_block_which_is_the_answer() {
        assert_eq!(
            first(&reply(
                "REVISED\n\n```python\ndef add(a, b):\n    return a + b\n```\n",
                "stop"
            )),
            Ok(Review::Revised("def add(a, b):\n    return a + b\n".into()))
        );
        // The word, joined to what follows it, is still the word.
        assert_eq!(
            first(&reply("Revised:\n```\nx = 1\n```", "stop")),
            Ok(Review::Revised("x = 1\n".into()))
        );
        assert_eq!(
            first(&reply("REVISED, but I have no code to give.", "stop")),
            Err(Why::NoBlock)
        );
        assert_eq!(
            first(&reply("REVISED\n```python\n\n```", "stop")),
            Err(Why::NoBlock)
        );
        assert_eq!(
            first(&reply(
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
                first(&reply(content, "stop")),
                Err(Why::NoVerdict),
                "{content:?}"
            );
        }
    }

    #[test]
    fn a_reply_that_was_cut_off_is_cut_off_whatever_it_begins_with() {
        assert_eq!(first(&reply("APPROVED", "length")), Err(Why::CutOff));
        assert_eq!(
            first(&reply("REVISED\n```python\ndef f():", "length")),
            Err(Why::CutOff)
        );
        assert_eq!(first(&reply("APPROVED", "")), Err(Why::CutOff));
    }

    const DRAFT: &str = "def f():\n    return 1\n";
    const OTHER: &str = "def f():\n    return 2\n";

    fn loosely(content: &str) -> Result<(Review, Option<Loosely>), Why> {
        read_review_loosely(&reply(content, "stop"), DRAFT)
    }

    fn fenced(code: &str) -> String {
        format!("```python\n{code}```\n")
    }

    #[test]
    fn a_reply_the_stricter_rule_reads_is_read_as_it_reads_it() {
        assert_eq!(
            loosely("All the examples hold.\n\nAPPROVED"),
            Ok((Review::Approved, None))
        );
        assert_eq!(
            loosely(&format!(
                "It is off by one.\n\nREVISED\n\n{}",
                fenced(OTHER)
            )),
            Ok((Review::Revised(OTHER.to_owned()), None))
        );
        // And what it could not use of a verdict on a line of its own,
        // the looser rule cannot use either: REVISED with no block, and
        // with two.
        assert_eq!(loosely("It is wrong.\n\nREVISED"), Err(Why::NoBlock));
        assert_eq!(
            loosely(&format!("REVISED\n{}{}", fenced(OTHER), fenced(DRAFT))),
            Err(Why::SeveralBlocks)
        );
        // A reply that was cut off is cut off, whatever it holds.
        assert_eq!(
            read_review_loosely(&reply("```\nAPPROVED\n```\n", "length"), DRAFT),
            Err(Why::CutOff)
        );
    }

    #[test]
    fn a_verdict_alone_inside_a_fence_is_a_verdict_and_no_block_of_code() {
        let form = Some(Loosely::VerdictInAFence);
        assert_eq!(
            loosely("I found nothing wrong.\n\n```\nAPPROVED\n```\n"),
            Ok((Review::Approved, form))
        );
        assert_eq!(
            loosely("Fine.\n\n```text\n**Approved.**\n```"),
            Ok((Review::Approved, form))
        );
        // REVISED in a fence, and then the one block of code.
        assert_eq!(
            loosely(&format!(
                "Off by one.\n```\nREVISED\n```\n{}",
                fenced(OTHER)
            )),
            Ok((Review::Revised(OTHER.to_owned()), form))
        );
        // With no block of code, or with two, it is as unreadable as it
        // was: by the stricter rule it held no verdict.
        assert_eq!(loosely("```\nREVISED\n```\n"), Err(Why::NoVerdict));
        assert_eq!(
            loosely(&format!(
                "```\nREVISED\n```\n{}{}",
                fenced(OTHER),
                fenced(DRAFT)
            )),
            Err(Why::NoVerdict)
        );
        // The last verdict is the reply's, wherever each stands: on a
        // line of its own and then in a fence, or in two fences.
        assert_eq!(
            loosely(&format!(
                "REVISED\n{}\nOn reflection:\n```\nAPPROVED\n```\n",
                fenced(OTHER)
            )),
            Ok((Review::Approved, form))
        );
        assert_eq!(
            loosely(&format!(
                "```\nAPPROVED\n```\nOn reflection:\n\nREVISED\n{}",
                fenced(OTHER)
            )),
            Ok((Review::Revised(OTHER.to_owned()), form))
        );
        assert_eq!(
            loosely(&format!(
                "```\nREVISED\n```\n{}\nOn reflection:\n```\nAPPROVED\n```\n",
                fenced(OTHER)
            )),
            Ok((Review::Approved, form))
        );
        // A block that holds a verdict among other things is code.
        assert_eq!(
            loosely("```\n# APPROVED\nx = 1\n```\n"),
            Ok((
                Review::Revised("# APPROVED\nx = 1\n".to_owned()),
                Some(Loosely::CodeWithNoVerdict)
            ))
        );
    }

    #[test]
    fn a_word_close_to_revised_on_a_line_of_its_own_is_revised_where_one_block_follows_it() {
        let form = Some(Loosely::MisspeltVerdict);
        for word in ["REISED", "REVIEWED", "Revise", "**REVISSED**"] {
            assert_eq!(
                loosely(&format!("It is off by one.\n\n{word}\n\n{}", fenced(OTHER))),
                Ok((Review::Revised(OTHER.to_owned()), form)),
                "{word}"
            );
        }
        // The block is the answer even where it is the draft again, as
        // it is after REVISED itself.
        assert_eq!(
            loosely(&format!("REISED\n{}", fenced(DRAFT))),
            Ok((Review::Revised(DRAFT.to_owned()), form))
        );
        // With no block after it, it is no verdict: and then nothing
        // of the reply is one.
        assert_eq!(loosely("Looked at it.\n\nREVIEWED"), Err(Why::NoVerdict));
        assert_eq!(
            loosely(&format!("{}\nREVIEWED", fenced(DRAFT))),
            Err(Why::NoVerdict)
        );
        assert_eq!(
            loosely(&format!("REISED\n{}{}", fenced(OTHER), fenced(DRAFT))),
            Err(Why::NoVerdict)
        );
        // A word three letters off, or one of several on its line, is
        // not REVISED misspelt. What follows is then code with no
        // verdict, or the draft again with none.
        assert_eq!(edits("REVISION", REVISED), 3);
        assert_eq!(edits("REVIEWED", REVISED), 2);
        assert_eq!(edits("REISED", REVISED), 1);
        assert_eq!(edits(REVISED, REVISED), 0);
        assert_eq!(edits("", REVISED), 7);
        for said in ["REVISION", "NOW REISED"] {
            assert_eq!(
                loosely(&format!("{said}\n{}", fenced(DRAFT))),
                Err(Why::NoVerdict),
                "{said}"
            );
            assert_eq!(
                loosely(&format!("{said}\n{}", fenced(OTHER))),
                Ok((
                    Review::Revised(OTHER.to_owned()),
                    Some(Loosely::CodeWithNoVerdict)
                )),
                "{said}"
            );
        }
    }

    #[test]
    fn one_block_that_is_not_the_draft_is_a_revision_where_no_verdict_is_given() {
        let form = Some(Loosely::CodeWithNoVerdict);
        assert_eq!(
            loosely(&format!("The draft is REVISED.\n\n{}", fenced(OTHER))),
            Ok((Review::Revised(OTHER.to_owned()), form))
        );
        assert_eq!(
            loosely(&fenced(OTHER)),
            Ok((Review::Revised(OTHER.to_owned()), form))
        );
        // The draft again is no correction, two blocks are no one
        // answer, and an empty block is none.
        assert_eq!(
            loosely(&format!("It looks right.\n\n{}", fenced(DRAFT))),
            Err(Why::NoVerdict)
        );
        assert_eq!(
            loosely(&format!("{}{}", fenced(OTHER), fenced(OTHER))),
            Err(Why::NoVerdict)
        );
        assert_eq!(loosely("```\n```\n"), Err(Why::NoVerdict));
        assert_eq!(loosely("It looks right to me."), Err(Why::NoVerdict));
    }

    #[test]
    fn the_forms_are_stated_by_a_word_each() {
        for (form, word) in [
            (Loosely::VerdictInAFence, "verdict_in_a_fence"),
            (Loosely::MisspeltVerdict, "misspelt_verdict"),
            (Loosely::CodeWithNoVerdict, "code_with_no_verdict"),
        ] {
            assert_eq!(form.as_str(), word);
            assert_eq!(serde_json::to_value(form).unwrap(), json!(word));
        }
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
        assert_eq!(
            reviewer_version(&one, ReadsVerdict::FirstWord),
            reviewer_version(&one.clone(), ReadsVerdict::FirstWord)
        );
        assert_ne!(
            reviewer_version(&one, ReadsVerdict::FirstWord),
            reviewer_version(&other, ReadsVerdict::FirstWord)
        );
        assert_ne!(
            reviewer_version(&one, ReadsVerdict::FirstWord),
            reviewer_version(&told, ReadsVerdict::FirstWord)
        );
        assert!(reviewer_version(&one, ReadsVerdict::FirstWord).starts_with("r-"));
        // The same words under another role's revision are another
        // version: a prompt cannot pass from one role to another.
        assert_ne!(
            reviewer_version(&one, ReadsVerdict::FirstWord),
            role_version("solver/2", &[&one], &[])
        );
        assert_ne!(
            reviewer_version(&one, ReadsVerdict::FirstWord),
            one.version()
        );
    }

    #[test]
    fn a_reviewer_that_says_what_it_checked_first_is_read_by_its_last_verdict_line() {
        // A few sentences, and then the word on a line of its own.
        assert_eq!(
            last(&reply(
                "I checked the empty list and negative numbers. Both are handled.\n\nAPPROVED",
                "stop"
            )),
            Ok(Review::Approved)
        );
        assert_eq!(
            last(&reply(
                "The draft divides where it should halve and round down.\n\n**REVISED**\n\n```python\ndef halve(n):\n    return n // 2\n```\n",
                "stop"
            )),
            Ok(Review::Revised("def halve(n):\n    return n // 2\n".into()))
        );
        // What it says before may use either word, and decides nothing:
        // the last line that is a verdict does.
        assert_eq!(
            last(&reply(
                "At first this looked fit to be approved.\nAPPROVED\nBut it fails on nought.\nREVISED\n```\nx = 1\n```",
                "stop"
            )),
            Ok(Review::Revised("x = 1\n".into()))
        );
        // A word inside the block of code is no verdict.
        assert_eq!(
            last(&reply(
                "It is right as it stands.\nAPPROVED\n```python\n# REVISED\nx = 1\n```",
                "stop"
            )),
            Ok(Review::Approved)
        );
        // Read by its first word, the same reply has no verdict.
        assert_eq!(
            first(&reply("I checked it.\n\nAPPROVED", "stop")),
            Err(Why::NoVerdict)
        );
    }

    #[test]
    fn a_verdict_that_is_not_on_a_line_of_its_own_is_not_read_as_the_last_line() {
        for content in [
            "",
            "I checked it and it is APPROVED.",
            "Verdict: APPROVED",
            "It should be revised, I think.",
            "```python\nAPPROVED\n```",
        ] {
            assert_eq!(
                last(&reply(content, "stop")),
                Err(Why::NoVerdict),
                "{content:?}"
            );
        }
        // Revised, with no block, with an empty one, and with two.
        assert_eq!(
            last(&reply("It is wrong.\nREVISED", "stop")),
            Err(Why::NoBlock)
        );
        assert_eq!(
            last(&reply("REVISED\n```\na = 1\n```\n```\na = 2\n```", "stop")),
            Err(Why::SeveralBlocks)
        );
        assert_eq!(
            last(&reply("All good.\nAPPROVED", "length")),
            Err(Why::CutOff)
        );
    }

    #[test]
    fn the_way_a_reviewer_reads_is_part_of_its_version_and_is_stated_by_a_word() {
        let prompt = review_prompt("r", None, "{task}\n{draft}").unwrap();
        assert_ne!(
            reviewer_version(&prompt, ReadsVerdict::FirstWord),
            reviewer_version(&prompt, ReadsVerdict::LastLine)
        );
        let seeds = Seeds::with_offset(0);
        assert_eq!(
            reviewer(prompt.clone(), ReadsVerdict::LastLine, seeds).version,
            reviewer_version(&prompt, ReadsVerdict::LastLine)
        );
        assert_eq!(
            serde_json::to_value(ReadsVerdict::LastLine).unwrap(),
            serde_json::json!("last_line")
        );
        assert_eq!(
            serde_json::from_value::<ReadsVerdict>(serde_json::json!("first_word")).unwrap(),
            ReadsVerdict::FirstWord
        );
        assert_eq!(ReadsVerdict::default(), ReadsVerdict::FirstWord);
        // A review that cannot be read is an answer too: the reviewer
        // has no unusable outcome to give.
        let emits = &reviewer(prompt, ReadsVerdict::FirstWord, seeds)
            .contract
            .emits;
        assert!(emits.contains(ANSWER) && emits.contains(NO_ANSWER));
        assert!(!emits.contains(crate::solver::UNUSABLE));
    }
}
