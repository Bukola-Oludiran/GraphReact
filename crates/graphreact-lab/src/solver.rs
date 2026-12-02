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

/// What stands in a prompt for the task's own text.
pub const TASK_SLOT: &str = "{task}";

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
        let mut messages = Vec::with_capacity(2);
        if let Some(system) = &self.system {
            messages.push(ChatMessage::system(system.clone()));
        }
        messages.push(ChatMessage::user(self.user.replace(TASK_SLOT, task)));
        messages
    }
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
}

impl Why {
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::CutOff => "cut_off",
            Self::NoBlock => "no_block",
            Self::SeveralBlocks => "several_blocks",
        }
    }
}

/// The blocks of code in a reply: what stands between a line of three or
/// more backticks and the next line of at least as many.
///
/// A fence may be indented by up to three spaces, and its opening line
/// may name a language. A fence that is never closed opens no block.
#[must_use]
pub fn fenced_blocks(reply: &str) -> Vec<String> {
    /// How many backticks open the line, if it is a fence.
    fn fence(line: &str) -> Option<(usize, &str)> {
        let indent = line.len() - line.trim_start_matches(' ').len();
        if indent > 3 {
            return None;
        }
        let rest = &line[indent..];
        let ticks = rest.len() - rest.trim_start_matches('`').len();
        (ticks >= 3).then(|| (ticks, &rest[ticks..]))
    }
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

struct Solver {
    prompt: Prompt,
    seeds: Seeds,
}

impl NodeBehavior for Solver {
    fn handle(&self, ctx: &mut ActivationCtx<'_>, message: &Incoming) -> Result<(), HandlerError> {
        match message.message_type.as_str() {
            TASK => {
                let props: SolverProps =
                    serde_json::from_value(ctx.props().clone()).map_err(|error| {
                        format!(
                            "node `{}` has props that are not a solver's: {error}",
                            ctx.node_id()
                        )
                    })?;
                let task: TaskMessage = serde_json::from_value(message.payload.clone())
                    .map_err(|error| format!("the message is not a task: {error}"))?;
                // The seed is the lab's, from the message in hand. There
                // is no other way to make the request.
                let request = ChatRequest::new(
                    props.model,
                    props.settings,
                    self.prompt.messages(&task.prompt),
                    self.seeds.seed_for(message),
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
                    EffectTerms::default()
                        .retrying(props.attempts, Duration::from_millis(props.retry_wait_ms)),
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
                // The kernel names the kind of a failure it has a name
                // for: one that was final, a time-out of its own, a call
                // not made. Any other failure of the adapter comes with
                // none, and is given the kernel's code for it.
                let text = |name: &str| message.payload.get(name).and_then(|value| value.as_str());
                ctx.emit(
                    NO_ANSWER,
                    json!({
                        "kind": text("kind").unwrap_or(ADAPTER_ERROR),
                        "error": text("error").unwrap_or_default(),
                    }),
                )?;
            }
            other => return Err(format!("a solver has nothing to do with `{other}`").into()),
        }
        Ok(())
    }
}

/// The solver under one prompt, with the store's seeds.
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
        Solver { prompt, seeds },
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

/// A solver node under `prompt`, as `components` has it registered.
#[must_use]
pub fn solver_node(
    components: &Components,
    id: impl Into<String>,
    prompt: &Prompt,
    props: &SolverProps,
) -> Option<NodeSpec> {
    let mut node = components.node_at(id, SOLVER, &prompt.version())?;
    node.props = serde_json::to_value(props).expect("a solver's props are valid JSON");
    Some(node)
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

    fn answer(content: &str, finish_reason: &str) -> ChatAnswer {
        ChatAnswer {
            content: content.to_owned(),
            thinking: String::new(),
            finish_reason: finish_reason.to_owned(),
            usage: None,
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
}
