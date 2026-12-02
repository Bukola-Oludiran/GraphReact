//! What an Ollama server is asked beside chat: the context it has a
//! model loaded with.
//!
//! An OpenAI-compatible request has no word for the context a model is
//! run with, and Ollama's endpoint of that kind passes over every
//! spelling of one. Ollama fixes the context elsewhere: in the server's
//! own setting, or in a model's own definition. What it will say is
//! what a model is loaded with now, at `GET /api/ps`.
//!
//! So a request states its context, and after a call the adapter asks.
//! A call that was answered under another context than its request
//! states is a failure, and a final one: making it again would get the
//! same.

use std::time::Duration;

use serde_json::Value;

use crate::http::{get_at_root, Endpoint};

/// Where an Ollama server lists the models it has loaded.
pub const LOADED: &str = "/api/ps";

/// How long the server is given to say.
const PATIENCE: Duration = Duration::from_secs(30);

/// Why a call cannot be said to have run under its request's context.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ContextError {
    #[error(
        "the runtime has `{model}` loaded with a context of {loaded} tokens, and the request states {stated}"
    )]
    Another {
        model: String,
        stated: u32,
        loaded: u64,
    },
    #[error("the runtime could not say what context `{model}` is loaded with: {why}")]
    NotSaid { model: String, why: String },
}

impl ContextError {
    /// Whether making the call again would get the same.
    #[must_use]
    pub fn is_final(&self) -> bool {
        matches!(self, Self::Another { .. })
    }
}

/// The context `model` is loaded with, read out of what `/api/ps`
/// answered. `None` if the model is not among those loaded.
pub fn context_in(loaded: &[u8], model: &str) -> Result<Option<u64>, String> {
    let loaded: Value =
        serde_json::from_slice(loaded).map_err(|error| format!("it is not JSON: {error}"))?;
    let models = loaded
        .get("models")
        .and_then(Value::as_array)
        .ok_or("it lists no models")?;
    let Some(entry) = models.iter().find(|entry| entry["name"] == model) else {
        return Ok(None);
    };
    entry
        .get("context_length")
        .and_then(Value::as_u64)
        .map(Some)
        .ok_or_else(|| "it gives the model no context length".to_owned())
}

/// Ask the server at `endpoint` what context it has `model` loaded
/// with. `None` if the model is not loaded.
pub async fn loaded_context(endpoint: &Endpoint, model: &str) -> Result<Option<u64>, String> {
    let reply = tokio::time::timeout(PATIENCE, get_at_root(endpoint, LOADED))
        .await
        .map_err(|_| format!("no answer to `{LOADED}` in {} seconds", PATIENCE.as_secs()))?
        .map_err(|error| error.to_string())?;
    if reply.status != 200 {
        return Err(format!("`{LOADED}` answered {}", reply.status));
    }
    context_in(&reply.body, model)
}

/// Whether the server at `endpoint` has `model` loaded with the context
/// a request states.
pub async fn keeps_to(endpoint: &Endpoint, model: &str, stated: u32) -> Result<(), ContextError> {
    let not_said = |why: String| ContextError::NotSaid {
        model: model.to_owned(),
        why,
    };
    match loaded_context(endpoint, model).await {
        Ok(Some(loaded)) if loaded == u64::from(stated) => Ok(()),
        Ok(Some(loaded)) => Err(ContextError::Another {
            model: model.to_owned(),
            stated,
            loaded,
        }),
        Ok(None) => Err(not_said("it does not have the model loaded".into())),
        Err(why) => Err(not_said(why)),
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn the_context_is_read_for_the_model_asked_about() {
        let loaded = json!({"models": [
            {"name": "small", "model": "small", "context_length": 4096},
            {"name": "big", "model": "big", "context_length": 8192},
        ]})
        .to_string();
        assert_eq!(context_in(loaded.as_bytes(), "big"), Ok(Some(8192)));
        assert_eq!(context_in(loaded.as_bytes(), "small"), Ok(Some(4096)));
        // A model that is not loaded has none to give.
        assert_eq!(context_in(loaded.as_bytes(), "other"), Ok(None));
        assert_eq!(context_in(br#"{"models": []}"#, "small"), Ok(None));
    }

    #[test]
    fn what_does_not_say_is_not_taken_for_an_answer() {
        for said in [
            "not json".to_owned(),
            json!({"version": "1"}).to_string(),
            json!({"models": [{"name": "small"}]}).to_string(),
            json!({"models": [{"name": "small", "context_length": "4096"}]}).to_string(),
        ] {
            assert!(context_in(said.as_bytes(), "small").is_err(), "{said}");
        }
    }

    #[test]
    fn another_context_is_final_and_a_runtime_that_does_not_say_is_not() {
        let another = ContextError::Another {
            model: "small".into(),
            stated: 4096,
            loaded: 2048,
        };
        assert!(another.is_final());
        let said = another.to_string();
        assert!(said.contains("2048") && said.contains("4096"), "{said}");
        let not_said = ContextError::NotSaid {
            model: "small".into(),
            why: "busy".into(),
        };
        assert!(!not_said.is_final());
    }
}
