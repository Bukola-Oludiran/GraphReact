//! A chat request, as the log holds it and as it goes over the wire.
//!
//! The request a handler makes is the effect's input, and the kernel
//! reuses a recorded result on a branch for an input that is the same.
//! So everything that can change a model's answer is in it: which model
//! exactly, the seed, every sampling setting, how much the model is to
//! think, and the context it is to be run with.

use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::seed::Seed;

/// Which model, exactly.
///
/// `name` is what the endpoint knows the model by. `digest` is the
/// digest of its weights where the runtime gives one, so that a recorded
/// answer is not reused once the weights under a name have changed.
///
/// The endpoint's address is no part of it. The host maps an identity to
/// an address when it builds the adapter, so a recorded answer is still
/// reused though the server has moved.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct ModelIdentity {
    pub name: String,
    pub digest: Option<String>,
}

impl ModelIdentity {
    /// A model known by its name alone.
    #[must_use]
    pub fn named(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            digest: None,
        }
    }

    #[must_use]
    pub fn with_digest(mut self, digest: impl Into<String>) -> Self {
        self.digest = Some(digest.into());
        self
    }
}

impl std::fmt::Display for ModelIdentity {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match &self.digest {
            Some(digest) => write!(f, "{}@{digest}", self.name),
            None => f.write_str(&self.name),
        }
    }
}

/// Every setting of a request, beside the seed. None is left to the
/// server.
///
/// Seven are sent every time: the six sampling settings an
/// OpenAI-compatible request can carry, and how much the model is to
/// think. The eighth, the context, is one such an endpoint has no word
/// for. It is stated here all the same, so that it is in the log and
/// decides what is reused, and the adapter keeps to it where the
/// runtime can be asked.
///
/// There is no default: whoever builds a structure says all eight.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Sampling {
    pub temperature: f64,
    pub top_p: f64,
    /// The most tokens the model may write, thinking and answer
    /// together.
    pub max_tokens: u32,
    pub stop: Vec<String>,
    pub frequency_penalty: f64,
    pub presence_penalty: f64,
    /// How much the model is to think before it answers, in the
    /// endpoint's word: `none` for not at all.
    pub reasoning_effort: String,
    /// The context the model is to be run with, in tokens: the room
    /// for the prompt and everything the model writes. It is not sent.
    pub context_length: u32,
}

/// One message of a chat.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChatMessage {
    pub role: String,
    pub content: String,
}

impl ChatMessage {
    #[must_use]
    pub fn system(content: impl Into<String>) -> Self {
        Self {
            role: "system".into(),
            content: content.into(),
        }
    }

    #[must_use]
    pub fn user(content: impl Into<String>) -> Self {
        Self {
            role: "user".into(),
            content: content.into(),
        }
    }
}

/// The tools a model may call, as the exact text of one JSON array.
///
/// Each tool of the array is an object with a `name`, and by custom a
/// `description` and its `parameters` as a JSON Schema. The text is
/// kept as it was given, order and all, so that the log says exactly
/// what a model was shown, and two requests whose tools differ in
/// anything are two inputs.
///
/// A text that is not such an array is no list of tools, whether it is
/// given by a host or read back from a log.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(transparent)]
pub struct ToolList(String);

impl ToolList {
    /// Read `text` as a list of tools.
    pub fn read(text: impl Into<String>) -> Result<Self, String> {
        let text = text.into();
        Self::listed(&text)?;
        Ok(Self(text))
    }

    /// The text as it was given.
    #[must_use]
    pub fn text(&self) -> &str {
        &self.0
    }

    fn listed(text: &str) -> Result<Vec<Value>, String> {
        let listed: Vec<Value> = serde_json::from_str(text)
            .map_err(|error| format!("the tools are not one JSON array: {error}"))?;
        for (at, tool) in listed.iter().enumerate() {
            let named = tool
                .get("name")
                .and_then(Value::as_str)
                .is_some_and(|name| !name.is_empty());
            if !tool.is_object() || !named {
                return Err(format!(
                    "tool {} of the list is not an object with a name",
                    at + 1
                ));
            }
        }
        Ok(listed)
    }

    /// The tools as an OpenAI-compatible endpoint takes them: each
    /// wrapped as a function, in the order of the list.
    fn functions(&self) -> Vec<Value> {
        Self::listed(&self.0)
            .expect("the text was read as a list of tools when this was made")
            .into_iter()
            .map(|tool| json!({ "type": "function", "function": tool }))
            .collect()
    }
}

impl<'de> Deserialize<'de> for ToolList {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Self::read(String::deserialize(deserializer)?).map_err(serde::de::Error::custom)
    }
}

/// A call a model asks to have made.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ToolCall {
    /// The tool, by the name the model gave.
    pub name: String,
    /// The arguments, as the text the model wrote for them. An endpoint
    /// gives them as text that should be a JSON object, and a model can
    /// write text that is none: it is kept as it came, and whoever
    /// reads the call says what it holds. Where an endpoint gives a
    /// value in place of text, this is that value written as JSON.
    pub arguments: String,
}

/// A request for one answer from one model.
///
/// It has no way to be given a seed as a number: the seed comes from
/// [`crate::Seeds`], which makes it from the message being handled.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChatRequest {
    model: ModelIdentity,
    messages: Vec<ChatMessage>,
    seed: u32,
    /// The offset the seed was made under. It is not sent to the model.
    /// It is here so that the log says under which offset each call was
    /// made.
    offset: u64,
    settings: Sampling,
    /// How long the call may take, from the moment it is sent. It is
    /// not sent to the model: the adapter keeps to it. It is here
    /// because a call that failed for want of time says nothing of the
    /// same call given longer, so a call under another limit is another
    /// request, and is made afresh on a branch.
    call_limit_ms: u64,
    /// The tools the model may call. `None` for a request with none,
    /// which is then written as a request was before it could have any:
    /// what was recorded of such requests is still reused.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    tools: Option<ToolList>,
}

impl ChatRequest {
    #[must_use]
    pub fn new(
        model: ModelIdentity,
        settings: Sampling,
        messages: Vec<ChatMessage>,
        seed: Seed,
        call_limit: Duration,
    ) -> Self {
        Self {
            model,
            messages,
            seed: seed.value(),
            offset: seed.offset(),
            settings,
            call_limit_ms: u64::try_from(call_limit.as_millis()).unwrap_or(u64::MAX),
            tools: None,
        }
    }

    /// The same request, with tools the model may call.
    #[must_use]
    pub fn with_tools(mut self, tools: ToolList) -> Self {
        self.tools = Some(tools);
        self
    }

    /// The tools the model may call, if it was given any.
    #[must_use]
    pub fn tools(&self) -> Option<&ToolList> {
        self.tools.as_ref()
    }

    /// How long the call may take, from the moment it is sent.
    #[must_use]
    pub fn call_limit(&self) -> Duration {
        Duration::from_millis(self.call_limit_ms)
    }

    #[must_use]
    pub fn model(&self) -> &ModelIdentity {
        &self.model
    }

    #[must_use]
    pub fn messages(&self) -> &[ChatMessage] {
        &self.messages
    }

    #[must_use]
    pub fn seed(&self) -> u32 {
        self.seed
    }

    #[must_use]
    pub fn offset(&self) -> u64 {
        self.offset
    }

    #[must_use]
    pub fn settings(&self) -> &Sampling {
        &self.settings
    }

    /// The request as an effect's input.
    #[must_use]
    pub fn to_input(&self) -> Value {
        serde_json::to_value(self).expect("a chat request is valid JSON")
    }

    /// Read a request back from an effect's input.
    pub fn from_input(input: &Value) -> Result<Self, String> {
        serde_json::from_value(input.clone())
            .map_err(|error| format!("the input is not a chat request: {error}"))
    }

    /// The body sent to the endpoint.
    ///
    /// The model goes by its name, which is all an endpoint takes. Every
    /// setting the endpoint has a word for is stated. The context is not
    /// among them: see [`Sampling`].
    ///
    /// The answer is asked for as a stream, with the endpoint's count of
    /// tokens at its end. A stream brings what the model thought and
    /// what it said piece by piece, and the pieces are how thinking is
    /// told from answer where the endpoint counts the two together: see
    /// [`Counted`]. How the reply is asked for is no part of the request
    /// the log holds.
    ///
    /// Tools, where the request has any, go as the endpoint takes them:
    /// the list read and written again as JSON, each tool wrapped as a
    /// function. Nothing is said of whether a tool must be called: that
    /// is left to the model, as an endpoint leaves it when it is told
    /// nothing.
    #[must_use]
    pub fn body(&self) -> Value {
        let mut body = json!({
            "model": self.model.name,
            "messages": self.messages,
            "seed": self.seed,
            "temperature": self.settings.temperature,
            "top_p": self.settings.top_p,
            "max_tokens": self.settings.max_tokens,
            "stop": self.settings.stop,
            "frequency_penalty": self.settings.frequency_penalty,
            "presence_penalty": self.settings.presence_penalty,
            "reasoning_effort": self.settings.reasoning_effort,
            "stream": true,
            "stream_options": { "include_usage": true },
        });
        if let Some(tools) = &self.tools {
            body["tools"] = Value::Array(tools.functions());
        }
        body
    }
}

/// What a model answered.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChatAnswer {
    pub content: String,
    /// What the model thought before it answered, where the endpoint
    /// gives that apart from the answer. Empty where it gave none.
    pub thinking: String,
    /// Why the answer ended, in the endpoint's word: `stop` when the
    /// model ended it, `length` when it ran out of tokens. Empty when
    /// the endpoint did not say.
    pub finish_reason: String,
    /// What the endpoint counted, if it counted.
    pub usage: Option<Usage>,
    /// The calls the model asked to have made, in its order. Empty for
    /// an answer with none, which is then written as an answer was
    /// before it could have any.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tool_calls: Vec<ToolCall>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Usage {
    pub prompt_tokens: u64,
    /// Everything the model wrote, thinking and answer together, as the
    /// endpoint counted it. It is what `max_tokens` bounds.
    pub completion_tokens: u64,
    /// The part of that which was thinking.
    pub thinking_tokens: u64,
    /// How the thinking was told from the answer.
    pub thinking_counted: Counted,
    /// How many pieces of thinking a streamed reply brought, and how
    /// many of answer. `None` for a reply that came whole. They are kept
    /// beside the endpoint's count so that it can be seen how far the
    /// pieces are from a piece for each token.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thinking_pieces: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub answer_pieces: Option<u64>,
}

impl Usage {
    /// The part of what the model wrote that was its answer.
    #[must_use]
    pub fn answer_tokens(&self) -> u64 {
        self.completion_tokens.saturating_sub(self.thinking_tokens)
    }

    /// How many tokens the endpoint counted beyond the pieces a stream
    /// brought: tokens that came with no text of their own, as the
    /// marks around thinking and the mark of the end do, or that shared
    /// a piece with another. `None` for a reply that came whole, and
    /// for one whose pieces came to more than the endpoint's count.
    #[must_use]
    pub fn tokens_in_no_piece(&self) -> Option<u64> {
        self.completion_tokens
            .checked_sub(self.thinking_pieces?.checked_add(self.answer_pieces?)?)
    }
}

/// How a reply's thinking tokens were told from its answer's.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Counted {
    /// The endpoint counted them apart.
    ByEndpoint,
    /// The endpoint counted the two together, and one of them was
    /// empty: the count is all the other's.
    Exactly,
    /// The endpoint counted the two together, both were there, the
    /// reply came as a stream, and the stream brought exactly as many
    /// pieces as the endpoint counted tokens: a piece for each token.
    /// The thinking is its pieces.
    ByPieces,
    /// The same, but the stream brought fewer pieces than the endpoint
    /// counted tokens: some tokens came in no piece of their own. Then
    /// a piece is not a token, and the count is shared out by how many
    /// pieces there were of each, which is an estimate. It is what an
    /// Ollama server gives: one reply, read on 2 December 2026, came as
    /// 760 pieces for 1,024 tokens.
    ByShareOfPieces,
    /// The endpoint counted the two together and both were there, and
    /// either the reply came whole or its pieces came to more than the
    /// endpoint's count. The count is shared out by the length of each
    /// in characters, which is an estimate.
    ByShareOfCharacters,
}

impl Counted {
    /// Whether the count is one that was made, and not an estimate.
    #[must_use]
    pub fn is_exact(self) -> bool {
        !matches!(self, Self::ByShareOfCharacters | Self::ByShareOfPieces)
    }
}

/// Share a count of tokens between thinking and answer, where the
/// endpoint counted the two together. Gives the thinking's part.
///
/// Where both are there, each is given at least one token if there are
/// two to give.
fn share_out(completion_tokens: u64, thinking: &str, answer: &str) -> (u64, Counted) {
    let (thought, answered) = (
        thinking.chars().count() as u128,
        answer.chars().count() as u128,
    );
    if thought == 0 {
        return (0, Counted::Exactly);
    }
    if answered == 0 {
        return (completion_tokens, Counted::Exactly);
    }
    (
        shared(completion_tokens, thought, answered),
        Counted::ByShareOfCharacters,
    )
}

/// The thinking's part of a count of tokens, shared by a weight for the
/// thinking and one for the answer, neither of them nought: to the
/// nearest token, each given at least one if there are two to give.
fn shared(completion_tokens: u64, thought: u128, answered: u128) -> u64 {
    let all = thought + answered;
    let share = (u128::from(completion_tokens) * thought + all / 2) / all;
    let share = u64::try_from(share).unwrap_or(completion_tokens);
    let least = completion_tokens.min(1);
    let most = completion_tokens.saturating_sub(1).max(least);
    share.clamp(least, most)
}

impl ChatAnswer {
    /// The answer as an effect's result.
    #[must_use]
    pub fn to_result(&self) -> Value {
        serde_json::to_value(self).expect("a chat answer is valid JSON")
    }

    /// Read an answer back from an effect's result.
    pub fn from_result(result: &Value) -> Result<Self, String> {
        serde_json::from_value(result.clone())
            .map_err(|error| format!("the result is not a chat answer: {error}"))
    }

    /// Read a reply's body, whichever way it came: whole, as one chat
    /// completion, or as a stream of them piece by piece.
    ///
    /// A whole completion is a JSON object. Anything else is read as a
    /// stream. An endpoint that was asked for a stream and answers
    /// whole is so taken at its word.
    pub fn from_reply(body: &[u8]) -> Result<Self, String> {
        let first = body.iter().find(|byte| !byte.is_ascii_whitespace());
        if first == Some(&b'{') {
            Self::from_completion(body)
        } else {
            Self::from_stream(body)
        }
    }

    /// Read the first choice out of a chat completion.
    ///
    /// A body that is not JSON, or has no first choice with a message,
    /// is not a chat completion. Content that is `null` is an empty
    /// answer.
    ///
    /// Thinking is read from the message's `reasoning`, or, where that
    /// is empty, its `reasoning_content`: the two names endpoints give
    /// it. Its tokens are the endpoint's own count where it gives one,
    /// `usage.completion_tokens_details.reasoning_tokens`. Where it
    /// gives none they are shared out: see [`Counted`].
    ///
    /// The calls the model asked for are the message's `tool_calls`, in
    /// their order. One that names no tool is not a chat completion.
    pub fn from_completion(body: &[u8]) -> Result<Self, String> {
        let completion: Value =
            serde_json::from_slice(body).map_err(|error| format!("it is not JSON: {error}"))?;
        let choice = completion
            .get("choices")
            .and_then(|choices| choices.get(0))
            .ok_or("it has no first choice")?;
        let message = choice
            .get("message")
            .filter(|message| message.is_object())
            .ok_or("its first choice has no message")?;
        let content = text_of(message, "content")?;
        let thinking = match text_of(message, "reasoning")? {
            reasoning if reasoning.is_empty() => text_of(message, "reasoning_content")?,
            reasoning => reasoning,
        };
        let finish_reason = choice
            .get("finish_reason")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned();
        let usage = usage_of(completion.get("usage"), &thinking, &content, None);
        let tool_calls = match message.get("tool_calls") {
            None | Some(Value::Null) => Vec::new(),
            Some(Value::Array(listed)) => listed
                .iter()
                .map(|call| {
                    let (name, arguments) = call_piece(call);
                    if name.is_empty() {
                        return Err("a tool call of its message names no tool".to_owned());
                    }
                    Ok(ToolCall { name, arguments })
                })
                .collect::<Result<_, _>>()?,
            Some(_) => return Err("its message's tool_calls is not a list".into()),
        };
        Ok(Self {
            content,
            thinking,
            finish_reason,
            usage,
            tool_calls,
        })
    }

    /// Read a streamed reply: server-sent events, each a piece of a chat
    /// completion, ended by `[DONE]`.
    ///
    /// What the model said is the pieces of `content` put end to end,
    /// and what it thought the pieces of `reasoning`, or of
    /// `reasoning_content`. How it ended is the last word an event gave
    /// for that. What the endpoint counted is in whichever event has a
    /// `usage`, which is the last where the request asked for one.
    ///
    /// A call the model asked for can come in pieces too: its name
    /// once, and its arguments a part at a time. A piece says which
    /// call it is of by its `index`. One that gives no index starts a
    /// call if it names a tool, and is more of the last call's
    /// arguments if it names none. The calls are given in the order of
    /// their indexes. A piece of a tool call is not counted as a piece
    /// of the answer.
    ///
    /// A stream that never reaches `[DONE]`, an event that is not JSON,
    /// an event that reports an error, and a call that never names its
    /// tool are not a chat completion.
    pub fn from_stream(body: &[u8]) -> Result<Self, String> {
        let text = std::str::from_utf8(body).map_err(|error| format!("it is not text: {error}"))?;
        let (mut content, mut thinking) = (String::new(), String::new());
        let (mut answer_pieces, mut thinking_pieces) = (0_u64, 0_u64);
        let mut finish_reason = String::new();
        let mut usage: Option<Value> = None;
        let mut calls: std::collections::BTreeMap<u64, ToolCall> =
            std::collections::BTreeMap::new();
        let (mut events, mut done) = (0_usize, false);
        for line in text.lines() {
            let Some(data) = line.strip_prefix("data:") else {
                // A blank line between events, a comment, or a field
                // the lab has no use for.
                continue;
            };
            let data = data.trim();
            if data == "[DONE]" {
                done = true;
                break;
            }
            let event: Value = serde_json::from_str(data)
                .map_err(|error| format!("an event of its stream is not JSON: {error}"))?;
            events += 1;
            if let Some(error) = event.get("error").filter(|error| !error.is_null()) {
                return Err(format!("its stream reported an error: {error}"));
            }
            if let Some(counted) = event.get("usage").filter(|usage| usage.is_object()) {
                usage = Some(counted.clone());
            }
            let Some(choice) = event.get("choices").and_then(|choices| choices.get(0)) else {
                continue;
            };
            if let Some(reason) = choice.get("finish_reason").and_then(Value::as_str) {
                reason.clone_into(&mut finish_reason);
            }
            let Some(delta) = choice.get("delta").filter(|delta| delta.is_object()) else {
                continue;
            };
            let said = text_of(delta, "content")?;
            if !said.is_empty() {
                answer_pieces += 1;
                content.push_str(&said);
            }
            let thought = match text_of(delta, "reasoning")? {
                reasoning if reasoning.is_empty() => text_of(delta, "reasoning_content")?,
                reasoning => reasoning,
            };
            if !thought.is_empty() {
                thinking_pieces += 1;
                thinking.push_str(&thought);
            }
            let pieces = match delta.get("tool_calls") {
                None | Some(Value::Null) => &[][..],
                Some(Value::Array(pieces)) => pieces.as_slice(),
                Some(_) => return Err("its stream's tool_calls is not a list".into()),
            };
            for piece in pieces {
                let (name, arguments) = call_piece(piece);
                let last = calls.keys().next_back().copied();
                let index = match (piece.get("index").and_then(Value::as_u64), last) {
                    (Some(index), _) => index,
                    (None, None) => 0,
                    (None, Some(last)) if name.is_empty() => last,
                    (None, Some(last)) => last + 1,
                };
                let call = calls.entry(index).or_insert_with(|| ToolCall {
                    name: String::new(),
                    arguments: String::new(),
                });
                if call.name.is_empty() {
                    call.name = name;
                }
                call.arguments.push_str(&arguments);
            }
        }
        if events == 0 {
            return Err("it is neither a chat completion nor a stream of one".into());
        }
        if !done {
            return Err("its stream ended before it was done".into());
        }
        let usage = usage_of(
            usage.as_ref(),
            &thinking,
            &content,
            Some((thinking_pieces, answer_pieces)),
        );
        let tool_calls: Vec<ToolCall> = calls.into_values().collect();
        if tool_calls.iter().any(|call| call.name.is_empty()) {
            return Err("a tool call of its stream names no tool".into());
        }
        Ok(Self {
            content,
            thinking,
            finish_reason,
            usage,
            tool_calls,
        })
    }
}

/// What one entry of a `tool_calls` list holds of a call: the tool's
/// name, empty where the entry gives none, and the arguments as text.
/// Arguments given as text are kept as they came, and arguments given
/// as any other value are that value written as JSON.
fn call_piece(entry: &Value) -> (String, String) {
    let function = entry.get("function");
    let name = function
        .and_then(|function| function.get("name"))
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned();
    let arguments = match function.and_then(|function| function.get("arguments")) {
        Some(Value::String(text)) => text.clone(),
        Some(Value::Null) | None => String::new(),
        Some(other) => other.to_string(),
    };
    (name, arguments)
}

/// A part of a message that is text: empty where it is not there or is
/// `null`.
fn text_of(message: &Value, name: &str) -> Result<String, String> {
    match message.get(name) {
        Some(Value::String(text)) => Ok(text.clone()),
        Some(Value::Null) | None => Ok(String::new()),
        Some(_) => Err(format!("its message's {name} is not text")),
    }
}

/// What an endpoint counted, with the thinking told from the answer.
///
/// `pieces` is how many pieces of thinking and of answer a stream
/// brought, for a reply that came as one.
fn usage_of(
    usage: Option<&Value>,
    thinking: &str,
    content: &str,
    pieces: Option<(u64, u64)>,
) -> Option<Usage> {
    let count = |name: &str| usage?.get(name).and_then(Value::as_u64);
    let (prompt_tokens, completion_tokens) = (count("prompt_tokens")?, count("completion_tokens")?);
    let stated = usage?
        .pointer("/completion_tokens_details/reasoning_tokens")
        .and_then(Value::as_u64);
    let (thinking_tokens, thinking_counted) = match (stated, pieces) {
        (Some(stated), _) => (stated.min(completion_tokens), Counted::ByEndpoint),
        // Both were there, and a piece came for each token the endpoint
        // counted: the thinking is its pieces.
        (None, Some((thought, said)))
            if thought > 0 && said > 0 && thought.saturating_add(said) == completion_tokens =>
        {
            (thought, Counted::ByPieces)
        }
        // Fewer pieces than tokens: a piece is not a token, and the
        // count is shared out by the pieces of each.
        (None, Some((thought, said)))
            if thought > 0 && said > 0 && thought.saturating_add(said) < completion_tokens =>
        {
            (
                shared(completion_tokens, thought.into(), said.into()),
                Counted::ByShareOfPieces,
            )
        }
        (None, _) => share_out(completion_tokens, thinking, content),
    };
    Some(Usage {
        prompt_tokens,
        completion_tokens,
        thinking_tokens,
        thinking_counted,
        thinking_pieces: pieces.map(|(thought, _)| thought),
        answer_pieces: pieces.map(|(_, said)| said),
    })
}

#[cfg(test)]
mod tests {
    use graphreact_persistence::MessageId;

    use super::*;
    use crate::seed::Seeds;

    fn settings() -> Sampling {
        Sampling {
            temperature: 0.7,
            top_p: 0.9,
            max_tokens: 256,
            stop: vec!["END".into()],
            frequency_penalty: 0.1,
            presence_penalty: 0.2,
            reasoning_effort: "none".into(),
            context_length: 4096,
        }
    }

    fn request(offset: u64) -> ChatRequest {
        let seed = Seeds::with_offset(offset).seed_of(&MessageId::derived("message", &["m"]));
        ChatRequest::new(
            ModelIdentity::named("small").with_digest("sha256:abc"),
            settings(),
            vec![ChatMessage::system("be brief"), ChatMessage::user("hello")],
            seed,
            Duration::from_secs(90),
        )
    }

    #[test]
    fn a_request_goes_into_the_log_whole_and_comes_back_the_same() {
        let request = request(5);
        let input = request.to_input();
        assert_eq!(input["model"]["name"], "small");
        assert_eq!(input["model"]["digest"], "sha256:abc");
        assert_eq!(input["seed"], request.seed());
        assert_eq!(input["offset"], 5);
        assert_eq!(input["settings"]["temperature"], 0.7);
        assert_eq!(input["settings"]["stop"], json!(["END"]));
        assert_eq!(input["settings"]["reasoning_effort"], "none");
        assert_eq!(input["settings"]["context_length"], 4096);
        assert_eq!(input["call_limit_ms"], 90_000);
        assert_eq!(request.call_limit(), Duration::from_secs(90));
        assert_eq!(ChatRequest::from_input(&input).unwrap(), request);
        assert!(ChatRequest::from_input(&json!({"model": "small"})).is_err());
    }

    /// Two tools as the world writes them, with a key order that is not
    /// the alphabet's.
    const TOOLS: &str = concat!(
        r#"[{"name":"turn_on_light","description":"Turn on the light in a room.","#,
        r#""parameters":{"type":"object","properties":{"room":{"type":"string","enum":["kitchen","study"]}},"required":["room"]}},"#,
        r#"{"name":"start_vacuum","description":"Start the robot vacuum cleaner.","parameters":{"type":"object","properties":{}}}]"#
    );

    #[test]
    fn a_request_with_no_tools_is_written_as_one_was_before_it_could_have_any() {
        let request = request(5);
        assert_eq!(request.tools(), None);
        let input = request.to_input();
        let mut keys: Vec<&str> = input
            .as_object()
            .unwrap()
            .keys()
            .map(String::as_str)
            .collect();
        keys.sort_unstable();
        assert_eq!(
            keys,
            [
                "call_limit_ms",
                "messages",
                "model",
                "offset",
                "seed",
                "settings"
            ]
        );
        assert!(request.body().get("tools").is_none());
        // A request recorded before there were tools is read back as
        // one with none.
        assert_eq!(ChatRequest::from_input(&input).unwrap(), request);
    }

    #[test]
    fn a_request_holds_its_tools_as_the_text_given_and_sends_each_as_a_function() {
        let plain = request(5);
        let request = plain.clone().with_tools(ToolList::read(TOOLS).unwrap());
        assert_eq!(request.tools().unwrap().text(), TOOLS);
        // The log holds the text, character for character.
        let input = request.to_input();
        assert_eq!(input["tools"], TOOLS);
        assert_eq!(ChatRequest::from_input(&input).unwrap(), request);
        // The endpoint is sent each tool as a function, in the order of
        // the list, and is told nothing of whether to call one.
        let body = request.body();
        let listed: Vec<Value> = serde_json::from_str(TOOLS).unwrap();
        assert_eq!(
            body["tools"],
            json!([
                {"type": "function", "function": listed[0]},
                {"type": "function", "function": listed[1]},
            ])
        );
        assert_eq!(body["tools"][0]["function"]["name"], "turn_on_light");
        assert!(body.get("tool_choice").is_none());
        // Everything else of the body is as it is without tools.
        let mut rest = body.clone();
        rest.as_object_mut().unwrap().remove("tools");
        assert_eq!(rest, plain.body());

        // Tools, other tools, the same tools in another order, and the
        // same tools written with a space more: four inputs.
        let turned: Vec<Value> = listed.iter().rev().cloned().collect();
        let others = [
            ToolList::read(serde_json::to_string(&turned).unwrap()).unwrap(),
            ToolList::read(serde_json::to_string(&listed[..1]).unwrap()).unwrap(),
            ToolList::read(format!(" {TOOLS}")).unwrap(),
        ];
        assert_ne!(input, plain.to_input());
        for other in others {
            assert_ne!(plain.clone().with_tools(other).to_input(), input);
        }
    }

    #[test]
    fn what_is_not_a_list_of_tools_is_refused_where_it_is_given_and_where_it_is_read_back() {
        for (text, why) in [
            ("turn_on_light", "not one JSON array"),
            (r#"{"name":"turn_on_light"}"#, "not one JSON array"),
            (
                r#"[{"name":"turn_on_light"},"start_vacuum"]"#,
                "tool 2 of the list",
            ),
            (
                r#"[{"description":"Turn on the light."}]"#,
                "tool 1 of the list",
            ),
            (r#"[{"name":""}]"#, "tool 1 of the list"),
        ] {
            let error = ToolList::read(text).unwrap_err();
            assert!(error.contains(why), "{text}: {error}");
            let mut input = request(0).to_input();
            input["tools"] = json!(text);
            let error = ChatRequest::from_input(&input).unwrap_err();
            assert!(error.contains(why), "{text}: {error}");
        }
        // An empty list is a list: a model shown no tool.
        let none = request(0).with_tools(ToolList::read("[]").unwrap());
        assert_eq!(none.body()["tools"], json!([]));
        assert_ne!(none.to_input(), request(0).to_input());
    }

    #[test]
    fn two_requests_that_differ_only_in_offset_are_two_inputs() {
        assert_ne!(request(0).to_input(), request(1).to_input());
        assert_eq!(request(1).to_input(), request(1).to_input());
    }

    #[test]
    fn two_requests_that_differ_only_in_the_limit_on_the_call_are_two_inputs() {
        let seed = Seeds::with_offset(0).seed_of(&MessageId::derived("message", &["m"]));
        let under = |limit: u64| {
            ChatRequest::new(
                ModelIdentity::named("small"),
                settings(),
                vec![ChatMessage::user("hello")],
                seed,
                Duration::from_secs(limit),
            )
        };
        assert_ne!(under(60).to_input(), under(120).to_input());
        assert_eq!(under(60).to_input(), under(60).to_input());
        // The limit is the adapter's to keep, and is not sent to the model.
        assert_eq!(under(60).body(), under(120).body());
        assert!(under(60).body().get("call_limit_ms").is_none());
    }

    #[test]
    fn the_body_states_every_setting_and_keeps_the_offset_and_digest_to_itself() {
        let request = request(5);
        let body = request.body();
        let mut stated: Vec<&str> = body
            .as_object()
            .unwrap()
            .keys()
            .map(String::as_str)
            .collect();
        stated.sort_unstable();
        assert_eq!(
            stated,
            [
                "frequency_penalty",
                "max_tokens",
                "messages",
                "model",
                "presence_penalty",
                "reasoning_effort",
                "seed",
                "stop",
                "stream",
                "stream_options",
                "temperature",
                "top_p"
            ]
        );
        assert_eq!(body["model"], "small");
        assert_eq!(body["seed"], request.seed());
        // The reply is asked for as a stream, with the endpoint's count
        // at its end.
        assert_eq!(body["stream"], true);
        assert_eq!(body["stream_options"], json!({"include_usage": true}));
        assert_eq!(body["reasoning_effort"], "none");
        assert_eq!(
            body["messages"][1],
            json!({"role": "user", "content": "hello"})
        );
    }

    #[test]
    fn an_answer_is_read_from_the_first_choice() {
        let body = json!({
            "choices": [{"message": {"role": "assistant", "content": "hi"}, "finish_reason": "stop"}],
            "usage": {"prompt_tokens": 12, "completion_tokens": 3, "total_tokens": 15}
        });
        let answer = ChatAnswer::from_completion(body.to_string().as_bytes()).unwrap();
        assert_eq!(answer.content, "hi");
        assert_eq!(answer.thinking, "");
        assert_eq!(answer.finish_reason, "stop");
        assert_eq!(
            answer.usage,
            Some(Usage {
                prompt_tokens: 12,
                completion_tokens: 3,
                thinking_tokens: 0,
                thinking_counted: Counted::Exactly,
                thinking_pieces: None,
                answer_pieces: None,
            })
        );
        assert_eq!(answer.usage.unwrap().answer_tokens(), 3);
        // A reply that came whole has no pieces, and its result is
        // written as it always was.
        assert_eq!(answer.usage.unwrap().tokens_in_no_piece(), None);
        assert!(answer.to_result()["usage"].get("thinking_pieces").is_none());
        assert_eq!(
            ChatAnswer::from_result(&answer.to_result()).unwrap(),
            answer
        );
    }

    #[test]
    fn an_answer_with_no_count_or_no_content_is_still_an_answer() {
        let body = json!({"choices": [{"message": {"role": "assistant", "content": null}}]});
        let answer = ChatAnswer::from_completion(body.to_string().as_bytes()).unwrap();
        assert_eq!(answer.content, "");
        assert_eq!(answer.thinking, "");
        assert_eq!(answer.finish_reason, "");
        assert_eq!(answer.usage, None);
    }

    /// A completion whose message is `message` and which counted
    /// `completion_tokens` in all, with `details` beside the count.
    fn thought(message: &Value, completion_tokens: u64, details: Option<Value>) -> ChatAnswer {
        let mut usage = json!({"prompt_tokens": 9, "completion_tokens": completion_tokens});
        if let Some(details) = details {
            usage["completion_tokens_details"] = details;
        }
        let body = json!({
            "choices": [{"message": message, "finish_reason": "stop"}],
            "usage": usage,
        });
        ChatAnswer::from_completion(body.to_string().as_bytes()).unwrap()
    }

    fn thinking_of(answer: &ChatAnswer) -> (u64, u64, Counted) {
        let usage = answer.usage.unwrap();
        (
            usage.thinking_tokens,
            usage.answer_tokens(),
            usage.thinking_counted,
        )
    }

    #[test]
    fn what_a_model_thought_is_kept_apart_from_what_it_answered() {
        // Under either of the two names endpoints give it.
        for name in ["reasoning", "reasoning_content"] {
            let answer = thought(&json!({"content": "4", name: "two and two"}), 10, None);
            assert_eq!(answer.content, "4", "{name}");
            assert_eq!(answer.thinking, "two and two", "{name}");
        }
        // The first name is the one read where both are there.
        let both = json!({"content": "4", "reasoning": "first", "reasoning_content": "second"});
        assert_eq!(thought(&both, 10, None).thinking, "first");
        // It goes into the log with the answer, and comes back.
        let answer = thought(&json!({"content": "4", "reasoning": "hm"}), 10, None);
        assert_eq!(answer.to_result()["thinking"], "hm");
        assert_eq!(
            ChatAnswer::from_result(&answer.to_result()).unwrap(),
            answer
        );
        // Thinking that is not text is no chat completion.
        let body = json!({"choices": [{"message": {"content": "4", "reasoning": {"a": 1}}}]});
        assert!(ChatAnswer::from_completion(body.to_string().as_bytes()).is_err());
    }

    #[test]
    fn thinking_tokens_are_the_endpoints_count_where_it_gives_one() {
        let message = json!({"content": "4", "reasoning": "a long thought"});
        let said = thought(&message, 40, Some(json!({"reasoning_tokens": 31})));
        assert_eq!(thinking_of(&said), (31, 9, Counted::ByEndpoint));
        // A count of more than was written is held to what was written.
        let too_many = thought(&message, 40, Some(json!({"reasoning_tokens": 99})));
        assert_eq!(thinking_of(&too_many), (40, 0, Counted::ByEndpoint));
        // An endpoint that says none is taken at its word.
        let none = thought(&message, 40, Some(json!({"reasoning_tokens": 0})));
        assert_eq!(thinking_of(&none), (0, 40, Counted::ByEndpoint));
    }

    #[test]
    fn where_the_endpoint_counts_the_two_together_the_count_is_shared_out() {
        // No thinking: every token is the answer's, and that is exact.
        let plain = thought(&json!({"content": "four"}), 7, None);
        assert_eq!(thinking_of(&plain), (0, 7, Counted::Exactly));
        // Nothing but thinking: every token is the thinking's.
        let cut = thought(&json!({"content": "", "reasoning": "still at it"}), 7, None);
        assert_eq!(thinking_of(&cut), (7, 0, Counted::Exactly));
        // Both: by the length of each. Thirty characters to ten is
        // three parts in four.
        let message = json!({"content": "a".repeat(10), "reasoning": "b".repeat(30)});
        let both = thought(&message, 100, None);
        assert_eq!(thinking_of(&both), (75, 25, Counted::ByShareOfCharacters));
        // To the nearest token: two parts in three of ten is seven.
        let message = json!({"content": "a", "reasoning": "bb"});
        assert_eq!(thinking_of(&thought(&message, 10, None)).0, 7);
        // Characters, not bytes: three two-byte letters are three.
        let message = json!({"content": "abc", "reasoning": "\u{e9}\u{e9}\u{e9}"});
        assert_eq!(thinking_of(&thought(&message, 10, None)).0, 5);
        // Each is given a token where there are two to give.
        let message = json!({"content": "4", "reasoning": "b".repeat(500)});
        assert_eq!(
            thinking_of(&thought(&message, 142, None)),
            (141, 1, Counted::ByShareOfCharacters)
        );
        let message = json!({"content": "a".repeat(500), "reasoning": "b"});
        assert_eq!(thinking_of(&thought(&message, 142, None)).0, 1);
        let message = json!({"content": "a", "reasoning": "b"});
        assert_eq!(
            thinking_of(&thought(&message, 1, None)),
            (1, 0, Counted::ByShareOfCharacters)
        );
        assert_eq!(thinking_of(&thought(&message, 0, None)).0, 0);
    }

    /// A streamed reply: an event for each piece of thinking and then
    /// of answer, how it ended, what was counted, and the mark of the
    /// end.
    fn stream_of(thinking: &[&str], said: &[&str], usage: Option<Value>) -> Vec<u8> {
        let mut events =
            vec![json!({"choices": [{"delta": {"role": "assistant", "content": ""}}]})];
        events.extend(
            thinking
                .iter()
                .map(|piece| json!({"choices": [{"delta": {"reasoning": piece}}]})),
        );
        events.extend(
            said.iter()
                .map(|piece| json!({"choices": [{"delta": {"content": piece}}]})),
        );
        events.push(json!({"choices": [{"delta": {}, "finish_reason": "stop"}]}));
        if let Some(usage) = usage {
            events.push(json!({"choices": [], "usage": usage}));
        }
        let mut text = String::new();
        for event in &events {
            use std::fmt::Write as _;
            let _ = write!(text, "data: {event}\n\n");
        }
        text.push_str("data: [DONE]\n\n");
        text.into_bytes()
    }

    fn counted(completion_tokens: u64) -> Value {
        json!({"prompt_tokens": 9, "completion_tokens": completion_tokens})
    }

    #[test]
    fn a_streamed_reply_is_its_pieces_put_end_to_end() {
        let body = stream_of(
            &["two ", "and ", "two"],
            &["it ", "is ", "four"],
            Some(counted(6)),
        );
        let answer = ChatAnswer::from_reply(&body).unwrap();
        assert_eq!(answer.content, "it is four");
        assert_eq!(answer.thinking, "two and two");
        assert_eq!(answer.finish_reason, "stop");
        let usage = answer.usage.unwrap();
        assert_eq!((usage.prompt_tokens, usage.completion_tokens), (9, 6));
        assert_eq!(
            (usage.thinking_pieces, usage.answer_pieces),
            (Some(3), Some(3))
        );
        // The pieces go into the log with the count, and come back.
        assert_eq!(answer.to_result()["usage"]["thinking_pieces"], 3);
        assert_eq!(
            ChatAnswer::from_result(&answer.to_result()).unwrap(),
            answer
        );
        // The other name endpoints give thinking is read as well.
        let other = String::from_utf8(body)
            .unwrap()
            .replace("\"reasoning\"", "\"reasoning_content\"");
        assert_eq!(
            ChatAnswer::from_reply(other.as_bytes()).unwrap().thinking,
            "two and two"
        );
        // A reply that came whole is still read, by the same door.
        let whole = json!({"choices": [{"message": {"content": "hi"}, "finish_reason": "stop"}]});
        assert_eq!(
            ChatAnswer::from_reply(format!("  {whole}").as_bytes())
                .unwrap()
                .content,
            "hi"
        );
    }

    #[test]
    fn thinking_tokens_of_a_stream_are_its_pieces_of_thinking() {
        // A piece for each token: three of thinking and four of answer
        // are the seven the endpoint counted.
        let exact = ChatAnswer::from_reply(&stream_of(
            &["a ", "b ", "c"],
            &["w ", "x ", "y ", "z"],
            Some(counted(7)),
        ))
        .unwrap();
        assert_eq!(thinking_of(&exact), (3, 4, Counted::ByPieces));
        assert_eq!(exact.usage.unwrap().tokens_in_no_piece(), Some(0));
        assert!(Counted::ByPieces.is_exact());
        // The endpoint counted three more tokens than it sent pieces
        // for. A piece is then not a token, and whose the three were
        // cannot be told: the ten are shared out by the pieces of each,
        // three parts in seven, and that is an estimate. What came in
        // no piece is given beside it.
        let marks = ChatAnswer::from_reply(&stream_of(
            &["a ", "b ", "c"],
            &["w ", "x ", "y ", "z"],
            Some(counted(10)),
        ))
        .unwrap();
        assert_eq!(thinking_of(&marks), (4, 6, Counted::ByShareOfPieces));
        assert_eq!(marks.usage.unwrap().tokens_in_no_piece(), Some(3));
        assert!(!Counted::ByShareOfPieces.is_exact());
        // As an Ollama server sent one reply: 704 pieces of thinking
        // and 56 of answer for 1,024 tokens. By its pieces alone the
        // thinking would be 704. Shared out, it is 949.
        let (thinking, said): (Vec<&str>, Vec<&str>) = (vec!["t "; 704], vec!["a "; 56]);
        let ollama =
            ChatAnswer::from_reply(&stream_of(&thinking, &said, Some(counted(1_024)))).unwrap();
        assert_eq!(thinking_of(&ollama), (949, 75, Counted::ByShareOfPieces));
        assert_eq!(ollama.usage.unwrap().tokens_in_no_piece(), Some(264));
        // No thinking, or nothing else: the one count is that part's,
        // whatever the pieces.
        let plain =
            ChatAnswer::from_reply(&stream_of(&[], &["w ", "x"], Some(counted(5)))).unwrap();
        assert_eq!(thinking_of(&plain), (0, 5, Counted::Exactly));
        let cut = ChatAnswer::from_reply(&stream_of(&["a ", "b"], &[], Some(counted(5)))).unwrap();
        assert_eq!(thinking_of(&cut), (5, 0, Counted::Exactly));
        // The endpoint's own count of thinking is taken before the
        // pieces.
        let stated = ChatAnswer::from_reply(&stream_of(
            &["a ", "b ", "c"],
            &["w"],
            Some(json!({
                "prompt_tokens": 9,
                "completion_tokens": 12,
                "completion_tokens_details": {"reasoning_tokens": 8},
            })),
        ))
        .unwrap();
        assert_eq!(thinking_of(&stated), (8, 4, Counted::ByEndpoint));
    }

    #[test]
    fn more_pieces_than_tokens_are_no_count_and_the_thinking_is_shared_out() {
        // Five pieces, and the endpoint counted four tokens: a piece is
        // not a token here. Six characters to two is three parts in four.
        let answer = ChatAnswer::from_reply(&stream_of(
            &["aa", "bb", "cc"],
            &["x", "y"],
            Some(counted(4)),
        ))
        .unwrap();
        assert_eq!(thinking_of(&answer), (3, 1, Counted::ByShareOfCharacters));
        assert!(!Counted::ByShareOfCharacters.is_exact());
        let usage = answer.usage.unwrap();
        assert_eq!(
            (usage.thinking_pieces, usage.answer_pieces),
            (Some(3), Some(2))
        );
        assert_eq!(usage.tokens_in_no_piece(), None);
    }

    fn call(name: &str, arguments: &str) -> ToolCall {
        ToolCall {
            name: name.to_owned(),
            arguments: arguments.to_owned(),
        }
    }

    fn whole(message: &Value) -> Result<ChatAnswer, String> {
        let body = json!({"choices": [{"message": message, "finish_reason": "tool_calls"}]});
        ChatAnswer::from_completion(body.to_string().as_bytes())
    }

    #[test]
    fn the_calls_of_a_whole_reply_are_read_in_their_order_with_their_arguments_as_text() {
        let answer = whole(
            &json!({"role": "assistant", "content": null, "tool_calls": [
                {"id": "a", "type": "function",
                 "function": {"name": "turn_on_light", "arguments": "{\"room\": \"kitchen\"}"}},
                // Arguments that are no JSON are kept as the model wrote them.
                {"id": "b", "type": "function",
                 "function": {"name": "start_timer", "arguments": "{\"minutes\": ten"}},
                // Arguments given as a value, as some endpoints give them.
                {"function": {"name": "set_wifi", "arguments": {"state": "on"}}},
                // And none given.
                {"function": {"name": "start_vacuum"}},
            ]}),
        )
        .unwrap();
        assert_eq!(
            answer.tool_calls,
            [
                call("turn_on_light", "{\"room\": \"kitchen\"}"),
                call("start_timer", "{\"minutes\": ten"),
                call("set_wifi", "{\"state\":\"on\"}"),
                call("start_vacuum", ""),
            ]
        );
        assert_eq!(answer.content, "");
        assert_eq!(answer.finish_reason, "tool_calls");
        // They go into the log, and come back the same.
        let result = answer.to_result();
        assert_eq!(result["tool_calls"][0]["name"], "turn_on_light");
        assert_eq!(ChatAnswer::from_result(&result).unwrap(), answer);

        // What is no list of calls, and a call that names no tool.
        for (calls, why) in [
            (json!({"name": "turn_on_light"}), "tool_calls is not a list"),
            (json!([{"function": {"arguments": "{}"}}]), "names no tool"),
            (json!([{"function": {"name": ""}}]), "names no tool"),
            (json!([{"name": "turn_on_light"}]), "names no tool"),
        ] {
            let error = whole(&json!({"content": "", "tool_calls": calls})).unwrap_err();
            assert!(error.contains(why), "{calls}: {error}");
        }
    }

    #[test]
    fn an_answer_with_no_calls_is_written_as_one_was_before_it_could_have_any() {
        for calls in [None, Some(Value::Null), Some(json!([]))] {
            let mut message = json!({"role": "assistant", "content": "four"});
            if let Some(calls) = calls {
                message["tool_calls"] = calls;
            }
            let answer = whole(&message).unwrap();
            assert!(answer.tool_calls.is_empty());
            let result = answer.to_result();
            let mut keys: Vec<&str> = result
                .as_object()
                .unwrap()
                .keys()
                .map(String::as_str)
                .collect();
            keys.sort_unstable();
            assert_eq!(keys, ["content", "finish_reason", "thinking", "usage"]);
            // An answer recorded before there were calls is read back
            // as one with none.
            assert_eq!(ChatAnswer::from_result(&result).unwrap(), answer);
        }
    }

    /// A stream whose events are these deltas, and then its end.
    fn stream_with(deltas: &[Value]) -> Vec<u8> {
        let mut text = String::new();
        for delta in deltas {
            use std::fmt::Write as _;
            let event = json!({"choices": [{"delta": delta}]});
            let _ = write!(text, "data: {event}\n\n");
        }
        let end = json!({"choices": [{"delta": {}, "finish_reason": "tool_calls"}]});
        let usage = json!({"choices": [], "usage": counted(12)});
        text.push_str(&format!("data: {end}\n\ndata: {usage}\n\ndata: [DONE]\n\n"));
        text.into_bytes()
    }

    #[test]
    fn the_calls_of_a_stream_are_put_together_by_their_index() {
        // Two calls, their pieces mixed: each names its tool once, and
        // its arguments come a part at a time.
        let body = stream_with(&[
            json!({"role": "assistant", "content": ""}),
            json!({"tool_calls": [{"index": 0, "id": "a", "type": "function",
                "function": {"name": "create_event", "arguments": ""}}]}),
            json!({"tool_calls": [{"index": 0, "function": {"arguments": "{\"title\": \"Lu"}}]}),
            json!({"tool_calls": [{"index": 1, "id": "b", "type": "function",
                "function": {"name": "start_vacuum", "arguments": "{"}}]}),
            json!({"tool_calls": [
                {"index": 0, "function": {"arguments": "nch\"}"}},
                {"index": 1, "function": {"name": "start_vacuum", "arguments": "}"}},
            ]}),
        ]);
        let answer = ChatAnswer::from_stream(&body).unwrap();
        assert_eq!(
            answer.tool_calls,
            [
                call("create_event", "{\"title\": \"Lunch\"}"),
                call("start_vacuum", "{}"),
            ]
        );
        assert_eq!(answer.finish_reason, "tool_calls");
        // A piece of a call is no piece of the answer: nothing was
        // said, and every token counted is the answer's.
        let usage = answer.usage.unwrap();
        assert_eq!(
            (answer.content.as_str(), usage.answer_pieces),
            ("", Some(0))
        );
        assert_eq!(
            (
                usage.completion_tokens,
                usage.thinking_tokens,
                usage.thinking_counted
            ),
            (12, 0, Counted::Exactly)
        );
        assert_eq!(ChatAnswer::from_reply(&body).unwrap(), answer);

        // The order is the indexes', whichever came first.
        let turned = stream_with(&[
            json!({"tool_calls": [{"index": 1, "function": {"name": "start_vacuum", "arguments": "{}"}}]}),
            json!({"tool_calls": [{"index": 0, "function": {"name": "create_event", "arguments": "{}"}}]}),
        ]);
        let names = |answer: ChatAnswer| -> Vec<String> {
            answer
                .tool_calls
                .into_iter()
                .map(|call| call.name)
                .collect()
        };
        assert_eq!(
            names(ChatAnswer::from_stream(&turned).unwrap()),
            ["create_event", "start_vacuum"]
        );

        // With no index: a piece that names a tool is a call of its
        // own, and one that names none is more of the last.
        let bare = stream_with(&[
            json!({"tool_calls": [{"function": {"name": "create_event", "arguments": "{\"title\":"}}]}),
            json!({"tool_calls": [{"function": {"arguments": " \"Lunch\"}"}}]}),
            json!({"tool_calls": [{"function": {"name": "start_vacuum", "arguments": {}}}]}),
        ]);
        assert_eq!(
            ChatAnswer::from_stream(&bare).unwrap().tool_calls,
            [
                call("create_event", "{\"title\": \"Lunch\"}"),
                call("start_vacuum", "{}"),
            ]
        );

        // A call that never names its tool, and what is no list.
        let nameless =
            stream_with(&[json!({"tool_calls": [{"index": 0, "function": {"arguments": "{}"}}]})]);
        let error = ChatAnswer::from_stream(&nameless).unwrap_err();
        assert!(error.contains("names no tool"), "{error}");
        let no_list = stream_with(&[json!({"tool_calls": "create_event"})]);
        let error = ChatAnswer::from_stream(&no_list).unwrap_err();
        assert!(error.contains("tool_calls is not a list"), "{error}");
    }

    #[test]
    fn a_stream_that_is_not_whole_or_reports_an_error_is_no_chat_completion() {
        let whole = String::from_utf8(stream_of(&[], &["hi"], Some(counted(1)))).unwrap();
        // Without the mark of its end.
        let cut = whole.replace("data: [DONE]\n\n", "");
        assert!(ChatAnswer::from_reply(cut.as_bytes())
            .unwrap_err()
            .contains("before it was done"));
        // An event that is not JSON.
        let broken = whole.replace("data: [DONE]", "data: {not json\n\ndata: [DONE]");
        assert!(ChatAnswer::from_reply(broken.as_bytes()).is_err());
        // An error given part-way.
        let failed = whole.replace(
            "data: [DONE]",
            "data: {\"error\": {\"message\": \"out of memory\"}}\n\ndata: [DONE]",
        );
        assert!(ChatAnswer::from_reply(failed.as_bytes())
            .unwrap_err()
            .contains("out of memory"));
        // Nothing of a stream at all.
        assert!(ChatAnswer::from_reply(b"this is not a chat completion").is_err());
        assert!(ChatAnswer::from_reply(b"data: [DONE]\n\n").is_err());
        // A stream with no count is an answer with none.
        let uncounted = ChatAnswer::from_reply(&stream_of(&[], &["hi"], None)).unwrap();
        assert_eq!((uncounted.content.as_str(), uncounted.usage), ("hi", None));
        // An endpoint that does not say how a reply ended.
        let silent = whole.replace("\"finish_reason\":\"stop\"", "\"finish_reason\":null");
        assert_eq!(
            ChatAnswer::from_reply(silent.as_bytes())
                .unwrap()
                .finish_reason,
            ""
        );
    }

    #[test]
    fn two_requests_that_differ_only_in_thinking_or_in_context_are_two_inputs() {
        let seed = Seeds::with_offset(0).seed_of(&MessageId::derived("message", &["m"]));
        let with = |change: fn(&mut Sampling)| {
            let mut settings = settings();
            change(&mut settings);
            ChatRequest::new(
                ModelIdentity::named("small"),
                settings,
                vec![ChatMessage::user("hello")],
                seed,
                Duration::from_secs(60),
            )
        };
        let plain = with(|_| {});
        let thinking = with(|settings| settings.reasoning_effort = "high".into());
        let roomier = with(|settings| settings.context_length = 8192);
        assert_ne!(plain.to_input(), thinking.to_input());
        assert_ne!(plain.to_input(), roomier.to_input());
        // How much to think is sent. The context is not: an endpoint of
        // this kind has no word for it, and the adapter keeps to it.
        assert_eq!(thinking.body()["reasoning_effort"], "high");
        assert_eq!(plain.body(), roomier.body());
        for name in ["context_length", "num_ctx", "options"] {
            assert!(roomier.body().get(name).is_none(), "{name}");
        }
        // A request that leaves either out is not a request.
        for name in ["reasoning_effort", "context_length"] {
            let mut input = plain.to_input();
            input["settings"].as_object_mut().unwrap().remove(name);
            assert!(ChatRequest::from_input(&input).is_err(), "{name}");
        }
    }

    #[test]
    fn what_is_not_a_chat_completion_is_refused() {
        for body in [
            "not json".to_owned(),
            json!({"choices": []}).to_string(),
            json!({"choices": [{"finish_reason": "stop"}]}).to_string(),
            json!({"choices": [{"message": {"content": 7}}]}).to_string(),
            json!({"error": "busy"}).to_string(),
        ] {
            assert!(
                ChatAnswer::from_completion(body.as_bytes()).is_err(),
                "{body}"
            );
        }
    }
}
