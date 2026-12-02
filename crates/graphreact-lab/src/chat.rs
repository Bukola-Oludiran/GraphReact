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
        }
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
    /// setting the endpoint has a word for is stated, and the answer is
    /// asked for whole, not as a stream. The context is not among them:
    /// see [`Sampling`].
    #[must_use]
    pub fn body(&self) -> Value {
        json!({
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
            "stream": false,
        })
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
}

impl Usage {
    /// The part of what the model wrote that was its answer.
    #[must_use]
    pub fn answer_tokens(&self) -> u64 {
        self.completion_tokens.saturating_sub(self.thinking_tokens)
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
    /// The endpoint counted the two together and both were there. The
    /// count is shared out by the length of each in characters, which
    /// is an estimate.
    ByShareOfCharacters,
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
    let all = thought + answered;
    let share = (u128::from(completion_tokens) * thought + all / 2) / all;
    let share = u64::try_from(share).unwrap_or(completion_tokens);
    let least = completion_tokens.min(1);
    let most = completion_tokens.saturating_sub(1).max(least);
    (share.clamp(least, most), Counted::ByShareOfCharacters)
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
        let text = |name: &str| match message.get(name) {
            Some(Value::String(text)) => Ok(text.clone()),
            Some(Value::Null) | None => Ok(String::new()),
            Some(_) => Err(format!("its message's {name} is not text")),
        };
        let content = text("content")?;
        let thinking = match text("reasoning")? {
            reasoning if reasoning.is_empty() => text("reasoning_content")?,
            reasoning => reasoning,
        };
        let finish_reason = choice
            .get("finish_reason")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned();
        let count = |name: &str| {
            completion
                .get("usage")
                .and_then(|usage| usage.get(name))
                .and_then(Value::as_u64)
        };
        let usage = match (count("prompt_tokens"), count("completion_tokens")) {
            (Some(prompt_tokens), Some(completion_tokens)) => {
                let stated = completion
                    .pointer("/usage/completion_tokens_details/reasoning_tokens")
                    .and_then(Value::as_u64);
                let (thinking_tokens, thinking_counted) = match stated {
                    Some(stated) => (stated.min(completion_tokens), Counted::ByEndpoint),
                    None => share_out(completion_tokens, &thinking, &content),
                };
                Some(Usage {
                    prompt_tokens,
                    completion_tokens,
                    thinking_tokens,
                    thinking_counted,
                })
            }
            _ => None,
        };
        Ok(Self {
            content,
            thinking,
            finish_reason,
            usage,
        })
    }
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
                "temperature",
                "top_p"
            ]
        );
        assert_eq!(body["model"], "small");
        assert_eq!(body["seed"], request.seed());
        assert_eq!(body["stream"], false);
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
            })
        );
        assert_eq!(answer.usage.unwrap().answer_tokens(), 3);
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
