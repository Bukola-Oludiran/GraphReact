//! The Pi node: a node that hands one task to Pi, and the adapter that
//! runs Pi for it.
//!
//! Pi is an agent harness, driven by a model, with a shell. It is run
//! from the source vendored under `vendor/pi`, in a container, as one
//! effect: the handler asks, and Pi's last message and the files it
//! changed come back as the result.
//!
//! - **Nothing of the kernel is offered to Pi.** It is given a
//!   workspace and a way to ask one model, and nothing else.
//! - **The container has no network at all.** Pi is told its model is at
//!   a port of the container's own. What it asks there is passed to the
//!   adapter over a pipe, and the adapter, outside, puts it to the real
//!   endpoint. Only chat-completion requests are passed.
//! - **The workspace is a copy.** The task's files are mounted where
//!   they cannot be written to, and copied to `/workspace` inside as the
//!   run starts. It is the same path every time, and nothing Pi does to
//!   it leaves the container.
//! - **The seed is the lab's.** It is in the request, made from the
//!   message in hand as every seed is, and a small extension adds it to
//!   each request Pi sends.
//! - Usage in Pi's event stream becomes counters, the stream is saved
//!   beside the store, filed under the effect's id, and the limit on a
//!   run kills the container.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

use graphreact_kernel::{
    ActivationCtx, Component, Components, Contract, EffectRequest, EffectTerms, HandlerError,
    Incoming, NodeBehavior, NodeSpec,
};
use graphreact_persistence::{
    AdapterFuture, DurableEffectAdapter, EffectAdapterError, EffectId, EffectReport, ReplayPolicy,
    ReportFuture,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::process::Command;
use tokio::sync::mpsc;

use crate::chat::{ModelIdentity, Sampling};
use crate::http::{post_streaming, Endpoint, EndpointError, Piece};
use crate::limit::InFlight;
use crate::model::{
    Calls, COMPLETION_TOKENS, DEFAULT_DECLARED_DEADLINE, PROMPT_TOKENS, QUEUED_MS, WALL_MS,
};
use crate::ollama::keeps_to;
use crate::seed::{Seed, Seeds};
use crate::solver::{Prompt, TaskMessage, ADAPTER_ERROR, ANSWER, NO_ANSWER, OUTCOMES, TASK};
use crate::task::dir_digest;

/// The name the Pi adapter is registered under.
pub const PI: &str = "pi";
/// Its one operation.
pub const RUN: &str = "run";
/// The component a Pi node names.
pub const PI_NODE: &str = "Pi";
/// Pi's result coming back to the node.
pub const PI_ANSWER: &str = "pi.answer";
/// Word to the node that the run failed.
pub const PI_FAILED: &str = "pi.failed";

/// The commit of Pi's source that is vendored, and so the Pi a request
/// asks for.
pub const PI_COMMIT: &str = "fb0fe823539f6d04850f6e34748c01f01f212e1f";
/// The image built from it, unless the host names another.
pub const PI_IMAGE: &str = "grx-lab-pi:fb0fe82";

/// How long one run of Pi may take, from the moment its container is
/// started, where whoever builds a structure does not say. A guess.
pub const DEFAULT_PI_LIMIT: Duration = Duration::from_secs(20 * 60);

/// Counter: how many requests Pi sent to its model.
pub const MODEL_REQUESTS: &str = "model_requests";

/// The label every container the adapter starts carries.
pub const PI_CONTAINER_LABEL: &str = "grx-lab=pi";

/// Where the wire's far end is run from, inside the container.
const PIPE: &str = "/opt/lab/pipe.mjs";

/// A workspace, as a request names it: by what the host calls it, and by
/// a digest of what is in it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkspaceRef {
    pub name: String,
    pub digest: String,
}

/// A request for one run of Pi, as the log holds it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PiRequest {
    model: ModelIdentity,
    prompt: String,
    seed: u32,
    /// The offset the seed was made under. Not sent to anything.
    offset: u64,
    /// The files Pi starts with, if any.
    workspace: Option<WorkspaceRef>,
    /// Which Pi: the commit of its source.
    pi: String,
    /// Every sampling setting, which the lab's extension states in each
    /// request Pi sends. Nothing is left to the server's default.
    settings: Sampling,
    /// How long the run may take, from the moment its container is
    /// started. A run under another limit is another request.
    limit_ms: u64,
}

impl PiRequest {
    #[must_use]
    pub fn new(
        model: ModelIdentity,
        settings: Sampling,
        prompt: String,
        workspace: Option<WorkspaceRef>,
        seed: Seed,
        limit: Duration,
    ) -> Self {
        Self {
            model,
            prompt,
            seed: seed.value(),
            offset: seed.offset(),
            workspace,
            pi: PI_COMMIT.to_owned(),
            settings,
            limit_ms: u64::try_from(limit.as_millis()).unwrap_or(u64::MAX),
        }
    }

    /// How long the run may take, from the moment its container is
    /// started.
    #[must_use]
    pub fn limit(&self) -> Duration {
        Duration::from_millis(self.limit_ms)
    }

    #[must_use]
    pub fn seed(&self) -> u32 {
        self.seed
    }

    #[must_use]
    pub fn to_input(&self) -> Value {
        serde_json::to_value(self).expect("a request is valid JSON")
    }

    pub fn from_input(input: &Value) -> Result<Self, String> {
        serde_json::from_value(input.clone())
            .map_err(|error| format!("the input is not a request for Pi: {error}"))
    }
}

/// The adapter that runs Pi.
#[derive(Debug)]
pub struct PiAdapter {
    endpoints: BTreeMap<ModelIdentity, Endpoint>,
    /// The models whose server is an Ollama server, and can be asked
    /// what context it ran them with.
    ollama: BTreeSet<ModelIdentity>,
    workspaces: BTreeMap<String, PathBuf>,
    image: String,
    docker: String,
    in_flight: InFlight,
    declared: Duration,
    artifacts: PathBuf,
    calls: Calls,
    count: AtomicU64,
}

impl PiAdapter {
    /// An adapter whose runs take their places from `in_flight`, and
    /// whose event streams are kept under `artifacts`: a directory
    /// beside the store.
    #[must_use]
    pub fn new(in_flight: InFlight, artifacts: impl Into<PathBuf>) -> Self {
        Self {
            endpoints: BTreeMap::new(),
            ollama: BTreeSet::new(),
            workspaces: BTreeMap::new(),
            image: PI_IMAGE.to_owned(),
            docker: "docker".to_owned(),
            in_flight,
            declared: DEFAULT_DECLARED_DEADLINE,
            artifacts: artifacts.into(),
            calls: Calls::default(),
            count: AtomicU64::new(0),
        }
    }

    /// Say where a model is served.
    pub fn with_model(
        mut self,
        model: ModelIdentity,
        base_url: &str,
    ) -> Result<Self, EndpointError> {
        self.endpoints.insert(model, Endpoint::parse(base_url)?);
        Ok(self)
    }

    /// Say where a model is served by an Ollama server. When a run that
    /// asked the model anything has ended, the server is asked what
    /// context it has the model loaded with, and the run fails if that
    /// is not the context its request states.
    pub fn with_ollama_model(
        self,
        model: ModelIdentity,
        base_url: &str,
    ) -> Result<Self, EndpointError> {
        let mut adapter = self.with_model(model.clone(), base_url)?;
        adapter.ollama.insert(model);
        Ok(adapter)
    }

    /// Say where the files of a workspace are on this machine.
    #[must_use]
    pub fn with_workspace(mut self, name: impl Into<String>, dir: impl Into<PathBuf>) -> Self {
        self.workspaces.insert(name.into(), dir.into());
        self
    }

    #[must_use]
    pub fn with_image(mut self, image: impl Into<String>) -> Self {
        self.image = image.into();
        self
    }

    #[must_use]
    pub fn image(&self) -> &str {
        &self.image
    }

    /// Where the event stream of each attempt at an effect is kept.
    #[must_use]
    pub fn artifacts_of(&self, effect: &EffectId) -> PathBuf {
        self.artifacts.join(effect.as_str())
    }

    async fn call(&self, effect_id: &EffectId, operation: &str, input: &Value) -> EffectReport {
        if operation != RUN {
            return EffectReport::err_final(failed(format!(
                "the Pi adapter has no operation `{operation}`"
            )));
        }
        let request = match PiRequest::from_input(input) {
            Ok(request) => request,
            Err(why) => return EffectReport::err_final(failed(why)),
        };
        if request.pi != PI_COMMIT {
            return EffectReport::err_final(failed(format!(
                "the request asks for Pi at `{}`, and the Pi here is `{PI_COMMIT}`",
                request.pi
            )));
        }
        let Some(endpoint) = self.endpoints.get(&request.model) else {
            return EffectReport::err_final(failed(format!(
                "the host named no endpoint for model `{}`",
                request.model
            )));
        };
        // The workspace must be the one the request was made for.
        let task_dir = match &request.workspace {
            None => None,
            Some(named) => {
                let Some(dir) = self.workspaces.get(&named.name) else {
                    return EffectReport::err_final(failed(format!(
                        "the host named no directory for workspace `{}`",
                        named.name
                    )));
                };
                match dir_digest(dir) {
                    Ok(digest) if digest == named.digest => Some(dir.clone()),
                    Ok(digest) => {
                        return EffectReport::err_final(failed(format!(
                            "workspace `{}` is `{digest}` here, and the request names `{}`",
                            named.name, named.digest
                        )));
                    }
                    Err(error) => return EffectReport::err_final(failed(error.to_string())),
                }
            }
        };

        // The limit on the run is the request's own.
        let limit = request.limit();
        if limit.is_zero() {
            return EffectReport::err_final(failed(
                "the request allows the run no time at all".into(),
            ));
        }

        let call = self.calls.begin(effect_id);
        let asked = Instant::now();
        let sent: OnceLock<Instant> = OnceLock::new();
        let events = self.next_events_file(effect_id);
        let ended = tokio::select! {
            biased;
            () = call.stop.notified() => Err("the run was cancelled".to_owned()),
            ended = async {
                let _place = self.in_flight.place().await;
                let _ = sent.set(Instant::now());
                match tokio::time::timeout(
                    limit,
                    self.run(&request, endpoint, task_dir.as_deref(), &events),
                )
                .await
                {
                    Ok(ran) => ran,
                    Err(_) => Err(format!(
                        "Pi had not ended {} ms after it was started, and was killed",
                        limit.as_millis()
                    )),
                }
            } => ended,
        };
        self.calls.end(&call);
        let now = Instant::now();
        let (queued, wall) = match sent.get() {
            Some(sent) => (*sent - asked, now - *sent),
            None => (now - asked, Duration::ZERO),
        };
        // The context cannot be stated in a request Pi sends. Where the
        // model's server can be asked, it is asked once the run has
        // ended what it has the model loaded with, and a run under
        // another context than its request states is a failure.
        let context = match &ended {
            Ok(requests) if *requests > 0 && self.ollama.contains(&request.model) => keeps_to(
                endpoint,
                &request.model.name,
                request.settings.context_length,
            )
            .await
            .err(),
            _ => None,
        };
        // Whatever came of the run, what Pi printed is read for what it
        // counted, and for how it ended.
        let read = Read::of(&events);
        let report = match (ended, context) {
            (Ok(requests), None) => read
                .result()
                .map_or_else(|why| EffectReport::err(failed(why)), EffectReport::ok)
                .with_counter(MODEL_REQUESTS, requests),
            (Ok(requests), Some(error)) => if error.is_final() {
                EffectReport::err_final(failed(error.to_string()))
            } else {
                EffectReport::err(failed(error.to_string()))
            }
            .with_counter(MODEL_REQUESTS, requests),
            (Err(why), _) => EffectReport::err(failed(why)),
        };
        report
            .with_counter(PROMPT_TOKENS, read.prompt_tokens)
            .with_counter(COMPLETION_TOKENS, read.completion_tokens)
            .with_counter(QUEUED_MS, millis(queued))
            .with_counter(WALL_MS, millis(wall))
    }

    /// The file the next attempt at an effect writes its events to.
    fn next_events_file(&self, effect: &EffectId) -> PathBuf {
        let dir = self.artifacts_of(effect);
        let _ = std::fs::create_dir_all(&dir);
        let already = std::fs::read_dir(&dir).map_or(0, Iterator::count);
        dir.join(format!("{}.events.jsonl", already + 1))
    }

    /// The arguments of the `docker run` that starts Pi.
    fn run_args(&self, request: &PiRequest, task_dir: Option<&Path>, name: &str) -> Vec<String> {
        let mut args: Vec<String> = [
            "run",
            "--rm",
            "--pull",
            "never",
            "--name",
            name,
            "--label",
            PI_CONTAINER_LABEL,
            "--network",
            "none",
            "--read-only",
            "--tmpfs",
            "/tmp:rw,exec,nosuid,size=256m,mode=1777",
            "--tmpfs",
            "/workspace:rw,exec,nosuid,size=256m,uid=65534,gid=65534,mode=0755",
            "--cap-drop",
            "ALL",
            "--security-opt",
            "no-new-privileges",
            "--user",
            "65534:65534",
            "--memory",
            "1024m",
            "--memory-swap",
            "1024m",
            "--cpus",
            "2",
            "--pids-limit",
            "256",
        ]
        .iter()
        .map(|arg| (*arg).to_owned())
        .collect();
        // The container stops itself a little after the limit, whatever
        // has become of the process that started it.
        let hard_stop = request.limit() + Duration::from_secs(30);
        for (name, value) in [
            ("GRX_LAB_MODEL", request.model.name.clone()),
            ("GRX_LAB_PROMPT", request.prompt.clone()),
            ("GRX_LAB_SEED", request.seed.to_string()),
            (
                "GRX_LAB_SAMPLING",
                serde_json::to_string(&request.settings).expect("settings are valid JSON"),
            ),
            ("GRX_LAB_HARD_STOP_MS", hard_stop.as_millis().to_string()),
        ] {
            args.extend(["--env".to_owned(), format!("{name}={value}")]);
        }
        if let Some(dir) = task_dir {
            args.extend([
                "--mount".to_owned(),
                format!("type=bind,source={},target=/task,readonly", dir.display()),
            ]);
        }
        args.push(self.image.clone());
        args
    }

    /// Run Pi once, to its end. Gives how many requests it sent to its
    /// model. What it printed is in `events`.
    async fn run(
        &self,
        request: &PiRequest,
        endpoint: &Endpoint,
        task_dir: Option<&Path>,
        events: &Path,
    ) -> Result<u64, String> {
        let name = format!(
            "grx-pi-{}-{}",
            std::process::id(),
            self.count.fetch_add(1, Ordering::SeqCst)
        );
        let said =
            |what: &str, error: &dyn std::fmt::Display| format!("docker could not {what}: {error}");
        let out =
            std::fs::File::create(events).map_err(|error| said("keep Pi's events", &error))?;
        let mut container = Command::new(&self.docker)
            .args(self.run_args(request, task_dir, &name))
            .stdin(Stdio::null())
            .stdout(out)
            .stderr(Stdio::piped())
            .kill_on_drop(true)
            .spawn()
            .map_err(|error| said("start Pi", &error))?;
        // If this run is given up, at its limit or by a cancel, the
        // container is killed and removed.
        let _killer = Killer {
            docker: self.docker.clone(),
            name: name.clone(),
        };
        let mut stderr = container.stderr.take().expect("the container's stderr");
        let complaints = Held(tokio::spawn(async move {
            let mut said = Vec::new();
            let _ = tokio::io::AsyncReadExt::read_to_end(&mut stderr, &mut said).await;
            said
        }));

        // The wire: the far end of it is a process inside the container.
        let requests = Arc::new(AtomicU64::new(0));
        let wire = Held(tokio::spawn(wire(
            self.docker.clone(),
            name.clone(),
            endpoint.clone(),
            Arc::clone(&requests),
        )));

        let status = container
            .wait()
            .await
            .map_err(|error| said("wait for Pi", &error))?;
        drop(wire);
        let complaints = tokio::time::timeout(Duration::from_secs(5), &mut { complaints }.0)
            .await
            .ok()
            .and_then(Result::ok)
            .unwrap_or_default();
        if status.success() {
            Ok(requests.load(Ordering::SeqCst))
        } else {
            let complaints = String::from_utf8_lossy(&complaints);
            let last: Vec<&str> = complaints.lines().rev().take(4).collect();
            Err(format!(
                "Pi's container ended with {status}: {}",
                last.into_iter().rev().collect::<Vec<_>>().join(" | ")
            ))
        }
    }
}

/// A task that is ended when whoever started it lets go of it. A run
/// that is given up, at its limit or by a cancel, then takes everything
/// it started with it: the wire, each request it was passing, and the
/// connection each of those had to the model.
struct Held<T>(tokio::task::JoinHandle<T>);

impl<T> Drop for Held<T> {
    fn drop(&mut self) {
        self.0.abort();
    }
}

/// Kills and removes a container when a run is over or given up.
struct Killer {
    docker: String,
    name: String,
}

impl Drop for Killer {
    fn drop(&mut self) {
        // Not waited for: this may run where nothing can wait.
        let _ = std::process::Command::new(&self.docker)
            .args(["rm", "-f", &self.name])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();
    }
}

fn failed(message: String) -> EffectAdapterError {
    EffectAdapterError::Operation {
        operation: RUN.to_owned(),
        message,
    }
}

fn millis(duration: Duration) -> u64 {
    u64::try_from(duration.as_millis()).unwrap_or(u64::MAX)
}

/// Pass what Pi asks of its model to the real endpoint, and the replies
/// back, for as long as the container runs.
async fn wire(docker: String, name: String, endpoint: Endpoint, requests: Arc<AtomicU64>) {
    // The far end can be started once the container is running.
    let began = Instant::now();
    loop {
        let running = Command::new(&docker)
            .args(["inspect", "--format", "{{.State.Running}}", &name])
            .stdin(Stdio::null())
            .output()
            .await;
        if running.is_ok_and(|output| output.stdout.starts_with(b"true")) {
            break;
        }
        if began.elapsed() > Duration::from_secs(60) {
            return;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    let Ok(mut far) = Command::new(&docker)
        .args(["exec", "--interactive", &name, "node", PIPE])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .spawn()
    else {
        return;
    };
    let mut to_pi = far.stdin.take().expect("the wire's way in");
    let from_pi = far.stdout.take().expect("the wire's way out");

    // One writer, so that the frames of two replies are never mixed.
    let (frames, mut waiting) = mpsc::channel::<String>(64);
    let _writer = Held(tokio::spawn(async move {
        while let Some(frame) = waiting.recv().await {
            if to_pi.write_all(frame.as_bytes()).await.is_err()
                || to_pi.write_all(b"\n").await.is_err()
                || to_pi.flush().await.is_err()
            {
                break;
            }
        }
    }));

    let mut out: HashMap<u64, Held<()>> = HashMap::new();
    let mut lines = BufReader::new(from_pi).lines();
    while let Ok(Some(line)) = lines.next_line().await {
        let Ok(frame) = serde_json::from_str::<Value>(&line) else {
            continue;
        };
        let Some(id) = frame["id"].as_u64() else {
            continue;
        };
        if frame["gone"] == true {
            // Pi gave the request up, so the lab does too.
            out.remove(&id);
            continue;
        }
        requests.fetch_add(1, Ordering::SeqCst);
        out.insert(
            id,
            Held(tokio::spawn(pass(
                id,
                frame,
                endpoint.clone(),
                frames.clone(),
            ))),
        );
    }
}

/// Pass one request on, if it is one the lab passes, and its reply back.
async fn pass(id: u64, frame: Value, endpoint: Endpoint, frames: mpsc::Sender<String>) {
    let say = |frame: Value| {
        let frames = frames.clone();
        async move {
            let _ = frames.send(frame.to_string()).await;
        }
    };
    let method = frame["method"].as_str().unwrap_or_default();
    let path = frame["path"].as_str().unwrap_or_default();
    let path = path.split('?').next().unwrap_or_default();
    // Chat completions, and nothing else.
    if method != "POST" || !path.ends_with("/chat/completions") {
        say(json!({ "id": id, "error": format!(
            "the lab passes chat completions and nothing else, and this was `{method} {path}`"
        ) }))
        .await;
        return;
    }
    let Some(body) = frame["body"].as_str().and_then(from_base64) else {
        say(json!({ "id": id, "error": "the request's body could not be read" })).await;
        return;
    };
    let (pieces, mut coming) = mpsc::channel(32);
    let _asking = Held(tokio::spawn(async move {
        post_streaming(&endpoint, "/chat/completions", body, pieces).await;
    }));
    while let Some(piece) = coming.recv().await {
        say(match piece {
            Piece::Head {
                status,
                content_type,
            } => json!({
                "id": id,
                "status": status,
                "headers": { "content-type": content_type.unwrap_or_else(|| "application/json".into()) },
            }),
            Piece::Chunk(bytes) => json!({ "id": id, "chunk": to_base64(&bytes) }),
            Piece::End => json!({ "id": id, "end": true }),
            Piece::Failed(why) => json!({ "id": id, "error": why }),
        })
        .await;
    }
}

const BASE64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

fn to_base64(bytes: &[u8]) -> String {
    let mut text = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for three in bytes.chunks(3) {
        let all = u32::from(three[0]) << 16
            | u32::from(*three.get(1).unwrap_or(&0)) << 8
            | u32::from(*three.get(2).unwrap_or(&0));
        for (at, shift) in [18, 12, 6, 0].into_iter().enumerate() {
            if at <= three.len() {
                text.push(char::from(BASE64[(all >> shift & 63) as usize]));
            } else {
                text.push('=');
            }
        }
    }
    text
}

fn from_base64(text: &str) -> Option<Vec<u8>> {
    let mut bytes = Vec::with_capacity(text.len() / 4 * 3);
    let (mut held, mut bits) = (0_u32, 0_u8);
    for byte in text.bytes().filter(|byte| *byte != b'=') {
        let six = u32::try_from(BASE64.iter().position(|known| *known == byte)?).ok()?;
        held = held << 6 | six;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            bytes.push(u8::try_from(held >> bits & 255).ok()?);
        }
    }
    Some(bytes)
}

/// What a run of Pi printed, read for what the lab needs of it.
#[derive(Debug, Default)]
struct Read {
    prompt_tokens: u64,
    completion_tokens: u64,
    /// The last thing the model said, and how it stopped.
    last: Option<(String, String, Option<String>)>,
    /// The lab's own last line: how Pi ended, and what it changed.
    ended: Option<Value>,
}

impl Read {
    /// Read the events in a file, and take the lab's own line out of
    /// it, so that what is kept is Pi's event stream and nothing else.
    fn of(events: &Path) -> Self {
        let mut read = Self::default();
        let Ok(text) = std::fs::read_to_string(events) else {
            return read;
        };
        let mut kept = String::with_capacity(text.len());
        for line in text.lines() {
            let Ok(event) = serde_json::from_str::<Value>(line) else {
                kept.push_str(line);
                kept.push('\n');
                continue;
            };
            if event["type"] == "grx_lab_ended" {
                read.ended = Some(event);
                continue;
            }
            kept.push_str(line);
            kept.push('\n');
            if event["type"] == "message_end" && event["message"]["role"] == "assistant" {
                let message = &event["message"];
                read.prompt_tokens += message["usage"]["input"].as_u64().unwrap_or(0);
                read.completion_tokens += message["usage"]["output"].as_u64().unwrap_or(0);
                let said: Vec<&str> = message["content"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter(|part| part["type"] == "text")
                    .filter_map(|part| part["text"].as_str())
                    .collect();
                read.last = Some((
                    said.join(""),
                    message["stopReason"]
                        .as_str()
                        .unwrap_or_default()
                        .to_owned(),
                    message["errorMessage"].as_str().map(str::to_owned),
                ));
            }
        }
        if read.ended.is_some() {
            let _ = std::fs::write(events, kept);
        }
        read
    }

    /// The result of a run that ended well: Pi's last message, and the
    /// files it changed.
    fn result(&self) -> Result<Value, String> {
        let ended = self
            .ended
            .as_ref()
            .ok_or("Pi ended without saying what it had changed")?;
        match &self.last {
            Some((message, stop, _)) if stop == "stop" => Ok(json!({
                "final_message": message,
                "changed": ended["changed"],
                "removed": ended["removed"],
            })),
            Some((_, stop, error)) => Err(format!(
                "Pi's last message ended `{stop}`: {}",
                error.as_deref().unwrap_or("it gave no reason")
            )),
            None => Err("Pi ended without a message from its model".to_owned()),
        }
    }
}

impl DurableEffectAdapter for PiAdapter {
    fn replay_policy(&self) -> ReplayPolicy {
        ReplayPolicy::Idempotent
    }

    fn execute<'a>(
        &'a self,
        effect_id: &'a EffectId,
        operation: &'a str,
        input: &'a Value,
    ) -> ReportFuture<'a> {
        Box::pin(self.call(effect_id, operation, input))
    }

    /// Nothing Pi does leaves its container, so a run changes nothing
    /// out there.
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

/// What a Pi node is told by its props.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PiProps {
    pub model: ModelIdentity,
    /// Every sampling setting, stated in each request Pi sends.
    pub settings: Sampling,
    /// How long one run may take, from the moment its container is
    /// started.
    pub limit_ms: u64,
    /// How many times a run may be made in all.
    pub attempts: u32,
    /// How long to wait after a run fails before the next.
    pub retry_wait_ms: u64,
}

struct PiBehavior {
    prompt: Prompt,
    seeds: Seeds,
}

impl NodeBehavior for PiBehavior {
    fn handle(&self, ctx: &mut ActivationCtx<'_>, message: &Incoming) -> Result<(), HandlerError> {
        match message.message_type.as_str() {
            TASK => {
                let props: PiProps =
                    serde_json::from_value(ctx.props().clone()).map_err(|error| {
                        format!(
                            "node `{}` has props that are not a Pi node's: {error}",
                            ctx.node_id()
                        )
                    })?;
                let task: TaskMessage = serde_json::from_value(message.payload.clone())
                    .map_err(|error| format!("the message is not a task: {error}"))?;
                let request = PiRequest::new(
                    props.model,
                    props.settings,
                    self.prompt.text(&task.prompt),
                    task.workspace,
                    self.seeds.seed_for(message),
                    Duration::from_millis(props.limit_ms),
                );
                ctx.effect_with(
                    EffectRequest {
                        key: RUN.to_owned(),
                        adapter: PI.to_owned(),
                        operation: RUN.to_owned(),
                        input: request.to_input(),
                        result_type: PI_ANSWER.to_owned(),
                        error_type: PI_FAILED.to_owned(),
                    },
                    EffectTerms::default()
                        .retrying(props.attempts, Duration::from_millis(props.retry_wait_ms)),
                )?;
            }
            PI_ANSWER => {
                ctx.emit(
                    ANSWER,
                    json!({
                        "text": message.payload["final_message"],
                        "changed": message.payload["changed"],
                        "removed": message.payload["removed"],
                    }),
                )?;
            }
            PI_FAILED => {
                let text = |name: &str| message.payload.get(name).and_then(Value::as_str);
                ctx.emit(
                    NO_ANSWER,
                    json!({
                        "kind": text("kind").unwrap_or(ADAPTER_ERROR),
                        "error": text("error").unwrap_or_default(),
                    }),
                )?;
            }
            other => return Err(format!("a Pi node has nothing to do with `{other}`").into()),
        }
        Ok(())
    }
}

/// The Pi node under one prompt, with the store's seeds. Register it
/// under [`PI_NODE`]. Its version is the prompt's, as a solver's is.
#[must_use]
pub fn pi(prompt: Prompt, seeds: Seeds) -> Component {
    let version = prompt.version();
    Component::new(
        Contract::new()
            .accepts_external([TASK])
            .accepts([TASK, PI_ANSWER, PI_FAILED])
            .emits(OUTCOMES),
        PiBehavior { prompt, seeds },
    )
    .version(version)
}

/// A Pi node under `prompt`, as `components` has it registered.
#[must_use]
pub fn pi_node(
    components: &Components,
    id: impl Into<String>,
    prompt: &Prompt,
    props: &PiProps,
) -> Option<NodeSpec> {
    let mut node = components.node_at(id, PI_NODE, &prompt.version())?;
    node.props = serde_json::to_value(props).expect("a Pi node's props are valid JSON");
    Some(node)
}

#[cfg(test)]
mod tests {
    use graphreact_persistence::MessageId;

    use super::*;

    fn settings() -> Sampling {
        Sampling {
            temperature: 0.0,
            top_p: 1.0,
            max_tokens: 512,
            stop: vec![],
            frequency_penalty: 0.0,
            presence_penalty: 0.0,
            reasoning_effort: "none".into(),
            context_length: 4096,
        }
    }

    fn adapter() -> PiAdapter {
        PiAdapter::new(InFlight::new(1), "/tmp/artifacts")
    }

    fn request(workspace: Option<WorkspaceRef>) -> PiRequest {
        PiRequest::new(
            ModelIdentity::named("small"),
            settings(),
            "Write a file.".to_owned(),
            workspace,
            Seeds::with_offset(2).seed_of(&MessageId::derived("message", &["m"])),
            Duration::from_secs(90),
        )
    }

    fn after<'a>(args: &'a [String], flag: &str) -> Vec<&'a str> {
        args.windows(2)
            .filter(|pair| pair[0] == flag)
            .map(|pair| pair[1].as_str())
            .collect()
    }

    #[test]
    fn pi_is_started_with_no_network_no_privileges_and_the_workspace_at_one_path() {
        let request = request(None);
        let args = adapter().run_args(&request, Some(Path::new("/tasks/a/workspace")), "grx-pi-1");
        assert_eq!(after(&args, "--network"), ["none"]);
        assert_eq!(after(&args, "--pull"), ["never"]);
        assert!(args.contains(&"--read-only".to_owned()) && args.contains(&"--rm".to_owned()));
        assert_eq!(after(&args, "--cap-drop"), ["ALL"]);
        assert_eq!(after(&args, "--security-opt"), ["no-new-privileges"]);
        assert_eq!(after(&args, "--user"), ["65534:65534"]);
        assert_eq!(after(&args, "--label"), [PI_CONTAINER_LABEL]);
        // The workspace is the container's own, always at the same path.
        // The task's files are beside it, and cannot be written to.
        assert!(after(&args, "--tmpfs")
            .iter()
            .any(|mount| mount.starts_with("/workspace:rw")));
        assert_eq!(
            after(&args, "--mount"),
            ["type=bind,source=/tasks/a/workspace,target=/task,readonly"]
        );
        // The seed, the model and the prompt are handed over, and the
        // container stops itself half a minute after the limit.
        let env = after(&args, "--env");
        assert!(env.contains(&format!("GRX_LAB_SEED={}", request.seed()).as_str()));
        assert!(env.contains(&"GRX_LAB_MODEL=small"));
        assert!(env.contains(&"GRX_LAB_PROMPT=Write a file."));
        // Half a minute after the request's own limit of ninety seconds.
        assert!(env.contains(&"GRX_LAB_HARD_STOP_MS=120000"));
        // And every sampling setting, for the extension to state.
        let sampling = env
            .iter()
            .find_map(|pair| pair.strip_prefix("GRX_LAB_SAMPLING="))
            .unwrap();
        assert_eq!(
            serde_json::from_str::<Value>(sampling).unwrap(),
            serde_json::to_value(settings()).unwrap()
        );
        assert_eq!(args.last().unwrap(), PI_IMAGE);
        for never in [
            "--privileged",
            "--volume",
            "-v",
            "--cap-add",
            "--publish",
            "--net",
        ] {
            assert!(!args.iter().any(|arg| arg == never), "{never}");
        }
        // With no files to start from, nothing is mounted.
        assert!(after(&adapter().run_args(&request, None, "x"), "--mount").is_empty());
    }

    #[test]
    fn the_adapter_is_safe_to_repeat_and_safe_on_a_branch_and_declares_a_long_deadline() {
        let adapter = PiAdapter::new(InFlight::new(1), "/tmp/artifacts");
        assert_eq!(adapter.replay_policy(), ReplayPolicy::Idempotent);
        assert!(adapter.safe_on_branch());
        assert_eq!(adapter.default_deadline(), Some(DEFAULT_DECLARED_DEADLINE));
        assert_eq!(DEFAULT_PI_LIMIT, Duration::from_secs(20 * 60));
    }

    #[test]
    fn a_request_names_the_pi_it_is_for_and_carries_the_seed_and_its_offset() {
        let workspace = WorkspaceRef {
            name: "sums/add".into(),
            digest: "sha256:abc".into(),
        };
        let request = request(Some(workspace));
        let input = request.to_input();
        assert_eq!(input["pi"], PI_COMMIT);
        assert_eq!(input["seed"], request.seed());
        assert_eq!(input["offset"], 2);
        assert_eq!(input["model"]["name"], "small");
        assert_eq!(
            input["workspace"],
            json!({"name": "sums/add", "digest": "sha256:abc"})
        );
        // Every sampling setting and the limit on the run are part of it.
        assert_eq!(input["settings"], serde_json::to_value(settings()).unwrap());
        assert_eq!(input["limit_ms"], 90_000);
        assert_eq!(PiRequest::from_input(&input).unwrap(), request);
    }

    /// Ask the adapter for one run, as the kernel would.
    fn ask(adapter: &PiAdapter, operation: &str, input: &Value) -> EffectReport {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        runtime.block_on(adapter.call(&EffectId::derived("effect", &["one"]), operation, input))
    }

    #[test]
    fn a_request_the_adapter_cannot_carry_out_is_a_final_failure_and_starts_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let files = dir.path().join("files");
        std::fs::create_dir_all(&files).unwrap();
        std::fs::write(files.join("a.txt"), "a").unwrap();
        // A docker that is not there: if anything were started, the
        // failure would be another one, and not final.
        let mut adapter = PiAdapter::new(InFlight::new(1), dir.path().join("artifacts"))
            .with_model(ModelIdentity::named("small"), "http://127.0.0.1:1/v1")
            .unwrap()
            .with_workspace("ws", &files);
        adapter.docker = "/nonexistent/docker".to_owned();
        let refused = |operation: &str, input: Value, said: &str| {
            let report = ask(&adapter, operation, &input);
            let error = report.result.unwrap_err().to_string();
            assert!(report.final_failure, "{error}");
            assert!(error.contains(said), "{error}");
        };
        let good = request(None).to_input();
        refused("walk", good.clone(), "no operation `walk`");
        refused(RUN, json!({"prompt": "x"}), "not a request for Pi");
        // Another Pi than the one that is here.
        let mut other_pi = good.clone();
        other_pi["pi"] = json!("0000000000000000000000000000000000000000");
        refused(RUN, other_pi, "the Pi here is");
        // A model the host named no endpoint for.
        let mut other_model = good.clone();
        other_model["model"]["name"] = json!("large");
        refused(RUN, other_model, "no endpoint for model `large`");
        // A workspace the host named no directory for, and one whose
        // files are not the ones the request was made for.
        let named = |name: &str, digest: &str| {
            let mut input = good.clone();
            input["workspace"] = json!({ "name": name, "digest": digest });
            input
        };
        refused(
            RUN,
            named("elsewhere", "sha256:0"),
            "no directory for workspace `elsewhere`",
        );
        refused(
            RUN,
            named("ws", "sha256:0"),
            "and the request names `sha256:0`",
        );
        // Under the digest its files have, the workspace is taken, and
        // the run gets as far as starting a container: a failure, with
        // this docker, and not a final one.
        let right = ask(&adapter, RUN, &named("ws", &dir_digest(&files).unwrap()));
        assert!(!right.final_failure);
        assert!(right
            .result
            .unwrap_err()
            .to_string()
            .contains("could not start Pi"));
    }

    #[test]
    fn only_chat_completions_are_passed_to_the_model() {
        use crate::stub::{Stub, StubAnswer};
        let stub = Stub::start(|_| StubAnswer::text("hello"));
        let endpoint = Endpoint::parse(&stub.base_url()).unwrap();
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let passed = |method: &str, path: &str| -> Vec<Value> {
            runtime.block_on(async {
                let (frames, mut coming) = mpsc::channel(32);
                let body = to_base64(br#"{"model":"small","messages":[]}"#);
                let frame = json!({ "id": 5, "method": method, "path": path, "body": body });
                pass(5, frame, endpoint.clone(), frames).await;
                let mut said = Vec::new();
                while let Some(frame) = coming.recv().await {
                    said.push(serde_json::from_str::<Value>(&frame).unwrap());
                }
                said
            })
        };
        // Anything else is refused, and the server hears nothing of it.
        for (method, path) in [
            ("GET", "/api/tags"),
            ("DELETE", "/api/delete"),
            ("POST", "/api/pull"),
            ("GET", "/v1/chat/completions"),
            ("POST", "/v1/models"),
        ] {
            let said = passed(method, path);
            assert_eq!(said.len(), 1, "{method} {path}: {said:?}");
            assert!(
                said[0]["error"]
                    .as_str()
                    .unwrap()
                    .contains("chat completions and nothing else"),
                "{said:?}"
            );
        }
        assert_eq!(stub.count(), 0);
        // A chat completion goes through, and its reply comes back whole.
        let said = passed("POST", "/v1/chat/completions");
        assert_eq!(stub.count(), 1);
        assert_eq!(said.first().unwrap()["status"], 200);
        assert_eq!(said.last().unwrap()["end"], true);
        let body: Vec<u8> = said
            .iter()
            .filter_map(|frame| frame["chunk"].as_str())
            .flat_map(|chunk| from_base64(chunk).unwrap())
            .collect();
        let reply: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(reply["choices"][0]["message"]["content"], "hello");
    }

    #[test]
    fn bytes_go_over_the_wire_and_come_back_the_same() {
        for bytes in [
            &b""[..],
            b"a",
            b"ab",
            b"abc",
            b"abcd",
            &[0, 255, 16, 128, 7][..],
        ] {
            assert_eq!(from_base64(&to_base64(bytes)).unwrap(), bytes);
        }
        assert_eq!(to_base64(b"hello"), "aGVsbG8=");
        assert_eq!(from_base64("aGVsbG8gd29ybGQ=").unwrap(), b"hello world");
        assert!(from_base64("not base64!").is_none());
    }

    #[test]
    fn pis_events_are_read_for_tokens_its_last_message_and_what_it_changed() {
        let dir = tempfile::tempdir().unwrap();
        let events = dir.path().join("1.events.jsonl");
        let lines = [
            json!({"type": "session", "version": 3, "id": "x"}),
            json!({"type": "message_end", "message": {"role": "user", "content": "Write a file."}}),
            json!({"type": "message_end", "message": {"role": "assistant", "stopReason": "toolUse",
                "content": [{"type": "toolCall", "name": "write"}], "usage": {"input": 30, "output": 9}}}),
            json!({"type": "message_end", "message": {"role": "assistant", "stopReason": "stop",
                "content": [{"type": "thinking", "thinking": "hm"}, {"type": "text", "text": "Done. "},
                            {"type": "text", "text": "I wrote it."}],
                "usage": {"input": 45, "output": 5}}}),
            json!({"type": "grx_lab_ended", "exit_code": 0,
                "changed": [{"path": "a.txt", "size": 2, "sha256": "ff", "content": "hi"}], "removed": ["old.txt"]}),
        ];
        let text = lines
            .iter()
            .fold(String::new(), |text, line| text + &line.to_string() + "\n");
        std::fs::write(&events, &text).unwrap();

        let read = Read::of(&events);
        assert_eq!((read.prompt_tokens, read.completion_tokens), (75, 14));
        assert_eq!(
            read.result().unwrap(),
            json!({
                "final_message": "Done. I wrote it.",
                "changed": [{"path": "a.txt", "size": 2, "sha256": "ff", "content": "hi"}],
                "removed": ["old.txt"],
            })
        );
        // What is kept is Pi's stream, without the lab's own line.
        let kept = std::fs::read_to_string(&events).unwrap();
        assert_eq!(kept.lines().count(), 4);
        assert!(!kept.contains("grx_lab_ended"));
    }

    #[test]
    fn a_run_that_did_not_end_well_has_no_result_and_says_why() {
        let dir = tempfile::tempdir().unwrap();
        let events = dir.path().join("1.events.jsonl");
        // Nothing printed at all, as when the container was killed.
        std::fs::write(&events, "").unwrap();
        assert!(Read::of(&events)
            .result()
            .unwrap_err()
            .contains("without saying"));
        // The model's last message was an error.
        let failed = [
            json!({"type": "message_end", "message": {"role": "assistant", "stopReason": "error",
                "errorMessage": "400 no such model", "content": [], "usage": {"input": 3, "output": 0}}}),
            json!({"type": "grx_lab_ended", "exit_code": 1, "changed": [], "removed": []}),
        ];
        let text = failed
            .iter()
            .fold(String::new(), |text, line| text + &line.to_string() + "\n");
        std::fs::write(&events, text).unwrap();
        let read = Read::of(&events);
        assert_eq!(read.prompt_tokens, 3);
        let why = read.result().unwrap_err();
        assert!(
            why.contains("`error`") && why.contains("400 no such model"),
            "{why}"
        );
        // No message from the model at all.
        std::fs::write(
            &events,
            format!(
                "{}\n",
                json!({"type": "grx_lab_ended", "changed": [], "removed": []})
            ),
        )
        .unwrap();
        assert!(Read::of(&events)
            .result()
            .unwrap_err()
            .contains("without a message"));
    }
}
