//! A chat request, as the log holds it and as it goes over the wire.
//!
//! The request a handler makes is the effect's input, and the kernel
//! reuses a recorded result on a branch for an input that is the same.
//! So everything that can change a model's answer is in it: which model
//! exactly, the seed, and every sampling setting.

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

/// Every sampling setting an OpenAI-compatible request can carry, beside
/// the seed. Each is sent every time, and none is left to the server.
///
/// There is no default: whoever builds a structure says all six.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Sampling {
    pub temperature: f64,
    pub top_p: f64,
    /// The most tokens the answer may run to.
    pub max_tokens: u32,
    pub stop: Vec<String>,
    pub frequency_penalty: f64,
    pub presence_penalty: f64,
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
    /// setting is stated, and the answer is asked for whole, not as a
    /// stream.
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
            "stream": false,
        })
    }
}

/// What a model answered.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChatAnswer {
    pub content: String,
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
    pub completion_tokens: u64,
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
        let content = match message.get("content") {
            Some(Value::String(content)) => content.clone(),
            Some(Value::Null) | None => String::new(),
            Some(_) => return Err("its message's content is not text".into()),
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
            (Some(prompt_tokens), Some(completion_tokens)) => Some(Usage {
                prompt_tokens,
                completion_tokens,
            }),
            _ => None,
        };
        Ok(Self {
            content,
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
        assert_eq!(answer.finish_reason, "stop");
        assert_eq!(
            answer.usage,
            Some(Usage {
                prompt_tokens: 12,
                completion_tokens: 3
            })
        );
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
        assert_eq!(answer.finish_reason, "");
        assert_eq!(answer.usage, None);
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
