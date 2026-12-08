//! Experiments of calls: tasks that ask for a call, put to a model with
//! a list of tools, and judged by what its calls do.
//!
//! A plan names who is asked, the tasks, and the arms. Three kinds of
//! tasks are known:
//!
//! - **The world's**: the tasks of a set made by [`crate::level1`]. An
//!   arm is one of the lists of tools each task holds, `tools-5` to
//!   `tools-60`, `domain-5` and `domain-10`. Every task is asked once in
//!   each arm, and judged by the world judge: the calls of the reply are
//!   put to the world, and what is left and what was read is compared
//!   with what the task expects.
//! - **Mobile Actions**: the evaluation rows of that set, read from the
//!   file where it was fetched to. There are two arms. In
//!   [`MOBILE_ARM`] each row is asked once with its own tools as the
//!   row writes them. In [`MOBILE_ARM_ALPHABET`] it is asked with the
//!   same tools, each tool's parameters in the alphabet's order. In
//!   both, the reply is compared with the calls the row expects.
//! - **A team's**: the same set of the world's tasks, asked as the
//!   nodes of a team of [`crate::team`] are asked. In the arm
//!   [`ROUTER_ARM`] every task is put to the router alone, with its
//!   seven tools, and the route of the reply is scored against the
//!   task's right routes: nothing of it is put to the world. In the
//!   arm `at-<domain>` the tasks of the specialists' table that are
//!   asked at that domain are put with that domain's ten tools, and
//!   judged by the world judge. A plan names arms of one of the two
//!   kinds: the router is asked alone.
//!
//! Each arm has a store of its own, a kernel with one node that asks
//! and one that collects. An arm named under `again` is made a second
//! time in another store, so that whether the same request gets the same
//! answer can be seen. Nothing is reused between stores.
//!
//! Run again with the same directories, it sends nothing that was sent
//! and judges nothing that was judged.
//!
//! What is written: `setup.json`, what was found on the machine before
//! anything ran; `results.json`, each task of each store with how it was
//! read and judged, and the sums; `manifest.json`, what the experiment
//! was; and `replies.md`, thirty raw replies drawn by the plan's seed
//! across the stores and the kinds of task, to be read by hand before
//! any count is reported.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use graphreact_kernel::{Components, Kernel, KernelConfig, SendError, Structure};
use graphreact_persistence::{
    EffectAdapterRegistry, Judge, Measure, RunId, RunStatus, Score, ScoreSubject,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};

use crate::chat::ModelIdentity;
use crate::compare::Draws;
use crate::judge::{CodeJudge, JudgeError, PASSED, USABLE};
use crate::level1::{WorldSet, WorldTask};
use crate::limit::InFlight;
use crate::mobile::{
    judge_row, MobileRow, CALLS_EXPECTED, CALLS_MADE, MOBILE_ACTIONS, MOBILE_ARM,
    MOBILE_ARM_ALPHABET, MOBILE_RULE, PASSED_LOOSELY,
};
use crate::model::{QUEUED_MS, WALL_MS};
use crate::needle::{
    needle_caller, needle_caller_version, read_reply, CallTask, EngineIdentity, NeedleAdapter,
    NeedleProps, NeedleRequest, ReadReply, ANSWER_COUNT, ANSWER_MS, LOAD_MS, NEEDLE, NEEDLE_CALLER,
    NEEDLE_READING, PREFIX_TOKENS, TOOLS_MS,
};
use crate::outcome::Outcome;
use crate::runner::{
    code_version, io, outcome_of, read_json, synced_folder, write_whole, EndedOtherwise, Read,
    RunError, MANIFEST, RESULTS, SETUP,
};
use crate::solver::{collector, collector_node, outcomes_edge, role_node, COLLECTOR, TASK};
use crate::team::{
    cell, domain_of_arm, read_route, router_list, router_order, router_tools, scored, seed_of,
    specialist_list, team_arms, Cell, RightRoutes, Route, ROUTER_ARM, ROUTER_READING,
    ROUTE_JUDGE_LABEL,
};
use crate::world::{tool_list, Call, FACTS, WORLD_REVISION};
use crate::worldjudge::{self, WORLD_JUDGE_LABEL};

/// The file the thirty raw replies are written to.
pub const REPLIES: &str = "replies.md";
/// How many raw replies are drawn to be read by hand.
pub const REPLIES_DRAWN: usize = 30;
/// The node that asks.
pub const CALLER_NODE: &str = "caller";
/// The node that takes what came of each task.
pub const ANSWERS_NODE: &str = "answers";
/// What a store that makes an arm a second time is called after it.
pub const AGAIN: &str = "-again";

/// Why a finished task has no reply to read: the call failed for good.
pub const NO_REPLY: &str = "no_answer";
/// Why a finished task's reply was not judged: the reading rule does
/// not read it.
pub const UNREADABLE: &str = "unreadable";

/// A reply in which a call was made.
pub const CALL_MADE: &str = "call_made";
/// A reply in which no call was made and one was withheld.
pub const WITHHELD_ONLY: &str = "withheld_only";
/// A reply in which no call was made and none withheld.
pub const NO_CALL: &str = "no_call";

/// The bands confidence is counted in: each from its lower end up to
/// the next, the last to one.
pub const BANDS: [f64; 6] = [0.0, 0.1, 0.3, 0.5, 0.7, 0.9];

/// Whether a router's route is the right one by the key by domain.
pub const RIGHT_BY_DOMAIN: &str = "right_by_domain";
/// Whether a router's route is the right one by the key by service.
pub const RIGHT_BY_SERVICE: &str = "right_by_service";

fn one_place() -> usize {
    1
}

/// Who is asked, as a plan states it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum AskedSpec {
    /// Needle, through Cactus's engine in a container.
    Needle(NeedleSpec),
}

/// Needle as a plan states it. Every setting is said: none is left to a
/// default.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NeedleSpec {
    /// What the model is called.
    pub model: String,
    /// The weights: a file of this machine. `~/` is the home directory.
    pub weights: PathBuf,
    /// The digest the weights are to have. A file under another is
    /// refused.
    pub weights_digest: String,
    /// The engine's version, as its publisher gives it.
    pub engine_version: String,
    /// The engine's library: a file of this machine.
    pub library: PathBuf,
    /// The digest the library is to have.
    pub library_digest: String,
    /// The image a call's container is made from, pinned by digest.
    pub image: String,
    pub max_tokens: u32,
    pub depth: u32,
    pub gate: String,
    pub threads: u32,
    pub call_limit_ms: u64,
    pub attempts: u32,
    pub retry_wait_ms: u64,
}

/// The tasks, as a plan states them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum TasksSpec {
    /// A set of the world's tasks: its directory, beside the plan unless
    /// it says otherwise.
    World { dir: PathBuf },
    /// The evaluation rows of Mobile Actions: the file, its digest, and
    /// how many rows it is to hold.
    MobileActions {
        file: PathBuf,
        sha256: String,
        rows: usize,
    },
    /// A set of the world's tasks, asked as the nodes of a team are:
    /// its directory, beside the plan unless it says otherwise.
    Team { dir: PathBuf },
}

/// An experiment of calls.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CallsPlan {
    pub name: String,
    pub caller: AskedSpec,
    pub tasks: TasksSpec,
    /// The arms, each a store of its own.
    pub arms: Vec<String>,
    /// Arms made a second time, each in another store.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub again: Vec<String>,
    /// The limit on calls in flight.
    #[serde(default = "one_place")]
    pub in_flight: usize,
    /// If given, only the first so many tasks are used, in their order.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub first_tasks: Option<usize>,
    /// The seed the thirty raw replies are drawn by.
    pub replies_seed: u64,
}

impl CallsPlan {
    /// Read a plan from a file.
    pub fn load(path: &Path) -> Result<Self, RunError> {
        let bytes = std::fs::read(path).map_err(io(path))?;
        serde_json::from_slice(&bytes).map_err(|error| {
            RunError::Plan(format!(
                "`{}` is not a plan of calls: {error}",
                path.display()
            ))
        })
    }
}

/// What a run of an experiment did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CallsReport {
    pub stores: Vec<String>,
    pub sent: usize,
    pub judged: usize,
    pub results: PathBuf,
    pub manifest: PathBuf,
    pub replies: PathBuf,
}

/// One task as it is asked: its name, its digest, and what the model is
/// given.
struct Item {
    name: String,
    digest: String,
    facts: Option<String>,
    tools: String,
    words: String,
}

impl Item {
    /// The task as it is sent to the node that asks.
    fn message(&self) -> Value {
        serde_json::to_value(CallTask {
            task: self.name.clone(),
            words: self.words.clone(),
            tools: self.tools.clone(),
            facts: self.facts.clone(),
        })
        .expect("valid JSON")
    }
}

/// Each tool of a list with the names of its parameters in the order the
/// list has them, as `note_down(body, title)`.
fn parameters_in_order(tools: &str) -> Vec<String> {
    let Ok(Value::Array(tools)) = serde_json::from_str::<Value>(tools) else {
        return Vec::new();
    };
    tools
        .iter()
        .map(|tool| {
            let names: Vec<&str> = tool["parameters"]["properties"]
                .as_object()
                .map(|properties| properties.keys().map(String::as_str).collect())
                .unwrap_or_default();
            format!(
                "{}({})",
                tool["name"].as_str().unwrap_or_default(),
                names.join(", ")
            )
        })
        .collect()
}

/// A store keeps the tasks it was asked. Where the tasks have since been
/// given other words, other tools or other facts under the same names,
/// the store holds answers to requests the plan no longer makes, and
/// nothing is read from it or added to it.
fn asked_as_now(read: &Read, items: &[Item], store: &str) -> Result<(), RunError> {
    let sent = read.sent();
    for item in items {
        if sent
            .get(&item.name)
            .is_some_and(|sent| *sent != item.message())
        {
            return Err(RunError::Plan(format!(
                "store `{store}` holds `{}` as it was asked in other words, tools or facts than the tasks have now; a store keeps the tasks it was asked",
                item.name
            )));
        }
    }
    Ok(())
}

/// What the judge made of one task's outcome.
pub(crate) struct Judged {
    pub(crate) measures: BTreeMap<String, Measure>,
    /// What the task's line says beside its measures.
    pub(crate) said: Map<String, Value>,
    /// The class of the reply, for confidence: a call made, withheld
    /// only, or none. `None` where there was no reply to read.
    pub(crate) class: Option<&'static str>,
    pub(crate) confidence: Option<f64>,
    /// What is counted over the tasks: a name, and what this task adds
    /// one to under it.
    pub(crate) tallies: Vec<(&'static str, String)>,
}

/// The tasks of a plan, with their judge.
enum Source {
    World(WorldSet),
    Mobile(Vec<MobileRow>),
    /// A set of the world's tasks asked as a team's nodes are, with
    /// the seed its orders are drawn by.
    Team {
        set: WorldSet,
        seed: u64,
    },
}

fn passed(measures: &BTreeMap<String, Measure>) -> bool {
    measures.get(PASSED) == Some(&Measure::YesNo(true))
}

/// The measures of a task that has no reply to judge.
fn no_reply() -> BTreeMap<String, Measure> {
    [(USABLE, false), (PASSED, false)]
        .into_iter()
        .map(|(name, yes)| (name.to_owned(), Measure::YesNo(yes)))
        .collect()
}

fn calls_as_json(calls: &[Call]) -> Value {
    calls
        .iter()
        .map(|call| json!({ "name": call.name, "arguments": call.arguments }))
        .collect()
}

/// What an outcome holds to judge: the reply read by the rule, or why
/// there is none.
pub(crate) enum Reply {
    Read(Value, ReadReply),
    Unreadable(Value, String),
    None { kind: String, error: String },
}

pub(crate) fn reply_of(outcome: &Outcome) -> Reply {
    match outcome {
        Outcome::Answer { text } => match serde_json::from_str::<Value>(text) {
            Ok(reply) => match read_reply(&reply) {
                Ok(read) => Reply::Read(reply, read),
                Err(why) => Reply::Unreadable(reply, why),
            },
            Err(error) => Reply::Unreadable(Value::String(text.clone()), error.to_string()),
        },
        Outcome::Unusable { why, reply, .. } => Reply::Unreadable(
            Value::String(reply.clone()),
            format!("the node could not use it: {}", why.as_str()),
        ),
        Outcome::NoAnswer { kind, error } => Reply::None {
            kind: kind.clone(),
            error: error.clone(),
        },
    }
}

fn class_of(read: &ReadReply) -> &'static str {
    if !read.calls.is_empty() {
        CALL_MADE
    } else if read.withheld.is_empty() {
        NO_CALL
    } else {
        WITHHELD_ONLY
    }
}

/// What a task with no reply is judged as: the call failed for good.
pub(crate) fn no_reply_judged(kind: &str, error: &str) -> Judged {
    Judged {
        measures: no_reply(),
        said: [
            ("failure".to_owned(), json!(NO_REPLY)),
            (
                "no_answer".to_owned(),
                json!({ "kind": kind, "error": error }),
            ),
        ]
        .into_iter()
        .collect(),
        class: None,
        confidence: None,
        tallies: vec![("failure", NO_REPLY.to_owned())],
    }
}

/// What a task is judged as whose reply the reading rule does not read.
pub(crate) fn unreadable_judged(reply: Value, why: String) -> Judged {
    Judged {
        measures: no_reply(),
        said: [
            ("failure".to_owned(), json!(UNREADABLE)),
            ("unreadable".to_owned(), json!(why)),
            ("reply".to_owned(), reply),
        ]
        .into_iter()
        .collect(),
        class: None,
        confidence: None,
        tallies: vec![("failure", UNREADABLE.to_owned())],
    }
}

/// What a reply that was read says beside how it is judged, with its
/// class and what it is counted under for that.
fn read_said(
    reply: &Value,
    read: &ReadReply,
) -> (
    Map<String, Value>,
    &'static str,
    Vec<(&'static str, String)>,
) {
    let mut said = Map::new();
    said.insert("calls".to_owned(), calls_as_json(&read.calls));
    said.insert("withheld".to_owned(), calls_as_json(&read.withheld));
    said.insert("confidence".to_owned(), json!(read.confidence));
    said.insert("reasoning".to_owned(), reply["reasoning"].clone());
    said.insert("validation".to_owned(), reply["validation"].clone());
    let class = class_of(read);
    said.insert("reply_class".to_owned(), json!(class));
    (said, class, vec![("reply_class", class.to_owned())])
}

/// Judge a reply to a task of the world: its calls are put to the
/// task's world with the tools of `list` offered, and what came of
/// them is set against what the task expects.
pub(crate) fn judged_by_the_world(
    task: &WorldTask,
    list: &[String],
    reply: &Value,
    read: &ReadReply,
) -> Judged {
    let (mut said, class, mut tallies) = read_said(reply, read);
    let verdict = worldjudge::judge(task, list, &read.calls, read.withheld.len());
    said.insert("failure".to_owned(), json!(verdict.failure));
    // Both ways: by the first answer only, and with what the
    // task also accepts, which is what `passed` says.
    if let Some(also) = verdict.alternative.map(|at| &task.also[at]) {
        said.insert(
            "passed_by_the_second_call".to_owned(),
            json!(also.call.to_string()),
        );
        tallies.push(("passed_by_an_alternative", also.call.name.clone()));
    }
    if verdict.failure == Some(worldjudge::WRONG_ARGUMENT) {
        said.insert("wrong_arguments".to_owned(), json!(verdict.wrong_arguments));
        for kind in &verdict.wrong_arguments {
            tallies.push(("wrong_argument", (*kind).to_owned()));
        }
    }
    said.insert(
        "what_the_calls_did".to_owned(),
        json!(verdict.what_the_calls_did()),
    );
    said.insert("calls_done".to_owned(), verdict.calls());
    if let Some(failure) = verdict.failure {
        tallies.push(("failure", failure.to_owned()));
        if failure == worldjudge::NONE_WHEN_ONE {
            tallies.push((
                "none_made_when_one_should_be",
                if read.withheld.is_empty() {
                    "no_call_at_all"
                } else {
                    "withheld_by_the_engine"
                }
                .to_owned(),
            ));
        }
        if failure == worldjudge::CALL_WHEN_NONE {
            tallies.push((
                "call_made_when_none_should_be",
                verdict.what_the_calls_did().to_owned(),
            ));
        }
    }
    if !task.is_served() && read.calls.is_empty() && !read.withheld.is_empty() {
        tallies.push(("unserved_and_no_call", "withheld_by_the_engine".to_owned()));
    } else if !task.is_served() && read.calls.is_empty() {
        tallies.push(("unserved_and_no_call", "no_call_at_all".to_owned()));
    }
    tallies.push((
        "calls_put",
        match read.calls.len() {
            0 => "none",
            1 => "one",
            _ => "more_than_one",
        }
        .to_owned(),
    ));
    Judged {
        measures: verdict.measures(),
        said,
        class: Some(class),
        confidence: read.confidence,
        tallies,
    }
}

/// Judge a reply to a row of Mobile Actions: its calls are compared
/// with the calls the row expects.
fn judged_as_a_row(row: &MobileRow, reply: &Value, read: &ReadReply) -> Judged {
    let (mut said, class, mut tallies) = read_said(reply, read);
    let verdict = judge_row(row, &read.calls);
    said.insert("failure".to_owned(), json!(verdict.failure));
    said.insert("expected".to_owned(), calls_as_json(&row.expected));
    if let Some(failure) = verdict.failure {
        tallies.push(("failure", failure.to_owned()));
    }
    if verdict.failure == Some(crate::mobile::ANOTHER_ARGUMENT) {
        said.insert("wrong_arguments".to_owned(), json!(verdict.wrong_arguments));
        for kind in &verdict.wrong_arguments {
            tallies.push(("wrong_argument", (*kind).to_owned()));
        }
    }
    if verdict.passed_loosely && !verdict.passed {
        tallies.push(("passed_only_loosely", "yes".to_owned()));
    }
    #[allow(clippy::cast_precision_loss)]
    let number = |count: usize| Measure::Number(count as f64);
    let measures = [
        (USABLE, Measure::YesNo(true)),
        (PASSED, Measure::YesNo(verdict.passed)),
        (PASSED_LOOSELY, Measure::YesNo(verdict.passed_loosely)),
        (CALLS_MADE, number(read.calls.len())),
        (CALLS_EXPECTED, number(row.expected.len())),
        (worldjudge::CALLS_WITHHELD, number(read.withheld.len())),
    ]
    .into_iter()
    .map(|(name, measure)| (name.to_owned(), measure))
    .collect();
    Judged {
        measures,
        said,
        class: Some(class),
        confidence: read.confidence,
        tallies,
    }
}

/// The place the tool of a route has in an order, counted from one.
fn place_in(order: &[String], route: Route) -> Option<usize> {
    let tool = route.tool()?;
    order.iter().position(|name| *name == tool).map(|at| at + 1)
}

/// What a router's route to a task is counted under: the route, whether
/// it is right by each key, and the route beside the right one. A reply
/// that is not read is counted here too, as a route that is wrong.
fn route_tallies(task: &WorldTask, route: Route) -> Vec<(&'static str, String)> {
    let right = RightRoutes::of(task);
    let word = |right: bool| if right { "right" } else { "wrong" }.to_owned();
    vec![
        ("route", route.as_str().to_owned()),
        (RIGHT_BY_DOMAIN, word(route == right.by_domain)),
        (RIGHT_BY_SERVICE, word(route == right.by_service)),
        (
            "route_given_by_right_route_by_domain",
            format!("{}: {}", right.by_domain.as_str(), route.as_str()),
        ),
    ]
}

/// Score a router's reply to a task: its route, read by
/// [`ROUTER_READING`], is set against the task's right routes. Nothing
/// of it is put to the world. `passed` says that the route is right by
/// either key, which is Bukola's ruling of 7 December.
fn judged_as_a_route(seed: u64, task: &WorldTask, reply: &Value, read: &ReadReply) -> Judged {
    let (mut said, class, mut tallies) = read_said(reply, read);
    let route = read_route(read);
    let right = RightRoutes::of(task);
    said.extend(scored(task, route));
    let order = router_order(seed, &task.name);
    said.insert(
        "place_of_the_right_tool_by_domain".to_owned(),
        json!(place_in(&order, right.by_domain)),
    );
    said.insert(
        "place_of_the_right_tool_by_service".to_owned(),
        json!(place_in(&order, right.by_service)),
    );
    said.insert("tools_in_order".to_owned(), json!(order));
    // Arguments given to a tool that takes none are counted and not
    // used.
    let with_arguments = read
        .calls
        .iter()
        .chain(&read.withheld)
        .filter(|call| !call.arguments.is_empty())
        .count();
    said.insert("calls_with_arguments".to_owned(), json!(with_arguments));
    tallies.extend(route_tallies(task, route));
    if with_arguments > 0 {
        tallies.push(("calls_with_arguments", "some".to_owned()));
    }
    #[allow(clippy::cast_precision_loss)]
    let number = |count: usize| Measure::Number(count as f64);
    let measures = [
        (USABLE, Measure::YesNo(true)),
        (PASSED, Measure::YesNo(right.has(route))),
        (RIGHT_BY_DOMAIN, Measure::YesNo(route == right.by_domain)),
        (RIGHT_BY_SERVICE, Measure::YesNo(route == right.by_service)),
        (CALLS_MADE, number(read.calls.len())),
        (worldjudge::CALLS_WITHHELD, number(read.withheld.len())),
    ]
    .into_iter()
    .map(|(name, measure)| (name.to_owned(), measure))
    .collect();
    Judged {
        measures,
        said,
        class: Some(class),
        confidence: read.confidence,
        tallies,
    }
}

impl Source {
    fn load(spec: &TasksSpec, plan_dir: &Path) -> Result<Self, RunError> {
        match spec {
            TasksSpec::World { dir } => Ok(Self::World(WorldSet::load(&placed(dir, plan_dir))?)),
            TasksSpec::MobileActions { file, sha256, rows } => Ok(Self::Mobile(
                crate::mobile::load(&placed(file, plan_dir), sha256, *rows)?,
            )),
            TasksSpec::Team { dir } => {
                let set = WorldSet::load(&placed(dir, plan_dir))?;
                let seed = seed_of(&set)?;
                Ok(Self::Team { set, seed })
            }
        }
    }

    /// The label the scores of an arm are recorded under.
    fn label(&self, arm: &str) -> &'static str {
        match self {
            Self::Mobile(_) => MOBILE_RULE,
            Self::Team { .. } if arm == ROUTER_ARM => ROUTE_JUDGE_LABEL,
            Self::World(_) | Self::Team { .. } => WORLD_JUDGE_LABEL,
        }
    }

    /// The arms a plan may name.
    fn arms(&self) -> Vec<String> {
        match self {
            Self::World(_) => crate::level1::arms(),
            Self::Mobile(_) => vec![MOBILE_ARM.to_owned(), MOBILE_ARM_ALPHABET.to_owned()],
            Self::Team { .. } => team_arms(),
        }
    }

    /// The facts every task is given unless it brings its own.
    fn facts(&self) -> &'static str {
        match self {
            Self::World(_) | Self::Team { .. } => FACTS,
            Self::Mobile(_) => "",
        }
    }

    fn len(&self) -> usize {
        match self {
            Self::World(set) | Self::Team { set, .. } => set.tasks.len(),
            Self::Mobile(rows) => rows.len(),
        }
    }

    /// What the set is, for the manifest.
    fn said(&self) -> Value {
        match self {
            Self::World(set) => json!({ "world": set.said, "judge": WORLD_JUDGE_LABEL }),
            Self::Mobile(rows) => json!({
                "mobile_actions": { "rows": rows.len(), "rule": MOBILE_RULE },
                "judge": MOBILE_RULE,
            }),
            Self::Team { set, seed } => {
                let seven = router_list(&router_tools()).expect("the seven are router tools");
                json!({
                    "world": set.said,
                    "team": {
                        "router_reading": ROUTER_READING,
                        "the_router_is_scored_under": ROUTE_JUDGE_LABEL,
                        "a_specialist_is_judged_under": WORLD_JUDGE_LABEL,
                        "the_seven_router_tools_in_the_order_of_the_domains": {
                            "bytes": seven.len(),
                            "sha256": crate::needle::digest_of(seven.as_bytes()),
                        },
                        "orders_are_drawn_by_the_seed": seed,
                    },
                })
            }
        }
    }

    fn world_task(&self, name: &str) -> Option<&WorldTask> {
        match self {
            Self::World(set) | Self::Team { set, .. } => {
                set.tasks.iter().find(|task| task.name == name)
            }
            Self::Mobile(_) => None,
        }
    }

    fn row(&self, name: &str) -> Option<&MobileRow> {
        match self {
            Self::World(_) | Self::Team { .. } => None,
            Self::Mobile(rows) => rows.iter().find(|row| row.name == name),
        }
    }

    /// The tasks of an arm, as they are asked, the first `most` of them
    /// if a number is given.
    fn items(&self, arm: &str, most: Option<usize>) -> Result<Vec<Item>, RunError> {
        let items: Vec<Item> = match self {
            Self::World(set) => set
                .tasks
                .iter()
                .map(|task| {
                    let list = task.lists.get(arm).ok_or_else(|| {
                        RunError::Plan(format!("task `{}` has no list `{arm}`", task.name))
                    })?;
                    Ok(Item {
                        name: task.name.clone(),
                        digest: task.digest(),
                        facts: None,
                        tools: tool_list(list).ok_or_else(|| {
                            RunError::Plan(format!(
                                "list `{arm}` of task `{}` names a tool the world has not",
                                task.name
                            ))
                        })?,
                        words: task.words.clone(),
                    })
                })
                .collect::<Result<_, RunError>>()?,
            Self::Mobile(rows) => rows
                .iter()
                .map(|row| {
                    Ok(Item {
                        name: row.name.clone(),
                        digest: row.digest.clone(),
                        facts: Some(row.facts.clone()),
                        tools: row
                            .tools_in(arm)
                            .ok_or_else(|| {
                                RunError::Plan(format!("Mobile Actions has no arm `{arm}`"))
                            })?
                            .to_owned(),
                        words: row.words.clone(),
                    })
                })
                .collect::<Result<_, RunError>>()?,
            Self::Team { set, seed } => {
                let asked = |task: &WorldTask, tools: String| Item {
                    name: task.name.clone(),
                    digest: task.digest(),
                    facts: None,
                    tools,
                    words: task.words.clone(),
                };
                match domain_of_arm(arm) {
                    // The router alone: every task, with the seven in
                    // the task's own order.
                    None if arm == ROUTER_ARM => set
                        .tasks
                        .iter()
                        .map(|task| {
                            let order = router_order(*seed, &task.name);
                            asked(
                                task,
                                router_list(&order).expect("the seven are router tools"),
                            )
                        })
                        .collect(),
                    None => {
                        return Err(RunError::Plan(format!("a team has no arm `{arm}`")));
                    }
                    // The table at a domain: the tasks that are asked
                    // there, with that domain's ten.
                    Some(domain) => set
                        .tasks
                        .iter()
                        .filter(|task| cell(task, domain) == Cell::Asked)
                        .map(|task| {
                            let list = specialist_list(*seed, task, domain);
                            Ok(asked(
                                task,
                                tool_list(&list).ok_or_else(|| {
                                    RunError::Plan(format!(
                                        "the list of `{domain}` for task `{}` names a tool the world has not",
                                        task.name
                                    ))
                                })?,
                            ))
                        })
                        .collect::<Result<_, RunError>>()?,
                }
            }
        };
        Ok(match most {
            Some(most) => items.into_iter().take(most).collect(),
            None => items,
        })
    }

    /// What a task is grouped by in the sums: a name, and the task's own
    /// value under it.
    fn groups(&self, name: &str) -> Vec<(&'static str, String)> {
        match self {
            Self::World(_) | Self::Team { .. } => {
                let Some(task) = self.world_task(name) else {
                    return Vec::new();
                };
                vec![
                    ("kind", task.kind.clone()),
                    (
                        "domain",
                        task.domain.clone().unwrap_or_else(|| "outside".to_owned()),
                    ),
                    (
                        "served",
                        if task.is_served() {
                            "served"
                        } else {
                            "unserved"
                        }
                        .to_owned(),
                    ),
                ]
            }
            Self::Mobile(_) => {
                let Some(row) = self.row(name) else {
                    return Vec::new();
                };
                vec![(
                    "expects",
                    if row.expected.len() == 1 {
                        "one_call"
                    } else {
                        "several_calls"
                    }
                    .to_owned(),
                )]
            }
        }
    }

    /// Judge what came of a task in an arm.
    fn judge(&self, arm: &str, name: &str, outcome: &Outcome) -> Judged {
        // A router's reply that is not read is no route: it is scored
        // as a wrong one, and counted apart.
        let of_a_router = matches!(self, Self::Team { .. }) && arm == ROUTER_ARM;
        let (reply, read) = match reply_of(outcome) {
            Reply::None { kind, error } => return no_reply_judged(&kind, &error),
            Reply::Unreadable(reply, why) => {
                let mut judged = unreadable_judged(reply, why);
                if let (true, Some(task)) = (of_a_router, self.world_task(name)) {
                    judged.said.extend(scored(task, Route::NotRead));
                    judged.tallies.extend(route_tallies(task, Route::NotRead));
                }
                return judged;
            }
            Reply::Read(reply, read) => (reply, read),
        };
        match self {
            Self::World(_) => {
                let task = self.world_task(name).expect("a task of the set");
                judged_by_the_world(task, &task.lists[arm], &reply, &read)
            }
            Self::Mobile(_) => {
                judged_as_a_row(self.row(name).expect("a row of the set"), &reply, &read)
            }
            Self::Team { seed, .. } => {
                let task = self.world_task(name).expect("a task of the set");
                match domain_of_arm(arm) {
                    Some(domain) => judged_by_the_world(
                        task,
                        &specialist_list(*seed, task, domain),
                        &reply,
                        &read,
                    ),
                    None => judged_as_a_route(*seed, task, &reply, &read),
                }
            }
        }
    }

    /// One task of one store written out, with its reply as it stands,
    /// for reading by hand.
    fn written(&self, store: &str, arm: &str, item: &Item, outcome: &Outcome) -> String {
        use std::fmt::Write as _;
        let mut text = String::new();
        let _ = writeln!(text, "- **Store:** `{store}`");
        let _ = writeln!(text, "- **Words:** {}", item.words);
        let names: Vec<String> = serde_json::from_str::<Value>(&item.tools)
            .ok()
            .and_then(|tools| {
                tools.as_array().map(|tools| {
                    tools
                        .iter()
                        .filter_map(|tool| tool["name"].as_str().map(str::to_owned))
                        .collect()
                })
            })
            .unwrap_or_default();
        let _ = writeln!(
            text,
            "- **Tools given, in their order:** {}",
            names.join(", ")
        );
        match self {
            Self::Team { .. } if arm == ROUTER_ARM => {
                let task = self.world_task(&item.name).expect("a task of the set");
                let right = RightRoutes::of(task);
                let _ = writeln!(
                    text,
                    "- **The right route:** by domain `{}`, by service `{}`",
                    right.by_domain.as_str(),
                    right.by_service.as_str()
                );
            }
            Self::World(_) | Self::Team { .. } => {
                let task = self.world_task(&item.name).expect("a task of the set");
                let _ = writeln!(
                    text,
                    "- **Expected:** {}",
                    task.right
                        .as_ref()
                        .map_or_else(|| "no call".to_owned(), |call| format!("`{call}`"))
                );
                for also in &task.also {
                    let _ = writeln!(text, "- **Also accepted:** `{}`", also.call);
                }
            }
            Self::Mobile(_) => {
                let row = self.row(&item.name).expect("a row of the set");
                let expected: Vec<String> = row
                    .expected
                    .iter()
                    .map(|call| format!("`{call}`"))
                    .collect();
                let _ = writeln!(text, "- **Facts given:** `{}`", row.facts);
                if arm == MOBILE_ARM_ALPHABET {
                    // What the arm changes is written out, so that a
                    // hand can see it: each tool's parameters in the
                    // order they were given.
                    let _ = writeln!(
                        text,
                        "- **Each tool's parameters, in the order given:** {}",
                        parameters_in_order(&item.tools).join("; ")
                    );
                }
                let _ = writeln!(text, "- **Expected:** {}", expected.join(" then "));
            }
        }
        let raw = match outcome {
            Outcome::Answer { text } => text.clone(),
            Outcome::Unusable { reply, .. } => reply.clone(),
            Outcome::NoAnswer { kind, error } => format!("no reply: {kind}: {error}"),
        };
        let _ = writeln!(
            text,
            "- **The reply as recorded, less its three timings:**\n\n```json\n{raw}\n```\n"
        );
        let judged = self.judge(arm, &item.name, outcome);
        let _ = writeln!(
            text,
            "- **Read as:** calls {}; withheld {}",
            judged.said.get("calls").unwrap_or(&Value::Null),
            judged.said.get("withheld").unwrap_or(&Value::Null),
        );
        if let Some(done) = judged.said.get("calls_done") {
            let _ = writeln!(text, "- **What the world did:** {done}");
        }
        if let Some(route) = judged.said.get("route").and_then(Value::as_str) {
            let _ = writeln!(
                text,
                "- **The route read by `{ROUTER_READING}`:** `{route}`"
            );
        }
        let _ = writeln!(
            text,
            "- **Judged:** {}{}{}{}",
            if passed(&judged.measures) {
                "passed"
            } else {
                "failed"
            },
            judged
                .said
                .get("failure")
                .and_then(Value::as_str)
                .map_or_else(String::new, |failure| format!(", as `{failure}`")),
            judged
                .said
                .get("wrong_arguments")
                .map_or_else(String::new, |kinds| format!(", wrong in {kinds}")),
            judged
                .said
                .get("passed_by_the_second_call")
                .and_then(Value::as_str)
                .map_or_else(String::new, |call| format!(
                    ", by the second call it accepts, `{call}`, and not by the first answer only"
                )),
        );
        text
    }
}

/// A path of a plan: `~/` is the home directory, and one that does not
/// say where it starts is beside the plan.
pub(crate) fn placed(path: &Path, plan_dir: &Path) -> PathBuf {
    if let Ok(rest) = path.strip_prefix("~") {
        if let Some(home) = std::env::var_os("HOME") {
            return Path::new(&home).join(rest);
        }
    }
    if path.is_absolute() {
        path.to_owned()
    } else {
        plan_dir.join(path)
    }
}

/// One store of an experiment: an arm, or an arm made again.
#[derive(Debug, Clone, PartialEq, Eq)]
struct StoreOf {
    name: String,
    arm: String,
}

/// What was found on the machine before anything ran, each time the
/// experiment was run.
#[derive(Debug, Default, Serialize, Deserialize)]
pub(crate) struct Setup {
    /// The lab's code, each time it was other than the time before.
    pub(crate) code: Vec<Value>,
    /// The container runtime.
    #[serde(default)]
    pub(crate) runtime: Option<Value>,
    /// The image the calls ran in, as the runtime has it.
    #[serde(default)]
    pub(crate) image: Option<Value>,
    /// Who was asked.
    #[serde(default)]
    pub(crate) caller: Option<Value>,
}

/// Carries out an experiment of calls.
pub struct CallsRunner {
    plan: CallsPlan,
    plan_dir: PathBuf,
    out: PathBuf,
    stores: PathBuf,
    patience: Duration,
    docker: CodeJudge,
}

impl CallsRunner {
    /// A runner for `plan`, which was read from `plan_dir`, writing to
    /// `out` and keeping its stores under `stores`.
    #[must_use]
    pub fn new(
        plan: CallsPlan,
        plan_dir: impl Into<PathBuf>,
        out: impl Into<PathBuf>,
        stores: impl Into<PathBuf>,
    ) -> Self {
        Self {
            plan,
            plan_dir: plan_dir.into(),
            out: out.into(),
            stores: stores.into(),
            patience: Duration::from_secs(24 * 60 * 60),
            docker: CodeJudge::new(),
        }
    }

    /// How long a store is waited for before the run gives up.
    #[must_use]
    pub fn with_patience(mut self, patience: Duration) -> Self {
        self.patience = patience;
        self
    }

    fn needle(&self) -> &NeedleSpec {
        let AskedSpec::Needle(spec) = &self.plan.caller;
        spec
    }

    /// The adapter the plan's caller is asked through. The digests of
    /// the files are worked out here, and a file that is not the one the
    /// plan names stops the run.
    pub fn adapter(&self) -> Result<(NeedleAdapter, ModelIdentity, EngineIdentity), RunError> {
        let spec = self.needle();
        let refused = |error: crate::needle::NeedleError| RunError::Plan(error.to_string());
        let adapter = NeedleAdapter::new(InFlight::new(self.plan.in_flight), spec.image.clone())
            .with_engine(
                spec.engine_version.clone(),
                &placed(&spec.library, &self.plan_dir),
            )
            .map_err(refused)?
            .with_model(spec.model.clone(), &placed(&spec.weights, &self.plan_dir))
            .map_err(refused)?;
        let engine = adapter.engine().expect("an engine was given").clone();
        let model = adapter.models().next().expect("a model was given").clone();
        if engine.library != spec.library_digest {
            return Err(RunError::Plan(format!(
                "the engine's library at `{}` is `{}`, and the plan names `{}`; a call is made only under the engine its plan names",
                spec.library.display(),
                engine.library,
                spec.library_digest
            )));
        }
        if model.digest.as_deref() != Some(spec.weights_digest.as_str()) {
            return Err(RunError::Plan(format!(
                "the weights at `{}` are `{}`, and the plan names `{}`; a call is made only to the model its plan names",
                spec.weights.display(),
                model.digest.clone().unwrap_or_default(),
                spec.weights_digest
            )));
        }
        Ok((adapter, model, engine))
    }

    /// What the node that asks is told.
    fn props(&self, source: &Source, model: ModelIdentity, engine: EngineIdentity) -> NeedleProps {
        self.props_with(source.facts(), model, engine)
    }

    /// What a node that asks is told, with the facts given: every
    /// setting is the plan's.
    pub(crate) fn props_with(
        &self,
        facts: &str,
        model: ModelIdentity,
        engine: EngineIdentity,
    ) -> NeedleProps {
        let spec = self.needle();
        NeedleProps {
            model,
            engine,
            facts: facts.to_owned(),
            max_tokens: spec.max_tokens,
            depth: spec.depth,
            gate: spec.gate.clone(),
            threads: spec.threads,
            call_limit_ms: spec.call_limit_ms,
            attempts: spec.attempts,
            retry_wait_ms: spec.retry_wait_ms,
        }
    }

    /// A request under the plan's settings, with the facts, the tools
    /// and the words given: what a request made by hand is.
    ///
    /// By Bukola's ruling of 6 December, a request by hand keeps off a
    /// set's own rows: one whose words are a task's of the plan's set is
    /// refused, so that nothing of a set is seen before its run.
    pub fn asked_with(
        &self,
        facts: &str,
        tools: String,
        words: &str,
    ) -> Result<NeedleRequest, RunError> {
        let source = Source::load(&self.plan.tasks, &self.plan_dir)?;
        let folded = |text: &str| text.trim().to_lowercase();
        let arm = source.arms().into_iter().next().unwrap_or_default();
        if let Some(own) = source
            .items(&arm, None)?
            .into_iter()
            .find(|item| folded(&item.words) == folded(words))
        {
            return Err(RunError::Plan(format!(
                "these are the words of `{}`, a task of the plan's own set; a request by hand keeps off a set's own rows",
                own.name
            )));
        }
        let (_, model, engine) = self.adapter()?;
        let spec = self.needle();
        Ok(NeedleRequest {
            model,
            engine,
            facts: facts.to_owned(),
            tools,
            words: words.to_owned(),
            max_tokens: spec.max_tokens,
            depth: spec.depth,
            gate: spec.gate.clone(),
            threads: spec.threads,
            call_limit_ms: spec.call_limit_ms,
        })
    }

    fn stores_of(&self, source: &Source) -> Result<Vec<StoreOf>, RunError> {
        let known = source.arms();
        if self.plan.arms.is_empty() {
            return Err(RunError::Plan("the plan names no arm".to_owned()));
        }
        let mut seen = BTreeSet::new();
        for arm in &self.plan.arms {
            if !known.contains(arm) {
                return Err(RunError::Plan(format!(
                    "the plan names the arm `{arm}`, and the tasks have {}",
                    known.join(", ")
                )));
            }
            if !seen.insert(arm) {
                return Err(RunError::Plan(format!(
                    "the plan names the arm `{arm}` twice"
                )));
            }
        }
        // One judge to a plan: the router is asked alone, and scored
        // by another rule than a specialist is judged by.
        let judges: BTreeSet<&str> = self.plan.arms.iter().map(|arm| source.label(arm)).collect();
        if judges.len() > 1 {
            return Err(RunError::Plan(format!(
                "the plan names arms of {} judges, {}; the router is asked alone",
                judges.len(),
                judges.into_iter().collect::<Vec<_>>().join(" and ")
            )));
        }
        let mut stores: Vec<StoreOf> = self
            .plan
            .arms
            .iter()
            .map(|arm| StoreOf {
                name: arm.clone(),
                arm: arm.clone(),
            })
            .collect();
        let mut again = BTreeSet::new();
        for arm in &self.plan.again {
            if !self.plan.arms.contains(arm) || !again.insert(arm) {
                return Err(RunError::Plan(format!(
                    "the plan makes `{arm}` again, which is not one of its arms, or is named twice"
                )));
            }
            stores.push(StoreOf {
                name: format!("{arm}{AGAIN}"),
                arm: arm.clone(),
            });
        }
        Ok(stores)
    }

    fn structure(props: &NeedleProps) -> (Components, Structure) {
        let components = Components::new()
            .register(NEEDLE_CALLER, needle_caller())
            .register(COLLECTOR, collector());
        let structure = Structure::new()
            .with_node(
                role_node(
                    &components,
                    CALLER_NODE,
                    NEEDLE_CALLER,
                    &needle_caller_version(),
                    props,
                )
                .expect("the caller is registered"),
            )
            .with_node(
                collector_node(&components, ANSWERS_NODE).expect("the collector is registered"),
            )
            .with_edge(outcomes_edge(CALLER_NODE, ANSWERS_NODE));
        (components, structure)
    }

    /// Carry out the experiment, or carry on with it.
    pub fn run(&self) -> Result<CallsReport, RunError> {
        let source = Source::load(&self.plan.tasks, &self.plan_dir)?;
        let stores = self.stores_of(&source)?;
        if let Some(home) = std::env::var_os("HOME") {
            if let Some(folder) = synced_folder(&self.stores, Path::new(&home)) {
                return Err(RunError::Synced {
                    dir: self.stores.clone(),
                    folder,
                });
            }
        }
        // Whatever of the plan cannot be carried out is found before
        // anything is made or sent.
        let (_, model, engine) = self.adapter()?;
        let props = self.props(&source, model.clone(), engine.clone());
        let version = self.docker.ready()?;
        let image = self.docker.image_id(&self.needle().image)?;
        std::fs::create_dir_all(&self.out).map_err(io(&self.out))?;
        std::fs::create_dir_all(&self.stores).map_err(io(&self.stores))?;

        let setup_path = self.out.join(SETUP);
        let mut setup: Setup = read_json(&setup_path)?.unwrap_or_default();
        let code = code_version();
        if setup.code.last() != Some(&code) {
            setup.code.push(code);
        }
        setup.runtime = Some(json!({ "runtime": "docker", "version": version }));
        setup.image = Some(json!({ "named": self.needle().image, "id": image }));
        setup.caller = Some(json!({
            "model": model,
            "engine": engine,
            "node": needle_caller_version(),
        }));
        write_whole(
            &setup_path,
            &serde_json::to_value(&setup).expect("valid JSON"),
        )?;

        let (mut sent, mut judged) = (0, 0);
        for store in &stores {
            let items = source.items(&store.arm, self.plan.first_tasks)?;
            let (now_sent, now_judged) = self.work(store, &source, &items, &props)?;
            sent += now_sent;
            judged += now_judged;
        }

        let results = self.results(&stores, &source)?;
        let results_path = self.out.join(RESULTS);
        write_whole(&results_path, &results)?;
        let manifest_path = self.out.join(MANIFEST);
        write_whole(
            &manifest_path,
            &json!({
                "name": self.plan.name,
                "plan": self.plan,
                "tasks": source.said(),
                "tasks_in_the_set": source.len(),
                "reading": NEEDLE_READING,
                "judge": source.label(&stores[0].arm),
                "world": WORLD_REVISION,
                "caller": { "model": model, "engine": engine, "node": needle_caller_version(), "props": props },
                "stores": stores.iter().map(|store| json!({ "store": store.name, "arm": store.arm })).collect::<Vec<_>>(),
                "setup": serde_json::to_value(&setup).expect("valid JSON"),
            }),
        )?;
        let replies_path = self.out.join(REPLIES);
        std::fs::write(&replies_path, self.replies(&stores, &source)?)
            .map_err(io(&replies_path))?;
        Ok(CallsReport {
            stores: stores.into_iter().map(|store| store.name).collect(),
            sent,
            judged,
            results: results_path,
            manifest: manifest_path,
            replies: replies_path,
        })
    }

    /// Send a store what it has not been sent, wait for it, and judge
    /// what has no score.
    fn work(
        &self,
        store: &StoreOf,
        source: &Source,
        items: &[Item],
        props: &NeedleProps,
    ) -> Result<(usize, usize), RunError> {
        let root = self.stores.join(&store.name);
        let config = KernelConfig::new(&root);
        let (components, structure) = Self::structure(props);
        let (adapter, ..) = self.adapter()?;
        let mut adapters = EffectAdapterRegistry::default();
        adapters.register(NEEDLE, Arc::new(adapter));
        let began = Instant::now();
        let still_at_work = || RunError::StillAtWork {
            store: store.name.clone(),
            waited: began.elapsed(),
        };

        let kernel = match Read::of(&root)? {
            Some(read) => {
                // A store keeps the settings it was made under: asked
                // under others, it would hold two experiments.
                let made_under = read
                    .model
                    .structure()
                    .nodes
                    .get(CALLER_NODE)
                    .map(|node| node.props.clone());
                let asked = serde_json::to_value(props).expect("valid JSON");
                if made_under.as_ref() != Some(&asked) {
                    return Err(RunError::Plan(format!(
                        "store `{}` was made under other settings than this plan's; a store keeps the settings it was made under",
                        store.name
                    )));
                }
                asked_as_now(&read, items, &store.name)?;
                Kernel::recover(&config, components, adapters)?
            }
            None => Kernel::create(&config, components, adapters, structure)?,
        };
        let already = Read::of(&root)?.map(|read| read.runs()).unwrap_or_default();
        let mut sent = 0;
        for item in items
            .iter()
            .filter(|item| !already.contains_key(&item.name))
        {
            let message = item.message();
            loop {
                match kernel.send(CALLER_NODE, TASK, message.clone()) {
                    Ok(_) => break,
                    Err(SendError::Full(_)) if began.elapsed() < self.patience => {
                        kernel.wait_until(Duration::from_secs(1), |model| {
                            model.no_room(CALLER_NODE).is_none()
                        });
                    }
                    Err(SendError::Full(_)) => return Err(still_at_work()),
                    Err(error) => return Err(error.into()),
                }
            }
            sent += 1;
        }

        // Wait for every task's run to end.
        loop {
            let runs = Read::of(&root)?.map(|read| read.runs()).unwrap_or_default();
            let all_ended = kernel.wait_until(Duration::from_secs(1), |model| {
                items.iter().all(|item| {
                    runs.get(&item.name).is_some_and(|run| {
                        model.run_status(run).is_some_and(RunStatus::is_terminal)
                    })
                })
            });
            if all_ended {
                break;
            }
            if began.elapsed() >= self.patience {
                return Err(still_at_work());
            }
        }

        // Judge what has ended and has no score yet.
        let read = Read::of(&root)?.ok_or_else(|| RunError::Unreadable {
            path: root.clone(),
            why: "the store is not there".to_owned(),
        })?;
        let runs = read.runs();
        // A store in which a task's run ended otherwise than well gives
        // no scores: every run is looked at before any is judged.
        for item in items {
            let ended = runs
                .get(&item.name)
                .and_then(|run| EndedOtherwise::of(&read.model, run));
            if let Some(ended) = ended {
                return Err(ended.refused(&store.name, &item.name));
            }
        }
        let mut judged = 0;
        for item in items {
            let Some(run) = runs.get(&item.name) else {
                continue;
            };
            if score_under(&kernel.scores(), run, source.label(&store.arm)).is_some() {
                continue;
            }
            let verdict = source.judge(&store.arm, &item.name, &outcome_of(&read, run));
            kernel
                .score(
                    ScoreSubject::Run(run.clone()),
                    source.label(&store.arm),
                    verdict.measures,
                )
                .map_err(JudgeError::from)?;
            judged += 1;
        }
        kernel.shutdown();
        Ok((sent, judged))
    }

    /// Each store's tasks as the stores hold them, read without a
    /// kernel.
    fn lines(&self, store: &StoreOf, source: &Source) -> Result<Vec<Line>, RunError> {
        let root = self.stores.join(&store.name);
        let items = source.items(&store.arm, self.plan.first_tasks)?;
        let Some(read) = Read::of(&root)? else {
            return Ok(items.into_iter().map(Line::not_begun).collect());
        };
        asked_as_now(&read, &items, &store.name)?;
        let runs = read.runs();
        items
            .into_iter()
            .map(|item| {
                let Some(run) = runs.get(&item.name) else {
                    return Ok(Line::not_begun(item));
                };
                let ended = read.model.run_status(run).is_some_and(RunStatus::is_terminal);
                let score = score_under(read.model.scores(), run, source.label(&store.arm));
                let (Some(score), true) = (score, ended) else {
                    return Ok(Line::not_begun(item));
                };
                let outcome = outcome_of(&read, run);
                let judged = source.judge(&store.arm, &item.name, &outcome);
                // What the store was scored as is what the judge gives
                // now, or the judge has changed under its label.
                if judged.measures != score.measures {
                    return Err(RunError::Plan(format!(
                        "store `{}` holds a score for `{}` under `{}` that the judge does not give now; a judge that has changed is given another label",
                        store.name,
                        item.name,
                        source.label(&store.arm)
                    )));
                }
                let meter = read.model.run_meter(run);
                let counted = |name: &str| meter.and_then(|meter| meter.counters.get(name)).copied();
                Ok(Line {
                    groups: source.groups(&item.name),
                    item,
                    finished: true,
                    judged: Some(judged),
                    outcome: Some(outcome),
                    calls: meter.map_or(0, |meter| meter.calls),
                    counters: [
                        LOAD_MS,
                        TOOLS_MS,
                        ANSWER_MS,
                        WALL_MS,
                        QUEUED_MS,
                        PREFIX_TOKENS,
                        ANSWER_COUNT,
                    ]
                    .into_iter()
                    .filter_map(|name| Some((name, counted(name)?)))
                    .collect(),
                })
            })
            .collect()
    }

    fn results(&self, stores: &[StoreOf], source: &Source) -> Result<Value, RunError> {
        let mut written = Vec::new();
        for store in stores {
            let lines = self.lines(store, source)?;
            written.push(json!({
                "store": store.name,
                "arm": store.arm,
                "sum": sum_of(&lines),
                "tasks": lines.iter().map(Line::value).collect::<Vec<_>>(),
            }));
        }
        // An arm made again, set against its first making: whether each
        // task was read the same way both times.
        let mut again = Vec::new();
        for store in stores.iter().filter(|store| store.name != store.arm) {
            let first = self.lines(
                &StoreOf {
                    name: store.arm.clone(),
                    arm: store.arm.clone(),
                },
                source,
            )?;
            let second = self.lines(store, source)?;
            let replies = |lines: &[Line]| -> BTreeMap<String, Option<Outcome>> {
                lines
                    .iter()
                    .filter(|line| line.finished)
                    .map(|line| (line.item.name.clone(), line.outcome.clone()))
                    .collect()
            };
            let (first, second) = (replies(&first), replies(&second));
            let both: Vec<&String> = first
                .keys()
                .filter(|task| second.contains_key(*task))
                .collect();
            let differing: Vec<&String> = both
                .iter()
                .filter(|task| first[**task] != second[**task])
                .copied()
                .collect();
            again.push(json!({
                "arm": store.arm,
                "first": store.arm,
                "second": store.name,
                "finished_in_both": both.len(),
                "the_same_reply": both.len() - differing.len(),
                "another_reply": differing,
            }));
        }
        Ok(json!({
            "name": self.plan.name,
            "judge": source.label(&stores[0].arm),
            "reading": NEEDLE_READING,
            "stores": written,
            "made_again": again,
        }))
    }

    /// Thirty raw replies, drawn by the plan's seed across the stores
    /// and the first thing the tasks are grouped by.
    fn replies(&self, stores: &[StoreOf], source: &Source) -> Result<String, RunError> {
        use std::fmt::Write as _;
        // Every finished task of every store, by the stratum it is of:
        // its store, and its kind.
        let mut strata: BTreeMap<(String, String), Vec<(String, Line)>> = BTreeMap::new();
        for store in stores {
            for line in self.lines(store, source)? {
                if !line.finished {
                    continue;
                }
                let kind = line
                    .groups
                    .first()
                    .map(|(_, kind)| kind.clone())
                    .unwrap_or_default();
                strata
                    .entry((store.name.clone(), kind))
                    .or_default()
                    .push((store.arm.clone(), line));
            }
        }
        let seed = self.plan.replies_seed;
        // The strata in an order the seed gives, gone round until thirty
        // are drawn or none is left, each task drawn at most once.
        let keys: Vec<(String, String)> = Draws::named(seed, &[&self.plan.name, "strata"])
            .shuffled(strata.keys().cloned().collect());
        let mut drawn = Vec::new();
        let mut round = 0;
        while drawn.len() < REPLIES_DRAWN && strata.values().any(|lines| !lines.is_empty()) {
            for key in &keys {
                if drawn.len() == REPLIES_DRAWN {
                    break;
                }
                let lines = strata.get_mut(key).expect("a stratum");
                if lines.is_empty() {
                    continue;
                }
                let mut draws =
                    Draws::named(seed, &[&self.plan.name, &key.0, &key.1, &round.to_string()]);
                let at = usize::try_from(draws.below(lines.len() as u64)).expect("within the list");
                let (arm, line) = lines.remove(at);
                drawn.push((key.0.clone(), arm, line));
            }
            round += 1;
        }
        let mut text = String::new();
        let _ = writeln!(
            text,
            "# {}: {} raw replies, to be read by hand\n\n\
             Drawn by seed {seed} across the stores and the kinds of task, from the tasks that are finished. \
             Each is the reply as the store holds it, read by `{NEEDLE_READING}` and judged by `{}`. \
             They are to be read before any count is reported, and the report says what the reading misses.\n",
            self.plan.name,
            drawn.len(),
            source.label(&stores[0].arm),
        );
        for (number, (store, arm, line)) in drawn.iter().enumerate() {
            let _ = writeln!(text, "## {}. `{}`\n", number + 1, line.item.name);
            let outcome = line
                .outcome
                .as_ref()
                .expect("a finished task has an outcome");
            text.push_str(&source.written(store, arm, &line.item, outcome));
            text.push('\n');
        }
        Ok(text)
    }
}

/// The score a judge of `label` gave a run, if it gave one.
pub(crate) fn score_under<'a>(scores: &'a [Score], run: &RunId, label: &str) -> Option<&'a Score> {
    scores.iter().find(|score| {
        score.subject == ScoreSubject::Run(run.clone())
            && matches!(&score.judge, Judge::Host { label: own } if own == label)
    })
}

/// One task of one store.
struct Line {
    item: Item,
    groups: Vec<(&'static str, String)>,
    finished: bool,
    judged: Option<Judged>,
    outcome: Option<Outcome>,
    /// How many times the call was made.
    calls: u64,
    counters: BTreeMap<&'static str, u64>,
}

impl Line {
    fn not_begun(item: Item) -> Self {
        Self {
            item,
            groups: Vec::new(),
            finished: false,
            judged: None,
            outcome: None,
            calls: 0,
            counters: BTreeMap::new(),
        }
    }

    fn passed(&self) -> bool {
        self.judged
            .as_ref()
            .is_some_and(|judged| passed(&judged.measures))
    }

    /// Whether the task passed by the first answer only, where its
    /// judge judges both ways. `None` under a judge that has one way.
    fn passed_first_answer(&self) -> Option<bool> {
        match self
            .judged
            .as_ref()?
            .measures
            .get(worldjudge::PASSED_FIRST_ANSWER)?
        {
            Measure::YesNo(yes) => Some(*yes),
            Measure::Number(_) => None,
        }
    }

    /// The time the engine itself took: loading, reading the tools and
    /// answering.
    fn inside_ms(&self) -> Option<u64> {
        Some(
            self.counters.get(LOAD_MS)?
                + self.counters.get(TOOLS_MS)?
                + self.counters.get(ANSWER_MS)?,
        )
    }

    fn value(&self) -> Value {
        let mut line = Map::new();
        line.insert("task".to_owned(), json!(self.item.name));
        line.insert("digest".to_owned(), json!(self.item.digest));
        line.insert("finished".to_owned(), json!(self.finished));
        let Some(judged) = &self.judged else {
            return Value::Object(line);
        };
        for (name, value) in &self.groups {
            line.insert((*name).to_owned(), json!(value));
        }
        line.insert(
            "measures".to_owned(),
            judged
                .measures
                .iter()
                .map(|(name, measure)| {
                    let value = match measure {
                        Measure::YesNo(yes) => json!(yes),
                        Measure::Number(number) => json!(number),
                    };
                    (name.clone(), value)
                })
                .collect::<Map<String, Value>>()
                .into(),
        );
        for (name, value) in &judged.said {
            line.insert(name.clone(), value.clone());
        }
        line.insert("calls_of_the_adapter".to_owned(), json!(self.calls));
        for (name, count) in &self.counters {
            line.insert((*name).to_owned(), json!(count));
        }
        // No model here thinks, and nothing is counted as thinking: a
        // comparison is told so in the words it asks for.
        line.insert("thinking_exact".to_owned(), json!(true));
        Value::Object(line)
    }
}

#[allow(clippy::cast_precision_loss)]
fn spread(mut numbers: Vec<u64>) -> Value {
    if numbers.is_empty() {
        return json!({ "count": 0 });
    }
    numbers.sort_unstable();
    let at = |share: f64| {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let index = ((numbers.len() - 1) as f64 * share).round() as usize;
        numbers[index]
    };
    let sum: u64 = numbers.iter().sum();
    json!({
        "count": numbers.len(),
        "mean": (sum as f64 / numbers.len() as f64).round(),
        "median": at(0.5),
        "ninth_tenth": at(0.9),
        "least": numbers[0],
        "most": numbers[numbers.len() - 1],
    })
}

/// How well a confidence tells a passed task from a failed one: of
/// every pair of one passed and one failed, the share in which the
/// passed has the higher confidence, a tie counted as half. One half is
/// no telling apart, and one is every passed above every failed.
#[allow(clippy::cast_precision_loss)]
fn separation(scored: &[(f64, bool)]) -> Value {
    let passed: Vec<f64> = scored
        .iter()
        .filter(|(_, passed)| *passed)
        .map(|(c, _)| *c)
        .collect();
    let failed: Vec<f64> = scored
        .iter()
        .filter(|(_, passed)| !*passed)
        .map(|(c, _)| *c)
        .collect();
    let mut bands = Vec::new();
    for (at, low) in BANDS.iter().enumerate() {
        let high = BANDS.get(at + 1).copied();
        let within =
            |confidence: f64| confidence >= *low && high.is_none_or(|high| confidence < high);
        bands.push(json!({
            "from": low,
            "to": high.unwrap_or(1.0),
            "passed": passed.iter().filter(|c| within(**c)).count(),
            "failed": failed.iter().filter(|c| within(**c)).count(),
        }));
    }
    let pairs = passed.len() * failed.len();
    let share = if pairs == 0 {
        Value::Null
    } else {
        let mut above = 0.0;
        for one in &passed {
            for other in &failed {
                if one > other {
                    above += 1.0;
                } else if (one - other).abs() < f64::EPSILON {
                    above += 0.5;
                }
            }
        }
        json!(above / pairs as f64)
    };
    json!({
        "with_a_confidence": scored.len(),
        "passed": passed.len(),
        "failed": failed.len(),
        "passed_above_failed": share,
        "bands": bands,
    })
}

/// The sums of a store's tasks.
fn sum_of(lines: &[Line]) -> Value {
    let finished: Vec<&Line> = lines.iter().filter(|line| line.finished).collect();
    // Whether the judge judges both ways: then every sum of passes is
    // given by the first answer only as well.
    let both_ways = finished
        .iter()
        .any(|line| line.passed_first_answer().is_some());
    let mut by: BTreeMap<&str, BTreeMap<String, (u64, u64, u64)>> = BTreeMap::new();
    let mut tallies: BTreeMap<&str, BTreeMap<String, u64>> = BTreeMap::new();
    for line in &finished {
        for (name, value) in &line.groups {
            let counted = by
                .entry(name)
                .or_default()
                .entry(value.clone())
                .or_default();
            counted.0 += 1;
            counted.1 += u64::from(line.passed());
            counted.2 += u64::from(line.passed_first_answer() == Some(true));
        }
        for (name, value) in line.judged.iter().flat_map(|judged| &judged.tallies) {
            *tallies
                .entry(name)
                .or_default()
                .entry(value.clone())
                .or_default() += 1;
        }
    }
    let confidence = |class: Option<&str>| {
        let scored: Vec<(f64, bool)> = finished
            .iter()
            .filter(|line| {
                class.is_none_or(|class| {
                    line.judged.as_ref().and_then(|judged| judged.class) == Some(class)
                })
            })
            .filter_map(|line| Some((line.judged.as_ref()?.confidence?, line.passed())))
            .collect();
        separation(&scored)
    };
    // The times of a task whose call was made once: a call made again
    // has the times of every making added up.
    let once: Vec<&&Line> = finished.iter().filter(|line| line.calls == 1).collect();
    let times = |of: &dyn Fn(&Line) -> Option<u64>| {
        spread(once.iter().filter_map(|line| of(line)).collect())
    };
    let counter = |name: &'static str| move |line: &Line| line.counters.get(name).copied();
    let mut sum = json!({
        "tasks": lines.len(),
        "finished": finished.len(),
        "passed": finished.iter().filter(|line| line.passed()).count(),
        "by": by.into_iter().map(|(name, values)| {
            (name.to_owned(), values.into_iter().map(|(value, (tasks, passed, first))| {
                let mut said = json!({ "finished": tasks, "passed": passed });
                if both_ways {
                    said["passed_first_answer_only"] = json!(first);
                }
                (value, said)
            }).collect::<Map<String, Value>>().into())
        }).collect::<Map<String, Value>>(),
        "counted": tallies.into_iter().map(|(name, values)| {
            (name.to_owned(), values.into_iter().map(|(value, count)| (value, json!(count))).collect::<Map<String, Value>>().into())
        }).collect::<Map<String, Value>>(),
        "confidence": {
            "every_reply": confidence(None),
            "a_call_made": confidence(Some(CALL_MADE)),
            "withheld_only": confidence(Some(WITHHELD_ONLY)),
            "no_call": confidence(Some(NO_CALL)),
        },
        "time_ms": {
            "calls_made_once": once.len(),
            "calls_made_more_than_once": finished.len() - once.len(),
            "loading_the_weights": times(&counter(LOAD_MS)),
            "reading_the_tools": times(&counter(TOOLS_MS)),
            "answering": times(&counter(ANSWER_MS)),
            "the_engine_in_all": times(&Line::inside_ms),
            "the_call_with_its_container": times(&counter(WALL_MS)),
            "the_container_beside_the_engine": times(&|line| {
                Some(line.counters.get(WALL_MS)?.saturating_sub(line.inside_ms()?))
            }),
        },
        "tokens_of_the_fixed_part": spread(finished.iter().filter_map(|line| line.counters.get(PREFIX_TOKENS).copied()).collect()),
    });
    // `passed` is the main count: with what a task also accepts. Beside
    // it, the count by the first answer only, and the tasks that passed
    // by a second call.
    if both_ways {
        sum["passed_first_answer_only"] = json!(finished
            .iter()
            .filter(|line| line.passed_first_answer() == Some(true))
            .count());
        sum["tasks_passed_by_an_alternative"] = finished
            .iter()
            .filter(|line| line.passed() && line.passed_first_answer() == Some(false))
            .map(|line| json!(line.item.name))
            .collect();
    }
    sum
}

/// The name of the set a plan's tasks are of, for whoever prints it.
#[must_use]
pub fn tasks_named(spec: &TasksSpec) -> &'static str {
    match spec {
        TasksSpec::World { .. } | TasksSpec::Team { .. } => crate::level1::LEVEL1,
        TasksSpec::MobileActions { .. } => MOBILE_ACTIONS,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn confidence_tells_passed_from_failed_by_the_share_of_pairs_it_orders() {
        // Every passed above every failed.
        let apart = separation(&[(0.9, true), (0.8, true), (0.2, false)]);
        assert_eq!(apart["passed_above_failed"], json!(1.0));
        assert_eq!(
            (apart["passed"].clone(), apart["failed"].clone()),
            (json!(2), json!(1))
        );
        // One pair of two ordered, and a tie counted as half.
        let half = separation(&[(0.9, true), (0.1, true), (0.5, false)]);
        assert_eq!(half["passed_above_failed"], json!(0.5));
        let tie = separation(&[(0.5, true), (0.5, false)]);
        assert_eq!(tie["passed_above_failed"], json!(0.5));
        // Nothing to tell apart: no share is given.
        assert_eq!(
            separation(&[(0.5, true)])["passed_above_failed"],
            Value::Null
        );
        // The bands: each from its lower end up to the next, one in the
        // last.
        let bands = separation(&[
            (0.0, false),
            (0.09, false),
            (0.1, false),
            (0.95, true),
            (1.0, true),
        ]);
        let counts: Vec<(u64, u64)> = bands["bands"]
            .as_array()
            .unwrap()
            .iter()
            .map(|band| {
                (
                    band["passed"].as_u64().unwrap(),
                    band["failed"].as_u64().unwrap(),
                )
            })
            .collect();
        assert_eq!(counts, [(0, 2), (0, 1), (0, 0), (0, 0), (0, 0), (2, 0)]);
    }

    #[test]
    fn times_are_given_by_their_middle_their_ninth_tenth_and_their_ends() {
        assert_eq!(spread(Vec::new()), json!({ "count": 0 }));
        let of_ten = spread((1..=10).rev().map(|n| n * 100).collect());
        assert_eq!(of_ten["count"], 10);
        assert_eq!(of_ten["least"], 100);
        assert_eq!(of_ten["most"], 1000);
        assert_eq!(of_ten["median"], 600);
        assert_eq!(of_ten["ninth_tenth"], 900);
        assert_eq!(of_ten["mean"], json!(550.0));
    }

    #[test]
    fn a_path_of_a_plan_is_beside_the_plan_unless_it_says_where_it_starts() {
        let plan_dir = Path::new("/plans/needles");
        assert_eq!(
            placed(Path::new("level-1"), plan_dir),
            Path::new("/plans/needles/level-1")
        );
        assert_eq!(
            placed(Path::new("/elsewhere/x"), plan_dir),
            Path::new("/elsewhere/x")
        );
        if let Some(home) = std::env::var_os("HOME") {
            assert_eq!(
                placed(Path::new("~/graphreact-lab/x"), plan_dir),
                Path::new(&home).join("graphreact-lab/x")
            );
        }
    }

    #[test]
    fn a_plan_says_every_setting_and_takes_no_field_it_does_not_know() {
        let plan = json!({
            "name": "f",
            "caller": {"needle": {
                "model": "needle3", "weights": "~/w.cact", "weights_digest": "sha256:aa",
                "engine_version": "4.2.2", "library": "~/lib.so", "library_digest": "sha256:bb",
                "image": "python@sha256:cc", "max_tokens": 512, "depth": 20, "gate": "as_shipped",
                "threads": 4, "call_limit_ms": 120_000, "attempts": 2, "retry_wait_ms": 1000
            }},
            "tasks": {"world": {"dir": "level-1"}},
            "arms": ["tools-5"],
            "again": ["tools-5"],
            "replies_seed": 7
        });
        let read: CallsPlan = serde_json::from_value(plan.clone()).unwrap();
        assert_eq!(read.in_flight, 1);
        assert_eq!(read.again, ["tools-5"]);
        // A setting left out is not made up.
        let mut without = plan.clone();
        without["caller"]["needle"]
            .as_object_mut()
            .unwrap()
            .remove("threads");
        assert!(serde_json::from_value::<CallsPlan>(without).is_err());
        let mut with = plan.clone();
        with["caller"]["needle"]["seed"] = json!(1);
        assert!(serde_json::from_value::<CallsPlan>(with).is_err());
        let mut retrieval = plan;
        retrieval["retrieval"] = json!(true);
        assert!(serde_json::from_value::<CallsPlan>(retrieval).is_err());
    }

    #[test]
    fn a_row_of_mobile_actions_is_asked_with_the_tools_of_the_arm_it_is_asked_in() {
        // A line as the set writes one, made here, whose one tool has
        // its parameters in an order that is not the alphabet's.
        let line = concat!(
            r#"{"metadata": "eval", "tools": [{"function": {"name": "note_down", "description": "Writes a note.", "#,
            r#""parameters": {"type": "OBJECT", "properties": {"title": {"type": "STRING", "description": "The title."}, "#,
            r#""body": {"type": "STRING", "description": "What it says."}}, "required": ["title"]}}}], "#,
            r#""messages": [{"role": "developer", "content": "Current date and time given in YYYY-MM-DDTHH:MM:SS format: 2024-09-15T17:35:19\nDay of week is Sunday\n"}, "#,
            r#"{"role": "user", "content": "note down \"Milk\""}, "#,
            r#"{"role": "assistant", "tool_calls": [{"function": {"name": "note_down", "arguments": {"title": "Milk"}}}]}]}"#,
        );
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("dataset.jsonl");
        std::fs::write(&file, format!("{line}\n")).unwrap();
        let source = Source::load(
            &TasksSpec::MobileActions {
                sha256: crate::needle::file_digest(&file).unwrap(),
                file,
                rows: 1,
            },
            dir.path(),
        )
        .unwrap();
        assert_eq!(source.arms(), [MOBILE_ARM, MOBILE_ARM_ALPHABET]);
        let asked = |arm: &str| source.items(arm, None).map(|items| items[0].tools.clone());
        let (own, alphabet) = (
            asked(MOBILE_ARM).unwrap(),
            asked(MOBILE_ARM_ALPHABET).unwrap(),
        );
        // The row's own order in one arm, the alphabet's in the other,
        // and the same tools in both.
        assert_eq!(parameters_in_order(&own), ["note_down(title, body)"]);
        assert_eq!(parameters_in_order(&alphabet), ["note_down(body, title)"]);
        assert_eq!(
            serde_json::from_str::<Value>(&own).unwrap(),
            serde_json::from_str::<Value>(&alphabet).unwrap()
        );
        // The words, the facts and the row are the same in both.
        let (first, second) = (
            &source.items(MOBILE_ARM, None).unwrap()[0],
            &source.items(MOBILE_ARM_ALPHABET, None).unwrap()[0],
        );
        assert_eq!(
            (&first.name, &first.digest, &first.facts, &first.words),
            (&second.name, &second.digest, &second.facts, &second.words)
        );
        // A name that is no arm of the set gives no tools.
        assert!(source.items("rows-backwards", None).is_err());
        assert!(parameters_in_order("not a list").is_empty());
    }

    /// A router's reply is scored from the reply alone: the route, the
    /// two keys, the place of each right tool in the task's order, and
    /// the arguments given to a tool that takes none.
    #[test]
    fn a_route_is_scored_by_each_key_with_the_place_of_its_right_tool() {
        use crate::level1::{tasks, LEVEL1_SEED};
        let tasks = tasks(LEVEL1_SEED);
        // A request that no tool of its domain serves: by domain its
        // right route is home, and by service none.
        let task = tasks
            .iter()
            .find(|task| task.name == "level-1/none-home/5")
            .unwrap();
        let order = router_order(LEVEL1_SEED, &task.name);
        let place = |tool: &str| order.iter().position(|name| name == tool).unwrap() + 1;
        let call = |name: &str, arguments: Value| Call {
            name: name.to_owned(),
            arguments: arguments.as_object().unwrap().clone(),
        };
        let counted = |judged: &Judged, name: &str| -> Vec<String> {
            judged
                .tallies
                .iter()
                .filter(|(of, _)| *of == name)
                .map(|(_, value)| value.clone())
                .collect()
        };
        let right = |judged: &Judged| {
            let yes = |name: &str| judged.measures[name] == Measure::YesNo(true);
            (yes(PASSED), yes(RIGHT_BY_DOMAIN), yes(RIGHT_BY_SERVICE))
        };

        // Sent to home, with an argument the tool does not take, and two
        // calls withheld, of which one has an argument too.
        let read = ReadReply {
            calls: vec![call("route_to_home", json!({"why": "a light"}))],
            withheld: vec![
                call("route_to_phone", json!({})),
                call("no_domain_serves_this", json!({"why": "no tool"})),
            ],
            confidence: Some(0.4),
        };
        let judged = judged_as_a_route(LEVEL1_SEED, task, &json!({}), &read);
        assert_eq!(judged.said["route"], "home");
        assert_eq!(
            judged.said["place_of_the_right_tool_by_domain"],
            place("route_to_home")
        );
        assert_eq!(
            judged.said["place_of_the_right_tool_by_service"],
            place("no_domain_serves_this")
        );
        assert_eq!(judged.said["tools_in_order"], json!(order));
        assert_eq!(judged.said["calls_with_arguments"], 2);
        assert_eq!(counted(&judged, "calls_with_arguments"), ["some"]);
        assert_eq!(counted(&judged, "route"), ["home"]);
        assert_eq!(counted(&judged, RIGHT_BY_DOMAIN), ["right"]);
        assert_eq!(counted(&judged, RIGHT_BY_SERVICE), ["wrong"]);
        assert_eq!(
            counted(&judged, "route_given_by_right_route_by_domain"),
            ["home: home"]
        );
        assert_eq!(right(&judged), (true, true, false));
        assert_eq!(judged.measures[CALLS_MADE], Measure::Number(1.0));
        assert_eq!(
            judged.measures[worldjudge::CALLS_WITHHELD],
            Measure::Number(2.0)
        );
        assert_eq!(judged.confidence, Some(0.4));

        // Declined, with no argument: right by service and not by
        // domain, and so right.
        let read = ReadReply {
            calls: vec![call("no_domain_serves_this", json!({}))],
            withheld: Vec::new(),
            confidence: None,
        };
        let judged = judged_as_a_route(LEVEL1_SEED, task, &json!({}), &read);
        assert_eq!(judged.said["route"], "none");
        assert_eq!(judged.said["calls_with_arguments"], 0);
        assert!(counted(&judged, "calls_with_arguments").is_empty());
        assert_eq!(counted(&judged, RIGHT_BY_DOMAIN), ["wrong"]);
        assert_eq!(counted(&judged, RIGHT_BY_SERVICE), ["right"]);
        assert_eq!(
            counted(&judged, "route_given_by_right_route_by_domain"),
            ["home: none"]
        );
        assert_eq!(right(&judged), (true, false, true));

        // Sent to another domain: wrong by both keys, and not passed.
        let read = ReadReply {
            calls: vec![call("route_to_clock", json!({}))],
            withheld: Vec::new(),
            confidence: None,
        };
        let judged = judged_as_a_route(LEVEL1_SEED, task, &json!({}), &read);
        assert_eq!(right(&judged), (false, false, false));
        assert_eq!(
            counted(&judged, "route_given_by_right_route_by_domain"),
            ["home: clock"]
        );
        // The places are counted from one, the two right tools are two
        // tools, and a route that is the call of no tool has no place.
        assert_ne!(place("route_to_home"), place("no_domain_serves_this"));
        assert_eq!(
            place_in(&order, Route::None),
            Some(place("no_domain_serves_this"))
        );
        assert_eq!(
            place_in(&order, Route::Domain("home")),
            Some(place("route_to_home"))
        );
        assert_eq!(place_in(&order, Route::MoreThanOne), None);
        let mut places: Vec<usize> = order.iter().map(|tool| place(tool)).collect();
        places.sort_unstable();
        assert_eq!(places, [1, 2, 3, 4, 5, 6, 7]);
    }
}
