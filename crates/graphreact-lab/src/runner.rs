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
//! Two experiments:
//!
//! - **Each model alone.** One store for each model, holding every task
//!   set: the rate of usable answers with why the rest were not, the
//!   success rate, tokens and time. If asked, each model's store is
//!   followed by a branch of it under the same offset with every call
//!   made again.
//! - **Repeats.** One structure, run first under the plan's offset and
//!   then again under other offsets, each repeat a branch of the first
//!   store with an offset of its own. And once more under the first
//!   offset with every call made again, to see whether the same request
//!   gets the same answer.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use graphreact_kernel::{
    read_model, Branch, BranchError, BranchPlan, Components, Kernel, KernelConfig, KernelError,
    Model, Recording, ReplayError, SendError, Structure,
};
use graphreact_persistence::{
    EffectAdapterRegistry, Judge, Measure, RunId, RunStatus, RuntimeRecordV1, Score, ScoreSubject,
    StoreReader,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::chat::{ChatAnswer, ModelIdentity, Sampling};
use crate::http::{get_at_root, Endpoint, EndpointError};
use crate::judge::{CodeJudge, JudgeError, JUDGE_LABEL, PASSED, USABLE};
use crate::limit::InFlight;
use crate::model::{
    ModelAdapter, ANSWER_TOKENS, COMPLETION_TOKENS, DEFAULT_CALL_LIMIT, DEFAULT_DECLARED_DEADLINE,
    MODEL, PROMPT_TOKENS, QUEUED_MS, THINKING_TOKENS, WALL_MS,
};
use crate::ollama::definition;
use crate::outcome::{outcomes_of, Outcome};
use crate::same::first_difference;
use crate::seed::Seeds;
use crate::solver::{
    collector, collector_node, outcomes_edge, solver, solver_node, Prompt, PromptError,
    SolverProps, COLLECTOR, MODEL_ANSWER, SOLVER, TASK,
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

/// The solver node of every structure the runner sets up, and the
/// collector its outcomes go to.
pub const SOLVER_NODE: &str = "solver";
pub const COLLECTOR_NODE: &str = "answers";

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
    /// The runtime's version, where the runner cannot ask for it. An
    /// Ollama server is asked, and this is then not needed.
    #[serde(default)]
    pub runtime_version: Option<String>,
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
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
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
    /// Which of the plan's models its solver puts tasks to.
    model: usize,
    offset: u64,
    branch: Option<BranchOf>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct BranchOf {
    parent: String,
    label: String,
    reuse: bool,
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
    fn finished(&self, tasks: &[&Task]) -> bool {
        let runs = self.runs();
        tasks.iter().all(|task| {
            runs.get(&task.name)
                .is_some_and(|run| self.ended(run) && self.score(run).is_some())
        })
    }
}

fn score_of<'a>(scores: &'a [Score], run: &RunId) -> Option<&'a Score> {
    scores.iter().find(|score| {
        score.subject == ScoreSubject::Run(run.clone())
            && matches!(&score.judge, Judge::Host { label } if label == JUDGE_LABEL)
    })
}

/// The outcome of a run that has ended. A run that ended with none, as
/// one whose handler failed does, is a call that gave no answer.
pub(crate) fn outcome_of(
    log: &[RuntimeRecordV1],
    run: &RunId,
    status: Option<RunStatus>,
) -> Outcome {
    outcomes_of(log, run).into_iter().next().map_or_else(
        || Outcome::NoAnswer {
            kind: "no_outcome".to_owned(),
            error: format!("the run ended {status:?} with no outcome"),
        },
        |recorded| recorded.outcome,
    )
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
            if !names.insert((&model.name, &model.digest)) {
                return Err(RunError::Plan(format!(
                    "it names model `{}` twice",
                    model.name
                )));
            }
        }
        match plan.experiment {
            Experiment::EachModelAlone { same_offset_again } => Ok(plan
                .models
                .iter()
                .enumerate()
                .flat_map(|(at, model)| {
                    let name = format!("model-{at}-{}", safe(&model.name));
                    let again = same_offset_again.then(|| StorePlan {
                        name: format!("{name}-same-offset"),
                        model: at,
                        offset: plan.offset,
                        branch: Some(BranchOf {
                            parent: name.clone(),
                            label: "same offset".to_owned(),
                            reuse: false,
                        }),
                    });
                    let first = StorePlan {
                        name,
                        model: at,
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
                if repeats == 0 {
                    return Err(RunError::Plan("it asks for no repeat at all".into()));
                }
                let first = "first".to_owned();
                let mut stores = vec![StorePlan {
                    name: first.clone(),
                    model: 0,
                    offset: plan.offset,
                    branch: None,
                }];
                stores.extend((1..repeats).map(|at| StorePlan {
                    name: format!("repeat-{at}"),
                    model: 0,
                    offset: plan.offset + u64::from(at),
                    branch: Some(BranchOf {
                        parent: first.clone(),
                        label: "repeat".to_owned(),
                        reuse: true,
                    }),
                }));
                if same_offset_again {
                    stores.push(StorePlan {
                        name: "same-offset".to_owned(),
                        model: 0,
                        offset: plan.offset,
                        branch: Some(BranchOf {
                            parent: first,
                            label: "same offset".to_owned(),
                            reuse: false,
                        }),
                    });
                }
                Ok(stores)
            }
        }
    }

    fn components(&self, prompt: &Prompt, offset: u64) -> Components {
        Components::new()
            .register(SOLVER, solver(prompt.clone(), Seeds::with_offset(offset)))
            .register(COLLECTOR, collector())
    }

    fn props(&self, model: usize) -> SolverProps {
        SolverProps::new(
            self.plan.models[model].identity(),
            self.plan.settings.clone(),
        )
        .retrying(
            self.plan.attempts,
            Duration::from_millis(self.plan.retry_wait_ms),
        )
        .with_call_limit(self.call_limit())
    }

    /// The structure of a store: one solver and the collector.
    fn structure(&self, prompt: &Prompt, model: usize) -> Structure {
        let components = self.components(prompt, 0);
        Structure::new()
            .with_node(
                solver_node(&components, SOLVER_NODE, prompt, &self.props(model))
                    .expect("the solver is registered under its prompt"),
            )
            .with_node(
                collector_node(&components, COLLECTOR_NODE).expect("the collector is registered"),
            )
            .with_edge(outcomes_edge(SOLVER_NODE, COLLECTOR_NODE))
    }

    fn call_limit(&self) -> Duration {
        Duration::from_millis(self.plan.call_limit_ms)
    }

    fn adapters(&self, model: usize) -> Result<EffectAdapterRegistry, RunError> {
        let spec = &self.plan.models[model];
        // An Ollama server is asked, after each call, what context it
        // ran the model with. No other runtime can be.
        let adapter = ModelAdapter::new(InFlight::new(self.plan.in_flight));
        let adapter = if spec.runtime == OLLAMA {
            adapter.with_ollama_model(spec.identity(), &spec.base_url)?
        } else {
            adapter.with_model(spec.identity(), &spec.base_url)?
        };
        let mut registry = EffectAdapterRegistry::default();
        registry.register(MODEL, Arc::new(adapter));
        Ok(registry)
    }

    /// Carry the experiment out, or carry on with it, and write its
    /// results and its manifest.
    pub fn run(&self) -> Result<Report, RunError> {
        let prompt = self.plan.prompt.prompt()?;
        let sets = self.task_sets()?;
        let tasks: Vec<&Task> = sets.iter().flat_map(|set| &set.tasks).collect();
        let stores = self.stores()?;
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
            self.ask_runtime(&mut setup, store.model)?;
            write_whole(
                &setup_path,
                &serde_json::to_value(&setup).expect("valid JSON"),
            )?;
            let did = self.work(store, &prompt, &sets, &tasks)?;
            sent += did.0;
            judged += did.1;
        }

        let results = self.out.join(RESULTS);
        let manifest = self.out.join(MANIFEST);
        write_whole(&results, &self.results(&stores, &prompt, &sets)?)?;
        write_whole(&manifest, &self.manifest(&stores, &prompt, &sets, &setup)?)?;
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
    /// asked for its version and for the model's digest, and a digest
    /// other than the one the plan names stops the run. It is asked
    /// too what the model is defined as, and that is recorded.
    fn ask_runtime(&self, setup: &mut Setup, model: usize) -> Result<(), RunError> {
        let spec = &self.plan.models[model];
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
            said["version"] = asked("/api/version")?["version"].clone();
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
        }
        setup.runtimes.insert(spec.name.clone(), said);
        Ok(())
    }

    /// Do what is left to do in one store. Gives how many tasks were
    /// sent and how many runs were judged.
    fn work(
        &self,
        store: &StorePlan,
        prompt: &Prompt,
        sets: &[TaskSet],
        tasks: &[&Task],
    ) -> Result<(usize, usize), RunError> {
        let root = self.store_root(&store.name);
        let config = KernelConfig::new(&root);
        let components = self.components(prompt, store.offset);
        let adapters = self.adapters(store.model)?;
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
                        self.structure(prompt, store.model),
                    )?
                };
                // Send in what has not been sent. The kernel refuses the
                // host at a full node, and the runner asks again.
                let already = Read::of(&root)?.map(|read| read.runs()).unwrap_or_default();
                for task in tasks
                    .iter()
                    .filter(|task| !already.contains_key(&task.name))
                {
                    let message = json!({ "task": task.name, "prompt": task.prompt });
                    loop {
                        match kernel.send(SOLVER_NODE, TASK, message.clone()) {
                            Ok(_) => break,
                            Err(SendError::Full(_)) if began.elapsed() < self.patience => {
                                kernel.wait_until(Duration::from_secs(1), |model| {
                                    model.no_room(SOLVER_NODE).is_none()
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
                let parent = self.store_root(&branch.parent);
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
                        .iter()
                        .filter_map(|task| by_task.get(&task.name))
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
                    let plan = BranchPlan::new(branch.label.clone(), runs)
                        .with_wait(self.call_limit() + Duration::from_secs(60));
                    let plan = if branch.reuse {
                        plan
                    } else {
                        plan.without_reuse()
                    };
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
            tasks.iter().all(|task| {
                log_runs
                    .get(&task.name)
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
        let mut judged = 0;
        for set in sets {
            for task in &set.tasks {
                let Some(run) = runs.get(&task.name) else {
                    continue;
                };
                if score_of(&kernel.scores(), run).is_some() {
                    continue;
                }
                let outcome = outcome_of(&read.log, run, kernel.run_status(run));
                self.judge.score(&kernel, run, &set.image, task, &outcome)?;
                judged += 1;
            }
        }
        kernel.shutdown();
        Ok((sent, judged))
    }

    /// The results, worked out from the stores.
    fn results(
        &self,
        stores: &[StorePlan],
        prompt: &Prompt,
        sets: &[TaskSet],
    ) -> Result<Value, RunError> {
        let mut listed = Vec::new();
        // Each model's own store, and which of its finished tasks
        // passed: what the models are set against each other by.
        let mut alone: Vec<Passes> = Vec::new();
        for store in stores {
            let root = self.store_root(&store.name);
            let Some(read) = Read::of(&root)? else {
                listed.push(json!({ "store": store.name, "made": false }));
                continue;
            };
            let runs = read.runs();
            let mut by_set = BTreeMap::new();
            let mut tasks = Vec::new();
            let mut passes = Passes {
                store: store.name.clone(),
                by_task: BTreeMap::new(),
            };
            for set in sets {
                let mut sum = Sum::default();
                for task in &set.tasks {
                    let line = task_line(&read, runs.get(&task.name), task, &set.name);
                    sum.add(&line);
                    passes.add(&task.name, &line);
                    tasks.push(line.value);
                }
                by_set.insert(set.name.clone(), sum.value());
            }
            if store.branch.is_none() {
                alone.push(passes);
            }
            let mut entry = json!({
                "store": store.name,
                "made": true,
                "model": self.plan.models[store.model].identity(),
                "offset": store.offset,
                "by_set": by_set,
                "tasks": tasks,
            });
            if let Some(branch) = &store.branch {
                entry["branch_of"] = json!(branch.parent);
                entry["label"] = json!(branch.label);
                entry["calls_reused_where_identical"] = json!(branch.reuse);
                entry["against_the_first"] =
                    self.against(&read, &branch.parent, prompt, store.model, &runs)?;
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
        if alone.len() > 1 {
            let names = |set: &TaskSet| -> Vec<String> {
                set.tasks.iter().map(|task| task.name.clone()).collect()
            };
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
        Ok(results)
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
        prompt: &Prompt,
        model: usize,
        runs: &BTreeMap<String, RunId>,
    ) -> Result<Value, RunError> {
        let Some(parent) = Read::of(&self.store_root(parent))? else {
            return Ok(Value::Null);
        };
        let genesis = self.structure(prompt, model);
        let of_run = |read: &Read, run: &RunId| {
            Recording::of(&genesis, &read.log, std::slice::from_ref(run))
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
        prompt: &Prompt,
        sets: &[TaskSet],
        setup: &Setup,
    ) -> Result<Value, RunError> {
        let plan = &self.plan;
        let mut listed = Vec::new();
        for store in stores {
            let made = Read::of(&self.store_root(&store.name))?;
            listed.push(json!({
                "store": store.name,
                "path": store.name,
                "model": plan.models[store.model].identity(),
                "offset": store.offset,
                "structure": hex(&self.structure(prompt, store.model).digest().0),
                "branch_of": store.branch.as_ref().map(|branch| &branch.parent),
                "label": store.branch.as_ref().map(|branch| &branch.label),
                "calls_reused_where_identical": store.branch.as_ref().map(|branch| branch.reuse),
                "seeds": made.map(|read| seeds_in(&read.log, None)),
            }));
        }
        Ok(json!({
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
            "prompt": {
                "label": plan.prompt.label,
                "version": prompt.version(),
                "system": plan.prompt.system,
                "user": plan.prompt.user,
            },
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
        }))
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

/// One task's line in the results, and what of it is summed.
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

fn task_line(read: &Read, run: Option<&RunId>, task: &Task, set: &str) -> Line {
    let mut counted = BTreeMap::new();
    let Some(run) = run else {
        return Line {
            value: json!({ "task": task.name, "set": set, "sent": false, "finished": false }),
            finished: false,
            usable: false,
            passed: false,
            why_not: None,
            thinking_chars: 0,
            think_tags: 0,
            counted,
        };
    };
    let status = read.model.run_status(run);
    let score = read.score(run);
    let finished = read.ended(run) && score.is_some();
    let outcome = read.ended(run).then(|| outcome_of(&read.log, run, status));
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
    let why_not = match &outcome {
        Some(Outcome::Unusable { why, .. }) => Some(("unusable", why.as_str().to_owned())),
        Some(Outcome::NoAnswer { kind, .. }) => Some(("no_answer", kind.clone())),
        _ => None,
    };
    let mut value = json!({
        "task": task.name,
        "set": set,
        "sent": true,
        "finished": finished,
        "run": run.as_str(),
        "status": status.map(|status| format!("{status:?}")),
        "seeds": seeds_in(&read.log, Some(run)),
        "outcome": outcome.as_ref().map(Outcome::message_type),
        "why": why_not.as_ref().map(|(_, why)| why),
        // The last reply the model gave: how the endpoint said it
        // ended, and how its thinking was told from its answer.
        "finish_reason": replies.last().map(|reply| &reply.finish_reason),
        "thinking_counted": replies
            .last()
            .and_then(|reply| reply.usage)
            .map(|usage| usage.thinking_counted),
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

    fn value(&self) -> Value {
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
        });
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
        "../graphreact-persistence",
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
        assert_eq!((stores[0].model, stores[1].model), (0, 1));
    }

    #[test]
    fn each_model_alone_and_again_is_each_models_store_and_then_a_branch_of_it() {
        let again = Experiment::EachModelAlone {
            same_offset_again: true,
        };
        let stores = stores(plan(again, &["small", "big"])).unwrap();
        let facts: Vec<(&str, usize, u64, Option<(&str, bool)>)> = stores
            .iter()
            .map(|store| {
                (
                    store.name.as_str(),
                    store.model,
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
                ("model-0-small", 0, 10, None),
                (
                    "model-0-small-same-offset",
                    0,
                    10,
                    Some(("model-0-small", false))
                ),
                ("model-1-big", 1, 10, None),
                (
                    "model-1-big-same-offset",
                    1,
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
            (plan(alone, &[]), "no model"),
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
