//! A stub model server, for tests only.
//!
//! It is an OpenAI-compatible chat endpoint on a port of this machine.
//! Its answer is a fixed function of the request: the test supplies the
//! function, and the stub counts tokens by a rule of its own, so that
//! the same request always gets the same reply, byte for byte.
//!
//! It can be told to do something else instead: answer with a status, a
//! body that is not a chat completion, drop the connection, or never
//! answer at all. And it keeps what it was sent, and the most requests
//! it had in hand at once, for a test to look at.

use std::collections::BTreeMap;
use std::convert::Infallible;
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use bytes::Bytes;
use http_body_util::{BodyExt, Full};
use hyper::body::Incoming;
use hyper::header::CONTENT_TYPE;
use hyper::service::service_fn;
use hyper::{Method, Request, Response, StatusCode};
use hyper_util::rt::TokioIo;
use parking_lot::Mutex;
use serde_json::{json, Value};
use tokio::net::TcpListener;

/// What the stub answers to one request.
///
/// Each true/false here is a way an endpoint can be, and any of them
/// can hold with any other.
#[derive(Debug, Clone, PartialEq, Eq)]
#[allow(clippy::struct_excessive_bools)]
pub struct StubAnswer {
    content: String,
    /// What the model thought, given apart from the answer.
    thinking: String,
    /// Whether the thinking's tokens are counted apart as well.
    thinking_counted: bool,
    finish_reason: String,
    counted: bool,
    /// A tool the model asks to have called, by name, with its
    /// arguments as JSON text.
    tool_call: Option<(String, String)>,
    /// How many tokens each piece of a streamed reply holds.
    packed: usize,
    /// Tokens the endpoint counts that come in no piece of a stream, as
    /// the marks around thinking and the mark of the end do.
    unspoken: u64,
    /// Whether the endpoint pays a request's `max_tokens` no heed.
    heedless: bool,
    /// Whether the endpoint answers whole whatever it was asked for.
    whole: bool,
}

impl StubAnswer {
    /// An answer the model ended of its own accord.
    #[must_use]
    pub fn text(content: impl Into<String>) -> Self {
        Self {
            content: content.into(),
            thinking: String::new(),
            thinking_counted: false,
            finish_reason: "stop".into(),
            counted: true,
            tool_call: None,
            packed: 1,
            unspoken: 0,
            heedless: false,
            whole: false,
        }
    }

    /// The same answer, from a model that thought this first. It is
    /// given as Ollama gives it: in a field of its own beside the
    /// answer, with its tokens counted in with the answer's.
    #[must_use]
    pub fn thinking(mut self, thinking: impl Into<String>) -> Self {
        self.thinking = thinking.into();
        self
    }

    /// The same answer, from an endpoint that counts thinking tokens
    /// apart.
    #[must_use]
    pub fn counting_thinking(mut self) -> Self {
        self.thinking_counted = true;
        self
    }

    /// An answer that says nothing and asks for a tool to be called.
    #[must_use]
    pub fn tool_call(name: impl Into<String>, arguments: &Value) -> Self {
        Self {
            content: String::new(),
            thinking: String::new(),
            thinking_counted: false,
            finish_reason: "tool_calls".into(),
            counted: true,
            tool_call: Some((name.into(), arguments.to_string())),
            packed: 1,
            unspoken: 0,
            heedless: false,
            whole: false,
        }
    }

    /// The same answer, from an endpoint that puts this many tokens in
    /// each piece of a stream, where one is a piece for each token.
    #[must_use]
    pub fn packed(mut self, tokens: usize) -> Self {
        self.packed = tokens.max(1);
        self
    }

    /// The same answer, from an endpoint that counts this many tokens
    /// more than it sends pieces for: the marks a model writes around
    /// its thinking and at its end, which are no text.
    #[must_use]
    pub fn unspoken(mut self, tokens: u64) -> Self {
        self.unspoken = tokens;
        self
    }

    /// The same answer, from an endpoint that writes on past the limit
    /// a request states, which no endpoint should.
    #[must_use]
    pub fn heedless(mut self) -> Self {
        self.heedless = true;
        self
    }

    /// The same answer, from an endpoint that sends no stream: it
    /// answers whole even where a stream was asked for.
    #[must_use]
    pub fn whole(mut self) -> Self {
        self.whole = true;
        self
    }

    /// The same answer, as one that ran out of tokens.
    #[must_use]
    pub fn cut_off(mut self) -> Self {
        self.finish_reason = "length".into();
        self
    }

    /// The same answer, from an endpoint that counts no tokens.
    #[must_use]
    pub fn uncounted(mut self) -> Self {
        self.counted = false;
        self
    }
}

/// Something the stub can be told to do in place of answering.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fault {
    /// Answer with this status and an error for a body.
    Status(u16),
    /// Answer 200 with a body that is not a chat completion.
    Garbage,
    /// Close the connection without a reply.
    Drop,
    /// Take the request and never answer.
    Hang,
}

/// Which requests a fault is for.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Matching {
    Any,
    Model(String),
}

#[derive(Debug)]
struct Told {
    fault: Fault,
    matching: Matching,
    /// How many more requests it is for. `None` is every one.
    left: Option<usize>,
}

type Answer = dyn Fn(&Value) -> StubAnswer + Send + Sync;

struct Shared {
    answer: Box<Answer>,
    state: Mutex<State>,
}

/// What the stub says of itself when it is asked as an Ollama server is.
#[derive(Debug, Clone)]
struct Ollama {
    version: String,
    /// Each model's name and digest.
    models: Vec<(String, String)>,
    /// The context it has its models loaded with, if it has them
    /// loaded.
    context: Option<u64>,
    /// What it says a model is defined as, by the model's name, where
    /// it was told.
    definitions: BTreeMap<String, Value>,
}

#[derive(Default)]
struct State {
    ollama: Option<Ollama>,
    requests: Vec<Value>,
    told: Vec<Told>,
    in_hand: usize,
    most: usize,
    hung_up_on: usize,
    delay: Duration,
}

/// The stub server. It stops when it is dropped.
pub struct Stub {
    addr: SocketAddr,
    shared: Arc<Shared>,
    runtime: Option<tokio::runtime::Runtime>,
}

impl std::fmt::Debug for Stub {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Stub").field("addr", &self.addr).finish()
    }
}

impl Stub {
    /// Start a stub that answers each request with what `answer` makes
    /// of the request's body.
    ///
    /// # Panics
    ///
    /// If it cannot take a port on this machine.
    #[must_use]
    pub fn start(answer: impl Fn(&Value) -> StubAnswer + Send + Sync + 'static) -> Self {
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .thread_name("grx-lab-stub")
            .enable_all()
            .build()
            .expect("a runtime for the stub");
        let shared = Arc::new(Shared {
            answer: Box::new(answer),
            state: Mutex::new(State::default()),
        });
        let listener = runtime
            .block_on(TcpListener::bind("127.0.0.1:0"))
            .expect("a port for the stub");
        let addr = listener.local_addr().expect("the stub's address");
        runtime.spawn(serve(Arc::clone(&shared), listener));
        Self {
            addr,
            shared,
            runtime: Some(runtime),
        }
    }

    /// Where the stub is, as an adapter is told of an endpoint.
    #[must_use]
    pub fn base_url(&self) -> String {
        format!("http://{}/v1", self.addr)
    }

    /// The body of every request it was sent, in order, whatever it did
    /// about each.
    #[must_use]
    pub fn requests(&self) -> Vec<Value> {
        self.shared.state.lock().requests.clone()
    }

    /// How many requests it was sent.
    #[must_use]
    pub fn count(&self) -> usize {
        self.shared.state.lock().requests.len()
    }

    /// The most requests it had in hand at once.
    #[must_use]
    pub fn most_at_once(&self) -> usize {
        self.shared.state.lock().most
    }

    /// How many requests it has in hand this moment.
    #[must_use]
    pub fn in_hand(&self) -> usize {
        self.shared.state.lock().in_hand
    }

    /// How many requests were given up by whoever sent them, before the
    /// stub had answered.
    #[must_use]
    pub fn hung_up_on(&self) -> usize {
        self.shared.state.lock().hung_up_on
    }

    /// Take this long over every answer from now on.
    pub fn answer_after(&self, delay: Duration) {
        self.shared.state.lock().delay = delay;
    }

    /// Do `fault` to every request from now on.
    pub fn tell(&self, fault: Fault) {
        self.told(fault, Matching::Any, None);
    }

    /// Do `fault` to the next `times` requests, then answer again.
    pub fn tell_next(&self, times: usize, fault: Fault) {
        self.told(fault, Matching::Any, Some(times));
    }

    /// Do `fault` to every request for `model` from now on.
    pub fn tell_model(&self, model: &str, fault: Fault) {
        self.told(fault, Matching::Model(model.to_owned()), None);
    }

    /// Answer as an Ollama server does when asked its version and its
    /// models: `GET /api/version` and `GET /api/tags`. See also
    /// [`Stub::loads_with_context`]. Each model is its
    /// name and its digest.
    pub fn as_ollama(&self, version: &str, models: &[(&str, &str)]) {
        self.shared.state.lock().ollama = Some(Ollama {
            version: version.to_owned(),
            models: models
                .iter()
                .map(|(name, digest)| ((*name).to_owned(), (*digest).to_owned()))
                .collect(),
            context: None,
            definitions: BTreeMap::new(),
        });
    }

    /// Say, as an Ollama server does at `POST /api/show`, that `model`
    /// is defined as `definition`. A model it has that it was told
    /// nothing of is defined as [`a_definition`] has it.
    ///
    /// # Panics
    /// If the stub was not first told to answer as Ollama.
    pub fn defines(&self, model: &str, definition: Value) {
        self.shared
            .state
            .lock()
            .ollama
            .as_mut()
            .expect("the stub answers as Ollama")
            .definitions
            .insert(model.to_owned(), definition);
    }

    /// Say, as an Ollama server does at `GET /api/ps`, that every model
    /// is loaded with a context of `context` tokens. Until this is
    /// called, a stub that answers as Ollama has no model loaded.
    ///
    /// # Panics
    /// If the stub was not first told to answer as Ollama.
    pub fn loads_with_context(&self, context: u64) {
        self.shared
            .state
            .lock()
            .ollama
            .as_mut()
            .expect("the stub answers as Ollama")
            .context = Some(context);
    }

    /// Forget everything it was told, and answer again.
    pub fn forget(&self) {
        self.shared.state.lock().told.clear();
    }

    fn told(&self, fault: Fault, matching: Matching, left: Option<usize>) {
        if left == Some(0) {
            return;
        }
        self.shared.state.lock().told.push(Told {
            fault,
            matching,
            left,
        });
    }
}

impl Drop for Stub {
    fn drop(&mut self) {
        if let Some(runtime) = self.runtime.take() {
            runtime.shutdown_background();
        }
    }
}

async fn serve(shared: Arc<Shared>, listener: TcpListener) {
    while let Ok((stream, _)) = listener.accept().await {
        let shared = Arc::clone(&shared);
        tokio::spawn(async move {
            let service = service_fn(move |request| handle(Arc::clone(&shared), request));
            let _ = hyper::server::conn::http1::Builder::new()
                .serve_connection(TokioIo::new(stream), service)
                .await;
        });
    }
}

/// The stub closed the connection on purpose.
#[derive(Debug, thiserror::Error)]
#[error("the stub was told to drop the connection")]
struct Dropped;

/// One request in the stub's hand, from its arrival to its answer.
struct InHand {
    shared: Arc<Shared>,
    answered: bool,
}

impl InHand {
    fn take(shared: &Arc<Shared>, body: Value) -> (Self, Option<Fault>, Duration) {
        let mut state = shared.state.lock();
        state.in_hand += 1;
        state.most = state.most.max(state.in_hand);
        let model = body.get("model").and_then(Value::as_str).map(str::to_owned);
        state.requests.push(body);
        let found = state.told.iter().position(|told| match &told.matching {
            Matching::Any => true,
            Matching::Model(wanted) => model.as_deref() == Some(wanted),
        });
        let fault = found.map(|at| {
            let fault = state.told[at].fault;
            if let Some(left) = &mut state.told[at].left {
                *left -= 1;
                if *left == 0 {
                    state.told.remove(at);
                }
            }
            fault
        });
        let delay = state.delay;
        (
            Self {
                shared: Arc::clone(shared),
                answered: false,
            },
            fault,
            delay,
        )
    }
}

impl Drop for InHand {
    fn drop(&mut self) {
        let mut state = self.shared.state.lock();
        state.in_hand -= 1;
        if !self.answered {
            state.hung_up_on += 1;
        }
    }
}

fn reply(status: StatusCode, content_type: &str, body: impl Into<Bytes>) -> Response<Full<Bytes>> {
    Response::builder()
        .status(status)
        .header(CONTENT_TYPE, content_type)
        .body(Full::new(body.into()))
        .expect("a reply")
}

fn error(status: StatusCode, message: &str) -> Response<Full<Bytes>> {
    reply(
        status,
        "application/json",
        json!({ "error": { "message": message, "type": "stub" } }).to_string(),
    )
}

/// How the stub counts tokens: the words, parted by white space.
fn words(text: &str) -> u64 {
    text.split_whitespace().count() as u64
}

/// A text as the stub's tokens: each word with the white space after
/// it, and the white space before the first word with the first. Put
/// end to end they are the text.
fn pieces(text: &str) -> Vec<&str> {
    let mut pieces = Vec::new();
    let (mut start, mut in_space, mut seen_word) = (0, false, false);
    for (at, c) in text.char_indices() {
        if c.is_whitespace() {
            in_space = seen_word;
        } else {
            if in_space {
                pieces.push(&text[start..at]);
                start = at;
            }
            (in_space, seen_word) = (false, true);
        }
    }
    if !text.is_empty() {
        pieces.push(&text[start..]);
    }
    pieces
}

/// The answer as an endpoint gives it under the request's `max_tokens`:
/// whole if it is within that, and otherwise cut there, the thinking
/// first and then the answer, and marked as having run out of tokens.
/// A request that states no such limit, and an answer that calls a
/// tool, are left as they are.
fn bounded(request: &Value, answer: &StubAnswer) -> StubAnswer {
    let Some(most) = request.get("max_tokens").and_then(Value::as_u64) else {
        return answer.clone();
    };
    if answer.tool_call.is_some() || answer.heedless {
        return answer.clone();
    }
    let (thought, said) = (pieces(&answer.thinking), pieces(&answer.content));
    let all = (thought.len() + said.len()) as u64 + answer.unspoken;
    if all <= most {
        return answer.clone();
    }
    let most = usize::try_from(most).unwrap_or(usize::MAX);
    let kept_thought = thought.len().min(most);
    let kept_said = said.len().min(most - kept_thought);
    StubAnswer {
        thinking: thought[..kept_thought].concat(),
        content: said[..kept_said].concat(),
        finish_reason: "length".into(),
        // A reply that was cut never came to the mark of its end.
        unspoken: 0,
        ..answer.clone()
    }
}

/// What the stub counted for one answer: a token for each word asked
/// and each word answered.
fn usage(request: &Value, answer: &StubAnswer) -> Option<Value> {
    if !answer.counted {
        return None;
    }
    let prompt: u64 = request
        .get("messages")
        .and_then(Value::as_array)
        .map(|messages| {
            messages
                .iter()
                .filter_map(|message| message.get("content").and_then(Value::as_str))
                .map(words)
                .sum()
        })
        .unwrap_or_default();
    let thought = words(&answer.thinking);
    let answered = thought
        + words(&answer.content)
        + answer.unspoken
        + answer
            .tool_call
            .as_ref()
            .map_or(0, |(_, arguments)| words(arguments));
    let mut usage = json!({
        "prompt_tokens": prompt,
        "completion_tokens": answered,
        "total_tokens": prompt + answered,
    });
    if answer.thinking_counted {
        usage["completion_tokens_details"] = json!({ "reasoning_tokens": thought });
    }
    Some(usage)
}

/// The tool call of an answer, as a completion holds it.
fn tool_calls(answer: &StubAnswer) -> Option<Value> {
    answer.tool_call.as_ref().map(|(name, arguments)| {
        json!([{
            "index": 0,
            "id": "call_stub_1",
            "type": "function",
            "function": { "name": name, "arguments": arguments },
        }])
    })
}

/// The chat completion for one answer. Nothing in it depends on when it
/// was made.
fn completion(request: &Value, answer: &StubAnswer) -> Value {
    let mut message = json!({ "role": "assistant", "content": answer.content });
    if !answer.thinking.is_empty() {
        message["reasoning"] = json!(answer.thinking);
    }
    if let Some(calls) = tool_calls(answer) {
        message["content"] = Value::Null;
        message["tool_calls"] = calls;
    }
    let mut completion = json!({
        "id": "stub",
        "object": "chat.completion",
        "created": 0,
        "model": request.get("model").cloned().unwrap_or_default(),
        "choices": [{
            "index": 0,
            "message": message,
            "finish_reason": answer.finish_reason,
        }],
    });
    if let Some(usage) = usage(request, answer) {
        completion["usage"] = usage;
    }
    completion
}

/// The same answer as a stream of server-sent events, for a request
/// that asked for one: what the model thought and then what it said,
/// piece by piece, how it ended, what was counted if the request asked
/// for that, and the mark that the stream is done.
///
/// A piece holds one of the stub's tokens, unless the answer was made
/// to pack more. Thinking comes as `reasoning`, as Ollama gives it.
fn stream(request: &Value, answer: &StubAnswer) -> String {
    let chunk = |choices: Value, usage: Option<Value>| {
        let mut chunk = json!({
            "id": "stub",
            "object": "chat.completion.chunk",
            "created": 0,
            "model": request.get("model").cloned().unwrap_or_default(),
            "choices": choices,
        });
        if let Some(usage) = usage {
            chunk["usage"] = usage;
        }
        format!("data: {chunk}\n\n")
    };
    let delta = |delta: Value| {
        chunk(
            json!([{ "index": 0, "delta": delta, "finish_reason": null }]),
            None,
        )
    };
    let mut events = String::new();
    match tool_calls(answer) {
        Some(calls) => {
            events.push_str(&delta(json!({ "role": "assistant", "tool_calls": calls })));
        }
        None => {
            events.push_str(&delta(json!({ "role": "assistant", "content": "" })));
            for (name, text) in [
                ("reasoning", &answer.thinking),
                ("content", &answer.content),
            ] {
                for packed in pieces(text).chunks(answer.packed) {
                    events.push_str(&delta(json!({ name: packed.concat() })));
                }
            }
        }
    }
    events.push_str(&chunk(
        json!([{ "index": 0, "delta": {}, "finish_reason": answer.finish_reason }]),
        None,
    ));
    let asked_for_usage =
        request.pointer("/stream_options/include_usage") == Some(&Value::Bool(true));
    if let Some(usage) = usage(request, answer).filter(|_| asked_for_usage) {
        events.push_str(&chunk(json!([]), Some(usage)));
    }
    events.push_str("data: [DONE]\n\n");
    events
}

/// What the stub says a model is defined as, when it was told nothing
/// else: the parts an Ollama server gives, with a licence's text, a
/// model file that names a place on this machine, and a time.
#[must_use]
pub fn a_definition(model: &str) -> Value {
    json!({
        "license": "The stub's licence, at length.",
        "modelfile": format!("# as shown\nFROM /Users/someone/.ollama/models/blobs/{model}\nPARAMETER top_k 40"),
        "modified_at": "2026-12-01T16:49:10.514390138-06:00",
        "parameters": "top_k                          40",
        "template": "{{ .Prompt }}",
        "details": { "format": "stub", "family": "stub" },
        "capabilities": ["completion"],
    })
}

async fn handle(
    shared: Arc<Shared>,
    request: Request<Incoming>,
) -> Result<Response<Full<Bytes>>, Dropped> {
    // What an Ollama server is asked beside chat. What a model is
    // defined as:
    if request.method() == Method::POST && request.uri().path() == "/api/show" {
        let ollama = shared.state.lock().ollama.clone();
        let Ok(body) = request.into_body().collect().await else {
            return Err(Dropped);
        };
        let asked = serde_json::from_slice::<Value>(&body.to_bytes())
            .ok()
            .and_then(|body| body["model"].as_str().map(str::to_owned));
        return Ok(match (ollama, asked) {
            (Some(ollama), Some(model)) if ollama.models.iter().any(|(name, _)| *name == model) => {
                let definition = ollama
                    .definitions
                    .get(&model)
                    .cloned()
                    .unwrap_or_else(|| a_definition(&model));
                reply(StatusCode::OK, "application/json", definition.to_string())
            }
            (Some(_), _) => error(StatusCode::NOT_FOUND, "the stub has no such model"),
            (None, _) => error(StatusCode::NOT_FOUND, "the stub has nothing there"),
        });
    }
    // And three more: its version, which models it has under which
    // digests, and what context it has them loaded with.
    if request.method() == Method::GET {
        let ollama = shared.state.lock().ollama.clone();
        return Ok(match (request.uri().path(), ollama) {
            ("/api/version", Some(ollama)) => reply(
                StatusCode::OK,
                "application/json",
                json!({ "version": ollama.version }).to_string(),
            ),
            ("/api/tags", Some(ollama)) => reply(
                StatusCode::OK,
                "application/json",
                json!({ "models": ollama.models.iter().map(|(name, digest)| {
                    json!({ "name": name, "model": name, "digest": digest })
                }).collect::<Vec<_>>() })
                .to_string(),
            ),
            ("/api/ps", Some(ollama)) => reply(
                StatusCode::OK,
                "application/json",
                json!({ "models": ollama.context.map_or_else(Vec::new, |context| {
                    ollama.models.iter().map(|(name, digest)| json!({
                        "name": name, "model": name, "digest": digest,
                        "context_length": context,
                    })).collect()
                }) })
                .to_string(),
            ),
            _ => error(StatusCode::NOT_FOUND, "the stub has nothing there"),
        });
    }
    if request.method() != Method::POST || !request.uri().path().ends_with("/chat/completions") {
        return Ok(error(
            StatusCode::NOT_FOUND,
            "the stub answers chat completions only",
        ));
    }
    let Ok(body) = request.into_body().collect().await else {
        return Err(Dropped);
    };
    let Ok(body) = serde_json::from_slice::<Value>(&body.to_bytes()) else {
        return Ok(error(StatusCode::BAD_REQUEST, "the request is not JSON"));
    };
    let (mut in_hand, fault, delay) = InHand::take(&shared, body.clone());
    let response = match fault {
        Some(Fault::Hang) => {
            // Until whoever asked gives up, which drops this future.
            std::future::pending::<Infallible>().await;
            unreachable!("a request the stub hangs on is never answered")
        }
        Some(Fault::Drop) => {
            in_hand.answered = true;
            return Err(Dropped);
        }
        Some(Fault::Status(status)) => error(
            StatusCode::from_u16(status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR),
            &format!("the stub was told to answer {status}"),
        ),
        Some(Fault::Garbage) => reply(
            StatusCode::OK,
            "text/plain",
            "this is not a chat completion",
        ),
        None => {
            if !delay.is_zero() {
                tokio::time::sleep(delay).await;
            }
            let answer = bounded(&body, &(shared.answer)(&body));
            if body.get("stream") == Some(&Value::Bool(true)) && !answer.whole {
                reply(StatusCode::OK, "text/event-stream", stream(&body, &answer))
            } else {
                reply(
                    StatusCode::OK,
                    "application/json",
                    completion(&body, &answer).to_string(),
                )
            }
        }
    };
    in_hand.answered = true;
    Ok(response)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::http::{post_json, Endpoint, HttpError};

    fn echo() -> Stub {
        Stub::start(|request| {
            StubAnswer::text(format!(
                "you said {}",
                request["messages"][0]["content"]
                    .as_str()
                    .unwrap_or("nothing")
            ))
        })
    }

    fn ask(stub: &Stub, body: &Value) -> Result<(u16, Vec<u8>), HttpError> {
        let endpoint = Endpoint::parse(&stub.base_url()).unwrap();
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        runtime
            .block_on(post_json(
                &endpoint,
                "/chat/completions",
                body.to_string().into_bytes(),
            ))
            .map(|reply| (reply.status, reply.body))
    }

    fn hello(model: &str) -> Value {
        json!({"model": model, "seed": 4, "messages": [{"role": "user", "content": "hello there stub"}]})
    }

    #[test]
    fn the_same_request_gets_the_same_reply_byte_for_byte() {
        let stub = echo();
        let first = ask(&stub, &hello("small")).unwrap();
        let second = ask(&stub, &hello("small")).unwrap();
        assert_eq!(first, second);
        assert_eq!(first.0, 200);
        let completion: Value = serde_json::from_slice(&first.1).unwrap();
        assert_eq!(
            completion["choices"][0]["message"]["content"],
            "you said hello there stub"
        );
        assert_eq!(completion["choices"][0]["finish_reason"], "stop");
        // Three words asked, five answered.
        assert_eq!(completion["usage"]["prompt_tokens"], 3);
        assert_eq!(completion["usage"]["completion_tokens"], 5);
        assert_eq!(completion["model"], "small");
        // It kept what it was sent.
        assert_eq!(stub.requests(), [hello("small"), hello("small")]);
        assert_eq!(
            (stub.count(), stub.in_hand(), stub.most_at_once()),
            (2, 0, 1)
        );
    }

    #[test]
    fn it_can_be_told_to_answer_with_a_status_for_so_many_requests() {
        let stub = echo();
        stub.tell_next(2, Fault::Status(500));
        assert_eq!(ask(&stub, &hello("small")).unwrap().0, 500);
        assert_eq!(ask(&stub, &hello("small")).unwrap().0, 500);
        assert_eq!(ask(&stub, &hello("small")).unwrap().0, 200);
        // Told for one model, it still answers another.
        stub.tell_model("broken", Fault::Status(400));
        assert_eq!(ask(&stub, &hello("broken")).unwrap().0, 400);
        assert_eq!(ask(&stub, &hello("small")).unwrap().0, 200);
        assert_eq!(ask(&stub, &hello("broken")).unwrap().0, 400);
        stub.forget();
        assert_eq!(ask(&stub, &hello("broken")).unwrap().0, 200);
        // Every one of those is among what it was sent.
        assert_eq!(stub.count(), 7);
    }

    #[test]
    fn it_can_be_told_to_answer_garbage_or_to_drop_the_connection() {
        let stub = echo();
        stub.tell_next(1, Fault::Garbage);
        let (status, body) = ask(&stub, &hello("small")).unwrap();
        assert_eq!(status, 200);
        assert!(serde_json::from_slice::<Value>(&body).is_err());
        stub.tell_next(1, Fault::Drop);
        assert!(matches!(
            ask(&stub, &hello("small")),
            Err(HttpError::Dropped { .. })
        ));
        assert_eq!(ask(&stub, &hello("small")).unwrap().0, 200);
        // A dropped connection is the stub's doing, not a caller giving up.
        assert_eq!(stub.hung_up_on(), 0);
    }

    #[test]
    fn it_can_be_told_never_to_answer_and_sees_the_caller_give_up() {
        let stub = echo();
        stub.tell(Fault::Hang);
        let endpoint = Endpoint::parse(&stub.base_url()).unwrap();
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let waited = runtime.block_on(async {
            tokio::time::timeout(
                Duration::from_millis(200),
                post_json(
                    &endpoint,
                    "/chat/completions",
                    hello("small").to_string().into_bytes(),
                ),
            )
            .await
        });
        assert!(waited.is_err(), "the stub answered");
        // Giving the call up closed its connection, and the stub let go.
        let deadline = std::time::Instant::now() + Duration::from_secs(5);
        while stub.in_hand() > 0 && std::time::Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(10));
        }
        assert_eq!((stub.in_hand(), stub.hung_up_on()), (0, 1));
    }

    #[test]
    fn an_answer_can_be_cut_off_or_uncounted_and_other_paths_are_not_found() {
        let stub = Stub::start(|request| match request["model"].as_str() {
            Some("short") => StubAnswer::text("half an ans").cut_off(),
            _ => StubAnswer::text("whole").uncounted(),
        });
        let cut: Value = serde_json::from_slice(&ask(&stub, &hello("short")).unwrap().1).unwrap();
        assert_eq!(cut["choices"][0]["finish_reason"], "length");
        let bare: Value = serde_json::from_slice(&ask(&stub, &hello("other")).unwrap().1).unwrap();
        assert!(bare.get("usage").is_none());
        let endpoint = Endpoint::parse(&stub.base_url()).unwrap();
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let elsewhere = runtime
            .block_on(post_json(&endpoint, "/models", b"{}".to_vec()))
            .unwrap();
        assert_eq!(elsewhere.status, 404);
    }

    /// The events of a streamed reply, as JSON, without the mark of the
    /// end.
    fn events(body: &[u8]) -> Vec<Value> {
        let text = String::from_utf8(body.to_vec()).unwrap();
        assert!(text.ends_with("data: [DONE]\n\n"), "{text}");
        text.lines()
            .filter_map(|line| line.strip_prefix("data: "))
            .filter(|data| *data != "[DONE]")
            .map(|data| serde_json::from_str(data).unwrap())
            .collect()
    }

    /// Every piece of one kind that a stream brought, in order.
    fn brought(events: &[Value], kind: &str) -> Vec<String> {
        events
            .iter()
            .filter_map(|event| event["choices"][0]["delta"][kind].as_str())
            .filter(|piece| !piece.is_empty())
            .map(str::to_owned)
            .collect()
    }

    fn streamed(model: &str, more: Value) -> Value {
        let mut body = hello(model);
        body["stream"] = json!(true);
        for (name, value) in more.as_object().unwrap() {
            body[name] = value.clone();
        }
        body
    }

    #[test]
    fn a_texts_pieces_are_its_words_and_put_end_to_end_are_the_text() {
        for text in [
            "one two  three",
            "  leading space",
            "trailing space \n",
            "```python\ndef f():\n    return 1\n```\n",
            "word",
            "",
        ] {
            assert_eq!(pieces(text).concat(), text, "{text:?}");
            assert_eq!(pieces(text).len() as u64, words(text), "{text:?}");
        }
    }

    #[test]
    fn a_stream_brings_the_thinking_and_then_the_answer_a_piece_for_each_token() {
        let stub = Stub::start(|_| StubAnswer::text("the answer is four").thinking("two and two"));
        let asked = streamed("small", json!({"stream_options": {"include_usage": true}}));
        let events = events(&ask(&stub, &asked).unwrap().1);
        assert_eq!(brought(&events, "reasoning"), ["two ", "and ", "two"]);
        assert_eq!(
            brought(&events, "content"),
            ["the ", "answer ", "is ", "four"]
        );
        // How it ended, and then what was counted: thinking and answer
        // together, as Ollama counts them.
        let ended: Vec<&str> = events
            .iter()
            .filter_map(|event| event["choices"][0]["finish_reason"].as_str())
            .collect();
        assert_eq!(ended, ["stop"]);
        let usage = &events.last().unwrap()["usage"];
        assert_eq!(usage["completion_tokens"], 7);
        assert!(usage.get("completion_tokens_details").is_none());
    }

    #[test]
    fn a_stream_says_what_was_counted_only_if_the_request_asked() {
        let stub = echo();
        let quiet = events(&ask(&stub, &streamed("small", json!({}))).unwrap().1);
        assert!(quiet.iter().all(|event| event.get("usage").is_none()));
        let asked = streamed("small", json!({"stream_options": {"include_usage": true}}));
        let counted = events(&ask(&stub, &asked).unwrap().1);
        assert_eq!(counted.last().unwrap()["usage"]["completion_tokens"], 5);
    }

    #[test]
    fn an_answer_can_pack_its_pieces_and_count_tokens_that_come_in_none() {
        let stub = Stub::start(|request| match request["model"].as_str() {
            Some("packs") => StubAnswer::text("a b c d e").thinking("x y z").packed(2),
            _ => StubAnswer::text("a b c").thinking("x y").unspoken(3),
        });
        let asked = |model: &str| {
            let asked = streamed(model, json!({"stream_options": {"include_usage": true}}));
            events(&ask(&stub, &asked).unwrap().1)
        };
        let packed = asked("packs");
        assert_eq!(brought(&packed, "reasoning"), ["x y ", "z"]);
        assert_eq!(brought(&packed, "content"), ["a b ", "c d ", "e"]);
        assert_eq!(packed.last().unwrap()["usage"]["completion_tokens"], 8);
        let marks = asked("marks");
        assert_eq!(brought(&marks, "reasoning").len(), 2);
        assert_eq!(brought(&marks, "content").len(), 3);
        assert_eq!(marks.last().unwrap()["usage"]["completion_tokens"], 8);
    }

    #[test]
    fn an_answer_longer_than_the_requests_limit_is_cut_there_thinking_first() {
        let stub = Stub::start(|_| {
            StubAnswer::text("one two three four")
                .thinking("a b c d e f")
                .unspoken(1)
        });
        let under = |most: u64| -> Value {
            let mut body = hello("small");
            body["max_tokens"] = json!(most);
            serde_json::from_slice(&ask(&stub, &body).unwrap().1).unwrap()
        };
        // Room for all eleven: it is whole, and ended of its own accord.
        let whole = under(11);
        assert_eq!(whole["choices"][0]["finish_reason"], "stop");
        assert_eq!(whole["usage"]["completion_tokens"], 11);
        // Room for eight: all the thinking and two words of the answer.
        let cut = under(8);
        assert_eq!(cut["choices"][0]["finish_reason"], "length");
        assert_eq!(cut["choices"][0]["message"]["reasoning"], "a b c d e f");
        assert_eq!(cut["choices"][0]["message"]["content"], "one two ");
        assert_eq!(cut["usage"]["completion_tokens"], 8);
        // Room for four: the thinking took it all.
        let thought = under(4);
        assert_eq!(thought["choices"][0]["message"]["reasoning"], "a b c d ");
        assert_eq!(thought["choices"][0]["message"]["content"], "");
        assert_eq!(thought["usage"]["completion_tokens"], 4);
        // An endpoint that sends no stream answers whole to a request
        // for one.
        let whole = Stub::start(|_| StubAnswer::text("one two").whole());
        let asked = streamed("small", json!({}));
        let answered: Value = serde_json::from_slice(&ask(&whole, &asked).unwrap().1).unwrap();
        assert_eq!(answered["choices"][0]["message"]["content"], "one two");
        // An endpoint that pays the limit no heed writes on past it.
        let heedless = Stub::start(|_| StubAnswer::text("one two three four").heedless());
        let mut body = hello("small");
        body["max_tokens"] = json!(2);
        let past: Value = serde_json::from_slice(&ask(&heedless, &body).unwrap().1).unwrap();
        assert_eq!(past["usage"]["completion_tokens"], 4);
        assert_eq!(past["choices"][0]["finish_reason"], "stop");
        // And a stream is cut the same.
        let mut body = streamed("small", json!({"stream_options": {"include_usage": true}}));
        body["max_tokens"] = json!(8);
        let events = events(&ask(&stub, &body).unwrap().1);
        assert_eq!(brought(&events, "reasoning").len(), 6);
        assert_eq!(brought(&events, "content"), ["one ", "two "]);
        assert_eq!(events.last().unwrap()["usage"]["completion_tokens"], 8);
    }
}
