//! The Needle adapter: one request to Needle 3, through Cactus's engine,
//! in a container with no network.
//!
//! Needle has no endpoint and no chat. Facts, a list of tools and the
//! words of a request go in, and one JSON object comes out: the calls it
//! means to be made, the calls the engine withheld, a line of reasoning
//! and a confidence. So it has an adapter of its own beside the model
//! adapter, built as that one is.
//!
//! - **One container for each call**, with no network, nothing
//!   writable, no capabilities and a user that is not root. The weights,
//!   the engine's library and the request are mounted to be read. In it
//!   a short program of the lab's, [`NEEDLE_PROGRAM`], in Python with
//!   nothing installed, loads the library, hands it the weights, the
//!   facts and the tools, asks once and prints what the engine said.
//!   Nothing of Cactus's Python package runs. Nothing is kept between
//!   calls: no conversation, and no list of tools the engine has read.
//! - **A request holds everything that can change the answer**: the
//!   model by name and the digest of its weights, the engine by version
//!   and the digests of its library and of the program that asks it, the
//!   facts as the exact text, the tools as the exact bytes of one JSON
//!   array, the words, the most tokens of an answer, the depth, the gate,
//!   the threads, and the limit on the call's time. There is no seed:
//!   the engine takes none. Two requests of the same bytes are one call.
//! - **The digests are worked out by the lab**, from the files it hands
//!   the engine, when the adapter is built and not once a call. A
//!   request under any other digest is refused.
//! - **What comes back is in two parts.** The answer is the engine's
//!   reply less its three timings, so that two replies that differ only
//!   in how long they took are one answer. The timings, the tokens of
//!   the fixed part and the times of each step are counters.
//! - **A call the engine itself refuses is a final failure**: the same
//!   bytes would be refused again. A container that could not be started
//!   or that ran past the limit may be tried again.
//! - **The depth is 20 and the gate is as shipped.** The engine's C
//!   interface has no word for either, so a request that asks otherwise
//!   is refused.
//!
//! The engine's source is not published. What is measured through this
//! adapter is the model with that engine, and never the model alone.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use graphreact_kernel::{
    ActivationCtx, Component, Contract, EffectRequest, EffectTerms, HandlerError, Incoming,
    NodeBehavior,
};
use graphreact_persistence::{
    AdapterFuture, DurableEffectAdapter, EffectAdapterError, EffectId, EffectReport, ReplayPolicy,
    ReportFuture,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};
use tokio::process::Command;

use crate::chat::ModelIdentity;
use crate::judge::open_to_read;
use crate::limit::InFlight;
use crate::model::{Calls, DEFAULT_DECLARED_DEADLINE, QUEUED_MS, WALL_MS};
use crate::runner::hex;
use crate::solver::{failure_of, item_key, props_of, take_kept, ANSWER, NO_ANSWER, OUTCOMES, TASK};
use crate::world::Call;

/// The name the Needle adapter is registered under.
pub const NEEDLE: &str = "needle";
/// Its one operation.
pub const ASK: &str = "ask";
/// The engine's reply coming back to the node that asked.
pub const NEEDLE_ANSWER: &str = "needle.answer";
/// Word to the node that the call failed for good.
pub const NEEDLE_FAILED: &str = "needle.failed";

/// The component a node that asks Needle names.
pub const NEEDLE_CALLER: &str = "NeedleCaller";
/// The revision of that node: what it does with a task and a reply. It
/// is part of the component's version, with the program.
pub const NEEDLE_CALLER_REVISION: &str = "needle-caller/1";

/// The program that asks the engine, inside the container.
pub const NEEDLE_PROGRAM: &str = include_str!("../needle/ask.py");

/// A stand-in for the engine, for tests: a fixed function of what it is
/// given, with no model in it.
#[cfg(feature = "stub")]
pub const STAND_IN_ENGINE: &str = include_str!("../needle/stand_in.py");
/// The first bytes of a file the stand-in loads as weights.
#[cfg(feature = "stub")]
pub const STAND_IN_WEIGHTS: &str = "stand-in weights\n";

/// The label every container of the adapter's carries.
pub const NEEDLE_CONTAINER_LABEL: &str = "grx-lab=needle";

/// The name of the model the lab measures.
pub const NEEDLE3: &str = "needle3";
/// The depth the engine's C interface runs the model at: all of it.
pub const DEPTH: u32 = 20;
/// The gate left as the engine ships it: a call under its confidence
/// floor, or one its rules find wanting, is withheld.
pub const AS_SHIPPED: &str = "as_shipped";
/// The most tokens of an answer unless a plan says otherwise: the
/// engine's own default.
pub const DEFAULT_MAX_TOKENS: u32 = 512;
/// The threads the engine is given unless a plan says otherwise.
pub const DEFAULT_THREADS: u32 = 4;
/// How long one call may take, from the moment its container is asked
/// for, unless a plan says otherwise.
pub const DEFAULT_NEEDLE_LIMIT: Duration = Duration::from_secs(120);

/// Counter: how long the engine took to load the weights.
pub const LOAD_MS: &str = "load_ms";
/// Counter: how long the engine took to read the facts and the tools.
pub const TOOLS_MS: &str = "tools_ms";
/// Counter: how long the engine took to answer.
pub const ANSWER_MS: &str = "answer_ms";
/// Counter: the tokens of the fixed part of the prompt, facts and tools,
/// as the engine counted them.
pub const PREFIX_TOKENS: &str = "prefix_tokens";
/// Counter: the number the engine returned with its answer.
pub const ANSWER_COUNT: &str = "answer_count";
/// Counter: prompt tokens a second, as the engine said, to the nearest
/// whole.
pub const PREFILL_TPS: &str = "prefill_tps";
/// Counter: answer tokens a second, as the engine said, to the nearest
/// whole.
pub const DECODE_TPS: &str = "decode_tps";
/// Counter: the engine's peak memory in MB, as it said, to the nearest
/// whole.
pub const PEAK_RAM_MB: &str = "peak_ram_mb";

/// The three numbers of a reply that say how fast it was made and are no
/// part of the answer.
pub const TIMINGS: [&str; 3] = [PREFILL_TPS, DECODE_TPS, PEAK_RAM_MB];

/// The rule a reply is read by: `function_calls` are the calls to carry
/// out, in their order, and `suppressed_calls` are not carried out.
pub const NEEDLE_READING: &str = "needle-reply/1";

/// The memory a call's container may use, in MB.
const MEMORY_MB: u32 = 1024;
/// The processes a call's container may hold.
const PIDS: u32 = 64;

/// The SHA-256 of some bytes, as the lab writes a digest.
#[must_use]
pub fn digest_of(bytes: &[u8]) -> String {
    format!("sha256:{}", hex(&Sha256::digest(bytes)))
}

/// The SHA-256 of a file, as the lab writes a digest.
pub fn file_digest(path: &Path) -> std::io::Result<String> {
    use std::io::Read as _;
    let mut file = std::fs::File::open(path)?;
    let mut hash = Sha256::new();
    let mut room = vec![0_u8; 1 << 16];
    loop {
        let read = file.read(&mut room)?;
        if read == 0 {
            break;
        }
        hash.update(&room[..read]);
    }
    Ok(format!("sha256:{}", hex(&hash.finalize())))
}

/// The digest of the program that asks the engine. It is in every
/// request, so a recorded answer is not reused once the program has
/// changed.
#[must_use]
pub fn program_digest() -> String {
    digest_of(NEEDLE_PROGRAM.as_bytes())
}

/// The engine a request is for: its version, the digest of its library,
/// and the digest of the program that asks it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EngineIdentity {
    pub version: String,
    pub library: String,
    pub program: String,
}

impl std::fmt::Display for EngineIdentity {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{} (library {}, program {})",
            self.version, self.library, self.program
        )
    }
}

/// One request to Needle, as the log holds it: everything that can
/// change the answer, and nothing else.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NeedleRequest {
    pub model: ModelIdentity,
    pub engine: EngineIdentity,
    /// What the model is told of the world, as the exact text given. No
    /// date is added by anything.
    pub facts: String,
    /// The tools, as the exact text of one JSON array. Their order is
    /// part of the request.
    pub tools: String,
    /// The words of the request.
    pub words: String,
    /// The most tokens of an answer. The engine holds that room back
    /// from the window.
    pub max_tokens: u32,
    pub depth: u32,
    pub gate: String,
    pub threads: u32,
    /// How long the call may take, from the moment its container is
    /// asked for.
    pub call_limit_ms: u64,
}

impl NeedleRequest {
    #[must_use]
    pub fn to_input(&self) -> Value {
        serde_json::to_value(self).expect("a request is valid JSON")
    }

    pub fn from_input(input: &Value) -> Result<Self, String> {
        serde_json::from_value(input.clone())
            .map_err(|error| format!("the input is not a request to Needle: {error}"))
    }

    #[must_use]
    pub fn limit(&self) -> Duration {
        Duration::from_millis(self.call_limit_ms)
    }
}

/// The engine's reply as the log holds it: what it wrote, less its three
/// timings.
#[must_use]
pub fn without_timings(mut reply: Map<String, Value>) -> (Value, BTreeMap<&'static str, u64>) {
    let mut timings = BTreeMap::new();
    for name in TIMINGS {
        if let Some(value) = reply.remove(name) {
            if let Some(number) = value.as_f64().filter(|number| *number >= 0.0) {
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                timings.insert(name, number.round() as u64);
            }
        }
    }
    (Value::Object(reply), timings)
}

/// A reply, read by [`NEEDLE_READING`].
#[derive(Debug, Clone, PartialEq)]
pub struct ReadReply {
    /// The calls to carry out, in the order the engine gave them.
    pub calls: Vec<Call>,
    /// The calls the engine withheld. They are not carried out.
    pub withheld: Vec<Call>,
    /// The confidence, where the reply gives one.
    pub confidence: Option<f64>,
}

/// Read a reply by [`NEEDLE_READING`]. An error says why the reply is
/// not one the rule reads: such a reply is counted apart, and nothing of
/// it is carried out.
pub fn read_reply(reply: &Value) -> Result<ReadReply, String> {
    let calls_under = |name: &str, needed: bool| -> Result<Vec<Call>, String> {
        let listed = match reply.get(name) {
            Some(Value::Array(listed)) => listed,
            None | Some(Value::Null) if !needed => return Ok(Vec::new()),
            None => return Err(format!("it has no `{name}`")),
            Some(_) => return Err(format!("its `{name}` is not a list")),
        };
        listed
            .iter()
            .map(|call| {
                let name_of = call
                    .get("name")
                    .and_then(Value::as_str)
                    .ok_or_else(|| format!("a call of `{name}` has no name"))?;
                let arguments = match call.get("arguments") {
                    Some(Value::Object(arguments)) => arguments.clone(),
                    _ => {
                        return Err(format!(
                            "the call of `{name_of}` in `{name}` has no arguments as an object"
                        ))
                    }
                };
                Ok(Call {
                    name: name_of.to_owned(),
                    arguments,
                })
            })
            .collect()
    };
    if !reply.is_object() {
        return Err("it is not a JSON object".to_owned());
    }
    Ok(ReadReply {
        calls: calls_under("function_calls", true)?,
        withheld: calls_under("suppressed_calls", false)?,
        confidence: reply.get("confidence").and_then(Value::as_f64),
    })
}

#[derive(Debug, thiserror::Error)]
pub enum NeedleError {
    #[error("`{}` could not be read: {source}", path.display())]
    File {
        path: PathBuf,
        source: std::io::Error,
    },
    #[error("`{}` is `{found}`, and it was named as `{named}`", path.display())]
    AnotherFile {
        path: PathBuf,
        named: String,
        found: String,
    },
    #[error("`{}` has no name of its own to be mounted under", path.display())]
    NoName { path: PathBuf },
}

/// A file the engine is handed, with the digest the lab worked out.
#[derive(Debug, Clone)]
struct Handed {
    path: PathBuf,
    /// The name it is mounted under.
    name: String,
}

impl Handed {
    fn of(path: &Path) -> Result<(Self, String), NeedleError> {
        let path = std::path::absolute(path).map_err(|source| NeedleError::File {
            path: path.to_owned(),
            source,
        })?;
        let digest = file_digest(&path).map_err(|source| NeedleError::File {
            path: path.clone(),
            source,
        })?;
        let name = path
            .file_name()
            .and_then(|name| name.to_str())
            .ok_or_else(|| NeedleError::NoName { path: path.clone() })?
            .to_owned();
        Ok((Self { path, name }, digest))
    }
}

/// The adapter for Needle.
///
/// It is safe to repeat and safe on a branch: nothing a call does leaves
/// its container.
#[derive(Debug)]
pub struct NeedleAdapter {
    docker: String,
    image: String,
    engine: Option<(EngineIdentity, Handed)>,
    models: BTreeMap<ModelIdentity, Handed>,
    in_flight: InFlight,
    declared: Duration,
    calls: Calls,
}

/// How many containers this process has asked for. It is one count for
/// every adapter, since a container's name is the machine's and two
/// adapters of one process must not ask for the same.
static CONTAINERS: AtomicU64 = AtomicU64::new(0);

fn failed(message: String) -> EffectAdapterError {
    EffectAdapterError::Operation {
        operation: ASK.to_owned(),
        message,
    }
}

fn millis(duration: Duration) -> u64 {
    u64::try_from(duration.as_millis()).unwrap_or(u64::MAX)
}

/// How one call ended.
enum Ended {
    /// The engine answered: its reply less the timings, and what was
    /// counted.
    Answered(Value, BTreeMap<&'static str, u64>),
    /// The same bytes would end the same way.
    Final(String),
    /// It may be tried again.
    Failed(String),
}

impl NeedleAdapter {
    /// An adapter with no engine and no model yet, whose calls take
    /// their places from `in_flight` and run in containers of `image`.
    #[must_use]
    pub fn new(in_flight: InFlight, image: impl Into<String>) -> Self {
        Self {
            docker: "docker".to_owned(),
            image: image.into(),
            engine: None,
            models: BTreeMap::new(),
            in_flight,
            declared: DEFAULT_DECLARED_DEADLINE,
            calls: Calls::default(),
        }
    }

    /// Run containers with the program at `docker`.
    #[must_use]
    pub fn with_docker(mut self, docker: impl Into<String>) -> Self {
        self.docker = docker.into();
        self
    }

    /// The engine: its version as its publisher gives it, and the
    /// library at `library`, whose digest is worked out here.
    pub fn with_engine(
        mut self,
        version: impl Into<String>,
        library: &Path,
    ) -> Result<Self, NeedleError> {
        let (handed, digest) = Handed::of(library)?;
        self.engine = Some((
            EngineIdentity {
                version: version.into(),
                library: digest,
                program: program_digest(),
            },
            handed,
        ));
        Ok(self)
    }

    /// A model: its name, and the weights at `weights`, whose digest is
    /// worked out here. Gives the identity a request names it by.
    pub fn with_model(
        mut self,
        name: impl Into<String>,
        weights: &Path,
    ) -> Result<Self, NeedleError> {
        let (handed, digest) = Handed::of(weights)?;
        self.models
            .insert(ModelIdentity::named(name).with_digest(digest), handed);
        Ok(self)
    }

    /// The engine this adapter asks, if it has been given one.
    #[must_use]
    pub fn engine(&self) -> Option<&EngineIdentity> {
        self.engine.as_ref().map(|(identity, _)| identity)
    }

    /// The models this adapter can ask.
    pub fn models(&self) -> impl Iterator<Item = &ModelIdentity> {
        self.models.keys()
    }

    #[must_use]
    pub fn image(&self) -> &str {
        &self.image
    }

    #[must_use]
    pub fn in_flight(&self) -> &InFlight {
        &self.in_flight
    }

    /// The arguments of the `docker run` that makes one call.
    ///
    /// Everything that keeps the engine in is here: no network, a file
    /// system that cannot be written to but for a small `/tmp` that
    /// nothing can be run from, no capabilities and none to be gained, a
    /// user that is not root, and limits on memory and processes. The
    /// image is never pulled.
    #[must_use]
    pub fn run_args(
        image: &str,
        name: &str,
        staged: &Path,
        engine: (&Path, &str),
        weights: (&Path, &str),
    ) -> Vec<String> {
        let mut args: Vec<String> = [
            "run",
            "--rm",
            "--pull",
            "never",
            "--name",
            name,
            "--label",
            NEEDLE_CONTAINER_LABEL,
            "--network",
            "none",
            "--read-only",
            "--tmpfs",
            "/tmp:rw,noexec,nosuid,size=16m",
            "--cap-drop",
            "ALL",
            "--security-opt",
            "no-new-privileges",
            "--user",
            "65534:65534",
            "--workdir",
            "/tmp",
            "--env",
            "HOME=/tmp",
            "--log-opt",
            "max-size=1m",
            "--log-opt",
            "max-file=1",
        ]
        .iter()
        .map(|arg| (*arg).to_owned())
        .collect();
        args.extend([
            "--memory".to_owned(),
            format!("{MEMORY_MB}m"),
            "--memory-swap".to_owned(),
            format!("{MEMORY_MB}m"),
            "--pids-limit".to_owned(),
            format!("{PIDS}"),
            "--mount".to_owned(),
            format!("type=bind,source={},target=/ask,readonly", staged.display()),
            "--mount".to_owned(),
            format!(
                "type=bind,source={},target=/engine/{},readonly",
                engine.0.display(),
                engine.1
            ),
            "--mount".to_owned(),
            format!(
                "type=bind,source={},target=/weights/{},readonly",
                weights.0.display(),
                weights.1
            ),
            image.to_owned(),
            "python3".to_owned(),
            "-I".to_owned(),
            "/ask/ask.py".to_owned(),
            format!("/engine/{}", engine.1),
            format!("/weights/{}", weights.1),
            "/ask/request.json".to_owned(),
        ]);
        args
    }

    /// Make one call, to its end.
    async fn run(&self, request: &NeedleRequest, engine: &Handed, weights: &Handed) -> Ended {
        let name = format!(
            "grx-needle-{}-{}",
            std::process::id(),
            CONTAINERS.fetch_add(1, Ordering::SeqCst)
        );
        // The program and the request, in a directory of their own for
        // this one call.
        let staged = match stage(request) {
            Ok(staged) => staged,
            Err(error) => {
                return Ended::Failed(format!(
                    "could not put the request where its container can read it: {error}"
                ))
            }
        };
        let args = Self::run_args(
            &self.image,
            &name,
            staged.path(),
            (&engine.path, &engine.name),
            (&weights.path, &weights.name),
        );
        let container = Command::new(&self.docker)
            .args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true)
            .spawn();
        let container = match container {
            Ok(container) => container,
            Err(error) => return Ended::Failed(format!("docker could not be run: {error}")),
        };
        // If this call is given up, at its limit or by a cancel, the
        // container is killed and removed.
        let _killer = Killer {
            docker: self.docker.clone(),
            name,
        };
        let output = match container.wait_with_output().await {
            Ok(output) => output,
            Err(error) => {
                return Ended::Failed(format!("docker could not wait for the call: {error}"))
            }
        };
        if !output.status.success() {
            let complaints = String::from_utf8_lossy(&output.stderr);
            let last: Vec<&str> = complaints.trim().lines().rev().take(3).collect();
            return Ended::Failed(format!(
                "the call's container ended with {}: {}",
                output.status,
                last.into_iter().rev().collect::<Vec<_>>().join(" | ")
            ));
        }
        read_printed(&String::from_utf8_lossy(&output.stdout))
    }

    async fn call(&self, effect_id: &EffectId, operation: &str, input: &Value) -> EffectReport {
        if operation != ASK {
            return EffectReport::err_final(failed(format!(
                "the Needle adapter has no operation `{operation}`"
            )));
        }
        let request = match NeedleRequest::from_input(input) {
            Ok(request) => request,
            Err(why) => return EffectReport::err_final(failed(why)),
        };
        let Some((identity, engine)) = &self.engine else {
            return EffectReport::err_final(failed("the host named no engine".to_owned()));
        };
        if request.engine != *identity {
            return EffectReport::err_final(failed(format!(
                "the request is for the engine {}, and the engine here is {identity}",
                request.engine
            )));
        }
        let Some(weights) = self.models.get(&request.model) else {
            return EffectReport::err_final(failed(format!(
                "the host named no weights for model `{}`",
                request.model
            )));
        };
        if request.depth != DEPTH {
            return EffectReport::err_final(failed(format!(
                "the request asks for depth {}, and through the engine's C interface the model runs at {DEPTH} and no other",
                request.depth
            )));
        }
        if request.gate != AS_SHIPPED {
            return EffectReport::err_final(failed(format!(
                "the request asks for the gate `{}`, and through the engine's C interface it is `{AS_SHIPPED}` and no other",
                request.gate
            )));
        }
        if request.threads == 0 || request.max_tokens == 0 {
            return EffectReport::err_final(failed(
                "the request allows the engine no thread, or the answer no token".to_owned(),
            ));
        }
        let limit = request.limit();
        if limit.is_zero() {
            return EffectReport::err_final(failed(
                "the request allows the call no time at all".to_owned(),
            ));
        }

        let call = self.calls.begin(effect_id);
        let asked = Instant::now();
        let sent: OnceLock<Instant> = OnceLock::new();
        let ended = tokio::select! {
            biased;
            () = call.stop.notified() => Ended::Failed("the call was cancelled".to_owned()),
            ended = async {
                let _place = self.in_flight.place().await;
                let _ = sent.set(Instant::now());
                match tokio::time::timeout(limit, self.run(&request, engine, weights)).await {
                    Ok(ended) => ended,
                    Err(_) => Ended::Failed(format!(
                        "the engine had not answered {} ms after its container was asked for, and was killed",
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
        let report = match ended {
            Ended::Answered(reply, counted) => counted.into_iter().fold(
                EffectReport::ok(json!({ "reply": reply })),
                |report, (name, count)| report.with_counter(name, count),
            ),
            Ended::Final(why) => EffectReport::err_final(failed(why)),
            Ended::Failed(why) => EffectReport::err(failed(why)),
        };
        report
            .with_counter(QUEUED_MS, millis(queued))
            .with_counter(WALL_MS, millis(wall))
    }

    /// The containers of the adapter's that are on this machine, running
    /// or not. There are none once every call has returned.
    pub fn containers(&self) -> std::io::Result<Vec<String>> {
        let output = std::process::Command::new(&self.docker)
            .args([
                "ps",
                "--all",
                "--quiet",
                "--filter",
                &format!("label={NEEDLE_CONTAINER_LABEL}"),
            ])
            .stdin(Stdio::null())
            .output()?;
        Ok(String::from_utf8_lossy(&output.stdout)
            .lines()
            .map(str::to_owned)
            .collect())
    }
}

/// Put the program and the request where a container can read them.
fn stage(request: &NeedleRequest) -> std::io::Result<tempfile::TempDir> {
    let staged = tempfile::Builder::new()
        .prefix("grx-lab-needle-")
        .tempdir()?;
    std::fs::write(staged.path().join("ask.py"), NEEDLE_PROGRAM)?;
    let asked = json!({
        "facts": request.facts,
        "tools": request.tools,
        "words": request.words,
        "max_tokens": request.max_tokens,
        "threads": request.threads,
    });
    std::fs::write(
        staged.path().join("request.json"),
        serde_json::to_vec(&asked).expect("a request is valid JSON"),
    )?;
    open_to_read(staged.path())?;
    Ok(staged)
}

/// Read what the program printed: its last line.
fn read_printed(printed: &str) -> Ended {
    let Some(line) = printed.lines().rev().find(|line| !line.trim().is_empty()) else {
        return Ended::Failed("the program that asks the engine printed nothing".to_owned());
    };
    let Ok(said) = serde_json::from_str::<Value>(line.trim()) else {
        return Ended::Failed(format!(
            "the program that asks the engine printed what is not JSON: {}",
            excerpt(line)
        ));
    };
    let count = |name: &str| said.get(name).and_then(Value::as_u64);
    match said.get("asked").and_then(Value::as_bool) {
        Some(true) => {
            let Some(raw) = said.get("reply").and_then(Value::as_str) else {
                return Ended::Failed("the program gave no reply of the engine's".to_owned());
            };
            // The engine writes under a grammar, so what is not a JSON
            // object here would not be one the next time either.
            let Ok(Value::Object(reply)) = serde_json::from_str::<Value>(raw) else {
                return Ended::Final(format!(
                    "the engine wrote what is not a JSON object: {}",
                    excerpt(raw)
                ));
            };
            let (reply, mut counted) = without_timings(reply);
            for name in [LOAD_MS, TOOLS_MS, ANSWER_MS, PREFIX_TOKENS, ANSWER_COUNT] {
                if let Some(count) = count(name) {
                    counted.insert(name, count);
                }
            }
            Ended::Answered(reply, counted)
        }
        Some(false) => Ended::Final(format!(
            "the engine refused at `{}` with {}: {}",
            said.get("step").and_then(Value::as_str).unwrap_or("?"),
            said.get("returned").and_then(Value::as_i64).unwrap_or(0),
            said.get("error")
                .and_then(Value::as_str)
                .unwrap_or_default(),
        )),
        None => Ended::Failed(format!(
            "the program that asks the engine printed what is not its own line: {}",
            excerpt(line)
        )),
    }
}

/// The start of a text, for an error message.
fn excerpt(text: &str) -> String {
    let text = text.trim();
    if text.chars().count() > 200 {
        let cut: String = text.chars().take(200).collect();
        format!("{cut}...")
    } else {
        text.to_owned()
    }
}

/// Kills and removes a container when a call is over or given up.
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

impl DurableEffectAdapter for NeedleAdapter {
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

/// What a node that asks Needle is told by its props: the model, the
/// engine, the facts, and every setting of a request but the tools and
/// the words, which a task brings.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NeedleProps {
    pub model: ModelIdentity,
    pub engine: EngineIdentity,
    pub facts: String,
    pub max_tokens: u32,
    pub depth: u32,
    pub gate: String,
    pub threads: u32,
    pub call_limit_ms: u64,
    /// How many times a call may be made in all.
    pub attempts: u32,
    /// How long to wait after an attempt fails before the next.
    pub retry_wait_ms: u64,
}

/// A task as it is sent to a node that asks for calls: its name, the
/// words of the request, and the tools as the exact text of one JSON
/// array. A task may bring facts of its own in place of the node's.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CallTask {
    pub task: String,
    pub words: String,
    pub tools: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub facts: Option<String>,
}

/// The version of the node that asks Needle: made from its revision and
/// the program.
#[must_use]
pub fn needle_caller_version() -> String {
    let mut hash = Sha256::new();
    hash.update(NEEDLE_CALLER_REVISION.as_bytes());
    hash.update([0]);
    hash.update(NEEDLE_PROGRAM.as_bytes());
    format!("needle-caller-{}", &hex(&hash.finalize())[..12])
}

struct NeedleCaller;

impl NodeBehavior for NeedleCaller {
    fn handle(&self, ctx: &mut ActivationCtx<'_>, message: &Incoming) -> Result<(), HandlerError> {
        match message.message_type.as_str() {
            TASK => {
                let props: NeedleProps = props_of(ctx, "Needle caller")?;
                let task: CallTask = serde_json::from_value(message.payload.clone())
                    .map_err(|error| format!("the task is not one of calls: {error}"))?;
                let request = NeedleRequest {
                    model: props.model,
                    engine: props.engine,
                    facts: task.facts.clone().unwrap_or(props.facts),
                    tools: task.tools.clone(),
                    words: task.words.clone(),
                    max_tokens: props.max_tokens,
                    depth: props.depth,
                    gate: props.gate,
                    threads: props.threads,
                    call_limit_ms: props.call_limit_ms,
                };
                let key = item_key(ctx)?;
                // The task's name is kept, and not its tools: they are
                // in the request.
                ctx.set_state(key, json!({ "task": task.task }));
                ctx.effect_with(
                    EffectRequest {
                        key: ASK.to_owned(),
                        adapter: NEEDLE.to_owned(),
                        operation: ASK.to_owned(),
                        input: request.to_input(),
                        result_type: NEEDLE_ANSWER.to_owned(),
                        error_type: NEEDLE_FAILED.to_owned(),
                    },
                    EffectTerms::default()
                        .retrying(props.attempts, Duration::from_millis(props.retry_wait_ms)),
                )?;
            }
            NEEDLE_ANSWER => {
                let key = item_key(ctx)?;
                let kept: Value = take_kept(ctx, &key)?;
                let reply = message
                    .payload
                    .get("reply")
                    .ok_or("the engine's answer holds no reply")?;
                // The outcome is the reply as it stands. How it is read
                // is the host's to say, by a rule with a name, so that
                // it can be read again by another.
                ctx.emit(
                    ANSWER,
                    json!({
                        "text": serde_json::to_string(reply).expect("a reply is valid JSON"),
                        "task": kept["task"],
                    }),
                )?;
            }
            NEEDLE_FAILED => {
                let key = item_key(ctx)?;
                let kept: Value = take_kept(ctx, &key)?;
                let mut outcome = failure_of(message);
                outcome["task"] = kept["task"].clone();
                ctx.emit(NO_ANSWER, outcome)?;
            }
            other => return Err(format!("a Needle caller has nothing to do with `{other}`").into()),
        }
        Ok(())
    }
}

/// The node that asks Needle: it takes a task of calls, asks the engine
/// once, and emits the reply as an answer, or word that there is none.
///
/// Register it under [`NEEDLE_CALLER`]. Its version is
/// [`needle_caller_version`].
#[must_use]
pub fn needle_caller() -> Component {
    Component::new(
        Contract::new()
            .accepts_external([TASK])
            .accepts([TASK, NEEDLE_ANSWER, NEEDLE_FAILED])
            .emits(OUTCOMES),
        NeedleCaller,
    )
    .version(needle_caller_version())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request() -> NeedleRequest {
        NeedleRequest {
            model: ModelIdentity::named(NEEDLE3).with_digest("sha256:aa"),
            engine: EngineIdentity {
                version: "4.2.2".to_owned(),
                library: "sha256:bb".to_owned(),
                program: program_digest(),
            },
            facts: "date: 2026-12-07 Mon 09:00".to_owned(),
            tools: "[]".to_owned(),
            words: "turn on the kitchen light".to_owned(),
            max_tokens: DEFAULT_MAX_TOKENS,
            depth: DEPTH,
            gate: AS_SHIPPED.to_owned(),
            threads: DEFAULT_THREADS,
            call_limit_ms: 120_000,
        }
    }

    fn after<'a>(args: &'a [String], flag: &str) -> Vec<&'a str> {
        args.windows(2)
            .filter(|pair| pair[0] == flag)
            .map(|pair| pair[1].as_str())
            .collect()
    }

    #[test]
    fn a_call_is_run_with_no_network_nothing_writable_and_no_privileges() {
        let args = NeedleAdapter::run_args(
            "python@sha256:cc",
            "grx-needle-1-0",
            Path::new("/staged"),
            (Path::new("/fetched/libcactus.so"), "libcactus.so"),
            (Path::new("/fetched/needle3.cact"), "needle3.cact"),
        );
        assert_eq!(after(&args, "--network"), ["none"]);
        assert_eq!(after(&args, "--pull"), ["never"]);
        assert_eq!(after(&args, "--cap-drop"), ["ALL"]);
        assert_eq!(after(&args, "--security-opt"), ["no-new-privileges"]);
        assert_eq!(after(&args, "--user"), ["65534:65534"]);
        assert_eq!(after(&args, "--label"), [NEEDLE_CONTAINER_LABEL]);
        assert!(args.contains(&"--read-only".to_owned()));
        assert!(args.contains(&"--rm".to_owned()));
        // The one place that can be written to is small, and nothing can
        // be run from it.
        assert_eq!(after(&args, "--tmpfs"), ["/tmp:rw,noexec,nosuid,size=16m"]);
        // Everything mounted is mounted to be read.
        let mounts = after(&args, "--mount");
        assert_eq!(mounts.len(), 3);
        assert!(mounts.iter().all(|mount| mount.ends_with(",readonly")));
        // No variable of the environment but the one that keeps Python's
        // files in the small place.
        assert_eq!(after(&args, "--env"), ["HOME=/tmp"]);
        // The image, and then the program by Python with nothing of the
        // surroundings taken in.
        let at = args
            .iter()
            .position(|arg| arg == "python@sha256:cc")
            .unwrap();
        assert_eq!(
            args[at + 1..],
            [
                "python3",
                "-I",
                "/ask/ask.py",
                "/engine/libcactus.so",
                "/weights/needle3.cact",
                "/ask/request.json"
            ]
        );
    }

    #[test]
    fn a_request_is_its_input_and_takes_no_field_it_does_not_know() {
        let request = request();
        let input = request.to_input();
        assert_eq!(NeedleRequest::from_input(&input).unwrap(), request);
        // Everything of the table of what decides a call is there.
        for field in [
            "model",
            "engine",
            "facts",
            "tools",
            "words",
            "max_tokens",
            "depth",
            "gate",
            "threads",
            "call_limit_ms",
        ] {
            assert!(input.get(field).is_some(), "{field}");
        }
        assert_eq!(input.as_object().unwrap().len(), 10);
        // And no seed: the engine takes none.
        let mut seeded = input.clone();
        seeded["seed"] = json!(1);
        assert!(NeedleRequest::from_input(&seeded).is_err());
        // Tools in another order are another request.
        let mut other = request.clone();
        other.tools = "[ ]".to_owned();
        assert_ne!(other.to_input(), input);
    }

    #[test]
    fn a_reply_is_kept_less_its_three_timings_which_are_counted() {
        let raw = r#"{"type":"call","success":true,"function_calls":[{"name":"turn_on_light","arguments":{"room":"kitchen"}}],"suppressed_calls":[],"reasoning":"r","confidence":0.9351,"prefill_tps":216.9,"decode_tps":42.4,"peak_ram_mb":131.1,"validation":{"ungrounded":[],"negation":false,"rules":[]}}"#;
        let other = raw
            .replace("216.9", "149.1")
            .replace("42.4", "94.1")
            .replace("131.1", "131.3");
        let printed = |raw: &str| {
            json!({"asked": true, "reply": raw, "prefix_tokens": 247, "answer_count": 38,
                   "load_ms": 103, "tools_ms": 580, "answer_ms": 952})
            .to_string()
        };
        let Ended::Answered(reply, counted) = read_printed(&printed(raw)) else {
            panic!("the engine answered");
        };
        // Two replies that differ only in how long they took are one
        // answer.
        let Ended::Answered(again, _) = read_printed(&printed(&other)) else {
            panic!("the engine answered");
        };
        assert_eq!(reply, again);
        for name in TIMINGS {
            assert!(reply.get(name).is_none(), "{name}");
        }
        assert_eq!(reply["confidence"], json!(0.9351));
        assert_eq!(counted[PREFILL_TPS], 217);
        assert_eq!(counted[DECODE_TPS], 42);
        assert_eq!(counted[PEAK_RAM_MB], 131);
        assert_eq!(counted[PREFIX_TOKENS], 247);
        assert_eq!(counted[ANSWER_COUNT], 38);
        assert_eq!(
            (counted[LOAD_MS], counted[TOOLS_MS], counted[ANSWER_MS]),
            (103, 580, 952)
        );
    }

    #[test]
    fn what_the_engine_refuses_is_final_and_what_the_program_fails_at_is_not() {
        let refused =
            json!({"asked": false, "step": "tools", "returned": -2, "error": "bad tools"});
        let Ended::Final(why) = read_printed(&format!("{refused}\n")) else {
            panic!("a refusal is final");
        };
        assert!(why.contains("`tools`") && why.contains("-2") && why.contains("bad tools"));
        // A reply that is no JSON object would be none the next time.
        let odd = json!({"asked": true, "reply": "not json at all"});
        assert!(matches!(read_printed(&odd.to_string()), Ended::Final(_)));
        let list = json!({"asked": true, "reply": "[1, 2]"});
        assert!(matches!(read_printed(&list.to_string()), Ended::Final(_)));
        // Nothing printed, or something that is not the program's line:
        // the call may be made again.
        assert!(matches!(read_printed(""), Ended::Failed(_)));
        assert!(matches!(read_printed("Traceback\n"), Ended::Failed(_)));
        assert!(matches!(read_printed("{\"other\": 1}\n"), Ended::Failed(_)));
    }

    #[test]
    fn a_reply_is_read_for_the_calls_to_carry_out_and_those_withheld() {
        let reply = json!({
            "function_calls": [
                {"name": "turn_on_light", "arguments": {"room": "kitchen"}},
                {"name": "start_vacuum", "arguments": {}}
            ],
            "suppressed_calls": [{"name": "set_wifi", "arguments": {"state": "on"}}],
            "confidence": 0.5
        });
        let read = read_reply(&reply).unwrap();
        assert_eq!(
            read.calls,
            [
                Call::new("turn_on_light", json!({"room": "kitchen"})),
                Call::new("start_vacuum", json!({}))
            ]
        );
        assert_eq!(
            read.withheld,
            [Call::new("set_wifi", json!({"state": "on"}))]
        );
        assert_eq!(read.confidence, Some(0.5));
        // No withheld calls said, and no confidence: none.
        let bare = read_reply(&json!({"function_calls": []})).unwrap();
        assert!(bare.calls.is_empty() && bare.withheld.is_empty());
        assert_eq!(bare.confidence, None);
        // What the rule does not read, with why.
        for (reply, why) in [
            (json!([]), "not a JSON object"),
            (json!({"confidence": 1.0}), "no `function_calls`"),
            (json!({"function_calls": "none"}), "not a list"),
            (json!({"function_calls": [{"arguments": {}}]}), "no name"),
            (
                json!({"function_calls": [{"name": "start_vacuum"}]}),
                "no arguments as an object",
            ),
            (
                json!({"function_calls": [{"name": "start_vacuum", "arguments": "{}"}]}),
                "no arguments as an object",
            ),
        ] {
            let error = read_reply(&reply).unwrap_err();
            assert!(error.contains(why), "{error}");
        }
    }

    #[test]
    fn the_adapter_is_safe_to_repeat_and_on_a_branch_and_works_its_digests_out_itself() {
        let dir = tempfile::tempdir().unwrap();
        let (library, weights) = (dir.path().join("lib.so"), dir.path().join("w.cact"));
        std::fs::write(&library, b"library").unwrap();
        std::fs::write(&weights, b"weights").unwrap();
        let adapter = NeedleAdapter::new(InFlight::new(1), "python@sha256:cc")
            .with_engine("4.2.2", &library)
            .unwrap()
            .with_model(NEEDLE3, &weights)
            .unwrap();
        assert_eq!(adapter.replay_policy(), ReplayPolicy::Idempotent);
        assert!(adapter.safe_on_branch());
        assert_eq!(adapter.default_deadline(), Some(DEFAULT_DECLARED_DEADLINE));
        let engine = adapter.engine().unwrap();
        assert_eq!(engine.version, "4.2.2");
        assert_eq!(engine.library, digest_of(b"library"));
        assert_eq!(engine.program, program_digest());
        let models: Vec<&ModelIdentity> = adapter.models().collect();
        assert_eq!(
            models,
            [&ModelIdentity::named(NEEDLE3).with_digest(digest_of(b"weights"))]
        );
        // A file that is not there is no engine.
        let missing = NeedleAdapter::new(InFlight::new(1), "python@sha256:cc")
            .with_engine("4.2.2", &dir.path().join("none.so"));
        assert!(matches!(missing, Err(NeedleError::File { .. })));
    }

    fn ask(adapter: &NeedleAdapter, operation: &str, input: &Value) -> EffectReport {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        runtime.block_on(adapter.call(&EffectId::derived("effect", &["one"]), operation, input))
    }

    #[test]
    fn a_request_the_adapter_cannot_carry_out_is_a_final_failure_and_starts_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let (library, weights) = (dir.path().join("lib.so"), dir.path().join("w.cact"));
        std::fs::write(&library, b"library").unwrap();
        std::fs::write(&weights, b"weights").unwrap();
        // A docker that is not there: if anything were started, the
        // failure would be of another kind.
        let adapter = NeedleAdapter::new(InFlight::new(1), "python@sha256:cc")
            .with_docker("/nonexistent/docker")
            .with_engine("4.2.2", &library)
            .unwrap()
            .with_model(NEEDLE3, &weights)
            .unwrap();
        let mut good = request();
        good.model = adapter.models().next().unwrap().clone();
        good.engine = adapter.engine().unwrap().clone();
        let refused = |change: &dyn Fn(&mut NeedleRequest), why: &str| {
            let mut request = good.clone();
            change(&mut request);
            let report = ask(&adapter, ASK, &request.to_input());
            let error = report.result.unwrap_err();
            assert!(report.final_failure, "{why}");
            assert!(error.to_string().contains(why), "{error}");
        };
        refused(&|r| r.depth = 8, "depth 8");
        refused(&|r| r.gate = "forced".to_owned(), "`forced`");
        refused(
            &|r| r.engine.version = "4.3.1".to_owned(),
            "the engine here is",
        );
        refused(
            &|r| r.engine.library = "sha256:00".to_owned(),
            "the engine here is",
        );
        refused(
            &|r| r.engine.program = "sha256:00".to_owned(),
            "the engine here is",
        );
        refused(
            &|r| r.model = ModelIdentity::named(NEEDLE3).with_digest("sha256:00"),
            "no weights for model",
        );
        refused(&|r| r.call_limit_ms = 0, "no time at all");
        refused(&|r| r.threads = 0, "no thread");
        let report = ask(&adapter, "chat", &good.to_input());
        assert!(report.final_failure && report.result.is_err());
        let report = ask(&adapter, ASK, &json!({"words": "hello"}));
        assert!(report.final_failure && report.result.is_err());
        // A request it can carry out gets as far as docker, which is not
        // there: a failure that may be tried again.
        let report = ask(&adapter, ASK, &good.to_input());
        assert!(!report.final_failure);
        assert!(report
            .result
            .unwrap_err()
            .to_string()
            .contains("docker could not be run"));
    }
}
