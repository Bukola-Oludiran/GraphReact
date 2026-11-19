//! Host-side effect adapters.
//!
//! The trait and registry live beside the records they act on so that any
//! runtime built on this log can dispatch effects without depending on
//! another runtime.

use std::collections::BTreeMap;
use std::sync::Arc;

use crate::{EffectId, ReplayPolicy};

pub type AdapterFuture<'a, T> =
    std::pin::Pin<Box<dyn std::future::Future<Output = Result<T, EffectAdapterError>> + Send + 'a>>;

#[derive(Debug, thiserror::Error, Clone, PartialEq, Eq)]
pub enum EffectAdapterError {
    #[error("effect adapter `{0}` is not registered")]
    NotRegistered(String),
    #[error("effect operation `{operation}` failed: {message}")]
    Operation { operation: String, message: String },
    #[error("effect adapter registry lock is poisoned")]
    RegistryPoisoned,
}

/// Host implementation for externally observable durable effects.
///
/// `effect_id` is the stable idempotency key and must be reused for every
/// retry of one committed intent. Implementations declaring `NonReplayable`
/// are never automatically called again after ambiguous dispatch.
pub trait DurableEffectAdapter: std::fmt::Debug + Send + Sync {
    fn replay_policy(&self) -> ReplayPolicy;

    fn execute<'a>(
        &'a self,
        effect_id: &'a EffectId,
        operation: &'a str,
        input: &'a serde_json::Value,
    ) -> AdapterFuture<'a, serde_json::Value>;

    /// Best-effort cooperative cancellation. It cannot roll back an external
    /// side effect that already completed.
    fn cancel<'a>(&'a self, _effect_id: &'a EffectId) -> AdapterFuture<'a, ()> {
        Box::pin(async { Ok(()) })
    }
}

#[derive(Debug, Default, Clone)]
pub struct EffectAdapterRegistry {
    adapters: BTreeMap<String, Arc<dyn DurableEffectAdapter>>,
}

impl EffectAdapterRegistry {
    pub fn register(
        &mut self,
        name: impl Into<String>,
        adapter: Arc<dyn DurableEffectAdapter>,
    ) -> Option<Arc<dyn DurableEffectAdapter>> {
        self.adapters.insert(name.into(), adapter)
    }

    #[must_use]
    pub fn get(&self, name: &str) -> Option<Arc<dyn DurableEffectAdapter>> {
        self.adapters.get(name).cloned()
    }

    pub fn require(&self, name: &str) -> Result<Arc<dyn DurableEffectAdapter>, EffectAdapterError> {
        self.get(name)
            .ok_or_else(|| EffectAdapterError::NotRegistered(name.to_owned()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug)]
    struct Echo;

    impl DurableEffectAdapter for Echo {
        fn replay_policy(&self) -> ReplayPolicy {
            ReplayPolicy::Idempotent
        }

        fn execute<'a>(
            &'a self,
            _effect_id: &'a EffectId,
            _operation: &'a str,
            input: &'a serde_json::Value,
        ) -> AdapterFuture<'a, serde_json::Value> {
            Box::pin(async move { Ok(input.clone()) })
        }
    }

    #[test]
    fn registry_returns_registered_adapter_and_names_a_missing_one() {
        let mut registry = EffectAdapterRegistry::default();
        assert!(registry.register("echo", Arc::new(Echo)).is_none());
        assert_eq!(
            registry.require("echo").unwrap().replay_policy(),
            ReplayPolicy::Idempotent
        );
        assert_eq!(
            registry.require("missing").unwrap_err(),
            EffectAdapterError::NotRegistered("missing".into())
        );
    }
}
