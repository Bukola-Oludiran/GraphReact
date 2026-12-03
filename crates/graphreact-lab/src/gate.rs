//! The gate: a node that checks a draft by code, with no model.
//!
//! It asks three things of a draft, and stops at the first that fails:
//! that it parses, that it defines the function the task names, and that
//! it passes every example the task itself shows. What the task shows is
//! read from the task's text, as the model was given it. The gate is
//! handed that text and the draft and nothing else: no file of the task
//! reaches it, so no test the task keeps to itself can.
//!
//! The check is run in a container made as the judge makes its own: no
//! network, a file system that cannot be written to, no privileges, and
//! limits on time, memory, processors and processes. With no container
//! runtime the gate refuses, as the judge does. Model-written code is
//! not run on this machine directly.
//!
//! A handler cannot run a container, so the check is an effect: the
//! node asks [`GateAdapter`] for it, and the verdict comes back as a
//! message.
//!
//! - A draft that passes goes on, as the answer it is.
//! - A draft that fails at its first try is handed back to the solver
//!   that wrote it, [`RETURNED`], with what was wrong.
//! - A draft that fails at its second try goes on all the same. The
//!   gate is no judge, and scores nothing.

use std::path::Path;
use std::time::{Duration, Instant};

use graphreact_kernel::{
    ActivationCtx, Component, Contract, EffectRequest, HandlerError, Incoming, NodeBehavior,
};
use graphreact_persistence::{
    AdapterFuture, DurableEffectAdapter, EffectAdapterError, EffectId, EffectReport, ReplayPolicy,
    ReportFuture,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

use crate::judge::{CodeJudge, JudgeError, Verdict};
use crate::runner::hex;
use crate::solver::{
    failure_of, item_key, props_of, take_kept, task_of, ANSWER, NO_ANSWER, RETURNED,
};
use crate::task::{Limits, Task};

/// The component a gate node names.
pub const GATE: &str = "Gate";
/// The name the gate's adapter is registered under.
pub const GATE_ADAPTER: &str = "gate";
/// Its one operation.
pub const CHECK: &str = "check";
/// The gate's verdict coming back to its node.
pub const GATE_CHECKED: &str = "gate.checked";
/// Word to the node that the check could not be made.
pub const GATE_FAILED: &str = "gate.failed";

/// The revision of the gate: what its node does with a verdict. It is
/// part of the component's version, with the script.
pub const GATE_REVISION: &str = "gate/1";

/// The script that makes the check, inside the container.
pub const GATE_SCRIPT: &str = include_str!("../gate/gate.py");

/// Counter: how long a check took, from when it was asked for.
pub const GATE_MS: &str = "gate_ms";

/// How much of what a check said is handed back to a solver unless the
/// node's props say otherwise, in characters: the end of it.
pub const DEFAULT_ERROR_CHARS: usize = 2_000;

/// The SHA-256 of the script, in hex. It is in every request, so a
/// recorded verdict is not reused once the script has changed.
#[must_use]
pub fn script_digest() -> String {
    hex(&Sha256::digest(GATE_SCRIPT.as_bytes()))
}

/// The version of the gate: made from its revision and its script.
#[must_use]
pub fn gate_version() -> String {
    let mut hash = Sha256::new();
    hash.update(GATE_REVISION.as_bytes());
    hash.update([0]);
    hash.update(GATE_SCRIPT.as_bytes());
    format!("gate-{}", &hex(&hash.finalize())[..12])
}

/// What a gate node is told by its props: the image its checks run in,
/// their limits, and how much of an error it hands back.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GateProps {
    /// The image, pinned by digest, as a task set names its own.
    pub image: String,
    pub limits: Limits,
    pub error_chars: usize,
}

impl GateProps {
    /// Checks in `image`, under the judge's own limits.
    #[must_use]
    pub fn new(image: impl Into<String>) -> Self {
        Self {
            image: image.into(),
            limits: Limits::default(),
            error_chars: DEFAULT_ERROR_CHARS,
        }
    }
}

/// One check, as the log holds it: everything that decides its verdict.
/// The task's text is what the model was given. No file of the task is
/// named, and none is used.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GateRequest {
    pub image: String,
    /// The digest of the script the check is to be made by.
    pub script: String,
    pub limits: Limits,
    /// The task's text.
    pub prompt: String,
    pub draft: String,
}

/// What a check found.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GateVerdict {
    pub passed: bool,
    /// How far the draft got: `parse`, `define`, `run`, `examples`,
    /// `time`, `memory`, or `passed`.
    pub stage: String,
    /// What was wrong, in words for whoever wrote the draft. Empty for
    /// a draft that passed.
    pub error: String,
    /// The functions the task's text names.
    #[serde(default)]
    pub named: Vec<String>,
    /// How many examples the task's text shows, where they were tried.
    #[serde(default)]
    pub examples: u64,
}

impl GateVerdict {
    /// Read a check's verdict from how its container ended and what its
    /// script printed. `None` if the script neither finished nor was
    /// stopped at a limit: then there is no verdict.
    #[must_use]
    pub fn read(verdict: &Verdict, limits: &Limits) -> Option<Self> {
        let stopped = |stage: &str, error: String| Self {
            passed: false,
            stage: stage.to_owned(),
            error,
            named: Vec::new(),
            examples: 0,
        };
        if verdict.timed_out {
            return Some(stopped(
                "time",
                format!(
                    "The draft was still running with the task's examples after {} seconds, and was stopped.",
                    limits.time_ms / 1000
                ),
            ));
        }
        if verdict.out_of_memory {
            return Some(stopped(
                "memory",
                format!(
                    "The draft used more than {} MB with the task's examples, and was stopped.",
                    limits.memory_mb
                ),
            ));
        }
        if !verdict.reached_the_end {
            return None;
        }
        // The script prints what it found on one line, and the marker
        // after it.
        let mut lines = verdict
            .stdout
            .lines()
            .rev()
            .filter(|line| !line.trim().is_empty());
        let _marker = lines.next()?;
        serde_json::from_str(lines.next()?.trim()).ok()
    }
}

/// The adapter that makes a gate's checks.
///
/// It is safe to repeat and safe on a branch: nothing a check does
/// leaves its container.
#[derive(Debug, Clone)]
pub struct GateAdapter {
    judge: CodeJudge,
}

impl Default for GateAdapter {
    fn default() -> Self {
        Self::new()
    }
}

fn failed(message: String) -> EffectAdapterError {
    EffectAdapterError::Operation {
        operation: CHECK.to_owned(),
        message,
    }
}

impl GateAdapter {
    /// An adapter that runs its containers with `docker`.
    #[must_use]
    pub fn new() -> Self {
        Self {
            judge: CodeJudge::new(),
        }
    }

    /// One that runs them as `judge` runs its own.
    #[must_use]
    pub fn with_judge(judge: CodeJudge) -> Self {
        Self { judge }
    }

    /// The files a check's container is given beside the draft: the
    /// script, and the task's text. Nothing else is put there.
    pub fn stage(dir: &Path, prompt: &str) -> std::io::Result<()> {
        std::fs::create_dir_all(dir)?;
        std::fs::write(dir.join("gate.py"), GATE_SCRIPT)?;
        std::fs::write(dir.join("prompt.md"), prompt)
    }

    /// Make one check.
    pub fn check(&self, request: &GateRequest) -> Result<GateVerdict, GateError> {
        if request.script != script_digest() {
            return Err(GateError::AnotherScript {
                asked: request.script.clone(),
                has: script_digest(),
            });
        }
        let staged = tempfile::Builder::new()
            .prefix("grx-lab-gate-")
            .tempdir()
            .map_err(GateError::Stage)?;
        let dir = staged.path().join("gate");
        Self::stage(&dir, &request.prompt).map_err(GateError::Stage)?;
        // The check is put to the judge's own machinery as a task whose
        // checker is the gate's script: the same container, the same
        // marker, the same clock.
        let task = Task {
            name: "gate".to_owned(),
            prompt: request.prompt.clone(),
            run: vec!["python3".to_owned(), "/checker/gate.py".to_owned()],
            limits: request.limits,
            checker: dir,
            digest: String::new(),
        };
        let verdict = self.judge.check(&request.image, &task, &request.draft)?;
        GateVerdict::read(&verdict, &request.limits).ok_or_else(|| GateError::NoVerdict {
            exit_code: verdict.exit_code,
            said: verdict
                .stderr
                .trim()
                .lines()
                .last()
                .unwrap_or_default()
                .to_owned(),
        })
    }

    async fn call(&self, operation: &str, input: &Value) -> EffectReport {
        if operation != CHECK {
            return EffectReport::err_final(failed(format!(
                "the gate's adapter has no operation `{operation}`"
            )));
        }
        let request: GateRequest = match serde_json::from_value(input.clone()) {
            Ok(request) => request,
            Err(error) => {
                return EffectReport::err_final(failed(format!(
                    "the input is not a gate's request: {error}"
                )))
            }
        };
        let began = Instant::now();
        let gate = self.clone();
        let checked = tokio::task::spawn_blocking(move || gate.check(&request)).await;
        let took = u64::try_from(began.elapsed().as_millis()).unwrap_or(u64::MAX);
        let report = match checked {
            Ok(Ok(verdict)) => EffectReport::ok(serde_json::to_value(verdict).expect("valid JSON")),
            Ok(Err(error)) if error.is_final() => {
                EffectReport::err_final(failed(error.to_string()))
            }
            Ok(Err(error)) => EffectReport::err(failed(error.to_string())),
            Err(error) => EffectReport::err(failed(format!("the check did not finish: {error}"))),
        };
        report.with_counter(GATE_MS, took)
    }
}

#[derive(Debug, thiserror::Error)]
pub enum GateError {
    #[error(transparent)]
    Judge(#[from] JudgeError),
    #[error("could not put the gate's files where its container can read them: {0}")]
    Stage(std::io::Error),
    #[error(
        "the request is for the gate's script under digest `{asked}`, and this lab's is `{has}`"
    )]
    AnotherScript { asked: String, has: String },
    #[error("the gate's script did not finish: it left with status {exit_code} and said `{said}`")]
    NoVerdict { exit_code: i64, said: String },
}

impl GateError {
    /// Whether making the check again would fail the same way: with no
    /// container runtime, without the image, or under another script.
    #[must_use]
    pub fn is_final(&self) -> bool {
        matches!(
            self,
            Self::Judge(JudgeError::NoRuntime(_) | JudgeError::ImageMissing(_))
                | Self::AnotherScript { .. }
        )
    }
}

impl DurableEffectAdapter for GateAdapter {
    fn replay_policy(&self) -> ReplayPolicy {
        ReplayPolicy::Idempotent
    }

    fn execute<'a>(
        &'a self,
        _effect_id: &'a EffectId,
        operation: &'a str,
        input: &'a Value,
    ) -> ReportFuture<'a> {
        Box::pin(self.call(operation, input))
    }

    fn safe_on_branch(&self) -> bool {
        true
    }

    fn default_deadline(&self) -> Option<Duration> {
        None
    }

    fn cancel<'a>(&'a self, _effect_id: &'a EffectId) -> AdapterFuture<'a, ()> {
        // A check ends at its own limit, and its container goes with it.
        Box::pin(async { Ok(()) })
    }
}

/// The end of a text: its last `most` characters.
#[must_use]
pub fn end_of(text: &str, most: usize) -> &str {
    let count = text.chars().count();
    match text.char_indices().nth(count.saturating_sub(most)) {
        Some((at, _)) => &text[at..],
        None => "",
    }
}

struct Gate;

impl NodeBehavior for Gate {
    fn handle(&self, ctx: &mut ActivationCtx<'_>, message: &Incoming) -> Result<(), HandlerError> {
        match message.message_type.as_str() {
            ANSWER => {
                let props: GateProps = props_of(ctx, "gate")?;
                let task = task_of(&message.payload)?;
                let draft = message
                    .payload
                    .get("text")
                    .and_then(Value::as_str)
                    .ok_or("the draft has no text")?
                    .to_owned();
                let request = GateRequest {
                    image: props.image,
                    script: script_digest(),
                    limits: props.limits,
                    prompt: task.prompt,
                    draft,
                };
                let key = item_key(ctx)?;
                ctx.set_state(key, message.payload.clone());
                ctx.effect(EffectRequest {
                    key: CHECK.to_owned(),
                    adapter: GATE_ADAPTER.to_owned(),
                    operation: CHECK.to_owned(),
                    input: serde_json::to_value(request).expect("valid JSON"),
                    result_type: GATE_CHECKED.to_owned(),
                    error_type: GATE_FAILED.to_owned(),
                })?;
            }
            GATE_CHECKED => {
                let props: GateProps = props_of(ctx, "gate")?;
                let key = item_key(ctx)?;
                let mut draft: Value = take_kept(ctx, &key)?;
                let verdict: GateVerdict = serde_json::from_value(message.payload.clone())
                    .map_err(|error| format!("the check's result is not a verdict: {error}"))?;
                let attempt = draft.get("try").and_then(Value::as_u64).unwrap_or(1);
                if verdict.passed || attempt >= 2 {
                    // It goes on, with what the gate made of it.
                    draft["gate"] = json!({
                        "passed": verdict.passed,
                        "stage": verdict.stage,
                        "examples": verdict.examples,
                        "named": verdict.named,
                    });
                    ctx.emit(ANSWER, draft)?;
                } else {
                    ctx.emit(
                        RETURNED,
                        json!({
                            "task": draft["task"],
                            "draft": draft["text"],
                            "error": end_of(&verdict.error, props.error_chars),
                            "stage": verdict.stage,
                        }),
                    )?;
                }
            }
            GATE_FAILED => {
                let key = item_key(ctx)?;
                let draft: Value = take_kept(ctx, &key)?;
                let mut outcome = failure_of(message);
                outcome["task"] = draft["task"].clone();
                ctx.emit(NO_ANSWER, outcome)?;
            }
            other => return Err(format!("a gate has nothing to do with `{other}`").into()),
        }
        Ok(())
    }
}

/// The gate.
///
/// Register it under [`GATE`]. Its version is [`gate_version`]. Its
/// adapter, [`GateAdapter`], is to be registered under [`GATE_ADAPTER`].
#[must_use]
pub fn gate() -> Component {
    Component::new(
        Contract::new()
            .accepts([ANSWER, GATE_CHECKED, GATE_FAILED])
            .emits([ANSWER, NO_ANSWER, RETURNED]),
        Gate,
    )
    .version(gate_version())
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;

    fn ended(stdout: &str, timed_out: bool, out_of_memory: bool) -> Verdict {
        Verdict {
            passed: false,
            reached_the_end: !timed_out && !out_of_memory && stdout.contains("MARK"),
            timed_out,
            out_of_memory,
            exit_code: 0,
            named: BTreeMap::new(),
            stdout: stdout.to_owned(),
            stderr: String::new(),
        }
    }

    #[test]
    fn a_verdict_is_the_line_the_script_printed_before_the_marker() {
        let said = "{\"passed\": false, \"stage\": \"define\", \"error\": \"no `add`\", \"named\": [\"add\"], \"examples\": 0}\nMARK\n";
        let verdict = GateVerdict::read(&ended(said, false, false), &Limits::default()).unwrap();
        assert_eq!(
            verdict,
            GateVerdict {
                passed: false,
                stage: "define".into(),
                error: "no `add`".into(),
                named: vec!["add".into()],
                examples: 0,
            }
        );
        // A script that did not reach its end has given no verdict,
        // whatever it printed.
        let cut = said.replace("MARK", "");
        assert_eq!(
            GateVerdict::read(&ended(&cut, false, false), &Limits::default()),
            None
        );
        // Nor one that printed a verdict and something after it that is
        // not the marker: it did not reach its end.
        let unfinished = said.replace("MARK", "and then it stopped");
        assert_eq!(
            GateVerdict::read(&ended(&unfinished, false, false), &Limits::default()),
            None
        );
        // Nor has one whose last line before the marker is not a
        // verdict.
        assert_eq!(
            GateVerdict::read(&ended("hello\nMARK\n", false, false), &Limits::default()),
            None
        );
    }

    #[test]
    fn a_check_stopped_at_a_limit_is_a_verdict_that_says_which() {
        let limits = Limits::default();
        let slow = GateVerdict::read(&ended("", true, false), &limits).unwrap();
        assert_eq!((slow.passed, slow.stage.as_str()), (false, "time"));
        assert!(slow.error.contains("10 seconds"), "{}", slow.error);
        let big = GateVerdict::read(&ended("", false, true), &limits).unwrap();
        assert_eq!((big.passed, big.stage.as_str()), (false, "memory"));
        assert!(big.error.contains("256 MB"), "{}", big.error);
    }

    #[test]
    fn the_end_of_a_text_is_its_last_characters_and_not_its_last_bytes() {
        assert_eq!(end_of("abcdef", 3), "def");
        assert_eq!(end_of("abc", 10), "abc");
        assert_eq!(end_of("abc", 0), "");
        assert_eq!(end_of("", 3), "");
        assert_eq!(end_of("a\u{e9}\u{e9}\u{e9}", 2), "\u{e9}\u{e9}");
    }

    #[test]
    fn the_gates_version_and_its_requests_turn_on_its_script() {
        assert!(gate_version().starts_with("gate-"));
        assert_eq!(gate_version().len(), "gate-".len() + 12);
        assert_eq!(script_digest().len(), 64);
        assert_eq!(gate().version, gate_version());
        // A request made for another script is refused, for good.
        let request = GateRequest {
            image: "python@sha256:0".into(),
            script: "0".repeat(64),
            limits: Limits::default(),
            prompt: String::new(),
            draft: String::new(),
        };
        let error = GateAdapter::new().check(&request).unwrap_err();
        assert!(matches!(error, GateError::AnotherScript { .. }), "{error}");
        assert!(error.is_final());
    }

    #[test]
    fn the_adapter_is_safe_to_repeat_and_safe_on_a_branch() {
        let adapter = GateAdapter::new();
        assert_eq!(adapter.replay_policy(), ReplayPolicy::Idempotent);
        assert!(adapter.safe_on_branch());
    }

    #[test]
    fn a_check_is_staged_with_the_script_and_the_tasks_text_and_nothing_else() {
        let dir = tempfile::tempdir().unwrap();
        let staged = dir.path().join("gate");
        GateAdapter::stage(&staged, "Write `add`.").unwrap();
        let mut files: Vec<String> = std::fs::read_dir(&staged)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        files.sort();
        assert_eq!(files, ["gate.py", "prompt.md"]);
        assert_eq!(
            std::fs::read_to_string(staged.join("prompt.md")).unwrap(),
            "Write `add`."
        );
        assert_eq!(
            std::fs::read_to_string(staged.join("gate.py")).unwrap(),
            GATE_SCRIPT
        );
    }

    #[test]
    fn with_no_container_runtime_the_gate_refuses_for_good() {
        let gate = GateAdapter::with_judge(CodeJudge::with_docker("/nowhere/docker"));
        let request = GateRequest {
            image: "python@sha256:0".into(),
            script: script_digest(),
            limits: Limits::default(),
            prompt: String::new(),
            draft: "x = 1\n".into(),
        };
        let error = gate.check(&request).unwrap_err();
        assert!(
            matches!(error, GateError::Judge(JudgeError::NoRuntime(_))),
            "{error}"
        );
        assert!(error.is_final());
    }
}
