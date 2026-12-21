//! The runner: it carries out an experiment and writes what came of it.
//!
//! An experiment is a plan: models, task sets, a prompt, settings. The
//! runner sets up a store and a structure for each part of it, sends the
//! tasks in as messages from outside, waits, has the judge score each
//! run, and writes one results file and a manifest.
//!
//! The stores are the record. Which task a run is for is in the message
//! that began it, and a task is finished when its run has ended and the
//! judge's score for it is in the store. So a rerun finds its place from
//! the stores after a kill, and sends nothing that was sent before. The
//! results file is worked out from the stores and the plan, and holds
//! nothing read off the clock as it is written: a rerun of a finished
//! experiment calls nothing and writes the same bytes.
//!
//! Five experiments:
//!
//! - **Each model alone.** One store for each model, holding every task
//!   set: the rate of usable answers with why the rest were not, the
//!   success rate, tokens and time. If asked, each model's store is
//!   followed by a branch of it under the same offset with every call
//!   made again.
//! - **Repeats.** One solver, run first under the plan's offset and
//!   then again under other offsets, each repeat a branch of the first
//!   store with an offset of its own. And once more under the first
//!   offset with every call made again, to see whether the same request
//!   gets the same answer.
//! - **A structure.** The structure the plan states, with the model of
//!   each node: in one store, and under further offsets if asked, each
//!   a branch of the first as a repeat is.
//! - **Nodes added.** The plan's structure grown from each recorded
//!   store of another experiment: a branch of that store whose
//!   changeset adds the nodes, with reuse on, so that what the recorded
//!   solver was answered is not asked again.
//! - **Recorded answers.** The plan's structure with its solvers'
//!   answers handed in: each solver's from a recorded store of another
//!   experiment. The host reads what each of those stores holds for a
//!   task and sends it in with the task, and the node in a solver's
//!   place emits it. No solver is asked. A kernel's branch has one
//!   parent, so the answers of several stores cannot be brought
//!   together by replay: this is how they are.
//!
//! The tasks of an experiment are those of the sets its plan names, and
//! an answer is judged by its task's own checker. Where nodes are added
//! to a recorded store, the plan says under which set's names that
//! store knows the tasks, and a task is taken up only if the store was
//! sent it in the same words.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use graphreact_kernel::{
    read_model, Branch, BranchError, BranchPlan, Kernel, KernelConfig, KernelError, Model,
    NodeSpec, Recording, ReplayError, SendError, Structure,
};
use graphreact_persistence::{
    EffectAdapterRegistry, Judge, Measure, RunId, RunStatus, RuntimeRecordV1, Score, ScoreSubject,
    StoreReader,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::chat::{ChatAnswer, ChatRequest, ModelIdentity, Sampling};
use crate::gate::{GateAdapter, GATE_ADAPTER};
use crate::http::{get_at_root, Endpoint, EndpointError};
use crate::judge::{CodeJudge, JudgeError, JUDGE_LABEL, PASSED, USABLE};
use crate::limit::InFlight;
use crate::model::{
    ModelAdapter, ANSWER_TOKENS, COMPLETION_TOKENS, DEFAULT_CALL_LIMIT, DEFAULT_DECLARED_DEADLINE,
    MODEL, PROMPT_TOKENS, QUEUED_MS, THINKING_TOKENS, WALL_MS,
};
use crate::ollama::definition;
use crate::outcome::{outcomes_of, Outcome};
use crate::review::{review_prompt, ReadsVerdict, UNREADABLE};
use crate::same::first_difference;
use crate::select::{ReadsChoice, SelectorPrompt};
use crate::selecting::{HandedInAs, RecordedProps, LEFT_OUT, RECORDED_FIELD};
use crate::solver::{
    Prompt, PromptError, SolverProps, COLLECTOR, DRAFT_SLOT, ERROR_SLOT, MODEL_ANSWER, OUTCOMES,
    RETURNED, TASK, TASK_SLOT,
};
use crate::structures::{
    growth, ModelRoom, Parts, Room, ShapeError, SolverSpec, StructureSpec, MOST_TASKS_ON_A_WAY_BACK,
};
use crate::task::{Task, TaskError, TaskSet};

/// The results file, in the experiment's directory.
pub const RESULTS: &str = "results.json";
/// The manifest, beside it.
pub const MANIFEST: &str = "manifest.json";
/// What was read of this machine when the experiment was first run.
pub const SETUP: &str = "setup.json";
/// The directory the experiment's stores are in, under the experiment's
/// own, unless the host names another: see [`Runner::with_stores`].
pub const STORES: &str = "stores";

/// The runtime a plan names for a model served by an Ollama server.
pub const OLLAMA: &str = "ollama";

/// The folders of a home directory that macOS can keep in iCloud. An
/// experiment's stores are not kept under any of them.
pub const SYNCED: [&str; 3] = ["Desktop", "Documents", "Library/Mobile Documents"];

pub use crate::structures::{COLLECTOR_NODE, SOLVER_NODE};

/// The rule by which a seed is made, as the manifest states it.
pub const SEED_RULE: &str =
    "1 + ((first 8 bytes of sha256(message id), big-endian, + offset) mod (2^31 - 1))";

/// A model, and where it is served.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModelSpec {
    /// The name the endpoint knows the model by.
    pub name: String,
    /// The digest of its weights, where the runtime gives one.
    #[serde(default)]
    pub digest: Option<String>,
    /// Where it is served: `http://host:port/v1`.
    pub base_url: String,
    /// What serves it: `ollama`, or whatever the host calls it.
    pub runtime: String,
    /// The runtime's version. Where the runner cannot ask for it, this
    /// is what is recorded. An Ollama server is asked, and work is done
    /// under it only if it says this version: a plan that names none
    /// for such a model, or another, has no call made for it.
    #[serde(default)]
    pub runtime_version: Option<String>,
    /// The word that lets this model think, as its endpoint takes it
    /// for `reasoning_effort`. Left out for a model that cannot think.
    /// It is what a solver with more room is given.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thinking: Option<String>,
}

impl ModelSpec {
    #[must_use]
    pub fn identity(&self) -> ModelIdentity {
        ModelIdentity {
            name: self.name.clone(),
            digest: self.digest.clone(),
        }
    }
}

/// Which experiment.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Experiment {
    /// Each model alone on each task set. If asked, each model's store
    /// is followed by a branch of it under the same offset, with every
    /// call made again.
    EachModelAlone {
        #[serde(default)]
        same_offset_again: bool,
    },
    /// One structure repeated under `repeats` offsets in all, the plan's
    /// own and those after it, and, if asked, once more under the plan's
    /// own with every call made again.
    Repeats {
        repeats: u32,
        same_offset_again: bool,
    },
    /// The structure the plan states, under `offsets` offsets in all:
    /// the plan's own in one store, and each later one in a branch of
    /// it. And, if asked, once more under the plan's own with every
    /// call made again.
    Structure {
        #[serde(default = "one")]
        offsets: u32,
        #[serde(default)]
        same_offset_again: bool,
    },
    /// The plan's structure grown from the recorded stores of the
    /// experiment `to`: each a branch of one of them, with the nodes
    /// added and reuse on. `stores` names which, and left empty is all
    /// of them.
    AddNodes {
        to: String,
        #[serde(default)]
        stores: Vec<String>,
    },
    /// The plan's structure with its solvers' answers handed in: for
    /// each solver, in the order the structure names them, the recorded
    /// store its answers are read from. No solver is asked. `answers`
    /// says how each is handed in, and left out is as its store holds
    /// it. A store marked `left_out` keeps its place, and nothing of it
    /// is handed in: its node gives no answer to any task.
    RecordedAnswers {
        of: Vec<RecordedOf>,
        #[serde(default, skip_serializing_if = "HandedInAs::as_recorded")]
        answers: HandedInAs,
    },
}

/// A recorded store of another experiment.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RecordedOf {
    /// The experiment, by its plan's name.
    pub experiment: String,
    pub store: String,
    /// Whether the store is left out of the structure: it is named, it
    /// must be what the plan says, and nothing of it is handed in.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub left_out: bool,
}

/// A prompt, as a plan states it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PromptSpec {
    pub label: String,
    #[serde(default)]
    pub system: Option<String>,
    /// The message the model is sent, with `{task}` where the task goes.
    pub user: String,
}

impl PromptSpec {
    pub fn prompt(&self) -> Result<Prompt, PromptError> {
        let prompt = Prompt::new(self.label.clone(), self.user.clone())?;
        Ok(match &self.system {
            Some(system) => prompt.with_system(system.clone()),
            None => prompt,
        })
    }
}

/// A reviewer's prompt, as a plan states it, with how its verdict is
/// read from a reply.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReviewerPromptSpec {
    pub label: String,
    #[serde(default)]
    pub system: Option<String>,
    /// The message the model is sent, with `{task}` where the task goes
    /// and `{draft}` where the draft goes.
    pub user: String,
    /// `first_word`, for a reviewer asked for its verdict and nothing
    /// before it, which is what it is taken to be if a plan does not
    /// say; or `last_line`, for one asked to say what it checked first.
    #[serde(default)]
    pub verdict: ReadsVerdict,
}

/// A selector's prompt, as a plan states it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SelectorPromptSpec {
    pub label: String,
    #[serde(default)]
    pub system: Option<String>,
    /// The message the model is sent, with `{task}` where the task goes
    /// and `{answers}` where the answers go.
    pub user: String,
    /// How one answer is shown, with `{n}` for its number and
    /// `{answer}` for its text.
    pub each: String,
    /// `alone_on_a_line`, for a choice read as a whole number alone on
    /// a line, which is what it is taken to be if a plan does not say;
    /// or `loosely`, for one also read from inside a fence or written
    /// as `Answer 2`.
    #[serde(default, skip_serializing_if = "ReadsChoice::is_default")]
    pub choice: ReadsChoice,
}

/// The prompts of the roles beside the solver's own, as a plan states
/// them. A plan states those its structure has a use for.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Prompts {
    /// The solver's prompt where it has more room and its model cannot
    /// think: it asks for a plan and then the code. `{task}`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plan_first: Option<PromptSpec>,
    /// How a draft a gate handed back is put to the solver again:
    /// `{task}`, `{draft}` and `{error}`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub second_try: Option<PromptSpec>,
    /// The reviewer's: `{task}` and `{draft}`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reviewer: Option<ReviewerPromptSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub selector: Option<SelectorPromptSpec>,
}

impl Prompts {
    fn is_empty(&self) -> bool {
        *self == Self::default()
    }
}

/// What "more room" is for a solver, of each of its two kinds: the cap
/// on all the tokens it may write in one reply, thinking and answer
/// together. A plan states the cap of each kind its structure has.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MoreRoom {
    /// For a solver that is told to plan before it writes its code.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plan: Option<u32>,
    /// For a solver that is allowed to think.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub think: Option<u32>,
}

fn one() -> u32 {
    1
}

fn one_place() -> usize {
    1
}

fn five_minutes() -> u64 {
    u64::try_from(DEFAULT_CALL_LIMIT.as_millis()).unwrap_or(u64::MAX)
}

/// An experiment, as the host states it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Plan {
    pub name: String,
    pub experiment: Experiment,
    pub models: Vec<ModelSpec>,
    /// The directory of each task set.
    pub task_sets: Vec<PathBuf>,
    pub prompt: PromptSpec,
    pub settings: Sampling,
    /// How many times a call may be made in all.
    #[serde(default = "one")]
    pub attempts: u32,
    /// How long to wait after an attempt fails before the next.
    #[serde(default)]
    pub retry_wait_ms: u64,
    /// The limit on calls in flight.
    #[serde(default = "one_place")]
    pub in_flight: usize,
    /// How long one call may take from the moment its request is sent.
    #[serde(default = "five_minutes")]
    pub call_limit_ms: u64,
    /// The repeat offset of the experiment's first store.
    #[serde(default)]
    pub offset: u64,
    /// If given, only the first so many tasks of each set are used, in
    /// the order of their names.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub first_tasks: Option<usize>,
    /// If given, only these tasks of the sets are used, by name: a
    /// fixed part of them. Every name must be a task of one of the
    /// sets.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub only_tasks: Option<Vec<String>>,
    /// The structure, with the model of each node, for the two
    /// experiments that take one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub structure: Option<StructureSpec>,
    /// The prompts of the roles beside the solver's own.
    #[serde(default, skip_serializing_if = "Prompts::is_empty")]
    pub prompts: Prompts,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub more_room: Option<MoreRoom>,
    /// Where nodes are added to a recorded store: for a task set of
    /// this plan, by its name, the name of the set under which that
    /// store knows the tasks.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub recorded_as: BTreeMap<String, String>,
}

impl Plan {
    /// Read a plan from a JSON file. A task set named by a path that
    /// does not start at the root is looked for beside the file.
    pub fn load(path: &Path) -> Result<Self, RunError> {
        let bytes = std::fs::read(path).map_err(io(path))?;
        let mut plan: Self = serde_json::from_slice(&bytes).map_err(|error| {
            RunError::Plan(format!("`{}` is not a plan: {error}", path.display()))
        })?;
        let beside = path.parent().unwrap_or(Path::new("."));
        for set in &mut plan.task_sets {
            if set.is_relative() {
                *set = beside.join(&*set);
            }
        }
        Ok(plan)
    }
}

#[derive(Debug, thiserror::Error)]
pub enum RunError {
    #[error("{}: {source}", path.display())]
    Io {
        path: PathBuf,
        source: std::io::Error,
    },
    #[error("the plan cannot be carried out: {0}")]
    Plan(String),
    #[error(transparent)]
    Prompt(#[from] PromptError),
    #[error(transparent)]
    Task(#[from] TaskError),
    #[error(transparent)]
    Endpoint(#[from] EndpointError),
    #[error(transparent)]
    Kernel(#[from] KernelError),
    #[error(transparent)]
    Branch(#[from] BranchError),
    #[error(transparent)]
    Send(#[from] SendError),
    #[error(transparent)]
    Replay(#[from] ReplayError),
    #[error(transparent)]
    Judge(#[from] JudgeError),
    #[error("the plan cannot be carried out: {0}")]
    Shape(#[from] ShapeError),
    #[error(
        "store `{store}` was made under offset {made_under}, and this plan gives it offset {asked}; a store keeps the offset it was made under"
    )]
    AnotherOffset {
        store: String,
        made_under: u64,
        asked: u64,
    },
    #[error(
        "the runtime at {endpoint} has model `{model}` under digest `{found}`, and the plan names it under `{named}`"
    )]
    AnotherModel {
        endpoint: String,
        model: String,
        named: String,
        found: String,
    },
    #[error(
        "the runtime at {endpoint} is version `{found}`, and the plan names version `{named}` for model `{model}`; a call is made only under the version its plan names"
    )]
    AnotherVersion {
        endpoint: String,
        model: String,
        named: String,
        found: String,
    },
    #[error(
        "the plan names no version of the runtime at {endpoint} that serves model `{model}`, which is version `{found}`; a call is made only under the version its plan names"
    )]
    NoVersionNamed {
        endpoint: String,
        model: String,
        found: String,
    },
    #[error("the runtime at {endpoint} could not be asked about itself: {why}")]
    Runtime { endpoint: String, why: String },
    #[error("store `{store}` was still at work after {waited:?}")]
    StillAtWork { store: String, waited: Duration },
    #[error("the store at `{}` could not be read: {why}", path.display())]
    Unreadable { path: PathBuf, why: String },
    #[error(
        "the stores would be kept at `{}`, which is under `{}`, a folder iCloud can sync; an experiment's stores are kept outside any such folder",
        dir.display(),
        folder.display()
    )]
    Synced { dir: PathBuf, folder: PathBuf },
}

/// The folder iCloud can sync that `dir` is under, if it is under one of
/// `home`'s.
#[must_use]
pub fn synced_folder(dir: &Path, home: &Path) -> Option<PathBuf> {
    let dir = std::path::absolute(dir).unwrap_or_else(|_| dir.to_owned());
    SYNCED
        .iter()
        .map(|folder| home.join(folder))
        .find(|folder| dir.starts_with(folder))
}

pub(crate) fn io(path: &Path) -> impl FnOnce(std::io::Error) -> RunError + '_ {
    move |source| RunError::Io {
        path: path.to_owned(),
        source,
    }
}

/// One store of an experiment.
#[derive(Debug, Clone, PartialEq, Eq)]
struct StorePlan {
    name: String,
    /// The structure it runs, with the model of each node.
    spec: StructureSpec,
    /// Whether its solver is of the first revision, as the first two
    /// experiments have it.
    bare: bool,
    offset: u64,
    branch: Option<BranchOf>,
}

impl StorePlan {
    /// The model of its solver, or of the first of them.
    fn model(&self) -> &str {
        self.spec
            .solvers()
            .first()
            .map_or("", |(_, solver)| solver.model.as_str())
    }

    /// Whether it is grown from a recorded store of another experiment.
    fn is_grown(&self) -> bool {
        self.branch
            .as_ref()
            .is_some_and(|branch| branch.recorded.is_some())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct BranchOf {
    parent: String,
    /// Where the parent is, if it is a recorded store of another
    /// experiment: the branch then adds nodes to it. `None` for a store
    /// of this experiment.
    recorded: Option<PathBuf>,
    label: String,
    reuse: bool,
}

/// A task of a store: the task, its set, and the name the store knows
/// it by, which is the task's own unless the store was recorded under
/// another set's names.
struct Asked<'a> {
    set: &'a TaskSet,
    task: &'a Task,
    sent: String,
    /// Where answers are handed in: what the recorded stores hold for
    /// the task, by the node that is to hand each in. It is sent in
    /// with the task.
    recorded: Option<Value>,
}

/// The tasks of one store, and the tasks of the plan it does not take
/// up, by why.
#[derive(Default)]
struct StoreTasks<'a> {
    asked: Vec<Asked<'a>>,
    left_out: BTreeMap<&'static str, Vec<String>>,
}

/// A recorded store whose answers are handed in, read: the node that
/// hands them in, where the store is, and its run for each task.
struct HandedIn {
    node: String,
    /// Whether the plan leaves the store out.
    left_out: bool,
    experiment: String,
    store: String,
    dir: PathBuf,
    read: Read,
    runs: BTreeMap<String, RunId>,
}

/// What is kept in a file beside each store.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Beside {
    offset: u64,
}

/// What was read of this machine and of the code, kept from the run
/// that read it so that a rerun need ask nothing again.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
struct Setup {
    /// Every version of the code that did work on this experiment, in
    /// order.
    code: Vec<Value>,
    /// The container runtime the judge used, and its version.
    judge: Option<Value>,
    /// Each image a task set names, and its digest on this machine.
    images: BTreeMap<String, String>,
    /// Each model's runtime and its version, by the model's name.
    runtimes: BTreeMap<String, Value>,
}

/// What a run of the runner did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Report {
    pub results: PathBuf,
    pub manifest: PathBuf,
    /// How many tasks this run sent in.
    pub sent: usize,
    /// How many runs this run had judged.
    pub judged: usize,
    /// The experiment's stores, in order.
    pub stores: Vec<String>,
}

/// The runner.
#[derive(Debug, Clone)]
pub struct Runner {
    plan: Plan,
    out: PathBuf,
    /// Where the stores are kept, if not under `out`.
    stores: Option<PathBuf>,
    /// Where the recorded stores of other experiments are, each
    /// experiment a directory by its name.
    recorded: Option<PathBuf>,
    judge: CodeJudge,
    patience: Duration,
}

/// A JSON value with the keys of every object in order.
fn in_order(value: Value) -> Value {
    match value {
        Value::Object(object) => {
            let sorted: BTreeMap<String, Value> = object
                .into_iter()
                .map(|(key, value)| (key, in_order(value)))
                .collect();
            Value::Object(sorted.into_iter().collect())
        }
        Value::Array(items) => Value::Array(items.into_iter().map(in_order).collect()),
        other => other,
    }
}

/// Write a file whole: under another name, and then moved into place.
pub(crate) fn write_whole(path: &Path, value: &Value) -> Result<(), RunError> {
    let mut text =
        serde_json::to_string_pretty(&in_order(value.clone())).expect("a value is valid JSON");
    text.push('\n');
    let beside = path.with_extension("writing");
    std::fs::write(&beside, text).map_err(io(&beside))?;
    std::fs::rename(&beside, path).map_err(io(path))
}

pub(crate) fn read_json<T: serde::de::DeserializeOwned>(
    path: &Path,
) -> Result<Option<T>, RunError> {
    match std::fs::read(path) {
        Ok(bytes) => serde_json::from_slice(&bytes).map(Some).map_err(|error| {
            RunError::Plan(format!(
                "`{}` is not as the runner wrote it: {error}",
                path.display()
            ))
        }),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(io(path)(error)),
    }
}

pub(crate) fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut hex, byte| {
        use std::fmt::Write as _;
        let _ = write!(hex, "{byte:02x}");
        hex
    })
}

/// A name that is safe as a directory's: letters, digits, dots and
/// dashes, with anything else turned into a dash.
fn safe(name: &str) -> String {
    name.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '.' || c == '-' {
                c
            } else {
                '-'
            }
        })
        .collect()
}

/// A store, read without a kernel on it.
pub(crate) struct Read {
    pub(crate) log: Vec<RuntimeRecordV1>,
    pub(crate) model: Model,
}

impl Read {
    /// Read the store at `root`, if a store is there.
    pub(crate) fn of(root: &Path) -> Result<Option<Self>, RunError> {
        let made = root
            .join("bundles")
            .read_dir()
            .is_ok_and(|mut entries| entries.next().is_some());
        if !made {
            return Ok(None);
        }
        let unreadable = |why: String| RunError::Unreadable {
            path: root.to_owned(),
            why,
        };
        let log = StoreReader::open(root)
            .and_then(|reader| reader.read_log())
            .map_err(|error| unreadable(error.to_string()))?
            .records;
        let model = read_model(root).map_err(|error| unreadable(error.to_string()))?;
        Ok(Some(Self { log, model }))
    }

    /// The run each task was sent in as, by the task's name. The first
    /// message for a task is the task's.
    pub(crate) fn runs(&self) -> BTreeMap<String, RunId> {
        let mut runs = BTreeMap::new();
        for record in &self.log {
            if let RuntimeRecordV1::RunStarted { message, .. } = record {
                if message.message_type != TASK {
                    continue;
                }
                if let Some(task) = message.payload.get("task").and_then(Value::as_str) {
                    runs.entry(task.to_owned())
                        .or_insert_with(|| message.run_id.clone());
                }
            }
        }
        runs
    }

    /// What each task was sent as: the message its run began with, by
    /// the task's name.
    pub(crate) fn sent(&self) -> BTreeMap<String, Value> {
        let mut sent = BTreeMap::new();
        for record in &self.log {
            if let RuntimeRecordV1::RunStarted { message, .. } = record {
                if message.message_type != TASK {
                    continue;
                }
                if let Some(task) = message.payload.get("task").and_then(Value::as_str) {
                    sent.entry(task.to_owned())
                        .or_insert_with(|| message.payload.clone());
                }
            }
        }
        sent
    }

    fn ended(&self, run: &RunId) -> bool {
        self.model
            .run_status(run)
            .is_some_and(RunStatus::is_terminal)
    }

    /// The judge's score for a run, if it has one.
    fn score(&self, run: &RunId) -> Option<&Score> {
        score_of(self.model.scores(), run)
    }

    /// Whether every one of `tasks` has been sent, has ended, and has
    /// been scored.
    fn finished(&self, tasks: &StoreTasks<'_>) -> bool {
        let runs = self.runs();
        tasks.asked.iter().all(|asked| {
            runs.get(&asked.sent)
                .is_some_and(|run| self.ended(run) && self.score(run).is_some())
        })
    }

    /// The nodes that are collectors, as the store's structure has
    /// them.
    fn collectors(&self) -> BTreeSet<&str> {
        self.model
            .structure()
            .nodes
            .values()
            .filter(|node| node.component == COLLECTOR)
            .map(|node| node.id.as_str())
            .collect()
    }
}

/// The prompt a run's task was put as: what the message that began the
/// run says.
pub(crate) fn prompt_of<'a>(log: &'a [RuntimeRecordV1], run: &RunId) -> Option<&'a str> {
    log.iter().find_map(|record| match record {
        RuntimeRecordV1::RunStarted { message, .. }
            if message.run_id == *run && message.message_type == TASK =>
        {
            message.payload.get("prompt").and_then(Value::as_str)
        }
        _ => None,
    })
}

/// The set a task is of, and its own name within it.
pub(crate) fn set_and_own(task: &str) -> (&str, &str) {
    task.split_once('/').unwrap_or(("", task))
}

fn score_of<'a>(scores: &'a [Score], run: &RunId) -> Option<&'a Score> {
    scores.iter().find(|score| {
        score.subject == ScoreSubject::Run(run.clone())
            && matches!(&score.judge, Judge::Host { label } if label == JUDGE_LABEL)
    })
}

/// The outcome of a run that has ended: the one a collector took, and
/// the last of them if it took several. An outcome that a node passed
/// on to another, as a solver's draft is passed to a reviewer, is not
/// the run's.
///
/// A run that ended well with none is a call that gave no answer. A
/// run that ended otherwise than well is not to be read here: see
/// [`EndedOtherwise`].
pub(crate) fn outcome_of(read: &Read, run: &RunId) -> Outcome {
    final_outcome(read, run).map_or_else(
        || Outcome::NoAnswer {
            kind: "no_outcome".to_owned(),
            error: format!(
                "the run ended {:?} with no outcome",
                read.model.run_status(run)
            ),
        },
        |recorded| recorded.outcome,
    )
}

/// The outcome a collector took last in a run, with where it is in the
/// log.
/// How a run ended, where it ended otherwise than well.
///
/// **A store in which a task's run ended otherwise than well gives no
/// scores and no results**, by Bukola's ruling on point 391. A run
/// ends as failed where a handler failed, or where the kernel gave up
/// a send that had waited too long for room. It ends as cancelled or
/// stopped where it was not let finish, as dropped where a branch left
/// it behind, and as indeterminate where it is not known what a call
/// of it did. Such a run holds no outcome, and that is also what a run
/// leaves that ended well with no answer: read as one, a failed run
/// would be counted as a task the model failed.
///
/// Such a store is not mended. It is kept, and the run is made again in
/// another.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct EndedOtherwise(pub(crate) RunStatus);

impl EndedOtherwise {
    /// A status, if it is one of a run that ended otherwise than well.
    /// Nothing for a run that succeeded, and nothing for one that has
    /// not ended.
    fn of_status(status: RunStatus) -> Option<Self> {
        (status.is_terminal() && status != RunStatus::Succeeded).then_some(Self(status))
    }

    /// How `run` ended, if it ended otherwise than well.
    pub(crate) fn of(model: &Model, run: &RunId) -> Option<Self> {
        model.run_status(run).and_then(Self::of_status)
    }

    /// The refusal of a store that holds such a run for a task.
    pub(crate) fn refused(self, store: &str, task: &str) -> RunError {
        RunError::Plan(format!(
            "store `{store}` holds `{task}` with a run that ended as {:?}, and not as one that finished: what it would have answered is not known; a store with such a task gives no scores and no results",
            self.0
        ))
    }
}

fn final_outcome(read: &Read, run: &RunId) -> Option<crate::outcome::Recorded> {
    let collectors = read.collectors();
    outcomes_of(&read.log, run)
        .into_iter()
        .rfind(|recorded| collectors.contains(recorded.to.as_str()))
}

/// The solver of a recorded store that nodes are to be added after.
fn recorded_solver<'a>(read: &'a Read, store: &str) -> Result<&'a NodeSpec, RunError> {
    read.model
        .structure()
        .nodes
        .get(SOLVER_NODE)
        .ok_or_else(|| {
            RunError::Plan(format!(
                "recorded store `{store}` has no node `{SOLVER_NODE}` to add nodes after"
            ))
        })
}

impl Runner {
    /// A runner for `plan`, which keeps its stores and writes its files
    /// under `out`.
    #[must_use]
    pub fn new(plan: Plan, out: impl Into<PathBuf>) -> Self {
        Self {
            plan,
            out: out.into(),
            stores: None,
            recorded: None,
            judge: CodeJudge::new(),
            patience: Duration::from_secs(24 * 60 * 60),
        }
    }

    /// Keep the experiment's stores in `dir`, and not under the
    /// directory its files are written to.
    #[must_use]
    pub fn with_stores(mut self, dir: impl Into<PathBuf>) -> Self {
        self.stores = Some(dir.into());
        self
    }

    /// Where the experiment's stores are kept.
    #[must_use]
    pub fn stores_dir(&self) -> PathBuf {
        self.stores.clone().unwrap_or_else(|| self.out.join(STORES))
    }

    /// Look for the recorded stores of other experiments under `dir`:
    /// those of experiment `e` in `dir/e`. Unless this is said, they
    /// are looked for beside this experiment's own stores.
    #[must_use]
    pub fn with_recorded(mut self, dir: impl Into<PathBuf>) -> Self {
        self.recorded = Some(dir.into());
        self
    }

    /// Where the recorded stores of experiment `name` are.
    fn recorded_dir(&self, name: &str) -> PathBuf {
        match &self.recorded {
            Some(dir) => dir.join(safe(name)),
            None => self.stores_dir().parent().map_or_else(
                || PathBuf::from(safe(name)),
                |beside| beside.join(safe(name)),
            ),
        }
    }

    #[must_use]
    pub fn with_judge(mut self, judge: CodeJudge) -> Self {
        self.judge = judge;
        self
    }

    /// How long a store may be at work before the runner gives up on it.
    #[must_use]
    pub fn with_patience(mut self, patience: Duration) -> Self {
        self.patience = patience;
        self
    }

    fn store_root(&self, store: &str) -> PathBuf {
        self.stores_dir().join(store)
    }

    fn beside(&self, store: &str) -> PathBuf {
        self.stores_dir().join(format!("{store}.lab.json"))
    }

    /// The stores this plan needs, in the order they are made.
    fn stores(&self) -> Result<Vec<StorePlan>, RunError> {
        let plan = &self.plan;
        if plan.models.is_empty() {
            return Err(RunError::Plan("it names no model".into()));
        }
        let mut names = BTreeSet::new();
        for model in &plan.models {
            if !names.insert(&model.name) {
                return Err(RunError::Plan(format!(
                    "it names model `{}` twice",
                    model.name
                )));
            }
        }
        let takes_a_structure = matches!(
            plan.experiment,
            Experiment::Structure { .. }
                | Experiment::AddNodes { .. }
                | Experiment::RecordedAnswers { .. }
        );
        if plan.structure.is_some() && !takes_a_structure {
            return Err(RunError::Plan(
                "it states a structure, and its experiment is of a solver alone".into(),
            ));
        }
        if !plan.recorded_as.is_empty() && !matches!(plan.experiment, Experiment::AddNodes { .. }) {
            return Err(RunError::Plan(
                "it says how a recorded store knows its tasks, and adds nodes to none".into(),
            ));
        }
        let solo = |model: &ModelSpec| StructureSpec::Solo {
            solver: SolverSpec::plain(model.name.clone()),
        };
        let stated = || {
            plan.structure.clone().ok_or_else(|| {
                RunError::Plan("its experiment takes a structure, and it states none".into())
            })
        };
        match &plan.experiment {
            Experiment::EachModelAlone { same_offset_again } => Ok(plan
                .models
                .iter()
                .enumerate()
                .flat_map(|(at, model)| {
                    let name = format!("model-{at}-{}", safe(&model.name));
                    let again = same_offset_again.then(|| StorePlan {
                        name: format!("{name}-same-offset"),
                        spec: solo(model),
                        bare: true,
                        offset: plan.offset,
                        branch: Some(BranchOf {
                            parent: name.clone(),
                            recorded: None,
                            label: "same offset".to_owned(),
                            reuse: false,
                        }),
                    });
                    let first = StorePlan {
                        name,
                        spec: solo(model),
                        bare: true,
                        offset: plan.offset,
                        branch: None,
                    };
                    std::iter::once(first).chain(again)
                })
                .collect()),
            Experiment::Repeats {
                repeats,
                same_offset_again,
            } => {
                if plan.models.len() != 1 {
                    return Err(RunError::Plan(
                        "repeats are of one structure, and so of one model".into(),
                    ));
                }
                if *repeats == 0 {
                    return Err(RunError::Plan("it asks for no repeat at all".into()));
                }
                Ok(self.under_offsets(&solo(&plan.models[0]), true, *repeats, *same_offset_again))
            }
            Experiment::Structure {
                offsets,
                same_offset_again,
            } => {
                if *offsets == 0 {
                    return Err(RunError::Plan("it asks for no offset at all".into()));
                }
                Ok(self.under_offsets(&stated()?, false, *offsets, *same_offset_again))
            }
            Experiment::AddNodes { to, stores } => self.grown(&stated()?, to, stores),
            Experiment::RecordedAnswers { of, .. } => {
                let spec = stated()?;
                if !spec.begins_with_a_desk() {
                    return Err(ShapeError::NoDeskToHandIn.into());
                }
                let solvers = spec.solvers().len();
                if solvers != of.len() {
                    return Err(ShapeError::NotOneForEachSolver {
                        solvers,
                        handed_in: of.len(),
                    }
                    .into());
                }
                if of.iter().all(|of| of.left_out) {
                    return Err(RunError::Plan(
                        "it leaves out every recorded store: no answer would be handed in".into(),
                    ));
                }
                Ok(vec![StorePlan {
                    name: "first".to_owned(),
                    spec,
                    bare: false,
                    offset: plan.offset,
                    branch: None,
                }])
            }
        }
    }

    /// The recorded stores a plan's solvers' answers are handed in
    /// from, read: one for each solver of the structure, in their
    /// order. None unless that is the plan's experiment.
    ///
    /// Each must be a solver and a collector and nothing else, whose
    /// solver asked the model the structure names for that solver,
    /// under the plan's own prompt and settings: what is handed in is
    /// then what that solver of this plan would have been answered.
    fn handed_in(&self, spec: &StructureSpec) -> Result<Vec<HandedIn>, RunError> {
        let Experiment::RecordedAnswers { of, .. } = &self.plan.experiment else {
            return Ok(Vec::new());
        };
        let prompt = self.plan.prompt.prompt()?;
        let versions = [
            prompt.version(),
            crate::solver::carrying_version(&prompt, None),
        ];
        let mut handed_in = Vec::new();
        for ((node, solver), of) in spec.solvers().into_iter().zip(of) {
            let dir = self.recorded_dir(&of.experiment).join(&of.store);
            let refuse = |why: String| {
                RunError::Plan(format!(
                    "the answers of `{node}` cannot be handed in from store `{}` of `{}`: {why}",
                    of.store, of.experiment
                ))
            };
            let read = Read::of(&dir)?
                .ok_or_else(|| refuse(format!("no store is at `{}`", dir.display())))?;
            let structure = read.model.structure();
            let asked = structure
                .nodes
                .get(SOLVER_NODE)
                .filter(|_| structure.nodes.len() == 2 && read.collectors().len() == 1)
                .ok_or_else(|| {
                    refuse("it is not a solver and a collector and nothing else".to_owned())
                })?;
            let props: SolverProps = serde_json::from_value(asked.props.clone())
                .map_err(|error| refuse(format!("its solver's props cannot be read: {error}")))?;
            let model = self.model_spec(&solver.model)?.identity();
            if props.model != model {
                return Err(refuse(format!(
                    "it put its tasks to `{}`, and the structure's `{node}` is `{model}`",
                    props.model
                )));
            }
            if props.settings != self.plan.settings {
                return Err(refuse(
                    "its solver was asked under other settings than this plan's".to_owned(),
                ));
            }
            if !versions.contains(&asked.version) {
                return Err(refuse(format!(
                    "its solver is under prompt version `{}`, which is not this plan's prompt",
                    asked.version
                )));
            }
            let runs = read.runs();
            handed_in.push(HandedIn {
                node,
                left_out: of.left_out,
                experiment: of.experiment.clone(),
                store: of.store.clone(),
                dir,
                read,
                runs,
            });
        }
        Ok(handed_in)
    }

    /// The models a store's nodes ask, each once. A solver whose
    /// answers are handed in asks none.
    fn models_asked(&self, store: &StorePlan) -> BTreeSet<String> {
        let handed_in: BTreeSet<String> = match self.plan.experiment {
            Experiment::RecordedAnswers { .. } => store
                .spec
                .solvers()
                .into_iter()
                .map(|(node, _)| node)
                .collect(),
            _ => BTreeSet::new(),
        };
        store
            .spec
            .models()
            .into_iter()
            .filter(|(node, _)| !handed_in.contains(node))
            .map(|(_, model)| model)
            .collect()
    }

    /// One structure under `count` offsets in all: the plan's own in a
    /// store, each later one in a branch of it, and, if asked, the
    /// plan's own once more with every call made again.
    fn under_offsets(
        &self,
        spec: &StructureSpec,
        bare: bool,
        count: u32,
        same_offset_again: bool,
    ) -> Vec<StorePlan> {
        let offset = self.plan.offset;
        let first = "first".to_owned();
        let branch = |label: &str, reuse: bool| {
            Some(BranchOf {
                parent: first.clone(),
                recorded: None,
                label: label.to_owned(),
                reuse,
            })
        };
        let mut stores = vec![StorePlan {
            name: first.clone(),
            spec: spec.clone(),
            bare,
            offset,
            branch: None,
        }];
        stores.extend((1..count).map(|at| StorePlan {
            name: format!("repeat-{at}"),
            spec: spec.clone(),
            bare,
            offset: offset + u64::from(at),
            branch: branch("repeat", true),
        }));
        if same_offset_again {
            stores.push(StorePlan {
                name: "same-offset".to_owned(),
                spec: spec.clone(),
                bare,
                offset,
                branch: branch("same offset", false),
            });
        }
        stores
    }

    /// The plan's structure grown from recorded stores of experiment
    /// `to`: a store for each, of the recorded one's name, with the
    /// recorded solver's model for its solver, under the recorded
    /// store's offset.
    fn grown(
        &self,
        spec: &StructureSpec,
        to: &str,
        named: &[String],
    ) -> Result<Vec<StorePlan>, RunError> {
        let dir = self.recorded_dir(to);
        let none_there = || {
            RunError::Plan(format!(
                "the recorded stores of `{to}` are looked for in `{}`, and none is there",
                dir.display()
            ))
        };
        let mut found: Vec<String> = std::fs::read_dir(&dir)
            .map_err(|_| none_there())?
            .filter_map(Result::ok)
            .filter(|entry| entry.path().is_dir())
            .filter_map(|entry| entry.file_name().into_string().ok())
            .collect();
        found.sort();
        let chosen: Vec<String> = if named.is_empty() {
            found
        } else {
            named.to_vec()
        };
        let mut stores = Vec::new();
        for name in chosen {
            let no_store = || RunError::Plan(format!("`{to}` has no recorded store `{name}`"));
            let Some(read) = Read::of(&dir.join(&name))? else {
                if named.is_empty() {
                    continue;
                }
                return Err(no_store());
            };
            let asked = recorded_solver(&read, &name)?;
            let props: SolverProps =
                serde_json::from_value(asked.props.clone()).map_err(|error| {
                    RunError::Plan(format!(
                        "recorded store `{name}` has a solver whose props cannot be read: {error}"
                    ))
                })?;
            let model = self
                .plan
                .models
                .iter()
                .find(|model| model.identity() == props.model)
                .ok_or_else(|| {
                    RunError::Plan(format!(
                        "recorded store `{name}` put its tasks to `{}`, which is none of this plan's models",
                        props.model
                    ))
                })?;
            let spec = spec.with_solver_model(&model.name).ok_or_else(|| {
                RunError::Plan(
                    "nodes are added after the one solver of a recorded store, and the structure has several".into(),
                )
            })?;
            let beside: Beside =
                read_json(&dir.join(format!("{name}.lab.json")))?.ok_or_else(|| {
                    RunError::Plan(format!(
                        "recorded store `{name}` has no offset written beside it"
                    ))
                })?;
            stores.push(StorePlan {
                name: name.clone(),
                spec,
                bare: false,
                offset: beside.offset,
                branch: Some(BranchOf {
                    parent: name,
                    recorded: Some(dir.clone()),
                    label: "nodes added".to_owned(),
                    reuse: true,
                }),
            });
        }
        if stores.is_empty() {
            return Err(none_there());
        }
        Ok(stores)
    }

    /// Everything of the plan that a structure is built from.
    fn parts(&self, sets: &[TaskSet]) -> Result<Parts, RunError> {
        let plan = &self.plan;
        let role =
            |spec: &Option<PromptSpec>, slots: &[&str]| -> Result<Option<Prompt>, RunError> {
                let Some(spec) = spec else {
                    return Ok(None);
                };
                let prompt = Prompt::with_slots(spec.label.clone(), spec.user.clone(), slots)?;
                Ok(Some(match &spec.system {
                    Some(system) => prompt.with_system(system.clone()),
                    None => prompt,
                }))
            };
        let images: BTreeSet<&str> = sets.iter().map(|set| set.image.as_str()).collect();
        Ok(Parts {
            models: plan
                .models
                .iter()
                .map(|model| {
                    (
                        model.name.clone(),
                        ModelRoom {
                            identity: model.identity(),
                            thinking: model.thinking.clone(),
                        },
                    )
                })
                .collect(),
            prompt: plan.prompt.prompt()?,
            plan_first: role(&plan.prompts.plan_first, &[TASK_SLOT])?,
            second_try: role(
                &plan.prompts.second_try,
                &[TASK_SLOT, DRAFT_SLOT, ERROR_SLOT],
            )?,
            reviewer: plan
                .prompts
                .reviewer
                .as_ref()
                .map(|spec| {
                    review_prompt(
                        spec.label.clone(),
                        spec.system.as_deref(),
                        spec.user.clone(),
                    )
                    .map(|prompt| (prompt, spec.verdict))
                })
                .transpose()?,
            selector: plan
                .prompts
                .selector
                .as_ref()
                .map(|spec| {
                    SelectorPrompt::new(
                        spec.label.clone(),
                        spec.system.as_deref(),
                        spec.user.clone(),
                        spec.each.clone(),
                    )
                    .map(|prompt| prompt.reading(spec.choice))
                })
                .transpose()?,
            settings: plan.settings.clone(),
            plan_cap: plan.more_room.and_then(|room| room.plan),
            think_cap: plan.more_room.and_then(|room| room.think),
            attempts: plan.attempts,
            retry_wait_ms: plan.retry_wait_ms,
            call_limit_ms: plan.call_limit_ms,
            // A gate checks in one image: the task sets' own, where
            // they all name the same.
            gate_image: match images.len() {
                1 => images.first().map(|image| (*image).to_owned()),
                _ => None,
            },
        })
    }

    /// The structure of a store. `recorded` is the solver of the
    /// recorded store it is grown from, if it is grown from one.
    fn shape(
        &self,
        store: &StorePlan,
        parts: &Parts,
        sets: &[TaskSet],
        recorded: Option<&NodeSpec>,
    ) -> Result<Structure, RunError> {
        if store.bare {
            return Ok(parts.bare(store.model())?);
        }
        if store.spec.checks_by_code() && parts.gate_image.is_none() {
            let images: BTreeSet<&str> = sets.iter().map(|set| set.image.as_str()).collect();
            return Err(ShapeError::NotOneImage(images.len()).into());
        }
        if let Experiment::RecordedAnswers { of, answers } = &self.plan.experiment {
            // Each solver's place is taken by a node that says where
            // its answers were recorded, by which model, and how they
            // are handed in.
            let handed_in = store
                .spec
                .solvers()
                .into_iter()
                .zip(of)
                .map(|((_, solver), of)| {
                    Ok(RecordedProps {
                        experiment: of.experiment.clone(),
                        store: of.store.clone(),
                        model: self.model_spec(&solver.model)?.identity(),
                        answers: *answers,
                        left_out: of.left_out,
                    })
                })
                .collect::<Result<Vec<_>, RunError>>()?;
            return Ok(parts.build_handed_in(&store.spec, &handed_in)?);
        }
        Ok(parts.build(&store.spec, recorded)?)
    }

    fn call_limit(&self) -> Duration {
        Duration::from_millis(self.plan.call_limit_ms)
    }

    fn model_spec(&self, name: &str) -> Result<&ModelSpec, RunError> {
        self.plan
            .models
            .iter()
            .find(|model| model.name == name)
            .ok_or_else(|| ShapeError::NoSuchModel(name.to_owned()).into())
    }

    /// The adapters of a store: one for every model its nodes ask, with
    /// the one limit on calls in flight, and the gate's.
    fn adapters(&self, store: &StorePlan) -> Result<EffectAdapterRegistry, RunError> {
        let mut adapter = ModelAdapter::new(InFlight::new(self.plan.in_flight));
        for name in self.models_asked(store) {
            let spec = self.model_spec(&name)?;
            // An Ollama server is asked, after each call, what context
            // it ran the model with. No other runtime can be.
            adapter = if spec.runtime == OLLAMA {
                adapter.with_ollama_model(spec.identity(), &spec.base_url)?
            } else {
                adapter.with_model(spec.identity(), &spec.base_url)?
            };
        }
        let mut registry = EffectAdapterRegistry::default();
        registry.register(MODEL, Arc::new(adapter));
        // A gate's check holds no place among the calls in flight: it
        // is no call to a model.
        registry.register(
            GATE_ADAPTER,
            Arc::new(GateAdapter::with_judge(self.judge.clone())),
        );
        Ok(registry)
    }

    /// The tasks of a store. For one grown from a recorded store, a
    /// task is taken up only if that store was sent it, under the name
    /// the plan says it knows it by, in the same words.
    fn tasks_of<'a>(
        &self,
        store: &StorePlan,
        sets: &'a [TaskSet],
    ) -> Result<StoreTasks<'a>, RunError> {
        let recorded = match &store.branch {
            Some(BranchOf {
                recorded: Some(dir),
                parent,
                ..
            }) => Some(Read::of(&dir.join(parent))?.ok_or_else(|| {
                RunError::Plan(format!(
                    "recorded store `{parent}` is not there to add nodes to"
                ))
            })?),
            _ => None,
        };
        let recorded = recorded.as_ref().map(|read| (read, read.runs()));
        let mut tasks = StoreTasks::default();
        let handed_in = self.handed_in(&store.spec)?;
        let handed_in_as = match &self.plan.experiment {
            Experiment::RecordedAnswers { answers, .. } => *answers,
            _ => HandedInAs::AsRecorded,
        };
        for set in sets {
            for task in &set.tasks {
                if !handed_in.is_empty() {
                    // A task is taken up only if every one of the
                    // recorded stores was sent it, in the same words,
                    // and its run there has ended.
                    let why_not =
                        handed_in
                            .iter()
                            .find_map(|handed| match handed.runs.get(&task.name) {
                                None => Some("not_in_a_recorded_store"),
                                Some(run)
                                    if prompt_of(&handed.read.log, run)
                                        != Some(task.prompt.as_str()) =>
                                {
                                    Some("another_prompt")
                                }
                                Some(run) if !handed.read.ended(run) => {
                                    Some("not_ended_in_a_recorded_store")
                                }
                                Some(_) => None,
                            });
                    match why_not {
                        Some(why) => tasks
                            .left_out
                            .entry(why)
                            .or_default()
                            .push(task.name.clone()),
                        None => tasks.asked.push(Asked {
                            set,
                            task,
                            sent: task.name.clone(),
                            recorded: Some(
                                handed_in
                                    .iter()
                                    .map(|handed| {
                                        let run = &handed.runs[&task.name];
                                        (
                                            handed.node.clone(),
                                            what_is_handed_in(handed, run, handed_in_as),
                                        )
                                    })
                                    .collect::<serde_json::Map<String, Value>>()
                                    .into(),
                            ),
                        }),
                    }
                    continue;
                }
                let Some((read, runs)) = &recorded else {
                    tasks.asked.push(Asked {
                        set,
                        task,
                        sent: task.name.clone(),
                        recorded: None,
                    });
                    continue;
                };
                let sent = match self.plan.recorded_as.get(&set.name) {
                    Some(known_as) => format!("{known_as}/{}", set_and_own(&task.name).1),
                    None => task.name.clone(),
                };
                let why_not = match runs.get(&sent) {
                    None => Some("not_in_the_recorded_store"),
                    Some(run) if prompt_of(&read.log, run) != Some(task.prompt.as_str()) => {
                        Some("another_prompt")
                    }
                    Some(_) => None,
                };
                match why_not {
                    Some(why) => tasks
                        .left_out
                        .entry(why)
                        .or_default()
                        .push(task.name.clone()),
                    None => {
                        // A run of the recorded store is one task's.
                        if let Some(other) = tasks.asked.iter().find(|asked| asked.sent == sent) {
                            return Err(RunError::Plan(format!(
                                "tasks `{}` and `{}` are both the recorded store's `{sent}`; a recorded run is judged as one task",
                                other.task.name, task.name
                            )));
                        }
                        tasks.asked.push(Asked {
                            set,
                            task,
                            sent,
                            recorded: None,
                        });
                    }
                }
            }
        }
        Ok(tasks)
    }

    /// Carry the experiment out, or carry on with it, and write its
    /// results and its manifest.
    pub fn run(&self) -> Result<Report, RunError> {
        let sets = self.task_sets()?;
        let parts = self.parts(&sets)?;
        let stores = self.stores()?;
        // Whatever of the plan cannot be built is found before anything
        // is made or sent. A store grown from a recorded one is built
        // around that store's own solver, and has to be one that the
        // recorded structure can be grown into under the prompt its
        // solver was asked under.
        for store in &stores {
            match &store.branch {
                Some(BranchOf {
                    recorded: Some(dir),
                    parent,
                    ..
                }) => {
                    let read = Read::of(&dir.join(parent))?.ok_or_else(|| {
                        RunError::Plan(format!(
                            "recorded store `{parent}` is not there to add nodes to"
                        ))
                    })?;
                    let solver = recorded_solver(&read, parent)?;
                    let wanted = self.shape(store, &parts, &sets, Some(solver))?;
                    Self::same_prompt(solver, &wanted, &parts, parent)?;
                    growth(read.model.structure(), &wanted)?;
                }
                _ => {
                    self.shape(store, &parts, &sets, None)?;
                    // Recorded stores that answers are to be handed in
                    // from are read, and must be what the plan says.
                    self.handed_in(&store.spec)?;
                }
            }
        }
        let stores_dir = self.stores_dir();
        if let Some(home) = std::env::var_os("HOME") {
            if let Some(folder) = synced_folder(&stores_dir, Path::new(&home)) {
                return Err(RunError::Synced {
                    dir: stores_dir,
                    folder,
                });
            }
        }
        std::fs::create_dir_all(&self.out).map_err(io(&self.out))?;
        std::fs::create_dir_all(&stores_dir).map_err(io(&stores_dir))?;

        let setup_path = self.out.join(SETUP);
        let mut setup: Setup = read_json(&setup_path)?.unwrap_or_default();
        let mut looked = false;
        let (mut sent, mut judged) = (0, 0);
        for store in &stores {
            let tasks = self.tasks_of(store, &sets)?;
            if store.spec.has_a_way_back() && tasks.asked.len() > MOST_TASKS_ON_A_WAY_BACK {
                return Err(RunError::Plan(format!(
                    "a structure in which a draft can be handed back has room for {MOST_TASKS_ON_A_WAY_BACK} tasks in a store, and store `{}` would hold {}",
                    store.name,
                    tasks.asked.len()
                )));
            }
            self.keep_offset(store)?;
            let root = self.store_root(&store.name);
            if Read::of(&root)?.is_some_and(|read| read.finished(&tasks)) {
                continue;
            }
            // There is work to do. What this machine and this code are
            // is read once, before the first of it.
            if !looked {
                self.look(&mut setup, &sets)?;
                write_whole(
                    &setup_path,
                    &serde_json::to_value(&setup).expect("valid JSON"),
                )?;
                looked = true;
            }
            for model in self.models_asked(store) {
                self.ask_runtime(&mut setup, store, &model)?;
            }
            write_whole(
                &setup_path,
                &serde_json::to_value(&setup).expect("valid JSON"),
            )?;
            let did = self.work(store, &parts, &sets, &tasks)?;
            sent += did.0;
            judged += did.1;
        }

        let results = self.out.join(RESULTS);
        let manifest = self.out.join(MANIFEST);
        write_whole(&results, &self.results(&stores, &sets)?)?;
        write_whole(&manifest, &self.manifest(&stores, &parts, &sets, &setup)?)?;
        Ok(Report {
            results,
            manifest,
            sent,
            judged,
            stores: stores.into_iter().map(|store| store.name).collect(),
        })
    }

    fn task_sets(&self) -> Result<Vec<TaskSet>, RunError> {
        let mut sets = self
            .plan
            .task_sets
            .iter()
            .map(|dir| TaskSet::load(dir))
            .collect::<Result<Vec<_>, _>>()?;
        sets.sort_by(|one, other| one.name.cmp(&other.name));
        if let Some(only) = &self.plan.only_tasks {
            // A fixed part of the sets' tasks, by name. A name that is
            // no task of any set is a mistake in the plan, and is not
            // passed over.
            let wanted: BTreeSet<&str> = only.iter().map(String::as_str).collect();
            let have: BTreeSet<&str> = sets
                .iter()
                .flat_map(|set| &set.tasks)
                .map(|task| task.name.as_str())
                .collect();
            if let Some(unknown) = wanted.difference(&have).next() {
                return Err(RunError::Plan(format!(
                    "it asks for task `{unknown}` alone with others, and no set of its has such a task"
                )));
            }
            if wanted.is_empty() {
                return Err(RunError::Plan("it asks for no task at all".into()));
            }
            for set in &mut sets {
                set.tasks.retain(|task| wanted.contains(task.name.as_str()));
            }
            sets.retain(|set| !set.tasks.is_empty());
        }
        if let Some(first) = self.plan.first_tasks {
            if first == 0 {
                return Err(RunError::Plan(
                    "it asks for none of each set's tasks".into(),
                ));
            }
            for set in &mut sets {
                set.tasks.truncate(first);
            }
        }
        if sets.is_empty() {
            return Err(RunError::Plan("it names no task set".into()));
        }
        if let Some(pair) = sets.windows(2).find(|pair| pair[0].name == pair[1].name) {
            return Err(RunError::Plan(format!(
                "two of its task sets are called `{}`",
                pair[0].name
            )));
        }
        Ok(sets)
    }

    /// A store keeps the offset it was made under. The offset is in a
    /// file beside the store, written before the store is made.
    fn keep_offset(&self, store: &StorePlan) -> Result<(), RunError> {
        let path = self.beside(&store.name);
        match read_json::<Beside>(&path)? {
            Some(beside) if beside.offset != store.offset => Err(RunError::AnotherOffset {
                store: store.name.clone(),
                made_under: beside.offset,
                asked: store.offset,
            }),
            Some(_) => Ok(()),
            None => write_whole(
                &path,
                &serde_json::to_value(Beside {
                    offset: store.offset,
                })
                .expect("valid JSON"),
            ),
        }
    }

    /// Read what this code is and what the judge will run in.
    fn look(&self, setup: &mut Setup, sets: &[TaskSet]) -> Result<(), RunError> {
        let code = code_version();
        if setup.code.last() != Some(&code) {
            setup.code.push(code);
        }
        let version = self.judge.ready()?;
        setup.judge = Some(json!({ "runtime": "docker", "version": version }));
        for set in sets {
            setup
                .images
                .insert(set.image.clone(), self.judge.image_id(&set.image)?);
        }
        Ok(())
    }

    /// Record a model's runtime and its version. An Ollama server is
    /// asked for its version and for the model's digest, and a version
    /// or a digest other than the one the plan names stops the run, as
    /// does a plan that names no version. It is asked too what the
    /// model is defined as, and that is recorded.
    ///
    /// Where a solver of the store is allowed to think and asks this
    /// model, what an Ollama server says the model can do is looked at:
    /// a model the server does not list as able to think stops the run.
    fn ask_runtime(
        &self,
        setup: &mut Setup,
        store: &StorePlan,
        model: &str,
    ) -> Result<(), RunError> {
        let spec = self.model_spec(model)?;
        let mut said = json!({
            "runtime": spec.runtime,
            "version": spec.runtime_version,
        });
        if spec.runtime == OLLAMA {
            let endpoint = Endpoint::parse(&spec.base_url)?;
            let failed = |why: String| RunError::Runtime {
                endpoint: endpoint.to_string(),
                why,
            };
            let runtime = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .map_err(|error| failed(error.to_string()))?;
            let asked = |path: &str| -> Result<Value, RunError> {
                let reply = runtime
                    .block_on(async {
                        tokio::time::timeout(Duration::from_secs(30), get_at_root(&endpoint, path))
                            .await
                    })
                    .map_err(|_| failed(format!("no answer to `{path}` in thirty seconds")))?
                    .map_err(|error| failed(error.to_string()))?;
                if reply.status != 200 {
                    return Err(failed(format!("`{path}` answered {}", reply.status)));
                }
                serde_json::from_slice(&reply.body).map_err(|error| failed(error.to_string()))
            };
            // The server's own version, and whether it is the plan's.
            // Nothing is asked of a model under another.
            let Some(found) = asked("/api/version")?["version"]
                .as_str()
                .map(str::to_owned)
            else {
                return Err(failed("`/api/version` gave no version".to_owned()));
            };
            match &spec.runtime_version {
                Some(named) if *named == found => {}
                Some(named) => {
                    return Err(RunError::AnotherVersion {
                        endpoint: endpoint.to_string(),
                        model: spec.name.clone(),
                        named: named.clone(),
                        found,
                    });
                }
                None => {
                    return Err(RunError::NoVersionNamed {
                        endpoint: endpoint.to_string(),
                        model: spec.name.clone(),
                        found,
                    });
                }
            }
            said["version"] = json!(found);
            let tags = asked("/api/tags")?;
            let found = tags["models"]
                .as_array()
                .into_iter()
                .flatten()
                .find(|listed| listed["name"] == spec.name.as_str())
                .and_then(|listed| listed["digest"].as_str())
                .map(str::to_owned);
            let plain = |digest: &str| digest.trim_start_matches("sha256:").to_owned();
            match (&spec.digest, &found) {
                (Some(named), Some(found)) if plain(named) != plain(found) => {
                    return Err(RunError::AnotherModel {
                        endpoint: endpoint.to_string(),
                        model: spec.name.clone(),
                        named: named.clone(),
                        found: found.clone(),
                    });
                }
                (_, None) => {
                    return Err(RunError::Runtime {
                        endpoint: endpoint.to_string(),
                        why: format!("it has no model `{}`", spec.name),
                    });
                }
                _ => {}
            }
            said["digest_found"] = json!(found);
            // What the model is defined as in this runtime: the
            // settings a request has no word for, such as `top_k`,
            // stand as the definition has them.
            said["definition"] = runtime
                .block_on(definition(&endpoint, &spec.name))
                .map_err(failed)?;
            // A solver that is allowed to think asks this of a model
            // that can. Where the server says what a model can do, a
            // model it does not list as able to think is not asked to.
            let is_to_think =
                store.spec.solvers().iter().any(|(_, solver)| {
                    solver.room == Some(Room::Think) && solver.model == spec.name
                });
            let can_think = said["definition"]["capabilities"]
                .as_array()
                .is_some_and(|can| can.iter().any(|one| one == "thinking"));
            if is_to_think && !can_think {
                return Err(RunError::Plan(format!(
                    "a solver that asks model `{}` is allowed to think, and the runtime at {endpoint} does not list the model as able to think",
                    spec.name
                )));
            }
        }
        setup.runtimes.insert(spec.name.clone(), said);
        Ok(())
    }

    /// Do what is left to do in one store. Gives how many tasks were
    /// sent and how many runs were judged.
    fn work(
        &self,
        store: &StorePlan,
        parts: &Parts,
        sets: &[TaskSet],
        tasks: &StoreTasks<'_>,
    ) -> Result<(usize, usize), RunError> {
        let root = self.store_root(&store.name);
        let config = KernelConfig::new(&root);
        let components = parts.components(store.offset);
        let adapters = self.adapters(store)?;
        let entry = store.spec.entry();
        let began = Instant::now();
        let still_at_work = || RunError::StillAtWork {
            store: store.name.clone(),
            waited: began.elapsed(),
        };
        let mut sent = 0;

        let kernel = match &store.branch {
            None => {
                let kernel = if Read::of(&root)?.is_some() {
                    Kernel::recover(&config, components, adapters)?
                } else {
                    Kernel::create(
                        &config,
                        components,
                        adapters,
                        self.shape(store, parts, sets, None)?,
                    )?
                };
                // Send in what has not been sent. The kernel refuses the
                // host at a full node, and the runner asks again.
                let already = Read::of(&root)?.map(|read| read.runs()).unwrap_or_default();
                for asked in tasks
                    .asked
                    .iter()
                    .filter(|asked| !already.contains_key(&asked.sent))
                {
                    let mut message = json!({ "task": asked.sent, "prompt": asked.task.prompt });
                    if let Some(recorded) = &asked.recorded {
                        message[RECORDED_FIELD] = recorded.clone();
                    }
                    loop {
                        match kernel.send(entry, TASK, message.clone()) {
                            Ok(_) => break,
                            Err(SendError::Full(_)) if began.elapsed() < self.patience => {
                                kernel.wait_until(Duration::from_secs(1), |model| {
                                    model.no_room(entry).is_none()
                                });
                            }
                            Err(SendError::Full(_)) => return Err(still_at_work()),
                            Err(error) => return Err(error.into()),
                        }
                    }
                    sent += 1;
                }
                kernel
            }
            Some(branch) => {
                let parent = match &branch.recorded {
                    Some(dir) => dir.join(&branch.parent),
                    None => self.store_root(&branch.parent),
                };
                if Read::of(&root)?.is_none() {
                    // The parent's runs for the tasks, in the order they
                    // were sent.
                    let parent_read = Read::of(&parent)?.ok_or_else(|| {
                        RunError::Plan(format!(
                            "store `{}` is not there to branch from",
                            branch.parent
                        ))
                    })?;
                    let by_task = parent_read.runs();
                    let chosen: BTreeSet<&RunId> = tasks
                        .asked
                        .iter()
                        .filter_map(|asked| by_task.get(&asked.sent))
                        .collect();
                    let runs: Vec<RunId> = parent_read
                        .model
                        .known_runs()
                        .iter()
                        .filter(|run| chosen.contains(run))
                        .cloned()
                        .collect();
                    // A replay gives up when nothing has been written
                    // for its wait. A call may write nothing for as long
                    // as its limit, so the wait is longer than that.
                    let mut plan = BranchPlan::new(branch.label.clone(), runs)
                        .with_wait(self.call_limit() + Duration::from_secs(60));
                    if branch.recorded.is_some() {
                        // The nodes are added by the branch's changeset:
                        // what turns the recorded structure into the
                        // plan's, around the recorded solver.
                        let recorded = parent_read.model.structure();
                        let solver = recorded_solver(&parent_read, &branch.parent)?;
                        let wanted = self.shape(store, parts, sets, Some(solver))?;
                        Self::same_prompt(solver, &wanted, parts, &branch.parent)?;
                        plan = plan.with_changeset(growth(recorded, &wanted)?);
                    }
                    if !branch.reuse {
                        plan = plan.without_reuse();
                    }
                    Branch::create(&parent, &root, &plan)?;
                }
                let kernel = Branch::open(
                    &config,
                    &parent,
                    components,
                    adapters,
                    EffectAdapterRegistry::default(),
                )?;
                kernel.replay()?;
                kernel
            }
        };

        // Wait for every task's run to end.
        let all_ended = |model: &Model, log_runs: &BTreeMap<String, RunId>| {
            tasks.asked.iter().all(|asked| {
                log_runs
                    .get(&asked.sent)
                    .is_some_and(|run| model.run_status(run).is_some_and(RunStatus::is_terminal))
            })
        };
        loop {
            let runs = Read {
                log: kernel.log()?,
                model: read_model(&root).map_err(|error| RunError::Unreadable {
                    path: root.clone(),
                    why: error.to_string(),
                })?,
            }
            .runs();
            if kernel.wait_until(Duration::from_secs(1), |model| all_ended(model, &runs)) {
                break;
            }
            if began.elapsed() >= self.patience {
                return Err(still_at_work());
            }
        }

        // Judge what has ended and has no score yet.
        let log = kernel.log()?;
        let read = Read {
            log,
            model: read_model(&root).map_err(|error| RunError::Unreadable {
                path: root.clone(),
                why: error.to_string(),
            })?,
        };
        let runs = read.runs();
        // A store in which a task's run ended otherwise than well gives
        // no scores: every run is looked at before any is judged.
        for asked in &tasks.asked {
            let ended = runs
                .get(&asked.sent)
                .and_then(|run| EndedOtherwise::of(&read.model, run));
            if let Some(ended) = ended {
                return Err(ended.refused(&store.name, &asked.task.name));
            }
        }
        let mut judged = 0;
        for asked in &tasks.asked {
            let Some(run) = runs.get(&asked.sent) else {
                continue;
            };
            if score_of(&kernel.scores(), run).is_some() {
                continue;
            }
            let outcome = outcome_of(&read, run);
            self.judge
                .score(&kernel, run, &asked.set.image, asked.task, &outcome)?;
            judged += 1;
        }
        kernel.shutdown();
        Ok((sent, judged))
    }

    /// A recorded solver's answers are reused only if the solver on the
    /// branch asks under the prompt it asked under. So the solver the
    /// structure wants must be one of the same prompt as the recorded
    /// one, whichever revision each is, or nodes cannot be added.
    fn same_prompt(
        recorded: &NodeSpec,
        wanted: &Structure,
        parts: &Parts,
        store: &str,
    ) -> Result<(), RunError> {
        let of = |prompt: &Prompt| {
            [
                prompt.version(),
                crate::solver::carrying_version(prompt, None),
                crate::solver::carrying_version(prompt, parts.second_try.as_ref()),
            ]
        };
        let wanted = wanted
            .nodes
            .get(SOLVER_NODE)
            .map(|node| node.version.clone())
            .unwrap_or_default();
        let same = std::iter::once(&parts.prompt)
            .chain(&parts.plan_first)
            .map(of)
            .any(|versions| versions.contains(&recorded.version) && versions.contains(&wanted));
        if same {
            Ok(())
        } else {
            Err(RunError::Plan(format!(
                "recorded store `{store}` has a solver under prompt version `{}`, and the solver this plan's structure wants is under `{wanted}`, which is of another prompt; a recorded answer is reused only under the prompt it was asked for",
                recorded.version
            )))
        }
    }

    /// The results, worked out from the stores.
    fn results(&self, stores: &[StorePlan], sets: &[TaskSet]) -> Result<Value, RunError> {
        let mut listed = Vec::new();
        // Each model's own store, and which of its finished tasks
        // passed: what the models are set against each other by.
        let mut alone: Vec<Passes> = Vec::new();
        // The stores that are one structure under one offset each: what
        // the offsets are set against each other by.
        let mut under_offsets: Vec<Passes> = Vec::new();
        for store in stores {
            let root = self.store_root(&store.name);
            let Some(read) = Read::of(&root)? else {
                listed.push(json!({ "store": store.name, "made": false }));
                continue;
            };
            let asked = self.tasks_of(store, sets)?;
            let runs = read.runs();
            let mut by_set = BTreeMap::new();
            let mut tasks = Vec::new();
            let mut passes = Passes {
                store: store.name.clone(),
                by_task: BTreeMap::new(),
            };
            for set in sets {
                let mut sum = Sum::default();
                for asked in asked
                    .asked
                    .iter()
                    .filter(|asked| asked.set.name == set.name)
                {
                    // A store that was scored before the ruling on
                    // point 391 may hold a score for a run that ended
                    // otherwise than well. It gives no results either.
                    let ended = runs
                        .get(&asked.sent)
                        .and_then(|run| EndedOtherwise::of(&read.model, run));
                    if let Some(ended) = ended {
                        return Err(ended.refused(&store.name, &asked.task.name));
                    }
                    let line = task_line(&read, runs.get(&asked.sent), asked, !store.bare);
                    sum.add(&line);
                    passes.add(&asked.task.name, &line);
                    tasks.push(line.value);
                }
                by_set.insert(set.name.clone(), sum.value(!store.bare));
            }
            let made_again = store
                .branch
                .as_ref()
                .is_some_and(|branch| !branch.reuse && branch.recorded.is_none());
            if store.branch.is_none() {
                alone.push(Passes {
                    store: passes.store.clone(),
                    by_task: passes.by_task.clone(),
                });
            }
            if !made_again && !store.is_grown() {
                under_offsets.push(passes);
            }
            let mut entry = json!({
                "store": store.name,
                "made": true,
                "model": self.model_spec(store.model())?.identity(),
                "offset": store.offset,
                "by_set": by_set,
                "tasks": tasks,
            });
            if !store.bare {
                entry["structure"] = serde_json::to_value(&store.spec).expect("valid JSON");
                entry["nodes"] = self.nodes(store, &read)?;
            }
            if let Experiment::RecordedAnswers { of, answers } = &self.plan.experiment {
                // No solver of this store was asked: what each node in
                // a solver's place handed in is from one of these. What
                // the store took up of the plan's tasks, and what it
                // left, is said.
                entry["answers_handed_in_from"] = json!(store
                    .spec
                    .solvers()
                    .into_iter()
                    .zip(of)
                    .map(|((node, _), of)| (node, json!(of)))
                    .collect::<BTreeMap<_, _>>());
                entry["tasks_left_out"] = json!(asked.left_out);
                // And where the answers were not handed in as their
                // stores hold them: how, and for each node how many of
                // its answers came out another text for it.
                if !answers.as_recorded() {
                    entry["answers_handed_in_as"] = handed_in_as_said(*answers, &entry["tasks"]);
                }
            }
            if let Some(branch) = &store.branch {
                entry["branch_of"] = json!(branch.parent);
                entry["label"] = json!(branch.label);
                entry["calls_reused_where_identical"] = json!(branch.reuse);
                if branch.recorded.is_some() {
                    // A store that nodes were added to is set against
                    // no other: its records are meant to differ from
                    // the recorded one's. What it took up of the plan's
                    // tasks, and what it left, is said instead.
                    entry["nodes_added_to"] = json!(branch.parent);
                    entry["tasks_left_out"] = json!(asked.left_out);
                } else {
                    entry["against_the_first"] = self.against(&read, &branch.parent, &runs)?;
                }
            }
            listed.push(entry);
        }
        let mut results = json!({
            "experiment": self.plan.name,
            "kind": self.plan.experiment,
            "judge": JUDGE_LABEL,
            "stores": listed,
        });
        // Where more than one store is no branch of another, which is
        // where each model has a store of its own, how their passes
        // fall across each other: set by set, and over every set
        // together.
        let names = |set: &TaskSet| -> Vec<String> {
            set.tasks.iter().map(|task| task.name.clone()).collect()
        };
        if alone.len() > 1 {
            let by_set: BTreeMap<&str, Value> = sets
                .iter()
                .map(|set| (set.name.as_str(), across(&names(set), &alone)))
                .collect();
            let every: Vec<String> = sets.iter().flat_map(names).collect();
            results["across_models"] = json!({
                "by_set": by_set,
                "all_sets": across(&every, &alone),
            });
        }
        // Where one structure was run under several offsets, how its
        // passes fall across them: the same figures, with an offset's
        // store in a model's place.
        let several_offsets = matches!(
            self.plan.experiment,
            Experiment::Structure { .. } | Experiment::Repeats { .. }
        ) && under_offsets.len() > 1;
        if several_offsets {
            let by_set: BTreeMap<&str, Value> = sets
                .iter()
                .map(|set| (set.name.as_str(), across(&names(set), &under_offsets)))
                .collect();
            let every: Vec<String> = sets.iter().flat_map(names).collect();
            results["across_offsets"] = json!({
                "by_set": by_set,
                "all_sets": across(&every, &under_offsets),
            });
        }
        Ok(results)
    }

    /// Each node of a store that asks for anything: which model it
    /// asks, and how many calls it had made for it, how many of those
    /// were settled from a recording, and what they counted.
    fn nodes(&self, store: &StorePlan, read: &Read) -> Result<Value, RunError> {
        let models = store.spec.models();
        let mut nodes = BTreeMap::new();
        for (id, node) in &read.model.structure().nodes {
            let Some(meter) = read.model.meter(id) else {
                continue;
            };
            if meter.effect_dispatches == 0 && !models.contains_key(id) {
                continue;
            }
            let model = match models.get(id) {
                Some(name) => Some(self.model_spec(name)?.identity()),
                None => None,
            };
            nodes.insert(
                id.clone(),
                json!({
                    "component": node.component,
                    "version": node.version,
                    "model": model,
                    "calls": meter.effect_dispatches,
                    "calls_reused": meter.reused_calls,
                    "calls_made": meter.effect_dispatches.saturating_sub(meter.reused_calls),
                    "failed_attempts": meter.failed_attempts,
                    "counters": meter.counters,
                    "counters_reused": meter.reused_counters,
                }),
            );
        }
        Ok(json!(nodes))
    }

    /// How a branch's records for its runs stand against its parent's.
    ///
    /// The two are compared run by run. Where calls are made afresh the
    /// kernel does not follow the recorded order, so the records of two
    /// runs that overlap may fall in another order in the branch's log.
    /// The records of any one run fall in the same order wherever it is
    /// run.
    fn against(
        &self,
        branch: &Read,
        parent: &str,
        runs: &BTreeMap<String, RunId>,
    ) -> Result<Value, RunError> {
        let Some(parent) = Read::of(&self.store_root(parent))? else {
            return Ok(Value::Null);
        };
        // The structure both began with: a store of this experiment
        // keeps the one it was made with, and a branch begins with its
        // parent's.
        let genesis = parent.model.structure();
        let of_run = |read: &Read, run: &RunId| {
            Recording::of(genesis, &read.log, std::slice::from_ref(run))
                .map(|recording| recording.records().to_vec())
                .map_err(|error| error.to_string())
        };
        let mut differing = Vec::new();
        let (mut seeds_there, mut seeds_here) = (Vec::new(), Vec::new());
        let (mut records_there, mut records_here) = (0, 0);
        for (task, run) in runs {
            let (first, here) = match (of_run(&parent, run), of_run(branch, run)) {
                (Ok(first), Ok(here)) => (first, here),
                (Err(why), _) | (_, Err(why)) => {
                    return Ok(json!({ "could_not_compare": why, "task": task }));
                }
            };
            if let Some((at, _, _)) = first_difference(&first, &here) {
                differing.push(json!({ "task": task, "first_difference_at": at }));
            }
            seeds_there.extend(seeds_in(&first, None));
            seeds_here.extend(seeds_in(&here, None));
            records_there += first.len();
            records_here += here.len();
        }
        if runs.is_empty() {
            return Ok(Value::Null);
        }
        let every_seed_differs = !seeds_there.is_empty()
            && seeds_there.len() == seeds_here.len()
            && seeds_there
                .iter()
                .zip(&seeds_here)
                .all(|(one, other)| one != other);
        Ok(json!({
            "identical_but_for_time": differing.is_empty(),
            "tasks_that_differ": differing,
            "records": { "first": records_there, "here": records_here },
            "every_seed_differs": every_seed_differs,
        }))
    }

    /// The manifest: what was run, with what, under which seeds.
    fn manifest(
        &self,
        stores: &[StorePlan],
        parts: &Parts,
        sets: &[TaskSet],
        setup: &Setup,
    ) -> Result<Value, RunError> {
        let plan = &self.plan;
        let mut listed = Vec::new();
        for store in stores {
            let made = Read::of(&self.store_root(&store.name))?;
            // The structure a store runs. One that nodes were added to
            // is read from the store, since it was built around the
            // recorded store's solver.
            let structure = match (&made, store.is_grown()) {
                (Some(read), true) => Some(hex(&read.model.structure().digest().0)),
                (None, true) => None,
                (_, false) => Some(hex(&self.shape(store, parts, sets, None)?.digest().0)),
            };
            let mut entry = json!({
                "store": store.name,
                "path": store.name,
                "model": self.model_spec(store.model())?.identity(),
                "offset": store.offset,
                "structure": structure,
                "branch_of": store.branch.as_ref().map(|branch| &branch.parent),
                "label": store.branch.as_ref().map(|branch| &branch.label),
                "calls_reused_where_identical": store.branch.as_ref().map(|branch| branch.reuse),
                "seeds": made.as_ref().map(|read| seeds_in(&read.log, None)),
            });
            if !store.bare {
                entry["shape"] = serde_json::to_value(&store.spec).expect("valid JSON");
                entry["nodes"] = json!(made.as_ref().map(|read| {
                    read.model
                        .structure()
                        .nodes
                        .iter()
                        .map(|(id, node)| {
                            (
                                id.clone(),
                                json!({
                                    "component": node.component,
                                    "version": node.version,
                                    "props": node.props,
                                    "queue_limit": node.queue_limit,
                                }),
                            )
                        })
                        .collect::<BTreeMap<_, _>>()
                }));
            }
            if let Some(BranchOf {
                recorded: Some(dir),
                parent,
                ..
            }) = &store.branch
            {
                let tasks = self.tasks_of(store, sets)?;
                entry["nodes_added_to"] = json!({
                    "store": parent,
                    "kept_at": shown(&dir.join(parent)),
                    "tasks_taken_up": tasks.asked.len(),
                    "tasks_left_out": tasks.left_out,
                    "known_there_as": tasks
                        .asked
                        .iter()
                        .filter(|asked| asked.sent != asked.task.name)
                        .map(|asked| (asked.task.name.clone(), asked.sent.clone()))
                        .collect::<BTreeMap<_, _>>(),
                });
            }
            if matches!(plan.experiment, Experiment::RecordedAnswers { .. }) {
                let tasks = self.tasks_of(store, sets)?;
                entry["answers_handed_in"] = json!({
                    "from": self.handed_in(&store.spec)?.iter().map(|handed| {
                        let mut from = json!({
                            "node": handed.node,
                            "experiment": handed.experiment,
                            "store": handed.store,
                            "kept_at": shown(&handed.dir),
                            "records": handed.read.log.len(),
                        });
                        if handed.left_out {
                            from[LEFT_OUT] = json!(true);
                        }
                        from
                    }).collect::<Vec<_>>(),
                    "tasks_taken_up": tasks.asked.len(),
                    "tasks_left_out": tasks.left_out,
                });
                if let Experiment::RecordedAnswers { answers, .. } = &plan.experiment {
                    if !answers.as_recorded() {
                        entry["answers_handed_in"]["taken"] = json!(answers);
                        entry["answers_handed_in"]["rule"] = json!(answers.rule());
                    }
                }
            }
            listed.push(entry);
        }
        let stated = |spec: &PromptSpec, version: String| {
            json!({
                "label": spec.label,
                "version": version,
                "system": spec.system,
                "user": spec.user,
            })
        };
        let mut manifest = json!({
            "experiment": plan.name,
            "kind": plan.experiment,
            "code": setup.code,
            "models": plan.models.iter().map(|model| json!({
                "name": model.name,
                "digest": model.digest,
                "base_url": model.base_url,
                "runtime": setup.runtimes.get(&model.name),
                // The context is stated in every request. Whether the
                // runtime was asked, after each call, what it ran the
                // model with: an Ollama server is, and no other can be.
                "context": {
                    "stated": plan.settings.context_length,
                    "runtime_asked_after_each_call": model.runtime == OLLAMA,
                },
            })).collect::<Vec<_>>(),
            "prompt": stated(&plan.prompt, parts.prompt.version()),
            "settings": {
                "sampling": plan.settings,
                "attempts": plan.attempts,
                "retry_wait_ms": plan.retry_wait_ms,
                "in_flight": plan.in_flight,
                "call_limit_ms": plan.call_limit_ms,
                "declared_deadline_ms":
                    u64::try_from(DEFAULT_DECLARED_DEADLINE.as_millis()).unwrap_or(u64::MAX),
            },
            "seeds": { "rule": SEED_RULE, "first_offset": plan.offset },
            "first_tasks_of_each_set": plan.first_tasks,
            "only_tasks": plan.only_tasks,
            "judge": { "label": JUDGE_LABEL, "container_runtime": setup.judge },
            "stores_kept_at": shown(&self.stores_dir()),
            "task_sets": sets.iter().map(|set| json!({
                "set": set.name,
                "image": set.image,
                "image_digest": setup.images.get(&set.image),
                "tasks": set.tasks.iter().map(|task| json!({
                    "task": task.name,
                    "digest": task.digest,
                })).collect::<Vec<_>>(),
            })).collect::<Vec<_>>(),
            "stores": listed,
        });
        // What a plan with a structure states beyond a solver and its
        // prompt. A plan of the first two experiments states none of
        // it, and its manifest is as it always was.
        if stores.iter().any(|store| !store.bare) {
            let version_of =
                |spec: &Option<PromptSpec>, prompt: &Option<Prompt>, of: fn(&Prompt) -> String| {
                    spec.as_ref()
                        .zip(prompt.as_ref())
                        .map(|(spec, prompt)| stated(spec, of(prompt)))
                };
            manifest["structure"] = json!(plan.structure);
            manifest["prompts"] = json!({
                // The solver's versions: as it carries its task, and as
                // it can be handed a draft back.
                "solver_that_carries": crate::solver::carrying_version(&parts.prompt, None),
                "solver_that_tries_again": parts.second_try.as_ref().map(|second| {
                    crate::solver::carrying_version(&parts.prompt, Some(second))
                }),
                "plan_first": version_of(&plan.prompts.plan_first, &parts.plan_first, |prompt| {
                    crate::solver::carrying_version(prompt, None)
                }),
                "second_try": plan.prompts.second_try.as_ref().map(|spec| json!({
                    "label": spec.label,
                    "system": spec.system,
                    "user": spec.user,
                })),
                "reviewer": plan.prompts.reviewer.as_ref().zip(parts.reviewer.as_ref()).map(
                    |(spec, (prompt, verdict))| json!({
                        "label": spec.label,
                        "version": crate::review::reviewer_version(prompt, *verdict),
                        "system": spec.system,
                        "user": spec.user,
                        "verdict": verdict,
                    }),
                ),
                "selector": plan.prompts.selector.as_ref().zip(parts.selector.as_ref()).map(
                    |(spec, prompt)| {
                        let mut said = json!({
                            "label": spec.label,
                            "version": prompt.version(),
                            "system": spec.system,
                            "user": spec.user,
                            "each": spec.each,
                        });
                        // How its choice is read, where that is not as
                        // it always was: what is written for a selector
                        // that reads a number alone is what was written
                        // before there was another way.
                        if !spec.choice.is_default() {
                            said["choice"] = json!(spec.choice);
                        }
                        said
                    },
                ),
            });
            manifest["more_room"] = json!(plan.more_room);
            manifest["models_that_think"] = json!(plan
                .models
                .iter()
                .map(|model| (model.name.clone(), model.thinking.clone()))
                .collect::<BTreeMap<_, _>>());
            manifest["gate"] = json!({
                "version": crate::gate::gate_version(),
                "script_sha256": crate::gate::script_digest(),
                "image": parts.gate_image,
            });
            manifest["recorded_as"] = json!(plan.recorded_as);
        }
        Ok(manifest)
    }
}

/// Which of the tasks one store has finished passed.
struct Passes {
    store: String,
    /// By the task's name. A task that is not here is not finished in
    /// this store.
    by_task: BTreeMap<String, bool>,
}

impl Passes {
    /// Take a task's line, if the task is finished.
    fn add(&mut self, task: &str, line: &Line) {
        if line.finished {
            self.by_task.insert(task.to_owned(), line.passed);
        }
    }
}

/// How several stores' passes fall across each other, over `tasks`.
///
/// Only the tasks every one of the stores has finished are compared:
/// a task one of them has yet to finish cannot be said to be passed by
/// none, or by this one and no other. How many were left out is given.
fn across(tasks: &[String], stores: &[Passes]) -> Value {
    let compared: Vec<&String> = tasks
        .iter()
        .filter(|task| stores.iter().all(|store| store.by_task.contains_key(*task)))
        .collect();
    let count = stores.len();
    let mut by_how_many = vec![0_u64; count + 1];
    let mut only: Vec<Vec<&String>> = vec![Vec::new(); count];
    let mut both = vec![vec![0_u64; count]; count];
    let (mut none, mut every) = (Vec::new(), Vec::new());
    for task in &compared {
        let passing: Vec<usize> = (0..count)
            .filter(|&store| stores[store].by_task.get(*task) == Some(&true))
            .collect();
        by_how_many[passing.len()] += 1;
        if passing.is_empty() {
            none.push(*task);
        }
        if passing.len() == count {
            every.push(*task);
        }
        if let [one] = passing[..] {
            only[one].push(*task);
        }
        for &one in &passing {
            for &other in &passing {
                both[one][other] += 1;
            }
        }
    }
    let by_store = |of: &dyn Fn(usize) -> Value| -> BTreeMap<&str, Value> {
        (0..count)
            .map(|store| (stores[store].store.as_str(), of(store)))
            .collect()
    };
    json!({
        "stores": stores.iter().map(|store| &store.store).collect::<Vec<_>>(),
        "tasks_compared": compared.len(),
        "tasks_left_out_as_unfinished_in_some_store": tasks.len() - compared.len(),
        // How many of the tasks compared each store passed.
        "passed": by_store(&|store| json!(both[store][store])),
        // The tasks one store passed and every other failed.
        "passed_by_it_and_no_other": by_store(&|store| json!(only[store])),
        // For each two stores, how many tasks both passed. A store
        // with itself is all it passed.
        "passed_by_both": by_store(&|one| json!(by_store(&|other| json!(both[one][other])))),
        // How many tasks were passed by none of the stores, by one of
        // them, by two, and so on.
        "tasks_by_how_many_passed": by_how_many
            .iter()
            .enumerate()
            .map(|(how_many, tasks)| (how_many.to_string(), json!(tasks)))
            .collect::<BTreeMap<_, _>>(),
        "passed_by_none": none,
        "passed_by_every": every,
    })
}

/// A path as a manifest shows it: with the home directory, if it is
/// under one, written `~`.
pub(crate) fn shown(path: &Path) -> String {
    let path = std::path::absolute(path).unwrap_or_else(|_| path.to_owned());
    std::env::var_os("HOME")
        .and_then(|home| {
            path.strip_prefix(home)
                .ok()
                .map(|rest| format!("~/{}", rest.display()))
        })
        .unwrap_or_else(|| path.display().to_string())
}

/// The model's replies in one run, in order, as the adapter recorded
/// them.
fn replies_of(log: &[RuntimeRecordV1], run: &RunId) -> Vec<ChatAnswer> {
    log.iter()
        .filter_map(|record| match record {
            RuntimeRecordV1::EffectCompleted {
                result_message: Some(message),
                ..
            } if message.run_id == *run && message.message_type == MODEL_ANSWER => {
                ChatAnswer::from_result(&message.payload).ok()
            }
            _ => None,
        })
        .collect()
}

/// The seed of every call a log holds, in order: all of them, or those
/// of one run.
fn seeds_in(log: &[RuntimeRecordV1], run: Option<&RunId>) -> Vec<Value> {
    log.iter()
        .filter_map(|record| match record {
            RuntimeRecordV1::ActivationCommitted(commit) => Some(commit),
            _ => None,
        })
        .filter(|commit| run.is_none_or(|run| commit.run_id == *run))
        .flat_map(|commit| &commit.effect_intents)
        .filter(|intent| intent.adapter == MODEL)
        .map(|intent| intent.input["seed"].clone())
        .collect()
}

/// How many calls of a run wrote more tokens than their request
/// allowed: more than its `max_tokens`, by the endpoint's own count.
fn over_their_cap(log: &[RuntimeRecordV1], run: &RunId) -> u64 {
    let caps: BTreeMap<&str, u64> = log
        .iter()
        .filter_map(|record| match record {
            RuntimeRecordV1::ActivationCommitted(commit) if commit.run_id == *run => Some(commit),
            _ => None,
        })
        .flat_map(|commit| &commit.effect_intents)
        .filter(|intent| intent.adapter == MODEL)
        .filter_map(|intent| {
            let request = ChatRequest::from_input(&intent.input).ok()?;
            Some((intent.id.as_str(), u64::from(request.settings().max_tokens)))
        })
        .collect();
    let mut over = 0;
    for record in log {
        let RuntimeRecordV1::EffectCompleted {
            effect_id,
            result_message: Some(message),
            ..
        } = record
        else {
            continue;
        };
        let (Some(cap), Ok(answer)) = (
            caps.get(effect_id.as_str()),
            ChatAnswer::from_result(&message.payload),
        ) else {
            continue;
        };
        over += u64::from(
            answer
                .usage
                .is_some_and(|usage| usage.completion_tokens > *cap),
        );
    }
    over
}

/// What a run wrote, in tokens, as a judging of it by other tests says
/// it beside its verdict: everything the store counted for the run, on
/// every node, with whether the thinking was counted or estimated.
pub(crate) fn tokens_of(read: &Read, run: &RunId) -> BTreeMap<&'static str, Value> {
    let meter = read.model.run_meter(run);
    let mut tokens: BTreeMap<&'static str, Value> = [
        PROMPT_TOKENS,
        COMPLETION_TOKENS,
        THINKING_TOKENS,
        ANSWER_TOKENS,
    ]
    .into_iter()
    .map(|name| {
        let counted = meter
            .and_then(|meter| meter.counters.get(name))
            .copied()
            .unwrap_or(0);
        (name, json!(counted))
    })
    .collect();
    tokens.insert("calls", json!(meter.map_or(0, |meter| meter.calls)));
    tokens.insert(
        "thinking_exact",
        json!(replies_of(&read.log, run)
            .iter()
            .filter_map(|reply| reply.usage)
            .all(|usage| usage.thinking_counted.is_exact())),
    );
    tokens
}

/// What passed between the nodes of a run, in order: each outcome a
/// node emitted and each draft that was handed back, with who sent it
/// to whom and what it says of itself. The last step to a collector is
/// the run's outcome.
fn trail_of(read: &Read, run: &RunId) -> Vec<Value> {
    /// What a step says of itself beside its type: why a reply could
    /// not be read, what a reviewer made of a draft, which try it was,
    /// what a gate found, what a selector chose and the form its
    /// choice was read in, and what a selecting gate checked and took.
    const SAID: [&str; 16] = [
        "why",
        "review",
        "try",
        "gate",
        "chosen",
        "chosen_from",
        "of",
        "asked",
        "turn",
        "shown",
        "stage",
        "checked",
        "passed_the_gate",
        "read_by",
        "took",
        LEFT_OUT,
    ];
    read.log
        .iter()
        .filter_map(|record| match record {
            RuntimeRecordV1::ActivationCommitted(commit) if commit.run_id == *run => Some(commit),
            _ => None,
        })
        .flat_map(|commit| &commit.emitted_messages)
        .filter(|message| {
            OUTCOMES.contains(&message.message_type.as_str()) || message.message_type == RETURNED
        })
        .map(|message| {
            let mut step = json!({
                "from": message.from,
                "to": message.to,
                "what": message.message_type,
            });
            for name in SAID {
                if let Some(value) = message.payload.get(name) {
                    step[name] = value.clone();
                }
            }
            // Which text it carried: the answer's, or the draft's that
            // was handed back. Two steps with one digest carried the
            // same text.
            for name in ["text", "draft"] {
                if let Some(text) = message.payload.get(name).and_then(Value::as_str) {
                    step["text_sha256"] = json!(crate::rejudge::answer_digest(text));
                }
            }
            step
        })
        .collect()
}

/// What each step of a trail counts as, for a set's tally of what its
/// roles did.
fn counted_as(step: &Value, collectors: &BTreeSet<&str>) -> Vec<String> {
    let text = |name: &str| step[name].as_str().unwrap_or_default();
    let from = text("from");
    let mut counted = Vec::new();
    if text("what") == RETURNED {
        counted.push(format!("{from}.handed_back.{}", text("stage")));
    }
    match step["review"].as_str() {
        // A review that could not be read, by why: the draft stood.
        Some(UNREADABLE) => counted.push(format!("{from}.{UNREADABLE}.{}", text("why"))),
        Some(review) => counted.push(format!("{from}.{review}")),
        None => {}
    }
    if let Some(passed) = step["gate"]["passed"].as_bool() {
        let which = if step["try"].as_u64().unwrap_or(1) >= 2 {
            "second"
        } else {
            "first"
        };
        let how = if passed { "passed" } else { "failed" };
        counted.push(format!("{from}.{how}_at_the_{which}_try"));
    }
    if let Some(asked) = step["asked"].as_bool() {
        counted.push(format!(
            "{from}.{}",
            if asked { "asked" } else { "not_asked" }
        ));
        if let (true, Some(chosen)) = (asked, step["chosen"].as_u64()) {
            counted.push(format!("{from}.chose_{chosen}"));
        }
        // The form its choice was read in, where it reads loosely.
        if let Some(form) = step["read_by"].as_str() {
            counted.push(format!("{from}.read_its_choice.{form}"));
        }
        if let Some(solver) = step["chosen_from"].as_str() {
            counted.push(format!("{from}.took_the_answer_of.{solver}"));
        }
    }
    // A selecting gate: how many checks it made before it took an
    // answer, whether the one it took had passed, and whose it was.
    if let Some(checked) = step["checked"].as_array() {
        counted.push(format!("{from}.made_{}_checks", checked.len()));
        counted.push(format!(
            "{from}.{}",
            match step["passed_the_gate"].as_bool() {
                Some(true) => "took_the_first_that_passed",
                Some(false) => "none_passed_and_took_the_first",
                None => "had_one_answer_and_took_it",
            }
        ));
        if let Some(solver) = step["chosen_from"].as_str() {
            counted.push(format!("{from}.took_the_answer_of.{solver}"));
        }
    }
    // A node that takes the first answer: of how many, and whose.
    if let Some(took) = step["took"].as_str() {
        counted.push(format!("{from}.took_{took}_of_{}", step["of"]));
        if let Some(solver) = step["chosen_from"].as_str() {
            counted.push(format!("{from}.took_the_answer_of.{solver}"));
        }
    }
    if collectors.contains(text("to")) && text("what") != crate::solver::ANSWER {
        match step["why"].as_str() {
            Some(why) => counted.push(format!("{from}.unusable.{why}")),
            None => counted.push(format!("{from}.no_answer")),
        }
    }
    counted
}

/// What the message that began a run held.
fn sent_with<'a>(log: &'a [RuntimeRecordV1], run: &RunId) -> Option<&'a Value> {
    log.iter().find_map(|record| match record {
        RuntimeRecordV1::RunStarted { message, .. }
            if message.run_id == *run && message.message_type == TASK =>
        {
            Some(&message.payload)
        }
        _ => None,
    })
}

/// What a recorded store holds for a task, as it is sent in with the
/// task for a node to hand in: the kind of outcome its run came to and
/// what the outcome said, which run of which store it was, and what the
/// run counted there.
///
/// A run that ended with no outcome is handed in as a call that gave no
/// answer, as it is read wherever a run's outcome is.
///
/// Where answers are handed in without the tests their models appended,
/// an answer's text is the recorded one with those taken out, and what
/// is handed in says so: the rule, the digest of the text as recorded,
/// what was taken out and whether that left another text. Only an
/// answer's outcome holds a text, so nothing is taken out of any other.
fn what_is_handed_in(handed: &HandedIn, run: &RunId, answers: HandedInAs) -> Value {
    if handed.left_out {
        // Nothing of the store is handed in, and nothing it counted is
        // counted here: the structure is as it would be without it.
        return json!({
            "outcome": crate::solver::NO_ANSWER,
            "payload": {
                "kind": LEFT_OUT,
                "error": "the plan leaves this store out: nothing of it is handed in",
                LEFT_OUT: true,
            },
            "from": {
                "experiment": handed.experiment,
                "store": handed.store,
                "run": run.as_str(),
            },
            "counted": {
                PROMPT_TOKENS: 0,
                COMPLETION_TOKENS: 0,
                THINKING_TOKENS: 0,
                ANSWER_TOKENS: 0,
                "calls": 0,
                "thinking_exact": true,
            },
            LEFT_OUT: true,
        });
    }
    let taken = final_outcome(&handed.read, run).and_then(|recorded| {
        handed
            .read
            .log
            .iter()
            .filter_map(|record| match record {
                RuntimeRecordV1::ActivationCommitted(commit) => Some(commit),
                _ => None,
            })
            .flat_map(|commit| &commit.emitted_messages)
            .find(|message| message.id == recorded.message)
    });
    let (outcome, payload) = match taken {
        Some(message) => (message.message_type.clone(), message.payload.clone()),
        None => (
            crate::solver::NO_ANSWER.to_owned(),
            json!({
                "kind": "no_outcome",
                "error": format!(
                    "the run ended {:?} with no outcome",
                    handed.read.model.run_status(run)
                ),
            }),
        ),
    };
    let mut payload = payload;
    let mut taken = None;
    if let (HandedInAs::WithoutAppendedTests, Some(recorded)) = (
        answers,
        payload
            .get("text")
            .and_then(Value::as_str)
            .map(str::to_owned),
    ) {
        let (text, out) = crate::appended::without_appended_tests(&recorded);
        taken = Some(json!({
            "rule": answers.rule(),
            "recorded_sha256": crate::rejudge::answer_digest(&recorded),
            "changed": text != recorded,
            "taken_out": out,
        }));
        payload["text"] = json!(text);
    }
    let mut handed_in = json!({
        "outcome": outcome,
        "payload": payload,
        "from": {
            "experiment": handed.experiment,
            "store": handed.store,
            "run": run.as_str(),
        },
        "counted": tokens_of(&handed.read, run),
    });
    if let Some(taken) = taken {
        handed_in["taken"] = taken;
    }
    handed_in
}

/// What a store's results say of answers that were not handed in as
/// their stores hold them: how they were taken, and for each node how
/// many answers it handed in, how many of them came out another text,
/// and what was taken out of them in all. Worked out from the lines of
/// the store's tasks.
fn handed_in_as_said(answers: HandedInAs, tasks: &Value) -> Value {
    let mut by_node: BTreeMap<String, BTreeMap<&'static str, u64>> = BTreeMap::new();
    let none = serde_json::Map::new();
    for line in tasks.as_array().map_or(&[][..], Vec::as_slice) {
        let nodes = line["handed_in"]["by_node"].as_object().unwrap_or(&none);
        for (node, said) in nodes {
            let counted = by_node.entry(node.clone()).or_default();
            let Some(taken) = said.get("taken") else {
                continue;
            };
            *counted.entry("answers").or_default() += 1;
            *counted.entry("changed").or_default() += u64::from(taken["changed"] == json!(true));
            for kind in ["assertions", "calls", "run_as_a_program"] {
                *counted.entry(kind).or_default() += taken["taken_out"][kind].as_u64().unwrap_or(0);
            }
        }
    }
    json!({
        "taken": answers,
        "rule": answers.rule(),
        "by_node": by_node,
    })
}

/// The counts a task's line gives of the answers handed in.
const HANDED_IN: [&str; 5] = [
    PROMPT_TOKENS,
    COMPLETION_TOKENS,
    THINKING_TOKENS,
    ANSWER_TOKENS,
    "calls",
];

/// What a task's line says of the answers that were handed in: for
/// each node, the kind of outcome, where it was recorded, the digest of
/// its text and what it counted there; and those counts over all the
/// nodes together.
fn handed_in_said(recorded: &Value) -> Value {
    let none = serde_json::Map::new();
    let nodes = recorded.as_object().unwrap_or(&none);
    let mut said = json!({
        "by_node": nodes
            .iter()
            .map(|(node, handed)| {
                (
                    node.clone(),
                    {
                        let mut said = json!({
                            "outcome": handed["outcome"],
                            "from": handed["from"],
                            "text_sha256": handed["payload"]["text"]
                                .as_str()
                                .map(crate::rejudge::answer_digest),
                            "counted": handed["counted"],
                        });
                        // How the answer was taken, where it was not
                        // handed in as its store holds it.
                        if let Some(taken) = handed.get("taken") {
                            said["taken"] = taken.clone();
                        }
                        if handed[LEFT_OUT] == json!(true) {
                            said[LEFT_OUT] = json!(true);
                        }
                        said
                    },
                )
            })
            .collect::<BTreeMap<_, _>>(),
        "thinking_exact": nodes
            .values()
            .all(|handed| handed["counted"]["thinking_exact"] != json!(false)),
    });
    for name in HANDED_IN {
        said[name] = json!(nodes
            .values()
            .map(|handed| handed["counted"][name].as_u64().unwrap_or(0))
            .sum::<u64>());
    }
    said
}

/// What a run's line says of the answers handed in to it, for a run
/// of a store that was handed its answers.
pub(crate) fn handed_in_of(read: &Read, run: &RunId) -> Option<Value> {
    sent_with(&read.log, run)
        .and_then(|sent| sent.get(RECORDED_FIELD))
        .map(handed_in_said)
}

/// One task's line in the results, and what of it is summed.
///
/// Four facts of a task, each of which can hold without the others, and
/// so four true/falses.
#[allow(clippy::struct_excessive_bools)]
struct Line {
    value: Value,
    finished: bool,
    usable: bool,
    passed: bool,
    /// Why there was no usable answer, where there was none: the reason
    /// a reply could not be read, or the kind of failure a call ended
    /// in.
    why_not: Option<(&'static str, String)>,
    /// How much the model thought, in characters: the thinking its
    /// replies in this run held apart from their answers.
    thinking_chars: usize,
    /// How many replies of this run had a `<think>` tag in the answer
    /// itself.
    think_tags: usize,
    /// Whether every reply's thinking tokens were counted and none was
    /// an estimate.
    thinking_exact: bool,
    /// How many calls wrote more tokens than their request allowed.
    over_cap: u64,
    /// What the roles of the run did, as [`counted_as`] has it.
    roles: Vec<String>,
    counted: BTreeMap<&'static str, u64>,
}

/// The counters a line and a sum hold: what was counted in the store,
/// and how much of it came with reused results.
const COUNTED: [&str; 6] = [
    PROMPT_TOKENS,
    COMPLETION_TOKENS,
    THINKING_TOKENS,
    ANSWER_TOKENS,
    WALL_MS,
    QUEUED_MS,
];

/// What marks thinking that a model wrote into its answer, where the
/// runtime did not take it out.
const THINK_TAG: &str = "<think>";

/// One task's line. `roles` is whether the store has more nodes than a
/// solver of the first revision and a collector: the line then says
/// what passed between them.
fn task_line(read: &Read, run: Option<&RunId>, asked: &Asked<'_>, roles: bool) -> Line {
    let task = asked.task;
    let mut counted = BTreeMap::new();
    let Some(run) = run else {
        return Line {
            value: json!({
                "task": task.name,
                "set": asked.set.name,
                "digest": task.digest,
                "sent": false,
                "finished": false,
            }),
            finished: false,
            usable: false,
            passed: false,
            why_not: None,
            thinking_chars: 0,
            think_tags: 0,
            thinking_exact: true,
            over_cap: 0,
            roles: Vec::new(),
            counted,
        };
    };
    let status = read.model.run_status(run);
    let score = read.score(run);
    let finished = read.ended(run) && score.is_some();
    let outcome = read.ended(run).then(|| outcome_of(read, run));
    let yes = |name: &str| {
        score.is_some_and(|score| score.measures.get(name) == Some(&Measure::YesNo(true)))
    };
    let meter = read.model.run_meter(run);
    let replies = replies_of(&read.log, run);
    let thinking_chars: usize = replies
        .iter()
        .map(|reply| reply.thinking.chars().count())
        .sum();
    let think_tags = replies
        .iter()
        .filter(|reply| reply.content.contains(THINK_TAG))
        .count();
    let thinking_exact = replies
        .iter()
        .filter_map(|reply| reply.usage)
        .all(|usage| usage.thinking_counted.is_exact());
    // The tokens the endpoint counted that came in no piece of a
    // stream, over every reply of the run that came as one.
    let in_no_piece: Option<u64> = replies
        .iter()
        .filter_map(|reply| reply.usage?.tokens_in_no_piece())
        .fold(None, |sum, more| Some(sum.unwrap_or(0) + more));
    let over_cap = over_their_cap(&read.log, run);
    let why_not = match &outcome {
        Some(Outcome::Unusable { why, .. }) => Some(("unusable", why.as_str().to_owned())),
        Some(Outcome::NoAnswer { kind, .. }) => Some(("no_answer", kind.clone())),
        _ => None,
    };
    let mut value = json!({
        "task": task.name,
        "set": asked.set.name,
        // The task as it was judged: a line of another store can be set
        // beside this one only if the two were judged by the same
        // checker of the same task.
        "digest": task.digest,
        "sent": true,
        "finished": finished,
        "run": run.as_str(),
        "status": status.map(|status| format!("{status:?}")),
        "seeds": seeds_in(&read.log, Some(run)),
        "outcome": outcome.as_ref().map(Outcome::message_type),
        "why": why_not.as_ref().map(|(_, why)| why),
        // The answer that was judged, by its digest: two lines with one
        // digest hold the same answer, character for character.
        "answer_sha256": match &outcome {
            Some(Outcome::Answer { text }) => Some(crate::rejudge::answer_digest(text)),
            _ => None,
        },
        // The last reply the model gave: how the endpoint said it
        // ended, and how its thinking was told from its answer.
        "finish_reason": replies.last().map(|reply| &reply.finish_reason),
        "thinking_counted": replies
            .last()
            .and_then(|reply| reply.usage)
            .map(|usage| usage.thinking_counted),
        "thinking_exact": thinking_exact,
        "tokens_in_no_piece": in_no_piece,
        "calls_over_their_cap": over_cap,
        "thinking_chars": thinking_chars,
        "think_tag_in_reply": think_tags > 0,
        "measures": score.map(|score| {
            score.measures.iter().map(|(name, measure)| (name.clone(), match measure {
                Measure::YesNo(yes) => json!(yes),
                Measure::Number(number) => json!(number),
            })).collect::<BTreeMap<_, _>>()
        }),
        "calls": meter.map(|meter| meter.calls),
        "calls_reused": meter.map(|meter| meter.reused_calls),
        "failed_attempts": meter.map(|meter| meter.failed_attempts),
    });
    if asked.sent != task.name {
        value["known_in_the_store_as"] = json!(asked.sent);
    }
    // Where answers were handed in: what the task's message held for
    // each node, and what those answers cost to write where they were
    // recorded. None of it is among this store's own counts below.
    if let Some(handed_in) = handed_in_of(read, run) {
        value["handed_in"] = handed_in;
    }
    let mut said = Vec::new();
    if roles {
        let trail = trail_of(read, run);
        let collectors = read.collectors();
        said = trail
            .iter()
            .flat_map(|step| counted_as(step, &collectors))
            .collect();
        value["from"] = json!(final_outcome(read, run).map(|recorded| recorded.from));
        // What a reviewer made of the draft, where the outcome is one a
        // reviewer gave: approved, revised, or unreadable.
        value["review"] = trail
            .iter()
            .rfind(|step| {
                step["to"]
                    .as_str()
                    .is_some_and(|to| collectors.contains(to))
            })
            .map_or(Value::Null, |step| step["review"].clone());
        value["trail"] = json!(trail);
    }
    for name in COUNTED {
        let all = meter
            .and_then(|meter| meter.counters.get(name))
            .copied()
            .unwrap_or(0);
        let reused = meter
            .and_then(|meter| meter.reused_counters.get(name))
            .copied()
            .unwrap_or(0);
        value[name] = json!(all);
        value[format!("{name}_reused")] = json!(reused);
        counted.insert(name, all);
    }
    Line {
        value,
        finished,
        usable: yes(USABLE),
        passed: yes(PASSED),
        why_not,
        thinking_chars,
        think_tags,
        thinking_exact,
        over_cap,
        roles: said,
        counted,
    }
}

/// What a set comes to in one store.
#[derive(Default)]
struct Sum {
    tasks: u64,
    finished: u64,
    usable: u64,
    passed: u64,
    /// How many replies could not be read, by why.
    unusable: BTreeMap<String, u64>,
    /// How many calls gave no answer, by the kind of failure.
    no_answer: BTreeMap<String, u64>,
    thought: u64,
    think_tag: u64,
    /// On how many tasks a reply's thinking tokens were an estimate.
    thinking_estimated: u64,
    /// How many calls wrote more tokens than their request allowed.
    over_cap: u64,
    /// What the roles did, over the set.
    roles: BTreeMap<String, u64>,
    counted: BTreeMap<&'static str, u64>,
}

impl Sum {
    fn add(&mut self, line: &Line) {
        self.tasks += 1;
        self.finished += u64::from(line.finished);
        self.usable += u64::from(line.usable);
        self.passed += u64::from(line.passed);
        match &line.why_not {
            Some(("unusable", why)) => *self.unusable.entry(why.clone()).or_default() += 1,
            Some((_, kind)) => *self.no_answer.entry(kind.clone()).or_default() += 1,
            None => {}
        }
        // The model thought on a task if a reply held thinking apart
        // from its answer, or the endpoint counted thinking tokens.
        let thinking_tokens = line.counted.get(THINKING_TOKENS).copied().unwrap_or(0);
        self.thought += u64::from(line.thinking_chars > 0 || thinking_tokens > 0);
        self.think_tag += u64::from(line.think_tags > 0);
        self.thinking_estimated += u64::from(!line.thinking_exact);
        self.over_cap += line.over_cap;
        for role in &line.roles {
            *self.roles.entry(role.clone()).or_default() += 1;
        }
        for (name, count) in &line.counted {
            *self.counted.entry(name).or_default() += count;
        }
    }

    /// The share of the set's tasks, finished or not, that a count is.
    #[allow(clippy::cast_precision_loss)]
    fn rate(&self, count: u64) -> Value {
        if self.tasks == 0 {
            Value::Null
        } else {
            json!(count as f64 / self.tasks as f64)
        }
    }

    fn value(&self, roles: bool) -> Value {
        let mut value = json!({
            "tasks": self.tasks,
            "finished": self.finished,
            "usable": self.usable,
            "passed": self.passed,
            "usable_rate": self.rate(self.usable),
            "success_rate": self.rate(self.passed),
            "unusable_by_why": self.unusable,
            "no_answer_by_kind": self.no_answer,
            // How many tasks' replies held thinking apart from the
            // answer, and how many had a `<think>` tag in the answer.
            "tasks_thought_on": self.thought,
            "tasks_with_think_tag_in_reply": self.think_tag,
            // On how many tasks a count of thinking tokens was an
            // estimate, and how many calls ran past the cap their
            // request stated. Both are nought where all is well.
            "tasks_with_thinking_estimated": self.thinking_estimated,
            "calls_over_their_cap": self.over_cap,
        });
        if roles {
            value["by_role"] = json!(self.roles);
        }
        for name in COUNTED {
            value[name] = json!(self.counted.get(name).copied().unwrap_or(0));
        }
        value
    }
}

/// The version of the code: the commit the source tree is at, and which
/// of the lab's, the kernel's and the store's sources differ from it.
///
/// It is read from the tree this crate was built in. Where that cannot
/// be asked, the version is given as unknown, with why.
pub(crate) fn code_version() -> Value {
    let tree = Path::new(env!("CARGO_MANIFEST_DIR"));
    let git = |args: &[&str]| -> Result<String, String> {
        let output = std::process::Command::new("git")
            .arg("-C")
            .arg(tree)
            .args(args)
            .output()
            .map_err(|error| error.to_string())?;
        if output.status.success() {
            Ok(String::from_utf8_lossy(&output.stdout).into_owned())
        } else {
            Err(String::from_utf8_lossy(&output.stderr).trim().to_owned())
        }
    };
    let commit = match git(&["rev-parse", "HEAD"]) {
        Ok(commit) => commit.trim().to_owned(),
        Err(why) => return json!({ "commit": "unknown", "why": why }),
    };
    let changed = git(&[
        "status",
        "--porcelain",
        "--",
        ".",
        "../graphreact-kernel",
        "../graphreact-kernel-store",
        "../../Cargo.lock",
    ])
    .map(|status| {
        status
            .lines()
            .map(|line| line.trim().to_owned())
            .collect::<Vec<_>>()
    })
    .unwrap_or_default();
    json!({ "commit": commit, "differs_from_it": changed })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Bukola's ruling on point 391: a run that ended otherwise than
    /// well is told from one that finished, and from one that has not
    /// ended.
    #[test]
    fn a_run_ended_otherwise_than_well_where_it_ended_and_did_not_succeed() {
        for ended in [
            RunStatus::Failed,
            RunStatus::Cancelled,
            RunStatus::Indeterminate,
            RunStatus::StoppedAtCap,
            RunStatus::Dropped,
        ] {
            assert_eq!(
                EndedOtherwise::of_status(ended),
                Some(EndedOtherwise(ended)),
                "{ended:?}"
            );
        }
        // One that finished.
        assert_eq!(EndedOtherwise::of_status(RunStatus::Succeeded), None);
        // And one that has not ended: it may yet end well.
        for open in [
            RunStatus::Queued,
            RunStatus::Running,
            RunStatus::Waiting,
            RunStatus::Cancelling,
        ] {
            assert_eq!(EndedOtherwise::of_status(open), None, "{open:?}");
        }
        let refused = EndedOtherwise(RunStatus::Failed)
            .refused("a-store", "set/a-task")
            .to_string();
        assert!(
            refused.ends_with(
                "store `a-store` holds `set/a-task` with a run that ended as Failed, and not as one that finished: what it would have answered is not known; a store with such a task gives no scores and no results"
            ),
            "{refused}"
        );
    }

    fn plan(experiment: Experiment, models: &[&str]) -> Plan {
        Plan {
            name: "a plan".into(),
            experiment,
            models: models
                .iter()
                .map(|name| ModelSpec {
                    name: (*name).to_owned(),
                    digest: None,
                    base_url: "http://127.0.0.1:1/v1".into(),
                    runtime: "stub".into(),
                    runtime_version: Some("0".into()),
                    thinking: None,
                })
                .collect(),
            task_sets: vec![],
            prompt: PromptSpec {
                label: "plain".into(),
                system: None,
                user: "{task}".into(),
            },
            settings: Sampling {
                temperature: 0.7,
                top_p: 1.0,
                max_tokens: 64,
                stop: vec![],
                frequency_penalty: 0.0,
                presence_penalty: 0.0,
                reasoning_effort: "none".into(),
                context_length: 4096,
            },
            attempts: 1,
            retry_wait_ms: 0,
            in_flight: 1,
            call_limit_ms: 1_000,
            offset: 10,
            first_tasks: None,
            only_tasks: None,
            structure: None,
            prompts: Prompts::default(),
            more_room: None,
            recorded_as: BTreeMap::new(),
        }
    }

    fn stores(plan: Plan) -> Result<Vec<StorePlan>, RunError> {
        Runner::new(plan, "/nowhere").stores()
    }

    #[test]
    fn each_model_alone_is_one_store_for_each_model_under_the_plans_offset() {
        let alone = Experiment::EachModelAlone {
            same_offset_again: false,
        };
        let stores = stores(plan(alone, &["small", "org/big:4b"])).unwrap();
        let names: Vec<&str> = stores.iter().map(|store| store.name.as_str()).collect();
        assert_eq!(names, ["model-0-small", "model-1-org-big-4b"]);
        assert!(stores
            .iter()
            .all(|store| store.offset == 10 && store.branch.is_none()));
        assert_eq!(
            (stores[0].model(), stores[1].model()),
            ("small", "org/big:4b")
        );
        // The solver of the first two experiments is the one they
        // always had.
        assert!(stores.iter().all(|store| store.bare));
    }

    #[test]
    fn each_model_alone_and_again_is_each_models_store_and_then_a_branch_of_it() {
        let again = Experiment::EachModelAlone {
            same_offset_again: true,
        };
        let stores = stores(plan(again, &["small", "big"])).unwrap();
        let facts: Vec<(&str, &str, u64, Option<(&str, bool)>)> = stores
            .iter()
            .map(|store| {
                (
                    store.name.as_str(),
                    store.model(),
                    store.offset,
                    store
                        .branch
                        .as_ref()
                        .map(|branch| (branch.parent.as_str(), branch.reuse)),
                )
            })
            .collect();
        // Each model's two stores stand together, so that a model is
        // loaded once. The branch is under the same offset, and makes
        // every call again.
        assert_eq!(
            facts,
            [
                ("model-0-small", "small", 10, None),
                (
                    "model-0-small-same-offset",
                    "small",
                    10,
                    Some(("model-0-small", false))
                ),
                ("model-1-big", "big", 10, None),
                (
                    "model-1-big-same-offset",
                    "big",
                    10,
                    Some(("model-1-big", false))
                ),
            ]
        );
        // A plan that does not ask for it gets the stores alone.
        let plain: Experiment =
            serde_json::from_value(json!({"kind": "each_model_alone"})).unwrap();
        assert_eq!(
            plain,
            Experiment::EachModelAlone {
                same_offset_again: false
            }
        );
    }

    #[test]
    fn stores_are_not_kept_under_a_folder_icloud_can_sync() {
        let home = Path::new("/Users/someone");
        for (dir, folder) in [
            ("/Users/someone/Desktop/lab/out/stores", "Desktop"),
            ("/Users/someone/Documents/stores", "Documents"),
            (
                "/Users/someone/Library/Mobile Documents/com~apple~CloudDocs/x",
                "Library/Mobile Documents",
            ),
        ] {
            assert_eq!(
                synced_folder(Path::new(dir), home),
                Some(home.join(folder)),
                "{dir}"
            );
        }
        for dir in [
            "/Users/someone/graphreact-lab/stores/x",
            "/Users/someone/Desktop-not/stores",
            "/Users/other/Desktop/stores",
            "/private/var/folders/x/stores",
        ] {
            assert_eq!(synced_folder(Path::new(dir), home), None, "{dir}");
        }
    }

    #[test]
    fn repeats_are_branches_of_the_first_store_each_with_an_offset_of_its_own() {
        let experiment = Experiment::Repeats {
            repeats: 3,
            same_offset_again: true,
        };
        let stores = stores(plan(experiment, &["small"])).unwrap();
        let facts: Vec<(&str, u64, Option<(&str, &str, bool)>)> = stores
            .iter()
            .map(|store| {
                (
                    store.name.as_str(),
                    store.offset,
                    store.branch.as_ref().map(|branch| {
                        (branch.parent.as_str(), branch.label.as_str(), branch.reuse)
                    }),
                )
            })
            .collect();
        assert_eq!(
            facts,
            [
                ("first", 10, None),
                ("repeat-1", 11, Some(("first", "repeat", true))),
                ("repeat-2", 12, Some(("first", "repeat", true))),
                // The same offset again, with every call made again.
                ("same-offset", 10, Some(("first", "same offset", false))),
            ]
        );
        // Without it there are the repeats alone.
        let plain = Experiment::Repeats {
            repeats: 2,
            same_offset_again: false,
        };
        assert_eq!(
            super::tests::stores(plan(plain, &["small"])).unwrap().len(),
            2
        );
    }

    #[test]
    fn a_plan_that_cannot_be_carried_out_is_refused() {
        let repeats = Experiment::Repeats {
            repeats: 2,
            same_offset_again: false,
        };
        let alone = Experiment::EachModelAlone {
            same_offset_again: false,
        };
        for (bad, said) in [
            (plan(alone.clone(), &[]), "no model"),
            (plan(alone, &["a", "a"]), "twice"),
            (plan(repeats, &["a", "b"]), "one model"),
            (
                plan(
                    Experiment::Repeats {
                        repeats: 0,
                        same_offset_again: true,
                    },
                    &["a"],
                ),
                "no repeat",
            ),
        ] {
            let refused = stores(bad).unwrap_err().to_string();
            assert!(refused.contains(said), "{refused}");
        }
    }

    #[test]
    fn a_plan_is_read_from_a_file_with_its_task_sets_beside_it() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("plan.json");
        std::fs::write(
            &path,
            r#"{
                "name": "from a file",
                "experiment": {"kind": "repeats", "repeats": 3, "same_offset_again": true},
                "models": [{"name": "small", "base_url": "http://127.0.0.1:11434/v1", "runtime": "ollama"}],
                "task_sets": ["tasks/sums", "/elsewhere/words"],
                "prompt": {"label": "plain", "user": "{task}"},
                "settings": {"temperature": 0.2, "top_p": 0.9, "max_tokens": 128, "stop": [],
                             "frequency_penalty": 0.0, "presence_penalty": 0.0,
                             "reasoning_effort": "none", "context_length": 4096}
            }"#,
        )
        .unwrap();
        let plan = Plan::load(&path).unwrap();
        assert_eq!(
            plan.experiment,
            Experiment::Repeats {
                repeats: 3,
                same_offset_again: true
            }
        );
        assert_eq!(
            plan.task_sets,
            [
                dir.path().join("tasks/sums"),
                PathBuf::from("/elsewhere/words")
            ]
        );
        // What it did not say is the narrowest: one attempt, one call in
        // flight, five minutes a call, offset nought.
        assert_eq!(
            (
                plan.attempts,
                plan.retry_wait_ms,
                plan.in_flight,
                plan.call_limit_ms,
                plan.offset
            ),
            (1, 0, 1, 300_000, 0)
        );
        // A plan that says something the runner does not know is refused.
        std::fs::write(&path, r#"{"name": "x", "surprise": true}"#).unwrap();
        assert!(matches!(Plan::load(&path), Err(RunError::Plan(_))));
    }

    fn passes(store: &str, by_task: &[(&str, bool)]) -> Passes {
        Passes {
            store: store.to_owned(),
            by_task: by_task
                .iter()
                .map(|(task, passed)| ((*task).to_owned(), *passed))
                .collect(),
        }
    }

    #[test]
    fn models_passes_are_set_against_each_other_task_by_task() {
        let tasks: Vec<String> = ["s/1", "s/2", "s/3", "s/4", "s/5", "s/6"]
            .iter()
            .map(|task| (*task).to_owned())
            .collect();
        // Three stores. Task 1 is passed by all, 2 by none, 3 by the
        // first alone, 4 by the first two, 5 by the last alone. Task 6
        // is not finished in the last store.
        let stores = [
            passes(
                "a",
                &[
                    ("s/1", true),
                    ("s/2", false),
                    ("s/3", true),
                    ("s/4", true),
                    ("s/5", false),
                    ("s/6", true),
                ],
            ),
            passes(
                "b",
                &[
                    ("s/1", true),
                    ("s/2", false),
                    ("s/3", false),
                    ("s/4", true),
                    ("s/5", false),
                    ("s/6", true),
                ],
            ),
            passes(
                "c",
                &[
                    ("s/1", true),
                    ("s/2", false),
                    ("s/3", false),
                    ("s/4", false),
                    ("s/5", true),
                ],
            ),
        ];
        let said = across(&tasks, &stores);
        assert_eq!(said["stores"], json!(["a", "b", "c"]));
        // The task one store has yet to finish is left out, and said to be.
        assert_eq!(said["tasks_compared"], 5);
        assert_eq!(said["tasks_left_out_as_unfinished_in_some_store"], 1);
        assert_eq!(said["passed"], json!({"a": 3, "b": 2, "c": 2}));
        assert_eq!(
            said["passed_by_it_and_no_other"],
            json!({"a": ["s/3"], "b": [], "c": ["s/5"]})
        );
        assert_eq!(
            said["passed_by_both"],
            json!({
                "a": {"a": 3, "b": 2, "c": 1},
                "b": {"a": 2, "b": 2, "c": 1},
                "c": {"a": 1, "b": 1, "c": 2},
            })
        );
        assert_eq!(
            said["tasks_by_how_many_passed"],
            json!({"0": 1, "1": 2, "2": 1, "3": 1})
        );
        assert_eq!(said["passed_by_none"], json!(["s/2"]));
        assert_eq!(said["passed_by_every"], json!(["s/1"]));

        // A store's passes are taken from its tasks' lines, and only
        // from those of tasks that are finished.
        let line = |finished: bool, passed: bool| Line {
            value: Value::Null,
            finished,
            usable: passed,
            passed,
            why_not: None,
            thinking_chars: 0,
            think_tags: 0,
            thinking_exact: true,
            over_cap: 0,
            roles: Vec::new(),
            counted: BTreeMap::new(),
        };
        let mut taken = passes("d", &[]);
        taken.add("s/1", &line(true, true));
        taken.add("s/2", &line(true, false));
        taken.add("s/3", &line(false, false));
        assert_eq!(
            taken.by_task,
            BTreeMap::from([("s/1".to_owned(), true), ("s/2".to_owned(), false)])
        );

        // Over a part of the tasks, only that part is counted.
        let part = across(&tasks[..2], &stores);
        assert_eq!(part["tasks_compared"], 2);
        assert_eq!(part["passed"], json!({"a": 1, "b": 1, "c": 1}));
        assert_eq!(
            part["tasks_by_how_many_passed"],
            json!({"0": 1, "1": 0, "2": 0, "3": 1})
        );
    }

    #[test]
    fn a_file_is_written_with_its_keys_in_order() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("out.json");
        write_whole(
            &path,
            &json!({"b": 1, "a": {"z": [{"y": 1, "x": 2}], "c": null}}),
        )
        .unwrap();
        assert_eq!(
            std::fs::read_to_string(&path).unwrap(),
            "{\n  \"a\": {\n    \"c\": null,\n    \"z\": [\n      {\n        \"x\": 2,\n        \"y\": 1\n      }\n    ]\n  },\n  \"b\": 1\n}\n"
        );
        assert!(!path.with_extension("writing").exists());
    }

    #[test]
    fn a_stores_name_is_safe_as_a_directorys() {
        assert_eq!(
            safe("hf.co/ggml-org/SmolLM3-3B-GGUF:Q4_K_M"),
            "hf.co-ggml-org-SmolLM3-3B-GGUF-Q4-K-M"
        );
    }
}
