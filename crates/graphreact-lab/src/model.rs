//! The model adapter: one chat request to an OpenAI-compatible endpoint.
//!
//! - It is safe to repeat and safe on a branch: a call to a model costs
//!   time, and changes nothing out there.
//! - A 4xx is a final failure, but for the three that say to try again
//!   later. A 5xx, a dropped connection and a reply that is not a chat
//!   completion are failures that may be tried again.
//! - One limit on calls in flight, shared by whatever was given the same
//!   [`InFlight`]. A call that finds no place free waits for one.
//! - Two deadlines. The kernel counts an effect's deadline from its
//!   dispatch, which is before the call has a place. So the adapter
//!   declares a long deadline to the kernel, to cover the wait, and
//!   keeps the limit on each call itself, counted from the moment the
//!   request is sent. A call does not time out while it waits.
//! - It reports prompt tokens, completion tokens, the time the call took
//!   and the time it waited for a place, as counters.

use std::collections::{BTreeMap, HashMap};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

use graphreact_persistence::{
    AdapterFuture, DurableEffectAdapter, EffectAdapterError, EffectId, EffectReport, ReplayPolicy,
    ReportFuture,
};
use parking_lot::Mutex;
use tokio::sync::Notify;

use crate::chat::{ChatAnswer, ChatRequest, ModelIdentity};
use crate::http::{post_json, Endpoint, EndpointError, HttpError, Reply};
use crate::limit::InFlight;

/// The name the model adapter is registered under.
pub const MODEL: &str = "model";

/// Its one operation.
pub const CHAT: &str = "chat";

/// How long one call may take, from the moment its request is sent,
/// unless the host says otherwise. A guess.
pub const DEFAULT_CALL_LIMIT: Duration = Duration::from_secs(5 * 60);

/// The deadline the adapter declares to the kernel unless the host says
/// otherwise. It is long so that it covers a call's wait for a place:
/// the limit on the call itself is [`DEFAULT_CALL_LIMIT`].
pub const DEFAULT_DECLARED_DEADLINE: Duration = Duration::from_secs(24 * 60 * 60);

/// Counter: tokens in the prompt, as the endpoint counted them.
pub const PROMPT_TOKENS: &str = "prompt_tokens";
/// Counter: tokens in the answer, as the endpoint counted them.
pub const COMPLETION_TOKENS: &str = "completion_tokens";
/// Counter: how long the call took, from the request being sent.
pub const WALL_MS: &str = "wall_ms";
/// Counter: how long the call waited for a place before it was sent.
pub const QUEUED_MS: &str = "queued_ms";

/// The statuses in the 4xx range that say to try again later.
const TRY_AGAIN: [u16; 3] = [408, 425, 429];

/// The adapter for OpenAI-compatible chat endpoints.
#[derive(Debug)]
pub struct ModelAdapter {
    endpoints: BTreeMap<ModelIdentity, Endpoint>,
    in_flight: InFlight,
    call_limit: Duration,
    declared: Duration,
    calls: Calls,
}

impl ModelAdapter {
    /// An adapter that knows no model yet, whose calls take their places
    /// from `in_flight`.
    #[must_use]
    pub fn new(in_flight: InFlight) -> Self {
        Self {
            endpoints: BTreeMap::new(),
            in_flight,
            call_limit: DEFAULT_CALL_LIMIT,
            declared: DEFAULT_DECLARED_DEADLINE,
            calls: Calls::default(),
        }
    }

    /// Say where a model is served: `http://host:port/v1`.
    pub fn with_model(
        mut self,
        model: ModelIdentity,
        base_url: &str,
    ) -> Result<Self, EndpointError> {
        self.endpoints.insert(model, Endpoint::parse(base_url)?);
        Ok(self)
    }

    /// How long one call may take from the moment its request is sent.
    #[must_use]
    pub fn with_call_limit(mut self, limit: Duration) -> Self {
        self.call_limit = limit;
        self
    }

    /// The deadline declared to the kernel, which has to cover a call's
    /// wait for a place.
    #[must_use]
    pub fn with_declared_deadline(mut self, deadline: Duration) -> Self {
        self.declared = deadline;
        self
    }

    #[must_use]
    pub fn call_limit(&self) -> Duration {
        self.call_limit
    }

    #[must_use]
    pub fn in_flight(&self) -> &InFlight {
        &self.in_flight
    }

    /// The models this adapter can reach.
    pub fn models(&self) -> impl Iterator<Item = &ModelIdentity> {
        self.endpoints.keys()
    }

    async fn call(
        &self,
        effect_id: &EffectId,
        operation: &str,
        input: &serde_json::Value,
    ) -> EffectReport {
        if operation != CHAT {
            return EffectReport::err_final(failed(format!(
                "the model adapter has no operation `{operation}`"
            )));
        }
        let request = match ChatRequest::from_input(input) {
            Ok(request) => request,
            Err(why) => return EffectReport::err_final(failed(why)),
        };
        let Some(endpoint) = self.endpoints.get(request.model()) else {
            return EffectReport::err_final(failed(format!(
                "the host named no endpoint for model `{}`",
                request.model()
            )));
        };
        let body = serde_json::to_vec(&request.body()).expect("a request body is valid JSON");

        let call = self.calls.begin(effect_id);
        let asked = Instant::now();
        // When the request was sent, once it has been. Kept outside the
        // call so that a call that is cancelled can still say how long it
        // had waited and how long it had been out.
        let sent: OnceLock<Instant> = OnceLock::new();
        let reply = tokio::select! {
            biased;
            () = call.stop.notified() => Ended::Cancelled,
            reply = async {
                let _place = self.in_flight.place().await;
                let _ = sent.set(Instant::now());
                match tokio::time::timeout(
                    self.call_limit,
                    post_json(endpoint, "/chat/completions", body),
                )
                .await
                {
                    Ok(reply) => Ended::Replied(reply),
                    Err(_) => Ended::TooLong,
                }
            } => reply,
        };
        self.calls.end(&call);
        let ended = Instant::now();
        let (queued, wall) = match sent.get() {
            Some(sent) => (*sent - asked, ended - *sent),
            None => (ended - asked, Duration::ZERO),
        };
        self.report(reply)
            .with_counter(QUEUED_MS, millis(queued))
            .with_counter(WALL_MS, millis(wall))
    }

    fn report(&self, ended: Ended) -> EffectReport {
        match ended {
            Ended::Cancelled => EffectReport::err(failed("the call was cancelled".into())),
            Ended::TooLong => EffectReport::err(failed(format!(
                "no answer within {} ms of the request being sent",
                self.call_limit.as_millis()
            ))),
            Ended::Replied(Err(
                error @ (HttpError::Connect { .. } | HttpError::Dropped { .. }),
            )) => EffectReport::err(failed(error.to_string())),
            Ended::Replied(Ok(Reply { status: 200, body })) => {
                match ChatAnswer::from_completion(&body) {
                    Ok(answer) => {
                        let report = EffectReport::ok(answer.to_result());
                        match answer.usage {
                            Some(usage) => report
                                .with_counter(PROMPT_TOKENS, usage.prompt_tokens)
                                .with_counter(COMPLETION_TOKENS, usage.completion_tokens),
                            None => report,
                        }
                    }
                    Err(why) => EffectReport::err(failed(format!(
                        "the endpoint answered 200 with what is not a chat completion: {why}"
                    ))),
                }
            }
            Ended::Replied(Ok(Reply { status, body })) => {
                let error = failed(format!(
                    "the endpoint answered {status}: {}",
                    excerpt(&body)
                ));
                if is_final(status) {
                    EffectReport::err_final(error)
                } else {
                    EffectReport::err(error)
                }
            }
        }
    }
}

/// How one call ended.
enum Ended {
    Replied(Result<Reply, HttpError>),
    /// Nothing came back within the limit on a call.
    TooLong,
    /// The kernel asked for the call to be stopped, or a later attempt
    /// at the same effect took its place.
    Cancelled,
}

/// Whether a status is a failure that making the call again would
/// repeat: a 4xx, but for those that say to try again later.
#[must_use]
pub fn is_final(status: u16) -> bool {
    (400..500).contains(&status) && !TRY_AGAIN.contains(&status)
}

fn failed(message: String) -> EffectAdapterError {
    EffectAdapterError::Operation {
        operation: CHAT.to_owned(),
        message,
    }
}

fn millis(duration: Duration) -> u64 {
    u64::try_from(duration.as_millis()).unwrap_or(u64::MAX)
}

/// The start of a reply's body, for an error message.
fn excerpt(body: &[u8]) -> String {
    let text = String::from_utf8_lossy(body);
    let text = text.trim();
    if text.chars().count() > 200 {
        let cut: String = text.chars().take(200).collect();
        format!("{cut}...")
    } else {
        text.to_owned()
    }
}

impl DurableEffectAdapter for ModelAdapter {
    fn replay_policy(&self) -> ReplayPolicy {
        ReplayPolicy::Idempotent
    }

    fn execute<'a>(
        &'a self,
        effect_id: &'a EffectId,
        operation: &'a str,
        input: &'a serde_json::Value,
    ) -> ReportFuture<'a> {
        Box::pin(self.call(effect_id, operation, input))
    }

    fn safe_on_branch(&self) -> bool {
        true
    }

    fn default_deadline(&self) -> Option<Duration> {
        Some(self.declared)
    }

    fn cancel<'a>(&'a self, effect_id: &'a EffectId) -> AdapterFuture<'a, ()> {
        Box::pin(async move {
            self.calls.cancel(effect_id);
            Ok(())
        })
    }
}

/// The calls an adapter has out, one for each effect.
///
/// Every attempt at an effect has the effect's id, and a cancel says
/// only the id. The kernel's cancel after a time-out can arrive when the
/// next attempt has begun. So a new attempt under an id that still has a
/// call out ends that call itself, and the cancel that then arrives for
/// the old one is not applied to the new.
///
/// One case is counted wrongly. A call left out by a kernel that was
/// shut down is ended when a second kernel in the same process makes the
/// call again, and no cancel is owed for it. The next cancel for that
/// effect is then passed over, and the call ends at its own limit.
#[derive(Debug, Default)]
pub(crate) struct Calls {
    out: Mutex<HashMap<String, Out>>,
    serial: AtomicU64,
}

#[derive(Debug)]
struct Out {
    serial: u64,
    stop: Arc<Notify>,
    /// Cancels still to come that are for earlier attempts.
    owed: u32,
}

/// One call that is out.
#[derive(Debug)]
pub(crate) struct Call {
    id: String,
    serial: u64,
    pub(crate) stop: Arc<Notify>,
}

impl Calls {
    /// A call for `effect` begins. An earlier one still out is ended.
    pub(crate) fn begin(&self, effect: &EffectId) -> Call {
        let serial = self.serial.fetch_add(1, Ordering::SeqCst);
        let stop = Arc::new(Notify::new());
        let mut out = self.out.lock();
        let owed = match out.remove(effect.as_str()) {
            Some(earlier) => {
                earlier.stop.notify_one();
                earlier.owed + 1
            }
            None => 0,
        };
        out.insert(
            effect.as_str().to_owned(),
            Out {
                serial,
                stop: Arc::clone(&stop),
                owed,
            },
        );
        Call {
            id: effect.as_str().to_owned(),
            serial,
            stop,
        }
    }

    /// The call is over, however it ended.
    pub(crate) fn end(&self, call: &Call) {
        let mut out = self.out.lock();
        if out
            .get(&call.id)
            .is_some_and(|now| now.serial == call.serial)
        {
            out.remove(&call.id);
        }
    }

    /// The kernel asks for the call for `effect` to be stopped.
    pub(crate) fn cancel(&self, effect: &EffectId) {
        if let Some(out) = self.out.lock().get_mut(effect.as_str()) {
            if out.owed > 0 {
                out.owed -= 1;
            } else {
                out.stop.notify_one();
            }
        }
    }

    #[cfg(test)]
    fn out(&self) -> usize {
        self.out.lock().len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_4xx_is_final_but_for_the_three_that_say_try_again() {
        for status in [400, 401, 403, 404, 409, 413, 422, 499] {
            assert!(is_final(status), "{status}");
        }
        for status in [408, 425, 429] {
            assert!(!is_final(status), "{status}");
        }
        for status in [200, 301, 399, 500, 502, 503, 529, 599] {
            assert!(!is_final(status), "{status}");
        }
    }

    #[test]
    fn the_adapter_says_it_is_safe_to_repeat_and_safe_on_a_branch() {
        let adapter = ModelAdapter::new(InFlight::new(1));
        assert_eq!(adapter.replay_policy(), ReplayPolicy::Idempotent);
        assert!(adapter.safe_on_branch());
    }

    #[test]
    fn it_declares_a_long_deadline_and_keeps_the_limit_on_a_call_itself() {
        let adapter = ModelAdapter::new(InFlight::new(1));
        assert_eq!(adapter.default_deadline(), Some(DEFAULT_DECLARED_DEADLINE));
        assert_eq!(adapter.call_limit(), Duration::from_secs(300));
        assert!(DEFAULT_DECLARED_DEADLINE > DEFAULT_CALL_LIMIT * 100);
        let adapter = adapter
            .with_call_limit(Duration::from_secs(7))
            .with_declared_deadline(Duration::from_secs(900));
        assert_eq!(adapter.default_deadline(), Some(Duration::from_secs(900)));
        assert_eq!(adapter.call_limit(), Duration::from_secs(7));
    }

    #[test]
    fn an_error_message_carries_the_start_of_a_long_body() {
        assert_eq!(excerpt(b"  short  "), "short");
        let long = "x".repeat(500);
        let cut = excerpt(long.as_bytes());
        assert_eq!(cut.chars().count(), 203);
        assert!(cut.ends_with("..."));
    }

    fn effect(name: &str) -> EffectId {
        EffectId::derived("effect", &[name])
    }

    async fn stopped(call: &Call) -> bool {
        tokio::time::timeout(Duration::from_millis(50), call.stop.notified())
            .await
            .is_ok()
    }

    #[tokio::test]
    async fn a_cancel_stops_the_call_that_is_out_for_its_effect() {
        let calls = Calls::default();
        let one = calls.begin(&effect("one"));
        let other = calls.begin(&effect("other"));
        calls.cancel(&effect("one"));
        assert!(stopped(&one).await);
        assert!(!stopped(&other).await);
        // A cancel for an effect with nothing out does nothing.
        calls.cancel(&effect("nothing"));
        calls.end(&one);
        calls.end(&other);
        assert_eq!(calls.out(), 0);
    }

    #[tokio::test]
    async fn a_later_attempt_ends_the_earlier_and_is_not_stopped_by_its_cancel() {
        let calls = Calls::default();
        let first = calls.begin(&effect("one"));
        // The second attempt begins while the first is still out.
        let second = calls.begin(&effect("one"));
        assert!(stopped(&first).await);
        // The cancel the kernel sent for the first arrives now.
        calls.cancel(&effect("one"));
        assert!(!stopped(&second).await);
        // The first ending late does not take the second off the list.
        calls.end(&first);
        assert_eq!(calls.out(), 1);
        // A second cancel is for the second attempt.
        calls.cancel(&effect("one"));
        assert!(stopped(&second).await);
        calls.end(&second);
        assert_eq!(calls.out(), 0);
    }

    #[tokio::test]
    async fn a_cancel_that_arrives_before_the_next_attempt_leaves_that_attempt_alone() {
        let calls = Calls::default();
        let first = calls.begin(&effect("one"));
        calls.cancel(&effect("one"));
        assert!(stopped(&first).await);
        calls.end(&first);
        let second = calls.begin(&effect("one"));
        assert!(!stopped(&second).await);
        // And a cancel for the second still stops it.
        calls.cancel(&effect("one"));
        assert!(stopped(&second).await);
    }
}
