//! What an Ollama server is asked beside chat: the context it has a
//! model loaded with, and what the model is defined as.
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
//!
//! A model in Ollama also carries a definition of its own: settings
//! such as `top_k`, its template, what it can do. A request replaces
//! some of those settings and has no word for others, which stand as
//! the model has them. So that they are written down, the definition
//! is read at `POST /api/show` and kept in an experiment's manifest.

use std::time::Duration;

use serde_json::{json, Value};
use sha2::{Digest, Sha256};

use crate::http::{get_at_root, post_at_root, Endpoint};

/// Where an Ollama server lists the models it has loaded.
pub const LOADED: &str = "/api/ps";

/// Where an Ollama server says what a model is defined as.
pub const SHOWN: &str = "/api/show";

/// What Ollama says of a model that is not kept as it stands.
///
/// - `license` is the text of the model's licence: long, and no
///   setting. Its SHA-256 is kept in its place, as `license_sha256`.
/// - `modelfile` says again what the other parts say, and names where
///   the weights are kept on this machine.
/// - `modified_at` is when this machine got the model, and is not of
///   the model.
pub const NOT_KEPT: [&str; 3] = ["license", "modelfile", "modified_at"];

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

/// A model's definition as a manifest keeps it, out of what `/api/show`
/// answered: everything the server said, less [`NOT_KEPT`], with the
/// licence's SHA-256 where its text was.
pub fn definition_in(shown: &[u8]) -> Result<Value, String> {
    let shown: Value =
        serde_json::from_slice(shown).map_err(|error| format!("it is not JSON: {error}"))?;
    let Value::Object(mut said) = shown else {
        return Err("it is not a JSON object".to_owned());
    };
    let licence = said.get("license").and_then(Value::as_str).map(|text| {
        Sha256::digest(text.as_bytes())
            .iter()
            .fold(String::new(), |mut hex, byte| {
                use std::fmt::Write as _;
                let _ = write!(hex, "{byte:02x}");
                hex
            })
    });
    for name in NOT_KEPT {
        said.remove(name);
    }
    if let Some(licence) = licence {
        said.insert("license_sha256".to_owned(), json!(licence));
    }
    Ok(Value::Object(said))
}

/// Ask the server at `endpoint` what `model` is defined as.
pub async fn definition(endpoint: &Endpoint, model: &str) -> Result<Value, String> {
    let body = json!({ "model": model }).to_string().into_bytes();
    let reply = tokio::time::timeout(PATIENCE, post_at_root(endpoint, SHOWN, body))
        .await
        .map_err(|_| format!("no answer to `{SHOWN}` in {} seconds", PATIENCE.as_secs()))?
        .map_err(|error| error.to_string())?;
    if reply.status != 200 {
        return Err(format!("`{SHOWN}` answered {} for `{model}`", reply.status));
    }
    definition_in(&reply.body).map_err(|why| format!("what `{SHOWN}` answered: {why}"))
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
    fn a_models_definition_is_kept_but_for_its_licence_text_and_what_is_of_this_machine() {
        let shown = json!({
            "license": "Do as you like.",
            "modelfile": "# made by show\nFROM /Users/someone/.ollama/models/blobs/sha256-0\nPARAMETER top_k 20",
            "modified_at": "2026-12-01T16:49:10-06:00",
            "parameters": "top_k                          20\ntemperature                    1",
            "template": "{{ .Prompt }}",
            "details": {"family": "small", "quantization_level": "Q4_K_M"},
            "capabilities": ["completion", "thinking"],
            "model_info": {"general.architecture": "small", "tokenizer.ggml.tokens": null},
        })
        .to_string();
        let kept = definition_in(shown.as_bytes()).unwrap();
        // The settings a request has no word for are there, as given.
        assert_eq!(
            kept["parameters"],
            "top_k                          20\ntemperature                    1"
        );
        assert_eq!(kept["template"], "{{ .Prompt }}");
        assert_eq!(kept["details"]["quantization_level"], "Q4_K_M");
        assert_eq!(kept["capabilities"], json!(["completion", "thinking"]));
        assert_eq!(kept["model_info"]["general.architecture"], "small");
        // The licence is kept as the SHA-256 of its text.
        assert_eq!(
            kept["license_sha256"],
            "48b609610be4ce97bcb54b0fa828a211ebc1b80610cccc21a1f3cef2186539dd"
        );
        let kept = kept.as_object().unwrap();
        for name in NOT_KEPT {
            assert!(!kept.contains_key(name), "{name}");
        }
        assert_eq!(kept.len(), 6);
        // Nothing of this machine's paths is in it.
        assert!(!serde_json::to_string(kept).unwrap().contains("/Users/"));
        // A model with no licence has no hash of one.
        let bare = definition_in(br#"{"parameters": "top_k 64"}"#).unwrap();
        assert_eq!(bare, json!({"parameters": "top_k 64"}));
        // What is no definition is not taken for one.
        for said in ["not json", "[1, 2]", "\"text\""] {
            assert!(definition_in(said.as_bytes()).is_err(), "{said}");
        }
    }

    #[test]
    fn a_server_is_asked_what_a_model_is_defined_as_and_a_refusal_is_no_definition() {
        let stub = crate::stub::Stub::start(|_| crate::stub::StubAnswer::text("x"));
        stub.as_ollama("0.40.16", &[("small", "0123")]);
        let endpoint = Endpoint::parse(&stub.base_url()).unwrap();
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let small = runtime.block_on(definition(&endpoint, "small")).unwrap();
        assert_eq!(small["parameters"], "top_k                          40");
        assert!(small.get("license").is_none() && small.get("modelfile").is_none());
        // A model the server does not have: it answers 404, with a body
        // that is JSON, and that body is not taken for a definition.
        let refused = runtime
            .block_on(definition(&endpoint, "missing"))
            .unwrap_err();
        assert!(
            refused.contains("404") && refused.contains("missing"),
            "{refused}"
        );
        // Asking is no chat request.
        assert_eq!(stub.count(), 0);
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
