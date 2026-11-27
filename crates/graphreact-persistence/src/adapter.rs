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

/// What an adapter hands back from [`DurableEffectAdapter::execute`].
pub type ReportFuture<'a> =
    std::pin::Pin<Box<dyn std::future::Future<Output = EffectReport> + Send + 'a>>;

/// The result of one call, with any named counters the adapter wants
/// recorded, tokens for example.
///
/// Counters are stored with the effect's result and not interpreted. They
/// are reported whether the call succeeded or failed, because a call that
/// fails has often spent something too.
#[derive(Debug, Clone, PartialEq)]
pub struct EffectReport {
    pub result: Result<serde_json::Value, EffectAdapterError>,
    pub counters: BTreeMap<String, u64>,
    /// Whether a failure is final: the call failed, and making it again
    /// would fail the same way. A runtime that would otherwise try the
    /// effect again does not. It means nothing on a success.
    pub final_failure: bool,
}

impl EffectReport {
    #[must_use]
    pub fn ok(value: serde_json::Value) -> Self {
        Self::from(Ok(value))
    }

    #[must_use]
    pub fn err(error: EffectAdapterError) -> Self {
        Self::from(Err(error))
    }

    /// A failure that is final: the call failed, and making it again
    /// would fail the same way. A bad request is one, where a time-out
    /// or a busy service is not. An effect that reports this is not
    /// tried again, whatever the request asked for.
    #[must_use]
    pub fn err_final(error: EffectAdapterError) -> Self {
        Self {
            final_failure: true,
            ..Self::from(Err(error))
        }
    }

    /// Add to a named counter.
    #[must_use]
    pub fn with_counter(mut self, name: impl Into<String>, count: u64) -> Self {
        let counter = self.counters.entry(name.into()).or_default();
        *counter = counter.saturating_add(count);
        self
    }
}

impl From<Result<serde_json::Value, EffectAdapterError>> for EffectReport {
    fn from(result: Result<serde_json::Value, EffectAdapterError>) -> Self {
        Self {
            result,
            counters: BTreeMap::new(),
            final_failure: false,
        }
    }
}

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
    ) -> ReportFuture<'a>;

    /// Whether a call to this adapter is safe to make on a branch: it
    /// only reads the outside world, or only computes, and changes nothing
    /// out there.
    ///
    /// A branch replays work that has already happened once. An adapter
    /// that says nothing is taken to change the outside world, and is
    /// never called on a branch. This is a different question from
    /// [`Self::replay_policy`]: a payment that is safe to retry under one
    /// key still moves money.
    fn safe_on_branch(&self) -> bool {
        false
    }

    /// How long a call to this adapter may take when the node that asks
    /// gives no deadline of its own. `None` leaves it to the runtime's
    /// own default. An adapter whose work is known to be long says so
    /// here, so that it is not cut short.
    fn default_deadline(&self) -> Option<std::time::Duration> {
        None
    }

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

    #[test]
    fn an_adapter_that_says_nothing_is_not_safe_on_a_branch() {
        assert!(!Echo.safe_on_branch());
    }

    impl DurableEffectAdapter for Echo {
        fn replay_policy(&self) -> ReplayPolicy {
            ReplayPolicy::Idempotent
        }

        fn execute<'a>(
            &'a self,
            _effect_id: &'a EffectId,
            _operation: &'a str,
            input: &'a serde_json::Value,
        ) -> ReportFuture<'a> {
            Box::pin(async move { EffectReport::ok(input.clone()).with_counter("calls", 1) })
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

    #[test]
    fn a_report_carries_counters_whether_the_call_succeeded_or_failed() {
        let ok = EffectReport::ok(serde_json::json!(1))
            .with_counter("tokens", 40)
            .with_counter("tokens", 2);
        assert_eq!(ok.counters, BTreeMap::from([("tokens".to_owned(), 42)]));
        assert!(ok.result.is_ok());

        let failed = EffectReport::err(EffectAdapterError::Operation {
            operation: "complete".into(),
            message: "overloaded".into(),
        })
        .with_counter("tokens", 7);
        assert!(failed.result.is_err());
        assert_eq!(failed.counters["tokens"], 7);

        // An adapter with nothing to count just converts its result.
        assert!(EffectReport::from(Ok(serde_json::Value::Null))
            .counters
            .is_empty());

        // A failure is final only where its adapter says so.
        let operation = || EffectAdapterError::Operation {
            operation: "complete".into(),
            message: "no such model".into(),
        };
        assert!(!EffectReport::err(operation()).final_failure);
        assert!(!EffectReport::ok(serde_json::json!(1)).final_failure);
        let refused = EffectReport::err_final(operation()).with_counter("tokens", 3);
        assert!(refused.final_failure && refused.result.is_err());
        assert_eq!(refused.counters["tokens"], 3);
    }
}
