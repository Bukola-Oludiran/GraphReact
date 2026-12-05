//! The solver: a node that puts one task to one model and says what came
//! of it.
//!
//! One model call for each activation. The first activation takes the
//! task and asks for the call; the second takes the model's answer, or
//! word that the call failed, and emits the outcome.
//!
//! There are three outcomes, each an ordinary message:
//!
//! - [`ANSWER`]: the reply held one block of code, which is the answer.
//! - [`UNUSABLE`]: the model replied, and the reply cannot be read as an
//!   answer. The outcome says why.
//! - [`NO_ANSWER`]: the call failed for good.
//!
//! None of them is a failed handler, so none counts toward suspension.
//!
//! Each prompt is a version of the component. The lab makes the version
//! from the author's label and a hash of the prompt's text, so a prompt
//! that is edited cannot keep its version.
//!
//! The solver has two revisions, and each is a version of its own.
//!
//! - The first emits its outcome and nothing with it. It is what ran
//!   before the lab had more than one node that calls a model, and it
//!   stays so that a store made then can be opened.
//! - The second carries the task in every outcome, so that a node after
//!   it has the task as well as the draft. And it can be handed a draft
//!   back with what was wrong with it, [`RETURNED`], and tries once
//!   more under a second prompt. What it will need when the model's
//!   reply comes is kept in the node's state meanwhile, under the id of
//!   the item it is working on.

use std::time::Duration;

use graphreact_kernel::{
    ActivationCtx, Component, Components, Contract, EdgeSpec, EffectRequest, EffectTerms,
    HandlerError, Incoming, NodeBehavior, NodeSpec,
};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sha2::{Digest, Sha256};

use crate::chat::{ChatAnswer, ChatMessage, ChatRequest, ModelIdentity, Sampling};
use crate::model::{CHAT, MODEL};
use crate::seed::Seeds;

/// The component a solver node names.
pub const SOLVER: &str = "Solver";
/// The component a collector node names.
pub const COLLECTOR: &str = "Collector";
/// The one version of the collector.
pub const COLLECTOR_VERSION: &str = "1";

/// A task, sent in from outside: `{"task": name, "prompt": text}`.
pub const TASK: &str = "task";
/// The model's answer coming back to the solver.
pub const MODEL_ANSWER: &str = "model.answer";
/// Word to the solver that the call failed.
pub const MODEL_FAILED: &str = "model.failed";

/// Outcome: `{"text": the code}`.
pub const ANSWER: &str = "answer";
/// Outcome: `{"why": why, "reply": the reply, "finish_reason": the endpoint's word}`.
pub const UNUSABLE: &str = "unusable";
/// Outcome: `{"kind": the kernel's kind, "error": what was said}`.
pub const NO_ANSWER: &str = "no_answer";

/// The kind a [`NO_ANSWER`] has when the adapter's failure was not one
/// the kernel has a kind for: the call failed, was not final, and no
/// attempt was left.
pub const ADAPTER_ERROR: &str = "adapter_error";

/// The three outcomes.
pub const OUTCOMES: [&str; 3] = [ANSWER, UNUSABLE, NO_ANSWER];

/// A draft handed back to the solver that wrote it:
/// `{"task": the task, "draft": the code, "error": what was wrong}`.
pub const RETURNED: &str = "returned";

/// What stands in a prompt for the task's own text.
pub const TASK_SLOT: &str = "{task}";
/// What stands in a prompt for a draft of an answer.
pub const DRAFT_SLOT: &str = "{draft}";
/// What stands in a prompt for what was found wrong with a draft.
pub const ERROR_SLOT: &str = "{error}";

/// The revision of the solver that carries the task and can try again.
/// It is part of that solver's version.
pub const SOLVER_REVISION: &str = "solver/2";

/// Put `with` into `template`: each slot's text where the slot stands.
///
/// The template is read once, from its start. What is put in is not
/// read again, so a task whose own text holds `{draft}` keeps it.
#[must_use]
pub fn fill(template: &str, with: &[(&str, &str)]) -> String {
    let mut filled = String::with_capacity(template.len());
    let mut rest = template;
    loop {
        let next = with
            .iter()
            .filter_map(|(slot, text)| rest.find(slot).map(|at| (at, *slot, *text)))
            .min_by_key(|(at, _, _)| *at);
        let Some((at, slot, text)) = next else {
            filled.push_str(rest);
            return filled;
        };
        filled.push_str(&rest[..at]);
        filled.push_str(text);
        rest = &rest[at + slot.len()..];
    }
}

/// A prompt: what the model is told before the task, and how the task is
/// put to it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Prompt {
    label: String,
    system: Option<String>,
    user: String,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum PromptError {
    #[error("a prompt's label must not be empty")]
    NoLabel,
    #[error("the prompt has no `{{task}}` in it, so the task would not be put to the model")]
    NoSlot,
    #[error("prompt `{label}` has no `{slot}` in it, so the model would not be shown that")]
    Missing { label: String, slot: String },
}

impl Prompt {
    /// A prompt under the author's `label`. `user` is the message the
    /// model is sent, with [`TASK_SLOT`] where the task's text goes.
    pub fn new(label: impl Into<String>, user: impl Into<String>) -> Result<Self, PromptError> {
        let (label, user) = (label.into(), user.into());
        if label.trim().is_empty() {
            return Err(PromptError::NoLabel);
        }
        if !user.contains(TASK_SLOT) {
            return Err(PromptError::NoSlot);
        }
        Ok(Self {
            label,
            system: None,
            user,
        })
    }

    /// A prompt that puts more than the task to the model: `user` must
    /// hold every one of `slots`.
    pub fn with_slots(
        label: impl Into<String>,
        user: impl Into<String>,
        slots: &[&str],
    ) -> Result<Self, PromptError> {
        let (label, user) = (label.into(), user.into());
        if label.trim().is_empty() {
            return Err(PromptError::NoLabel);
        }
        if let Some(slot) = slots.iter().find(|slot| !user.contains(**slot)) {
            return Err(PromptError::Missing {
                label,
                slot: (*slot).to_owned(),
            });
        }
        Ok(Self {
            label,
            system: None,
            user,
        })
    }

    /// The author's label.
    #[must_use]
    pub fn label(&self) -> &str {
        &self.label
    }

    /// What the model is told before anything else.
    #[must_use]
    pub fn with_system(mut self, system: impl Into<String>) -> Self {
        self.system = Some(system.into());
        self
    }

    /// The component version this prompt is: the label, and the first
    /// twelve hex digits of a SHA-256 over the prompt's text.
    #[must_use]
    pub fn version(&self) -> String {
        let mut hash = Sha256::new();
        // The two parts are kept apart, and a prompt with no system
        // message is told from one whose system message is empty.
        match &self.system {
            Some(system) => {
                hash.update(b"system:");
                hash.update(
                    u64::try_from(system.len())
                        .unwrap_or(u64::MAX)
                        .to_be_bytes(),
                );
                hash.update(system.as_bytes());
            }
            None => hash.update(b"no-system:"),
        }
        hash.update(b"user:");
        hash.update(self.user.as_bytes());
        let hex = hash
            .finalize()
            .iter()
            .take(6)
            .fold(String::new(), |mut hex, byte| {
                use std::fmt::Write as _;
                let _ = write!(hex, "{byte:02x}");
                hex
            });
        format!("{}-{hex}", self.label)
    }

    /// The prompt as one text, for something that takes one: what is
    /// said first, if anything, and then the task put as the prompt
    /// puts it.
    #[must_use]
    pub fn text(&self, task: &str) -> String {
        let asked = self.user.replace(TASK_SLOT, task);
        match &self.system {
            Some(system) => format!("{system}\n\n{asked}"),
            None => asked,
        }
    }

    /// The messages that put `task` to a model.
    #[must_use]
    pub fn messages(&self, task: &str) -> Vec<ChatMessage> {
        self.filled(&[(TASK_SLOT, task)])
    }

    /// The messages that put `with` to a model: each slot's text where
    /// the slot stands in the user message.
    #[must_use]
    pub fn filled(&self, with: &[(&str, &str)]) -> Vec<ChatMessage> {
        let mut messages = Vec::with_capacity(2);
        if let Some(system) = &self.system {
            messages.push(ChatMessage::system(system.clone()));
        }
        messages.push(ChatMessage::user(fill(&self.user, with)));
        messages
    }

    /// Take this prompt's texts into a hash, each with its length, so
    /// that where one ends and the next begins is part of what is
    /// hashed.
    fn absorb(&self, hash: &mut Sha256) {
        let mut part = |name: &[u8], text: &str| {
            hash.update(name);
            hash.update(u64::try_from(text.len()).unwrap_or(u64::MAX).to_be_bytes());
            hash.update(text.as_bytes());
        };
        part(b"label:", &self.label);
        match &self.system {
            Some(system) => part(b"system:", system),
            None => part(b"no-system:", ""),
        }
        part(b"user:", &self.user);
    }
}

/// The version of a component that is `revision` of a role, under
/// `prompts`, with whatever other `texts` it puts to a model: the first
/// prompt's label, and the first twelve hex digits of a SHA-256 over
/// the revision and every text.
///
/// So the code that reads a reply and the words that ask for it are
/// both in the version, and neither can change under it.
///
/// # Panics
/// If there is no prompt.
#[must_use]
pub fn role_version(revision: &str, prompts: &[&Prompt], texts: &[&str]) -> String {
    let mut hash = Sha256::new();
    hash.update(b"revision:");
    hash.update(
        u64::try_from(revision.len())
            .unwrap_or(u64::MAX)
            .to_be_bytes(),
    );
    hash.update(revision.as_bytes());
    for prompt in prompts {
        prompt.absorb(&mut hash);
    }
    for text in texts {
        hash.update(b"text:");
        hash.update(u64::try_from(text.len()).unwrap_or(u64::MAX).to_be_bytes());
        hash.update(text.as_bytes());
    }
    let hex = hash
        .finalize()
        .iter()
        .take(6)
        .fold(String::new(), |mut hex, byte| {
            use std::fmt::Write as _;
            let _ = write!(hex, "{byte:02x}");
            hex
        });
    let label = &prompts.first().expect("a role has a prompt").label;
    format!("{label}-{hex}")
}

/// What a solver node is told by its props: which model, how it is
/// sampled, and how often the call is tried. They are in the structure,
/// so its digest says which model a structure ran.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SolverProps {
    pub model: ModelIdentity,
    pub settings: Sampling,
    /// How many times the call may be made in all.
    pub attempts: u32,
    /// How long to wait after an attempt fails before the next.
    pub retry_wait_ms: u64,
    /// How long one attempt may take, from the moment its request is
    /// sent.
    pub call_limit_ms: u64,
}

impl SolverProps {
    /// One attempt at each call, of five minutes at most.
    #[must_use]
    pub fn new(model: ModelIdentity, settings: Sampling) -> Self {
        Self {
            model,
            settings,
            attempts: 1,
            retry_wait_ms: 0,
            call_limit_ms: u64::try_from(crate::model::DEFAULT_CALL_LIMIT.as_millis())
                .unwrap_or(u64::MAX),
        }
    }

    /// How long one attempt may take, from the moment its request is
    /// sent.
    #[must_use]
    pub fn with_call_limit(mut self, limit: Duration) -> Self {
        self.call_limit_ms = u64::try_from(limit.as_millis()).unwrap_or(u64::MAX);
        self
    }

    #[must_use]
    pub fn retrying(mut self, attempts: u32, wait: Duration) -> Self {
        self.attempts = attempts;
        self.retry_wait_ms = u64::try_from(wait.as_millis()).unwrap_or(u64::MAX);
        self
    }
}

/// Why a reply cannot be read as an answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Why {
    /// The reply did not end of its own accord: it ran out of tokens, or
    /// the endpoint did not say that the model ended it.
    CutOff,
    /// The reply holds no block of code, or one with nothing in it.
    NoBlock,
    /// The reply holds more than one block of code.
    SeveralBlocks,
    /// A reviewer's reply begins with neither of the two words that
    /// say what it made of the draft.
    NoVerdict,
    /// A selector's reply names none of the answers it was shown.
    NoChoice,
    /// A selector was handed no answer that could be used.
    NoneUsable,
}

impl Why {
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::CutOff => "cut_off",
            Self::NoBlock => "no_block",
            Self::SeveralBlocks => "several_blocks",
            Self::NoVerdict => "no_verdict",
            Self::NoChoice => "no_choice",
            Self::NoneUsable => "none_usable",
        }
    }
}

/// How many backticks open the line, if it is a fence, and what follows
/// them on it.
fn fence(line: &str) -> Option<(usize, &str)> {
    let indent = line.len() - line.trim_start_matches(' ').len();
    if indent > 3 {
        return None;
    }
    let rest = &line[indent..];
    let ticks = rest.len() - rest.trim_start_matches('`').len();
    (ticks >= 3).then(|| (ticks, &rest[ticks..]))
}

/// The lines of a reply that are in no block of code and are no fence
/// of one, in order. A fence that is never closed opens no block, so
/// the lines after it are among them.
#[must_use]
pub fn lines_outside_blocks(reply: &str) -> Vec<&str> {
    let lines: Vec<&str> = reply.lines().collect();
    let mut inside = vec![false; lines.len()];
    let mut open: Option<(usize, usize)> = None;
    for (at, line) in lines.iter().enumerate() {
        match (open, fence(line)) {
            (None, Some((ticks, after))) if !after.contains('`') => open = Some((ticks, at)),
            (Some((ticks, opened)), Some((closing, after)))
                if closing >= ticks && after.trim().is_empty() =>
            {
                for mark in &mut inside[opened..=at] {
                    *mark = true;
                }
                open = None;
            }
            _ => {}
        }
    }
    lines
        .into_iter()
        .zip(inside)
        .filter(|(_, inside)| !inside)
        .map(|(line, _)| line)
        .collect()
}

/// The blocks of code in a reply: what stands between a line of three or
/// more backticks and the next line of at least as many.
///
/// A fence may be indented by up to three spaces, and its opening line
/// may name a language. A fence that is never closed opens no block.
#[must_use]
pub fn fenced_blocks(reply: &str) -> Vec<String> {
    let mut blocks = Vec::new();
    let mut open: Option<(usize, Vec<&str>)> = None;
    for line in reply.lines() {
        match &mut open {
            None => {
                // An opening fence may be followed by a language, which
                // may not itself hold a backtick.
                if let Some((ticks, after)) = fence(line) {
                    if !after.contains('`') {
                        open = Some((ticks, Vec::new()));
                    }
                }
            }
            Some((ticks, lines)) => match fence(line) {
                Some((closing, after)) if closing >= *ticks && after.trim().is_empty() => {
                    let mut block = lines.join("\n");
                    if !lines.is_empty() {
                        block.push('\n');
                    }
                    blocks.push(block);
                    open = None;
                }
                _ => lines.push(line),
            },
        }
    }
    blocks
}

/// One part of a reply: a line that is in no block of code and is no
/// fence of one, or a block.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Part<'a> {
    Line(&'a str),
    Block(String),
}

/// A reply part by part, in the order the parts stand: its lines as
/// [`lines_outside_blocks`] has them, and its blocks as
/// [`fenced_blocks`] has them, each where it stands among the lines.
#[must_use]
pub(crate) fn parts_in_order(reply: &str) -> Vec<Part<'_>> {
    let lines: Vec<&str> = reply.lines().collect();
    // Each block that closes: the line of its opening fence, and of its
    // closing one.
    let mut blocks: Vec<(usize, usize)> = Vec::new();
    let mut open: Option<(usize, usize)> = None;
    for (at, line) in lines.iter().enumerate() {
        match (open, fence(line)) {
            (None, Some((ticks, after))) if !after.contains('`') => open = Some((ticks, at)),
            (Some((ticks, opened)), Some((closing, after)))
                if closing >= ticks && after.trim().is_empty() =>
            {
                blocks.push((opened, at));
                open = None;
            }
            _ => {}
        }
    }
    let mut parts = Vec::new();
    let mut next = 0;
    for (opened, closed) in blocks {
        parts.extend(lines[next..opened].iter().map(|line| Part::Line(line)));
        let inside = &lines[opened + 1..closed];
        let mut block = inside.join("\n");
        if !inside.is_empty() {
            block.push('\n');
        }
        parts.push(Part::Block(block));
        next = closed + 1;
    }
    parts.extend(lines[next..].iter().map(|line| Part::Line(line)));
    parts
}

/// Read a model's reply as an answer: the one block of code in it.
pub fn read_answer(answer: &ChatAnswer) -> Result<String, Why> {
    if answer.finish_reason != "stop" {
        return Err(Why::CutOff);
    }
    let mut blocks = fenced_blocks(&answer.content);
    match blocks.len() {
        0 => Err(Why::NoBlock),
        1 => {
            let block = blocks.remove(0);
            if block.trim().is_empty() {
                Err(Why::NoBlock)
            } else {
                Ok(block)
            }
        }
        _ => Err(Why::SeveralBlocks),
    }
}

/// The message a task is sent in as.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TaskMessage {
    /// What the task is called: its set and its name.
    pub task: String,
    /// The task's own text, which the prompt puts to the model.
    pub prompt: String,
    /// The files the task starts from, for a node that works on files.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub workspace: Option<crate::pi::WorkspaceRef>,
}

/// What a role keeps of a task while its model is asked: the task, and
/// which try at it this is.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct InHand {
    task: TaskMessage,
    #[serde(rename = "try")]
    attempt: u32,
}

/// The props of the node a handler is running as.
pub(crate) fn props_of<T: serde::de::DeserializeOwned>(
    ctx: &ActivationCtx<'_>,
    role: &str,
) -> Result<T, HandlerError> {
    serde_json::from_value(ctx.props().clone()).map_err(|error| {
        format!(
            "node `{}` has props that are not a {role}'s: {error}",
            ctx.node_id()
        )
        .into()
    })
}

/// Ask for one call to the model the node's props name.
pub(crate) fn ask(
    ctx: &mut ActivationCtx<'_>,
    props: SolverProps,
    messages: Vec<ChatMessage>,
    seed: crate::seed::Seed,
) -> Result<(), HandlerError> {
    let request = ChatRequest::new(
        props.model,
        props.settings,
        messages,
        seed,
        Duration::from_millis(props.call_limit_ms),
    );
    ctx.effect_with(
        EffectRequest {
            key: CHAT.to_owned(),
            adapter: MODEL.to_owned(),
            operation: CHAT.to_owned(),
            input: request.to_input(),
            result_type: MODEL_ANSWER.to_owned(),
            error_type: MODEL_FAILED.to_owned(),
        },
        EffectTerms::default().retrying(props.attempts, Duration::from_millis(props.retry_wait_ms)),
    )?;
    Ok(())
}

/// What a failed call comes to as an outcome: the kind and what was
/// said.
///
/// The kernel names the kind of a failure it has a name for: one that
/// was final, a time-out of its own, a call not made. Any other failure
/// of the adapter comes with none, and is given the kernel's code for
/// it.
pub(crate) fn failure_of(message: &Incoming) -> serde_json::Value {
    let text = |name: &str| message.payload.get(name).and_then(|value| value.as_str());
    json!({
        "kind": text("kind").unwrap_or(ADAPTER_ERROR),
        "error": text("error").unwrap_or_default(),
    })
}

/// The key a role keeps a task under in its node's state while a call
/// is out: the id of the item the activation is part of, which is the
/// message that brought the task and the message its reply answers.
pub(crate) fn item_key(ctx: &ActivationCtx<'_>) -> Result<String, HandlerError> {
    ctx.item()
        .map(|item| format!("item/{item}"))
        .ok_or_else(|| {
            format!(
                "node `{}` has no item in hand to keep a task under",
                ctx.node_id()
            )
            .into()
        })
}

/// Take back what was kept under `key`, and keep it no longer.
pub(crate) fn take_kept<T: serde::de::DeserializeOwned>(
    ctx: &mut ActivationCtx<'_>,
    key: &str,
) -> Result<T, HandlerError> {
    let kept = ctx
        .state(key)
        .filter(|kept| !kept.is_null())
        .cloned()
        .ok_or_else(|| {
            format!(
                "node `{}` was answered and holds nothing to say what it had asked",
                ctx.node_id()
            )
        })?;
    ctx.set_state(key, serde_json::Value::Null);
    serde_json::from_value(kept).map_err(|error| {
        format!(
            "node `{}` holds something that is not what it kept: {error}",
            ctx.node_id()
        )
        .into()
    })
}

/// The task an outcome carries with it.
pub(crate) fn task_of(payload: &serde_json::Value) -> Result<TaskMessage, HandlerError> {
    let task = payload
        .get("task")
        .ok_or("the outcome does not say which task it is of")?;
    serde_json::from_value(task.clone())
        .map_err(|error| format!("the outcome's task is not a task: {error}").into())
}

struct Solver {
    prompt: Prompt,
    /// How a draft that was handed back is put to the model, for a
    /// solver that can be handed one.
    second: Option<Prompt>,
    /// Whether this is the revision that carries the task.
    carries: bool,
    seeds: Seeds,
}

impl Solver {
    /// The first revision: the outcome and nothing with it.
    fn handle_bare(
        &self,
        ctx: &mut ActivationCtx<'_>,
        message: &Incoming,
    ) -> Result<(), HandlerError> {
        match message.message_type.as_str() {
            TASK => {
                let props: SolverProps = props_of(ctx, "solver")?;
                let task: TaskMessage = serde_json::from_value(message.payload.clone())
                    .map_err(|error| format!("the message is not a task: {error}"))?;
                // The seed is the lab's, from the message in hand. There
                // is no other way to make the request.
                ask(
                    ctx,
                    props,
                    self.prompt.messages(&task.prompt),
                    self.seeds.seed_for(message),
                )?;
            }
            MODEL_ANSWER => {
                let answer = ChatAnswer::from_result(&message.payload)?;
                match read_answer(&answer) {
                    Ok(text) => ctx.emit(ANSWER, json!({ "text": text }))?,
                    Err(why) => ctx.emit(
                        UNUSABLE,
                        json!({
                            "why": why.as_str(),
                            "reply": answer.content,
                            "finish_reason": answer.finish_reason,
                        }),
                    )?,
                };
            }
            MODEL_FAILED => {
                ctx.emit(NO_ANSWER, failure_of(message))?;
            }
            other => return Err(format!("a solver has nothing to do with `{other}`").into()),
        }
        Ok(())
    }

    /// The second revision: the task goes with every outcome, and a
    /// draft that is handed back is tried once more.
    fn handle_carrying(
        &self,
        ctx: &mut ActivationCtx<'_>,
        message: &Incoming,
    ) -> Result<(), HandlerError> {
        match message.message_type.as_str() {
            TASK => {
                let props: SolverProps = props_of(ctx, "solver")?;
                let task: TaskMessage = serde_json::from_value(message.payload.clone())
                    .map_err(|error| format!("the message is not a task: {error}"))?;
                let messages = self.prompt.messages(&task.prompt);
                let key = item_key(ctx)?;
                ctx.set_state(
                    key,
                    serde_json::to_value(InHand { task, attempt: 1 }).expect("valid JSON"),
                );
                ask(ctx, props, messages, self.seeds.seed_for(message))?;
            }
            RETURNED => {
                let second = self
                    .second
                    .as_ref()
                    .ok_or("this solver has no prompt for a draft that is handed back")?;
                let props: SolverProps = props_of(ctx, "solver")?;
                let task = task_of(&message.payload)?;
                let text = |name: &str| {
                    message
                        .payload
                        .get(name)
                        .and_then(|value| value.as_str())
                        .ok_or_else(|| format!("a draft was handed back with no `{name}`"))
                };
                let messages = second.filled(&[
                    (TASK_SLOT, task.prompt.as_str()),
                    (DRAFT_SLOT, text("draft")?),
                    (ERROR_SLOT, text("error")?),
                ]);
                let key = item_key(ctx)?;
                ctx.set_state(
                    key,
                    serde_json::to_value(InHand { task, attempt: 2 }).expect("valid JSON"),
                );
                // One model call in this activation, as in every other,
                // under the seed of the message that handed the draft
                // back.
                ask(ctx, props, messages, self.seeds.seed_for(message))?;
            }
            MODEL_ANSWER => {
                let key = item_key(ctx)?;
                let InHand { task, attempt } = take_kept(ctx, &key)?;
                let answer = ChatAnswer::from_result(&message.payload)?;
                match read_answer(&answer) {
                    Ok(text) => ctx.emit(
                        ANSWER,
                        json!({ "text": text, "task": task, "try": attempt }),
                    )?,
                    Err(why) => ctx.emit(
                        UNUSABLE,
                        json!({
                            "why": why.as_str(),
                            "reply": answer.content,
                            "finish_reason": answer.finish_reason,
                            "task": task,
                            "try": attempt,
                        }),
                    )?,
                };
            }
            MODEL_FAILED => {
                let key = item_key(ctx)?;
                let InHand { task, attempt } = take_kept(ctx, &key)?;
                let mut outcome = failure_of(message);
                outcome["task"] = serde_json::to_value(task).expect("valid JSON");
                outcome["try"] = json!(attempt);
                ctx.emit(NO_ANSWER, outcome)?;
            }
            other => return Err(format!("a solver has nothing to do with `{other}`").into()),
        }
        Ok(())
    }
}

impl NodeBehavior for Solver {
    fn handle(&self, ctx: &mut ActivationCtx<'_>, message: &Incoming) -> Result<(), HandlerError> {
        if self.carries {
            self.handle_carrying(ctx, message)
        } else {
            self.handle_bare(ctx, message)
        }
    }
}

/// The solver under one prompt, with the store's seeds: the first
/// revision, whose outcome is the answer and nothing with it.
///
/// Register it under [`SOLVER`]. Its version is [`Prompt::version`], and
/// several prompts may be registered at once.
#[must_use]
pub fn solver(prompt: Prompt, seeds: Seeds) -> Component {
    let version = prompt.version();
    Component::new(
        Contract::new()
            .accepts_external([TASK])
            .accepts([TASK, MODEL_ANSWER, MODEL_FAILED])
            .emits(OUTCOMES),
        Solver {
            prompt,
            second: None,
            carries: false,
            seeds,
        },
    )
    .version(version)
}

/// The version of the solver that carries the task: made from its
/// revision, its prompt, and the prompt for a second try if it has one.
#[must_use]
pub fn carrying_version(prompt: &Prompt, second: Option<&Prompt>) -> String {
    let mut prompts = vec![prompt];
    prompts.extend(second);
    role_version(SOLVER_REVISION, &prompts, &[])
}

/// The solver that carries the task in every outcome. With `second`, a
/// prompt that holds [`TASK_SLOT`], [`DRAFT_SLOT`] and [`ERROR_SLOT`],
/// it can be handed a draft back, and tries once more under that.
///
/// Register it under [`SOLVER`], beside whatever else is there. Its
/// version is [`carrying_version`].
#[must_use]
pub fn solver_that_carries(prompt: Prompt, second: Option<Prompt>, seeds: Seeds) -> Component {
    let version = carrying_version(&prompt, second.as_ref());
    let mut accepts = vec![TASK, MODEL_ANSWER, MODEL_FAILED];
    if second.is_some() {
        accepts.push(RETURNED);
    }
    Component::new(
        Contract::new()
            .accepts_external([TASK])
            .accepts(accepts)
            .emits(OUTCOMES),
        Solver {
            prompt,
            second,
            carries: true,
            seeds,
        },
    )
    .version(version)
}

/// The collector: a node that takes outcomes and does nothing with them.
///
/// In the kernel a message with no recipient is blocked and its payload
/// is not recorded. A collector is where a structure's outcomes go so
/// that they are in the log, as its inputs, for the host to read.
#[must_use]
pub fn collector() -> Component {
    Component::new(
        Contract::new().accepts(OUTCOMES),
        |_: &mut ActivationCtx<'_>, _: &Incoming| -> Result<(), HandlerError> { Ok(()) },
    )
    .version(COLLECTOR_VERSION)
}

/// A node of `component` at `version`, as `components` has it
/// registered, with `props`.
#[must_use]
pub fn role_node(
    components: &Components,
    id: impl Into<String>,
    component: &str,
    version: &str,
    props: &impl Serialize,
) -> Option<NodeSpec> {
    let mut node = components.node_at(id, component, version)?;
    node.props = serde_json::to_value(props).expect("a node's props are valid JSON");
    Some(node)
}

/// A solver node under `prompt`, as `components` has it registered.
#[must_use]
pub fn solver_node(
    components: &Components,
    id: impl Into<String>,
    prompt: &Prompt,
    props: &SolverProps,
) -> Option<NodeSpec> {
    role_node(components, id, SOLVER, &prompt.version(), props)
}

/// A collector node.
#[must_use]
pub fn collector_node(components: &Components, id: impl Into<String>) -> Option<NodeSpec> {
    components.node_at(id, COLLECTOR, COLLECTOR_VERSION)
}

/// The edge that carries a node's outcomes to a collector.
#[must_use]
pub fn outcomes_edge(from: &str, to: &str) -> EdgeSpec {
    EdgeSpec::new(from, to, "outcomes").carrying(OUTCOMES)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_reply_part_by_part_holds_the_lines_and_the_blocks_the_two_readings_give() {
        for reply in [
            "One.\n```python\ndef f():\n    pass\n```\nTwo.\n\n```\nAPPROVED\n```\n",
            "```\n```\nno block here\n```python\nnever closed\n",
            "   ```py\nx = 1\n   ````\nafter\n````\nin four\n```\nstill in\n````\n",
            "no fence at all\nsecond line",
            "```a`b\nnot a fence\n```\ntext\n```\n",
            "",
        ] {
            let parts = parts_in_order(reply);
            let lines: Vec<&str> = parts
                .iter()
                .filter_map(|part| match part {
                    Part::Line(line) => Some(*line),
                    Part::Block(_) => None,
                })
                .collect();
            let blocks: Vec<String> = parts
                .iter()
                .filter_map(|part| match part {
                    Part::Block(block) => Some(block.clone()),
                    Part::Line(_) => None,
                })
                .collect();
            assert_eq!(lines, lines_outside_blocks(reply), "{reply}");
            assert_eq!(blocks, fenced_blocks(reply), "{reply}");
        }
        // And each part stands where it stood.
        assert_eq!(
            parts_in_order("a\n```\nb\n```\nc\n```\n```\nd"),
            [
                Part::Line("a"),
                Part::Block("b\n".to_owned()),
                Part::Line("c"),
                Part::Block(String::new()),
                Part::Line("d"),
            ]
        );
    }

    fn answer(content: &str, finish_reason: &str) -> ChatAnswer {
        ChatAnswer {
            content: content.to_owned(),
            thinking: String::new(),
            finish_reason: finish_reason.to_owned(),
            usage: None,
            tool_calls: Vec::new(),
        }
    }

    #[test]
    fn a_reply_with_one_block_is_an_answer_and_the_block_is_its_text() {
        let reply =
            "Here you are:\n\n```python\ndef add(a, b):\n    return a + b\n```\nThat is all.";
        assert_eq!(
            read_answer(&answer(reply, "stop")).unwrap(),
            "def add(a, b):\n    return a + b\n"
        );
        // No language, more backticks, and a little indentation.
        assert_eq!(
            read_answer(&answer("````\nx = 1\n````", "stop")).unwrap(),
            "x = 1\n"
        );
        assert_eq!(
            read_answer(&answer("  ```py\n  x = 1\n  ```", "stop")).unwrap(),
            "  x = 1\n"
        );
        // Fewer backticks inside a block do not close it.
        assert_eq!(
            read_answer(&answer("````\n```\ninner\n```\n````", "stop")).unwrap(),
            "```\ninner\n```\n"
        );
    }

    #[test]
    fn a_reply_with_no_block_is_unusable_and_says_so() {
        for reply in [
            "",
            "I cannot help with that.",
            "```\n```",
            "```python\n   \n```",
            // A fence that is never closed opens no block.
            "```python\ndef add(a, b):\n    return a + b",
            // Indented by four, which is code of another kind.
            "    ```\n    x = 1\n    ```",
            // Backticks inside a line are not a fence.
            "use `x = 1` and ```x``` inline",
        ] {
            assert_eq!(
                read_answer(&answer(reply, "stop")),
                Err(Why::NoBlock),
                "{reply:?}"
            );
        }
    }

    #[test]
    fn a_reply_with_several_blocks_is_unusable_and_says_so() {
        let reply = "```\na = 1\n```\nand then\n```\nb = 2\n```";
        assert_eq!(read_answer(&answer(reply, "stop")), Err(Why::SeveralBlocks));
        // Even when all but one are empty: the reply is not one block.
        assert_eq!(
            read_answer(&answer("```\n```\n```\nb = 2\n```", "stop")),
            Err(Why::SeveralBlocks)
        );
    }

    #[test]
    fn a_reply_that_did_not_end_of_its_own_accord_is_cut_off_whatever_it_holds() {
        let whole = "```\nx = 1\n```";
        assert_eq!(read_answer(&answer(whole, "length")), Err(Why::CutOff));
        assert_eq!(read_answer(&answer(whole, "")), Err(Why::CutOff));
        assert_eq!(
            read_answer(&answer("no block at all", "length")),
            Err(Why::CutOff)
        );
    }

    #[test]
    fn the_three_reasons_have_their_names() {
        assert_eq!(Why::CutOff.as_str(), "cut_off");
        assert_eq!(Why::NoBlock.as_str(), "no_block");
        assert_eq!(Why::SeveralBlocks.as_str(), "several_blocks");
        assert_eq!(
            serde_json::to_value(Why::SeveralBlocks).unwrap(),
            "several_blocks"
        );
    }

    #[test]
    fn a_prompt_puts_the_task_where_its_slot_is() {
        let prompt = Prompt::new("plain", "Solve this.\n\n{task}\n\nAnswer in one block.")
            .unwrap()
            .with_system("You write Python.");
        assert_eq!(
            prompt.messages("Add two numbers."),
            [
                ChatMessage::system("You write Python."),
                ChatMessage::user("Solve this.\n\nAdd two numbers.\n\nAnswer in one block."),
            ]
        );
        let bare = Prompt::new("bare", "{task}").unwrap();
        assert_eq!(bare.messages("x"), [ChatMessage::user("x")]);
    }

    #[test]
    fn a_prompt_must_have_a_label_and_a_place_for_the_task() {
        assert_eq!(Prompt::new(" ", "{task}"), Err(PromptError::NoLabel));
        assert_eq!(Prompt::new("plain", "Solve it."), Err(PromptError::NoSlot));
    }

    #[test]
    fn an_edited_prompt_cannot_keep_its_version() {
        let first = Prompt::new("plain", "Solve: {task}").unwrap();
        let version = first.version();
        assert!(version.starts_with("plain-"), "{version}");
        assert_eq!(version.len(), "plain-".len() + 12);
        // The same text is the same version.
        assert_eq!(
            Prompt::new("plain", "Solve: {task}").unwrap().version(),
            version
        );
        // Any change to the text is another.
        assert_ne!(
            Prompt::new("plain", "Solve:  {task}").unwrap().version(),
            version
        );
        assert_ne!(first.clone().with_system("").version(), version);
        assert_ne!(
            first.clone().with_system("a").version(),
            first.clone().with_system("b").version()
        );
        // What is said first and what is asked are not run together.
        assert_ne!(
            Prompt::new("plain", "b{task}")
                .unwrap()
                .with_system("a")
                .version(),
            Prompt::new("plain", "{task}")
                .unwrap()
                .with_system("ab")
                .version()
        );
        // And the label is part of it.
        assert_ne!(
            Prompt::new("other", "Solve: {task}").unwrap().version(),
            version
        );
    }

    #[test]
    fn a_solver_is_registered_under_its_prompts_version() {
        let prompt = Prompt::new("plain", "{task}").unwrap();
        let component = solver(prompt.clone(), Seeds::with_offset(0));
        assert_eq!(component.version, prompt.version());
        assert!(!component.judge);
        assert!(component.contract.accepts_external.contains(TASK));
        for outcome in OUTCOMES {
            assert!(component.contract.emits.contains(outcome));
            assert!(collector().contract.accepts.contains(outcome));
        }
    }

    #[test]
    fn a_template_is_filled_once_and_what_is_put_in_is_not_read_again() {
        assert_eq!(
            fill("{task} then {draft}", &[("{task}", "A"), ("{draft}", "B")]),
            "A then B"
        );
        // A slot that stands twice is filled twice, and one that is not
        // given is left.
        assert_eq!(
            fill("{task}{task} {other}", &[("{task}", "ab")]),
            "abab {other}"
        );
        // A task whose own text names a slot keeps it: the draft is not
        // put into the task.
        assert_eq!(
            fill(
                "Task: {task}\nDraft: {draft}",
                &[("{task}", "say {draft} twice"), ("{draft}", "x = 1")]
            ),
            "Task: say {draft} twice\nDraft: x = 1"
        );
        // And in the other order of slots too.
        assert_eq!(
            fill(
                "{draft} | {task}",
                &[("{task}", "T"), ("{draft}", "has {task} in it")]
            ),
            "has {task} in it | T"
        );
        assert_eq!(
            fill("nothing to fill", &[("{task}", "T")]),
            "nothing to fill"
        );
    }

    #[test]
    fn a_prompt_that_puts_more_than_the_task_must_hold_every_slot() {
        let prompt = Prompt::with_slots(
            "again",
            "{task}\n{draft}\n{error}",
            &[TASK_SLOT, DRAFT_SLOT, ERROR_SLOT],
        )
        .unwrap();
        assert_eq!(prompt.label(), "again");
        let messages = prompt.filled(&[
            (TASK_SLOT, "add"),
            (DRAFT_SLOT, "def ad(): pass"),
            (ERROR_SLOT, "no `add`"),
        ]);
        assert_eq!(messages[0].content, "add\ndef ad(): pass\nno `add`");
        assert_eq!(
            Prompt::with_slots(
                "again",
                "{task}\n{draft}",
                &[TASK_SLOT, DRAFT_SLOT, ERROR_SLOT]
            ),
            Err(PromptError::Missing {
                label: "again".into(),
                slot: ERROR_SLOT.into()
            })
        );
        assert_eq!(
            Prompt::with_slots(" ", "{task}", &[TASK_SLOT]),
            Err(PromptError::NoLabel)
        );
    }

    #[test]
    fn the_solver_that_carries_is_another_version_than_the_one_that_does_not() {
        let prompt = Prompt::new("plain", "Solve:\n{task}").unwrap();
        let second = Prompt::with_slots(
            "again",
            "{task}\n{draft}\n{error}",
            &[TASK_SLOT, DRAFT_SLOT, ERROR_SLOT],
        )
        .unwrap();
        let bare = prompt.version();
        let carrying = carrying_version(&prompt, None);
        let trying = carrying_version(&prompt, Some(&second));
        // Three versions, all under the first prompt's label.
        assert_ne!(bare, carrying);
        assert_ne!(carrying, trying);
        assert_ne!(bare, trying);
        for version in [&bare, &carrying, &trying] {
            assert!(version.starts_with("plain-"), "{version}");
            assert_eq!(version.len(), "plain-".len() + 12);
        }
        // Either prompt edited is another version.
        let edited = Prompt::new("plain", "Solve this:\n{task}").unwrap();
        assert_ne!(carrying_version(&edited, Some(&second)), trying);
        let second_edited = Prompt::with_slots(
            "again",
            "{task}\n\n{draft}\n{error}",
            &[TASK_SLOT, DRAFT_SLOT, ERROR_SLOT],
        )
        .unwrap();
        assert_ne!(carrying_version(&prompt, Some(&second_edited)), trying);
        // Where one text ends and the next begins is part of it. These
        // two are the same letters in the same order, marks between the
        // texts and all, parted otherwise: `a` then `buser:{task}`, and
        // `auser:b` then `{task}`. They are two versions.
        let one = Prompt::new("p", "buser:{task}").unwrap().with_system("a");
        let other = Prompt::new("p", "{task}").unwrap().with_system("auser:b");
        assert_ne!(carrying_version(&one, None), carrying_version(&other, None));
        // And the components say so.
        let seeds = Seeds::with_offset(0);
        assert_eq!(solver(prompt.clone(), seeds).version, bare);
        assert_eq!(
            solver_that_carries(prompt.clone(), None, seeds).version,
            carrying
        );
        let tries = solver_that_carries(prompt, Some(second), seeds);
        assert_eq!(tries.version, trying);
        assert!(tries.contract.accepts.contains(RETURNED));
    }

    #[test]
    fn a_solver_takes_a_draft_back_only_if_it_has_a_prompt_for_one() {
        let prompt = Prompt::new("plain", "Solve:\n{task}").unwrap();
        let seeds = Seeds::with_offset(0);
        assert!(!solver(prompt.clone(), seeds)
            .contract
            .accepts
            .contains(RETURNED));
        assert!(!solver_that_carries(prompt, None, seeds)
            .contract
            .accepts
            .contains(RETURNED));
    }

    #[test]
    fn the_lines_outside_a_replys_blocks_are_those_in_no_block_and_no_fence() {
        let reply =
            "I checked the loop.\n\nREVISED\n```python\n# APPROVED\nx = 1\n```\nThat is all.";
        assert_eq!(
            lines_outside_blocks(reply),
            ["I checked the loop.", "", "REVISED", "That is all."]
        );
        // What fenced_blocks takes for a block, this leaves out, and no
        // more: a fence that is never closed opens no block.
        let open = "First.\n```python\nx = 1\nLast.";
        assert_eq!(fenced_blocks(open), Vec::<String>::new());
        assert_eq!(
            lines_outside_blocks(open),
            ["First.", "```python", "x = 1", "Last."]
        );
        // A longer fence is closed only by one as long.
        let nested = "a\n````\n```\nb\n```\n````\nc";
        assert_eq!(lines_outside_blocks(nested), ["a", "c"]);
        assert_eq!(lines_outside_blocks(""), Vec::<&str>::new());
    }
}
