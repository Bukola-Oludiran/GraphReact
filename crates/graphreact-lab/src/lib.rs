//! A lab for running experiments with real models, on top of the kernel.
//!
//! Nothing here is part of the kernel, and nothing here changes it. See
//! `docs/lab/README.md` for the design, the rulings on it and the limits.
//!
//! - [`seed`]: the seed for a call, made from the message in hand and the
//!   store's repeat offset. A handler never chooses one.
//! - [`chat`]: a chat request as the log holds it: the model's exact
//!   identity, the seed and every sampling setting.
//! - [`model`]: the adapter for OpenAI-compatible chat endpoints.
//! - [`limit`]: the one limit on calls in flight.
//! - `stub`: a stub model server, for tests only, behind the `stub`
//!   feature.

pub mod chat;
pub mod http;
pub mod limit;
pub mod model;
pub mod seed;
#[cfg(feature = "stub")]
pub mod stub;

pub use chat::{ChatAnswer, ChatMessage, ChatRequest, ModelIdentity, Sampling, Usage};
pub use http::{Endpoint, EndpointError};
pub use limit::InFlight;
pub use model::{
    is_final, ModelAdapter, CHAT, COMPLETION_TOKENS, DEFAULT_CALL_LIMIT, DEFAULT_DECLARED_DEADLINE,
    MODEL, PROMPT_TOKENS, QUEUED_MS, WALL_MS,
};
pub use seed::{Seed, Seeds, SEEDS};
