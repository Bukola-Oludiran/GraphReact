//! Credit and blame in a team of Needles, worked out from results
//! files alone. No model is asked, no container is started and no
//! store is read.
//!
//! A plan names the set, and the results of up to five runs: one
//! Needle shown all sixty tools, the specialists shown their own ten,
//! the router alone, the specialists' table, and the real team. From
//! them it works out, in this order, each from what the ones before
//! it need and no more:
//!
//! - **The router's score**, from its replies alone: right or wrong by
//!   the key by domain, by the key by service, and with either right,
//!   which is Bukola's ruling of 7 December for the requests that no
//!   tool of their domain serves. Beside it stand three bars: one
//!   route of seven by chance, always the commonest right route, and
//!   one Needle with all sixty read as a router.
//! - **What two numbers alone predict of the team**: the router's
//!   share right, times the specialists' share right with the right
//!   list.
//! - **The structures that need no router of a model**: no call ever,
//!   one Needle with all sixty, a perfect router by each key, and,
//!   with the table, a random router.
//! - **With the real team's results**: the team against one Needle
//!   with all sixty; two games, in which the random router stands in
//!   the router's place and nothing stands in a specialist's; each
//!   specialist's worth behind the perfect, the real and the random
//!   router; the blame table; and success and blame for each of the
//!   seven nodes that ask a model.
//! - **Two teams that were not run**, by Bukola's ruling of 7 December
//!   after the team's report: one whose router is one Needle with all
//!   sixty, and the real router with perfect specialists in every
//!   place. Each is worked out from the table, set against one Needle
//!   with all sixty and against the real team, task by task, and given
//!   a blame table of its own.
//! - **What a structure costs**: its calls, and what the records say
//!   those calls cost. The time of a call is the engine's two parts,
//!   with the time with its container beside it, by point 190.
//!
//! Rule `team-credit/2` says everything `team-credit/1` said, in the
//! same words and to the same figures, and the last two beside it.
//!
//! **The specialists' table.** What the specialist of a domain does
//! with a task is one cell. A task at the domain its `domain-10` list
//! is of is on record in that arm. A request that no tool serves, at
//! another domain, was asked in the table's run. A request that a tool
//! serves, at a domain that is not its own, is taken as failed without
//! asking, by Bukola's ruling on point 337; where the real team asked
//! one all the same, because its router sent the task there, what the
//! judge said of that reply is the cell.
//!
//! **A router that is left out.** In its place stands the random
//! router, which takes each of the seven routes with the same chance.
//! Its worth for a task is the mean over the seven, so a figure with
//! no router in it is a count of sevenths. Every figure is kept exact.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};

use crate::calls::BANDS;
use crate::compare::interval;
use crate::credit::{factorial, members, rounded, written, Exact};
use crate::level1::{WorldSet, WorldTask, KINDS};
use crate::model::WALL_MS;
use crate::needle::{file_digest, ANSWER_MS, PREFIX_TOKENS, TOOLS_MS};
use crate::runner::{io, shown, write_whole, RunError};
use crate::team::{
    at_arm, cell, model_nodes, router_order, seed_of, specialist_node, Cell, RightRoutes, Route,
    ROUTER_NODE, ROUTER_READING, ROUTES,
};
use crate::world::{tool, DOMAINS};

/// The file the credit of a team is written to.
pub const TEAM_CREDIT: &str = "team-credit.json";
/// The rule the credit of a team is worked out by.
pub const TEAM_CREDIT_RULE: &str = "team-credit/2";

fn default_resamples() -> u32 {
    10_000
}

/// One store of a results file, as a plan names it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FromSpec {
    /// The results of the run. A path that does not start at the root
    /// is beside the plan.
    pub results: PathBuf,
    /// The store of those results.
    pub store: String,
}

/// A plan for the credit of a team.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TeamCreditPlan {
    pub name: String,
    /// The set of the world's tasks: its directory.
    pub tasks: PathBuf,
    /// One Needle shown all sixty tools.
    pub one_needle: FromSpec,
    /// The specialists shown their own ten: each task at the domain
    /// its `domain-10` list is of.
    pub own_lists: FromSpec,
    /// The router alone.
    pub router: FromSpec,
    /// The specialists' table: the results of the run that asked the
    /// cells that are on no other record.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub table: Option<PathBuf>,
    /// The real team.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub team: Option<PathBuf>,
    /// How many times the tasks are drawn again for an interval.
    #[serde(default = "default_resamples")]
    pub resamples: u32,
    /// What the draws are made from.
    pub seed: u64,
}

impl TeamCreditPlan {
    /// Read a plan from a JSON file. A path that does not start at the
    /// root is looked for beside the file.
    pub fn load(path: &Path) -> Result<Self, RunError> {
        let bytes = std::fs::read(path).map_err(io(path))?;
        let mut plan: Self = serde_json::from_slice(&bytes).map_err(|error| {
            RunError::Plan(format!(
                "`{}` is not a plan for the credit of a team: {error}",
                path.display()
            ))
        })?;
        let beside = path.parent().unwrap_or(Path::new("."));
        let place = |path: &mut PathBuf| {
            if path.is_relative() {
                *path = beside.join(&*path);
            }
        };
        place(&mut plan.tasks);
        for from in [&mut plan.one_needle, &mut plan.own_lists, &mut plan.router] {
            place(&mut from.results);
        }
        for results in plan.table.iter_mut().chain(&mut plan.team) {
            place(results);
        }
        Ok(plan)
    }
}

fn plan_error<T>(why: String) -> Result<T, RunError> {
    Err(RunError::Plan(why))
}

/// What a run of the credit of a team did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TeamCreditReport {
    pub credit: PathBuf,
    pub tasks: usize,
    /// Whether the table and the real team were there to be read.
    pub with_the_table: bool,
    pub with_the_team: bool,
}

/// A results file, read.
struct Results {
    path: PathBuf,
    sha256: String,
    value: Value,
}

impl Results {
    fn read(path: &Path) -> Result<Self, RunError> {
        let bytes = std::fs::read(path).map_err(io(path))?;
        let value = serde_json::from_slice(&bytes).map_err(|error| {
            RunError::Plan(format!(
                "`{}` is not a results file: {error}",
                path.display()
            ))
        })?;
        Ok(Self {
            path: path.to_owned(),
            sha256: file_digest(path).map_err(io(path))?,
            value,
        })
    }

    fn said(&self, store: Option<&str>) -> Value {
        json!({
            "results": shown(&self.path),
            "sha256": self.sha256,
            "store": store,
            "name": self.value["name"],
            "judge": self.value["judge"],
        })
    }

    /// The lines of a store, each by its task. Every task of `tasks`
    /// that is `wanted` is to be there, finished, and the same task by
    /// its digest; no other task is to be.
    fn lines<'a>(
        &'a self,
        store: &str,
        tasks: &[WorldTask],
        wanted: &dyn Fn(&WorldTask) -> bool,
    ) -> Result<BTreeMap<&'a str, &'a Value>, RunError> {
        let refused = |why: String| RunError::Plan(format!("`{}`: {why}", self.path.display()));
        let held = self.value["stores"]
            .as_array()
            .and_then(|stores| stores.iter().find(|held| held["store"] == store))
            .ok_or_else(|| refused(format!("it has no store `{store}`")))?;
        let lines: BTreeMap<&str, &Value> = held["tasks"]
            .as_array()
            .ok_or_else(|| refused(format!("its store `{store}` has no tasks")))?
            .iter()
            .filter_map(|line| Some((line["task"].as_str()?, line)))
            .collect();
        self.checked(store, lines, tasks, wanted)
    }

    fn checked<'a>(
        &self,
        store: &str,
        lines: BTreeMap<&'a str, &'a Value>,
        tasks: &[WorldTask],
        wanted: &dyn Fn(&WorldTask) -> bool,
    ) -> Result<BTreeMap<&'a str, &'a Value>, RunError> {
        let refused = |why: String| RunError::Plan(format!("`{}`: {why}", self.path.display()));
        let wanted: Vec<&WorldTask> = tasks.iter().filter(|task| wanted(task)).collect();
        for task in &wanted {
            let line = lines.get(task.name.as_str()).ok_or_else(|| {
                refused(format!("its store `{store}` has no task `{}`", task.name))
            })?;
            if line["finished"] != true {
                return Err(refused(format!(
                    "task `{}` of its store `{store}` is not finished",
                    task.name
                )));
            }
            if line["digest"] != task.digest().as_str() {
                return Err(refused(format!(
                    "task `{}` of its store `{store}` is not the task of the set: its digest is another",
                    task.name
                )));
            }
            if !line["measures"]["passed"].is_boolean() {
                return Err(refused(format!(
                    "task `{}` of its store `{store}` does not say whether it passed",
                    task.name
                )));
            }
        }
        if lines.len() != wanted.len() {
            return Err(refused(format!(
                "its store `{store}` holds {} tasks, and {} of the set are its",
                lines.len(),
                wanted.len()
            )));
        }
        Ok(lines)
    }
}

fn passed(line: &Value) -> bool {
    line["measures"]["passed"] == true
}

/// A key the right route is read by.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Key {
    /// Right by the key by domain or by the key by service.
    Either,
    ByDomain,
    ByService,
}

const KEYS: [Key; 3] = [Key::Either, Key::ByDomain, Key::ByService];

impl Key {
    fn as_str(self) -> &'static str {
        match self {
            Self::Either => "either",
            Self::ByDomain => "by_domain",
            Self::ByService => "by_service",
        }
    }

    /// The right routes of a task by this key.
    fn right_routes(self, right: RightRoutes) -> Vec<Route> {
        match self {
            Self::ByDomain => vec![right.by_domain],
            Self::ByService => vec![right.by_service],
            Self::Either if right.by_domain == right.by_service => vec![right.by_domain],
            Self::Either => vec![right.by_domain, right.by_service],
        }
    }

    fn is_right(self, right: RightRoutes, route: Route) -> bool {
        self.right_routes(right).contains(&route)
    }
}

/// What kind of wrong a route is, where a right route is `right`.
fn kind_of_wrong(right: Route, route: Route) -> &'static str {
    match route {
        Route::Domain(_) if right.domain().is_some() => "another_domain",
        Route::Domain(_) => "a_domain_where_none_was_right",
        Route::None => "none_where_a_domain_was_right",
        other => other.as_str(),
    }
}

/// The route one Needle with every tool is read as: the domain of the
/// tools it called, and none where it made no call. Calls of tools of
/// two domains are more than one route, and a call of a tool the world
/// has not is not read.
fn read_as_a_router(line: &Value) -> Route {
    let mut domains: Vec<Option<&'static str>> = line["calls"]
        .as_array()
        .map(|calls| {
            calls
                .iter()
                .map(|call| call["name"].as_str().and_then(tool).map(|tool| tool.domain))
                .collect()
        })
        .unwrap_or_default();
    domains.dedup();
    match domains.as_slice() {
        [] => Route::None,
        [Some(domain)] => Route::Domain(domain),
        [None] => Route::NotRead,
        _ => Route::MoreThanOne,
    }
}

/// What the real team did with a task.
#[derive(Debug, Clone, PartialEq)]
struct TeamLine {
    route: Route,
    /// The domain of the specialist that was asked, if one was.
    asked: Option<&'static str>,
    passed: bool,
    failure: Option<String>,
    /// What the specialist's call cost, where the team asked it of the
    /// model and did not take it from a record.
    spent: Option<Spent>,
}

/// Everything read for a plan.
#[derive(Clone)]
struct Known<'a> {
    plan: &'a TeamCreditPlan,
    tasks: &'a [WorldTask],
    seed: u64,
    right: Vec<RightRoutes>,
    /// One Needle with all sixty: whether it passed, and the route it
    /// is read as.
    one: Vec<bool>,
    one_route: Vec<Route>,
    /// The router: its route, its confidence, and the routes of the
    /// calls the engine withheld.
    routes: Vec<Route>,
    confidence: Vec<Option<f64>>,
    withheld: Vec<Vec<String>>,
    /// The specialists' table: whether each task passes at each
    /// domain, and where that is known from. `None` for a cell that
    /// nothing read says anything of.
    cells: Vec<[Option<bool>; 6]>,
    cells_from: Vec<[&'static str; 6]>,
    /// What the judge said of a cell that failed, where the cell is
    /// read from a record of calls, and what a cell's call cost, where
    /// a record holds that.
    cells_failure: Vec<[Option<String>; 6]>,
    cells_spent: Vec<[Option<Spent>; 6]>,
    /// What each call of one Needle with all sixty cost, and each call
    /// of the router.
    one_spent: Vec<Option<Spent>>,
    router_spent: Vec<Option<Spent>>,
    team: Option<Vec<TeamLine>>,
}

const OWN_LIST: &str = "on_record_with_its_own_list";
const ASKED_IN_THE_TABLE: &str = "asked_in_the_table";
const ASKED_BY_THE_TEAM: &str = "asked_by_the_team";
const TAKEN_AS_FAILED: &str = "taken_as_failed_without_asking";
const NOT_KNOWN: &str = "not_known";
const NO_SPECIALIST_ASKED: &str = "no_specialist_asked";
const A_PERFECT_SPECIALIST: &str = "a_perfect_specialist";

/// What one call cost, as the line of the run that made it says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Spent {
    /// The engine's two parts of the time: over the facts and the
    /// tools, and over the answer. The time of a call, by point 190.
    engine_ms: u64,
    /// The time with the container.
    wall_ms: u64,
    /// The tokens of the fixed part of the prompt, facts and tools.
    prefix_tokens: u64,
}

/// The parts of a cost, as they are written.
const SPENT: [&str; 3] = ["engine_ms", "ms_with_the_container", "prefix_tokens"];

impl Spent {
    /// What a line says its call cost. Nothing where it does not say
    /// every part.
    fn of(line: &Value) -> Option<Self> {
        let at = |key: &str| line[key].as_u64();
        Some(Self {
            engine_ms: at(TOOLS_MS)? + at(ANSWER_MS)?,
            wall_ms: at(WALL_MS)?,
            prefix_tokens: at(PREFIX_TOKENS)?,
        })
    }

    fn parts(self) -> [u64; 3] {
        [self.engine_ms, self.wall_ms, self.prefix_tokens]
    }
}

fn whole(number: u64) -> i64 {
    i64::try_from(number).expect("a sum of the records")
}

fn count(number: usize) -> i64 {
    i64::try_from(number).expect("a count of the records")
}

/// The sums of the parts of some calls, and how many they are.
fn summed<'a>(calls: impl Iterator<Item = &'a Spent>) -> ([u64; 3], usize) {
    calls.fold(([0; 3], 0), |(mut sums, calls), spent| {
        for (sum, part) in sums.iter_mut().zip(spent.parts()) {
            *sum += part;
        }
        (sums, calls + 1)
    })
}

/// What one call of some costs, by the mean, with how many they are.
fn said_of_a_call<'a>(calls: impl Iterator<Item = &'a Spent>) -> Value {
    let (sums, calls) = summed(calls);
    let mut said = json!({ "calls_with_a_cost_on_record": calls });
    if calls > 0 {
        for (name, sum) in SPENT.iter().zip(sums) {
            said[*name] = written(Exact::new(whole(sum), count(calls)));
        }
    }
    said
}

/// The middle of some numbers: of two in the middle, the mean.
fn middle(mut numbers: Vec<u64>) -> Option<Exact> {
    numbers.sort_unstable();
    let half = numbers.len() / 2;
    match numbers.len() {
        0 => None,
        odd if odd % 2 == 1 => Some(Exact::whole(whole(numbers[half]))),
        _ => Some(Exact::new(whole(numbers[half - 1] + numbers[half]), 2)),
    }
}

fn failure_of(line: &Value) -> Option<String> {
    line["failure"].as_str().map(str::to_owned)
}

fn place_of(domain: &str) -> usize {
    DOMAINS
        .iter()
        .position(|own| *own == domain)
        .expect("a domain of the world")
}

/// Every specialist there: the six, as the bits of a set.
const ALL_SIX: usize = (1 << 6) - 1;

impl Known<'_> {
    fn count(&self) -> usize {
        self.tasks.len()
    }

    fn served(&self, task: usize) -> bool {
        self.tasks[task].is_served()
    }

    /// Whether a task passes where its route is `route` and the
    /// specialists of `there` are there. Where the route names no
    /// domain, or the domain's specialist is left out, no call is
    /// made, which passes a request that no tool serves and no other.
    fn passes_at(&self, task: usize, route: Route, there: usize) -> bool {
        match route.domain().map(place_of) {
            Some(domain) if there & (1 << domain) != 0 => self.cells[task][domain].unwrap_or(false),
            _ => !self.served(task),
        }
    }

    /// How many of the seven routes pass a task, with the specialists
    /// of `there`: seven times what a random router is worth on it.
    fn sevenths_at_random(&self, task: usize, there: usize) -> i64 {
        let domains = DOMAINS
            .iter()
            .filter(|domain| self.passes_at(task, Route::Domain(domain), there))
            .count();
        i64::try_from(domains).expect("six at the most") + i64::from(!self.served(task))
    }

    /// The interval on a sum over the tasks, from what each task adds
    /// to it.
    #[allow(clippy::cast_precision_loss)]
    fn interval(&self, by_task: &[f64], of: &str) -> Value {
        match interval(
            by_task,
            self.plan.resamples,
            self.plan.seed,
            (&self.plan.name, of),
        ) {
            Some((lower, upper)) => {
                let tasks = by_task.len() as f64;
                json!([rounded(lower * tasks), rounded(upper * tasks)])
            }
            None => Value::Null,
        }
    }

    /// A structure's passes, from what each task adds in sevenths: in
    /// all, with an interval, and by the kind of task.
    fn said_of(&self, of: &str, sevenths: &[i64]) -> Value {
        let sum = |tasks: &mut dyn Iterator<Item = usize>| {
            Exact::new(tasks.map(|task| sevenths[task]).sum(), 7)
        };
        let by_kind: Map<String, Value> = KINDS
            .iter()
            .map(|kind| {
                let of_kind = |task: &usize| self.tasks[*task].kind == *kind;
                (
                    (*kind).to_owned(),
                    json!({
                        "tasks": (0..self.count()).filter(of_kind).count(),
                        "passes": written(sum(&mut (0..self.count()).filter(of_kind))),
                    }),
                )
            })
            .collect();
        json!({
            "passes": written(sum(&mut (0..self.count()))),
            "interval": self.interval(&as_shares(sevenths), of),
            "by_kind": by_kind,
        })
    }

    /// One structure less another, task by task: the difference with
    /// its interval, and, where both are whole on every task, the
    /// tasks only one of them passes.
    fn less(&self, of: &str, one: &[i64], other: &[i64]) -> Value {
        let by_task: Vec<i64> = one.iter().zip(other).map(|(a, b)| a - b).collect();
        let mut said = json!({
            "difference": written(Exact::new(by_task.iter().sum(), 7)),
            "interval": self.interval(&as_shares(&by_task), of),
        });
        let whole = |sevenths: &[i64]| sevenths.iter().all(|worth| *worth == 0 || *worth == 7);
        if whole(one) && whole(other) {
            let named = |keep: &dyn Fn(i64, i64) -> bool| -> Vec<&str> {
                (0..self.count())
                    .filter(|task| keep(one[*task], other[*task]))
                    .map(|task| self.tasks[task].name.as_str())
                    .collect()
            };
            let only_the_first = named(&|a, b| a == 7 && b == 0);
            let only_the_second = named(&|a, b| a == 0 && b == 7);
            said["both_pass"] = json!(named(&|a, b| a == 7 && b == 7).len());
            said["neither_passes"] = json!(named(&|a, b| a == 0 && b == 0).len());
            said["only_the_first_passes"] = json!(only_the_first.len());
            said["only_the_second_passes"] = json!(only_the_second.len());
            said["tasks_only_the_first_passes"] = json!(only_the_first);
            said["tasks_only_the_second_passes"] = json!(only_the_second);
        }
        said
    }

    /// What each task is worth, in sevenths, where a router gives the
    /// routes `routes` and the specialists of `there` are there.
    fn with_routes(&self, routes: &[Route], there: usize) -> Vec<i64> {
        (0..self.count())
            .map(|task| 7 * i64::from(self.passes_at(task, routes[task], there)))
            .collect()
    }

    fn at_random(&self, there: usize) -> Vec<i64> {
        (0..self.count())
            .map(|task| self.sevenths_at_random(task, there))
            .collect()
    }

    fn right_by(&self, key: Key) -> Vec<Route> {
        self.right
            .iter()
            .map(|right| match key {
                Key::ByService => right.by_service,
                Key::ByDomain | Key::Either => right.by_domain,
            })
            .collect()
    }

    /// Whether the routes are right, task by task, by a key.
    fn rights(&self, routes: &[Route], key: Key) -> Vec<bool> {
        routes
            .iter()
            .zip(&self.right)
            .map(|(route, right)| key.is_right(*right, *route))
            .collect()
    }
}

/// What each task adds to a sum of sevenths, as a share of one task.
#[allow(clippy::cast_precision_loss)]
fn as_shares(sevenths: &[i64]) -> Vec<f64> {
    sevenths.iter().map(|worth| *worth as f64 / 7.0).collect()
}

fn yes_no(flags: &[bool]) -> Vec<i64> {
    flags.iter().map(|flag| 7 * i64::from(*flag)).collect()
}

/// What is owed to one player of a game.
struct Owed {
    all: Exact,
    without: Exact,
    lost_by_task: Vec<f64>,
    shapley: Exact,
    shapley_by_task: Vec<f64>,
}

/// The shares of the players of a game: `players` of them, in which
/// the set `set` is worth `sevenths(set, task)` sevenths of task
/// `task`.
#[allow(clippy::cast_precision_loss)]
fn owed(players: usize, tasks: usize, sevenths: &dyn Fn(usize, usize) -> i64) -> Vec<Owed> {
    let every = (1_usize << players) - 1;
    let worth: Vec<Vec<i64>> = (0..=every)
        .map(|set| (0..tasks).map(|task| sevenths(set, task)).collect())
        .collect();
    let sums: Vec<i64> = worth.iter().map(|by_task| by_task.iter().sum()).collect();
    (0..players)
        .map(|player| {
            let own = 1_usize << player;
            let without = every & !own;
            let mut shapley = Exact::whole(0);
            let mut shapley_by_task = vec![0.0; tasks];
            for set in (0..=every).filter(|set| set & own == 0) {
                let before = members(set);
                let weight = Exact::new(
                    factorial(before) * factorial(players - before - 1),
                    factorial(players),
                );
                shapley = shapley.plus(weight.times(Exact::new(sums[set | own] - sums[set], 7)));
                for (task, adds) in shapley_by_task.iter_mut().enumerate() {
                    *adds +=
                        weight.value() * (worth[set | own][task] - worth[set][task]) as f64 / 7.0;
                }
            }
            Owed {
                all: Exact::new(sums[every], 7),
                without: Exact::new(sums[without], 7),
                lost_by_task: (0..tasks)
                    .map(|task| (worth[every][task] - worth[without][task]) as f64 / 7.0)
                    .collect(),
                shapley,
                shapley_by_task,
            }
        })
        .collect()
}

impl Known<'_> {
    /// A game as it is written: what each player loses the team when
    /// it is left out, and its Shapley value, each with an interval.
    fn said_of_a_game(
        &self,
        game: &str,
        players: &[String],
        sevenths: &dyn Fn(usize, usize) -> i64,
    ) -> Value {
        let shares = owed(players.len(), self.count(), sevenths);
        let nothing: i64 = (0..self.count()).map(|task| sevenths(0, task)).sum();
        let by: Vec<Value> = players
            .iter()
            .zip(&shares)
            .map(|(player, share)| {
                json!({
                    "node": player,
                    "lost_when_left_out": {
                        "all_together": written(share.all),
                        "without_it": written(share.without),
                        "lost": written(share.all.less(share.without)),
                        "interval": self.interval(
                            &share.lost_by_task,
                            &format!("{game}: lost without {player}"),
                        ),
                    },
                    "shapley": {
                        "value": rounded(share.shapley.value()),
                        "exactly": share.shapley.written(),
                        "interval": self.interval(
                            &share.shapley_by_task,
                            &format!("{game}: Shapley value of {player}"),
                        ),
                    },
                })
            })
            .collect();
        let sum = shares
            .iter()
            .fold(Exact::whole(0), |sum, share| sum.plus(share.shapley));
        let ranked = |of: &dyn Fn(&Owed) -> Exact| -> Vec<&str> {
            let mut order: Vec<usize> = (0..players.len()).collect();
            order.sort_by(|one, other| {
                of(&shares[*other])
                    .value()
                    .total_cmp(&of(&shares[*one]).value())
                    .then(one.cmp(other))
            });
            order.into_iter().map(|at| players[at].as_str()).collect()
        };
        json!({
            "players": players,
            "all_together": shares.first().map(|share| written(share.all)),
            "with_no_player": written(Exact::new(nothing, 7)),
            "by_node": by,
            "the_values_add_up_to": sum.written(),
            "ranked_by_what_is_lost_without_it": ranked(&|share| share.all.less(share.without)),
            "ranked_by_shapley_value": ranked(&|share| share.shapley),
        })
    }

    /// The score of a router's routes, from the routes alone: by each
    /// key, right of all the tasks with an interval, by the kind of
    /// task and by the right route; and the table of the right route
    /// against the route given.
    fn said_of_routes(&self, of: &str, routes: &[Route]) -> Value {
        let mut by_key = Map::new();
        for key in KEYS {
            let rights = self.rights(routes, key);
            let count = |keep: &dyn Fn(usize) -> bool| -> Value {
                let of_them: Vec<usize> = (0..self.count()).filter(|task| keep(*task)).collect();
                json!({
                    "tasks": of_them.len(),
                    "right": of_them.iter().filter(|task| rights[**task]).count(),
                })
            };
            let by_kind: Map<String, Value> = KINDS
                .iter()
                .map(|kind| {
                    (
                        (*kind).to_owned(),
                        count(&|task| self.tasks[task].kind == *kind),
                    )
                })
                .collect();
            // By the right route, and against the route given. With
            // either right, a task with two right routes is under its
            // domain.
            let right_routes = self.right_by(key);
            let mut by_right_route = Map::new();
            let mut against = Map::new();
            for right in ROUTES.iter().take(7) {
                let of_it = |task: usize| right_routes[task].as_str() == *right;
                by_right_route.insert((*right).to_owned(), count(&of_it));
                let given: Map<String, Value> = ROUTES
                    .iter()
                    .map(|given| {
                        (
                            (*given).to_owned(),
                            json!((0..self.count())
                                .filter(|task| of_it(*task) && routes[*task].as_str() == *given)
                                .count()),
                        )
                    })
                    .collect();
                against.insert((*right).to_owned(), Value::Object(given));
            }
            by_key.insert(
                key.as_str().to_owned(),
                json!({
                    "right": rights.iter().filter(|right| **right).count(),
                    "interval": self.interval(
                        &as_shares(&yes_no(&rights)),
                        &format!("{of}: right, {}", key.as_str()),
                    ),
                    "by_kind": by_kind,
                    "by_right_route": by_right_route,
                    "right_route_against_route_given": against,
                }),
            );
        }
        let given: Map<String, Value> = ROUTES
            .iter()
            .map(|route| {
                (
                    (*route).to_owned(),
                    json!(routes
                        .iter()
                        .filter(|given| given.as_str() == *route)
                        .count()),
                )
            })
            .collect();
        json!({ "tasks": self.count(), "routes_given": given, "right": by_key })
    }

    /// The router's score: its routes scored, the three bars, and the
    /// score by the place of the right tool, by the engine's
    /// confidence, and for the calls the engine withheld.
    fn said_of_the_router(&self) -> Value {
        let mut said = self.said_of_routes("the router", &self.routes);
        let one = self.said_of_routes("one Needle with all 60, read as a router", &self.one_route);
        let mut bars = Map::new();
        let mut by_place = Map::new();
        let mut by_confidence = Map::new();
        for key in KEYS {
            let rights = self.rights(&self.routes, key);
            // One route of seven by chance: for each task, how many of
            // the seven are right.
            let seven: Vec<Route> = ROUTES
                .iter()
                .take(7)
                .filter_map(|route| Route::from_word(route))
                .collect();
            let by_chance: i64 = self
                .right
                .iter()
                .map(|right| {
                    i64::try_from(
                        seven
                            .iter()
                            .filter(|route| key.is_right(*right, **route))
                            .count(),
                    )
                    .expect("seven at the most")
                })
                .sum();
            // Always one route: the most that any one of the seven is
            // right.
            let always = seven
                .iter()
                .map(|route| {
                    (
                        self.right
                            .iter()
                            .filter(|right| key.is_right(**right, *route))
                            .count(),
                        route.as_str(),
                    )
                })
                .fold((0, ""), |most, one| if one.0 > most.0 { one } else { most });
            let one_rights = self.rights(&self.one_route, key);
            bars.insert(
                key.as_str().to_owned(),
                json!({
                    "one_route_of_seven_by_chance": written(Exact::new(by_chance, 7)),
                    "always_the_commonest_right_route": { "route": always.1, "right": always.0 },
                    "one_needle_with_all_60_read_as_a_router": {
                        "right": one_rights.iter().filter(|right| **right).count(),
                        "the_router_less_it": self.less(
                            &format!("the router less one Needle read as a router, {}", key.as_str()),
                            &yes_no(&rights),
                            &yes_no(&one_rights),
                        ),
                    },
                }),
            );
            // By the place of the right tool in the list the router
            // was given. With either right, the place of the domain's.
            let right_routes = self.right_by(key);
            let places: Vec<Value> = (1..=7)
                .map(|place| {
                    let at: Vec<usize> = (0..self.count())
                        .filter(|task| {
                            let order = router_order(self.seed, &self.tasks[*task].name);
                            right_routes[*task]
                                .tool()
                                .and_then(|tool| order.iter().position(|name| *name == tool))
                                == Some(place - 1)
                        })
                        .collect();
                    json!({
                        "place": place,
                        "tasks": at.len(),
                        "right": at.iter().filter(|task| rights[**task]).count(),
                    })
                })
                .collect();
            by_place.insert(key.as_str().to_owned(), Value::Array(places));
            // By the engine's confidence, in the bands each from its
            // lower end up to the next, the last to one.
            let bands: Vec<Value> = BANDS
                .iter()
                .enumerate()
                .map(|(at, low)| {
                    let high = BANDS.get(at + 1).copied();
                    let within: Vec<usize> = (0..self.count())
                        .filter(|task| {
                            self.confidence[*task].is_some_and(|confidence| {
                                confidence >= *low && high.is_none_or(|high| confidence < high)
                            })
                        })
                        .collect();
                    json!({
                        "from": low,
                        "to": high.unwrap_or(1.0),
                        "right": within.iter().filter(|task| rights[**task]).count(),
                        "wrong": within.iter().filter(|task| !rights[**task]).count(),
                    })
                })
                .collect();
            by_confidence.insert(key.as_str().to_owned(), Value::Array(bands));
        }
        // What was withheld: the route each withheld call would have
        // been, and whether that would have been right.
        let withheld: Vec<Value> = (0..self.count())
            .filter(|task| !self.withheld[*task].is_empty())
            .map(|task| {
                let would: Vec<Value> = self.withheld[task]
                    .iter()
                    .map(|name| {
                        let route = Route::of_tool(name).unwrap_or(Route::NotRead);
                        json!({
                            "call": name,
                            "route": route.as_str(),
                            "right_by_domain": Key::ByDomain.is_right(self.right[task], route),
                            "right_by_service": Key::ByService.is_right(self.right[task], route),
                            "right": Key::Either.is_right(self.right[task], route),
                        })
                    })
                    .collect();
                json!({
                    "task": self.tasks[task].name,
                    "route": self.routes[task].as_str(),
                    "withheld": would,
                })
            })
            .collect();
        said["reading"] = json!(ROUTER_READING);
        said["bars"] = Value::Object(bars);
        said["one_needle_with_all_60_read_as_a_router"] = one;
        said["by_the_place_of_the_right_tool"] = Value::Object(by_place);
        said["without_a_confidence"] = json!(self
            .confidence
            .iter()
            .filter(|confidence| confidence.is_none())
            .count());
        said["by_confidence"] = Value::Object(by_confidence);
        said["replies_with_a_call_withheld"] = Value::Array(withheld);
        said
    }

    /// What two numbers alone predict of the team: the router's share
    /// right, times the specialists' share right with the right list,
    /// times the tasks. Three pairs: the router right by either key
    /// with the right list by domain, and each key with its own.
    fn predicted(&self) -> Value {
        let tasks = i64::try_from(self.count()).expect("a count of tasks");
        let pairs = [
            (Key::Either, Key::ByDomain),
            (Key::ByDomain, Key::ByDomain),
            (Key::ByService, Key::ByService),
        ];
        pairs
            .iter()
            .map(|(router, list)| {
                let right = i64::try_from(
                    self.rights(&self.routes, *router)
                        .iter()
                        .filter(|right| **right)
                        .count(),
                )
                .expect("a count of tasks");
                let with_the_right_list: i64 = self
                    .with_routes(&self.right_by(*list), ALL_SIX)
                    .iter()
                    .sum::<i64>()
                    / 7;
                let predicted = Exact::new(right * with_the_right_list, tasks);
                json!({
                    "the_router_is_right": router.as_str(),
                    "the_right_list_is": list.as_str(),
                    "the_router_is_right_on": right,
                    "the_specialists_pass_with_the_right_list": with_the_right_list,
                    "of_tasks": tasks,
                    "predicted_passes": written(predicted),
                })
            })
            .collect()
    }

    /// The blame table by a key, and success and blame for each node
    /// that asks a model.
    #[allow(clippy::too_many_lines)]
    fn said_of_blame(&self, team: &[TeamLine], key: Key) -> Value {
        const ROWS: [&str; 5] = [
            "routed_right_and_passed",
            "routed_wrong_and_passed_all_the_same",
            "routed_right_and_the_specialist_was_wrong_with_the_right_list",
            "routed_wrong_and_the_router_alone_lost_it",
            "routed_wrong_and_lost_either_way",
        ];
        let nodes = model_nodes();
        let mut rows: Vec<Vec<usize>> = vec![Vec::new(); 5];
        let mut wrong_kinds: Vec<BTreeMap<&str, usize>> = vec![BTreeMap::new(); 5];
        let mut how_passed: BTreeMap<&str, usize> = BTreeMap::new();
        let mut wrong_with_the_right_list: BTreeMap<String, BTreeMap<String, usize>> =
            BTreeMap::new();
        let mut lost_either_way_of: BTreeMap<String, usize> = BTreeMap::new();
        // For each node: passed tasks that count as its success, and
        // failed tasks it is blamed for, alone and with another.
        let mut success: BTreeMap<&str, usize> = BTreeMap::new();
        let mut alone: BTreeMap<&str, usize> = BTreeMap::new();
        let mut shared: BTreeMap<&str, usize> = BTreeMap::new();
        let mut answered: BTreeMap<&str, (usize, usize)> = BTreeMap::new();
        let node_of = |domain: &str| -> &str {
            nodes
                .iter()
                .find(|node| **node == specialist_node(domain))
                .expect("a specialist's node")
        };
        let (mut gained, mut lost) = (0_usize, 0_usize);
        // Routed right and failed, where another right route would
        // have passed: only where two routes are right.
        let mut another_right_route = 0_usize;
        for (task, line) in team.iter().enumerate() {
            let right = self.right[task];
            let right_routes = key.right_routes(right);
            let routed_right = key.is_right(right, line.route);
            // What the specialist does with the right list: whether a
            // right route passes. Where two routes are right, the task
            // passes with the right list if either does.
            let right_list_passes = right_routes
                .iter()
                .any(|route| self.passes_at(task, *route, ALL_SIX));
            // The specialist of the right list, where the right list
            // is one.
            let of_the_right_list = right_routes.iter().find_map(|route| route.domain());
            if let Some(domain) = line.asked {
                let counted = answered.entry(node_of(domain)).or_default();
                counted.0 += 1;
                counted.1 += usize::from(line.passed);
            }
            let row = match (line.passed, routed_right) {
                (true, true) => 0,
                (true, false) => 1,
                (false, true) => 2,
                (false, false) if right_list_passes => 3,
                (false, false) => 4,
            };
            rows[row].push(task);
            if !routed_right {
                *wrong_kinds[row]
                    .entry(kind_of_wrong(right_routes[0], line.route))
                    .or_default() += 1;
            }
            match row {
                0 => {
                    *success.entry(ROUTER_NODE).or_default() += 1;
                    if let Some(domain) = line.asked {
                        *success.entry(node_of(domain)).or_default() += 1;
                    }
                }
                1 => {
                    // Passed with a wrong route: how.
                    let how = match line.asked {
                        None => "no_call_was_made_and_no_tool_serves_the_request",
                        Some(_) if !self.served(task) => {
                            "a_specialist_of_another_domain_made_no_call"
                        }
                        Some(_) => "a_tool_of_another_domain_is_accepted",
                    };
                    *how_passed.entry(how).or_default() += 1;
                    if let Some(domain) = line.asked {
                        *success.entry(node_of(domain)).or_default() += 1;
                    }
                    // A wrong route gained the task where the right
                    // list would have failed it.
                    gained += usize::from(!right_list_passes);
                }
                2 => {
                    let node = line.asked.map_or(ROUTER_NODE, node_of);
                    *alone.entry(node).or_default() += 1;
                    another_right_route += usize::from(right_list_passes);
                    *wrong_with_the_right_list
                        .entry(node.to_owned())
                        .or_default()
                        .entry(
                            line.failure
                                .clone()
                                .unwrap_or_else(|| "not_said".to_owned()),
                        )
                        .or_default() += 1;
                }
                3 => {
                    *alone.entry(ROUTER_NODE).or_default() += 1;
                    lost += 1;
                }
                _ => {
                    *shared.entry(ROUTER_NODE).or_default() += 1;
                    if let Some(domain) = of_the_right_list {
                        *shared.entry(node_of(domain)).or_default() += 1;
                        *lost_either_way_of
                            .entry(node_of(domain).to_owned())
                            .or_default() += 1;
                    }
                }
            }
        }
        let named = |tasks: &[usize]| -> Vec<&str> {
            tasks
                .iter()
                .map(|task| self.tasks[*task].name.as_str())
                .collect()
        };
        let mut table = Map::new();
        for (at, row) in ROWS.iter().enumerate() {
            let mut said = json!({ "tasks": rows[at].len(), "which": named(&rows[at]) });
            if matches!(at, 1 | 3 | 4) {
                said["by_kind_of_wrong_route"] = json!(wrong_kinds[at]);
            }
            match at {
                1 => {
                    said["how"] = json!(how_passed);
                    said["of_them_the_right_list_would_have_failed"] = json!(gained);
                }
                2 => {
                    said["by_specialist_and_kind_of_failure"] = json!(wrong_with_the_right_list);
                    said["of_them_another_right_route_would_have_passed"] =
                        json!(another_right_route);
                }
                4 => said["by_specialist_of_the_right_list"] = json!(lost_either_way_of),
                _ => {}
            }
            table.insert((*row).to_owned(), said);
        }
        let of =
            |counts: &BTreeMap<&str, usize>, node: &str| counts.get(node).copied().unwrap_or(0);
        let by_node: Vec<Value> = nodes
            .iter()
            .map(|node| {
                let node = node.as_str();
                let mut said = json!({
                    "node": node,
                    "success": of(&success, node),
                    "blamed_alone": of(&alone, node),
                    "blamed_with_another": of(&shared, node),
                    "blame": of(&alone, node) + of(&shared, node),
                });
                if node != ROUTER_NODE {
                    let (asked, passed) = answered.get(node).copied().unwrap_or((0, 0));
                    said["tasks_it_was_asked"] = json!(asked);
                    said["of_them_passed"] = json!(passed);
                }
                said
            })
            .collect();
        let ranked = |of_node: &dyn Fn(&str) -> usize| -> Vec<&str> {
            let mut order: Vec<&str> = nodes.iter().map(String::as_str).collect();
            order.sort_by_key(|node| std::cmp::Reverse(of_node(node)));
            order
        };
        json!({
            "the_right_route_is_read": key.as_str(),
            "rows": table,
            "what_routing_lost": lost,
            "what_a_wrong_route_gained": gained,
            "by_node": by_node,
            "ranked_by_success": ranked(&|node| of(&success, node)),
            "ranked_by_blame": ranked(&|node| of(&alone, node) + of(&shared, node)),
        })
    }

    /// Each specialist's worth behind a router: what the team passes
    /// with all six, less what it passes with that one left out and
    /// nothing in its place.
    fn worth_behind(&self, of: &str, worth: &dyn Fn(usize) -> Vec<i64>) -> Value {
        let all = worth(ALL_SIX);
        let by: Vec<Value> = DOMAINS
            .iter()
            .enumerate()
            .map(|(at, domain)| {
                let without = worth(ALL_SIX & !(1 << at));
                let lost: Vec<i64> = all.iter().zip(&without).map(|(a, b)| a - b).collect();
                json!({
                    "node": specialist_node(domain),
                    "all_six": written(Exact::new(all.iter().sum(), 7)),
                    "without_it": written(Exact::new(without.iter().sum(), 7)),
                    "worth": written(Exact::new(lost.iter().sum(), 7)),
                    "interval": self.interval(
                        &as_shares(&lost),
                        &format!("{of}: worth of {}", specialist_node(domain)),
                    ),
                })
            })
            .collect();
        Value::Array(by)
    }
}

impl<'a> Known<'a> {
    /// What a team that was not run does with each task, where its
    /// router gives the routes `routes`. The specialist of a route's
    /// domain is asked, and what it does is the cell of the table.
    /// Every other route ends with no call made. The kind of a failure
    /// is the kind the cell's record gives; it is said only of a task
    /// that was routed right, and such a task's cell is on record. No
    /// call of such a team was asked of the model, so none has a cost
    /// of its own: what a structure costs is read from the table.
    fn lines_with(&self, routes: &[Route]) -> Vec<TeamLine> {
        (0..self.count())
            .map(|task| {
                let route = routes[task];
                let asked = route.domain();
                TeamLine {
                    route,
                    asked,
                    passed: self.passes_at(task, route, ALL_SIX),
                    failure: asked
                        .and_then(|domain| self.cells_failure[task][place_of(domain)].clone()),
                    spent: None,
                }
            })
            .collect()
    }

    /// The same records with a perfect specialist in every place. A
    /// perfect specialist does the right thing with its own ten. It
    /// passes each task at the domain its list is of, and it makes no
    /// call for a request that no tool serves, which passes. For a
    /// request that a tool of another domain serves it has no tool
    /// that is right, and the cell stays as the table has it: failed,
    /// unless the real team asked it and the judge passed the reply.
    fn with_perfect_specialists(&self) -> Known<'a> {
        let mut perfect = self.clone();
        for (task, cells) in perfect.cells.iter_mut().enumerate() {
            for (at, domain) in DOMAINS.iter().enumerate() {
                if cells[at] != Some(true) && cell(&self.tasks[task], domain) != Cell::TakenAsFailed
                {
                    cells[at] = Some(true);
                    perfect.cells_from[task][at] = A_PERFECT_SPECIALIST;
                }
            }
        }
        perfect
    }

    /// A team that was not run, from the table: what it passes, set
    /// against one Needle with all sixty and against the real team,
    /// task by task; where what its specialists do is known from; and
    /// its blame table by each key. The second part of what is
    /// returned is what each task is worth, in sevenths.
    fn said_of_a_team_not_run(
        &self,
        of: &str,
        routes: &[Route],
        real: &[i64],
    ) -> (Value, Vec<i64>) {
        let lines = self.lines_with(routes);
        let passes: Vec<i64> = lines
            .iter()
            .map(|line| 7 * i64::from(line.passed))
            .collect();
        let mut from: BTreeMap<&str, (usize, usize)> = BTreeMap::new();
        for (task, line) in lines.iter().enumerate() {
            let known_from = line.asked.map_or(NO_SPECIALIST_ASKED, |domain| {
                self.cells_from[task][place_of(domain)]
            });
            let counted = from.entry(known_from).or_default();
            counted.0 += 1;
            counted.1 += usize::from(line.passed);
        }
        let given: Map<String, Value> = ROUTES
            .iter()
            .map(|route| {
                (
                    (*route).to_owned(),
                    json!(routes
                        .iter()
                        .filter(|given| given.as_str() == *route)
                        .count()),
                )
            })
            .collect();
        let said = json!({
            "routes_given": given,
            "passes": self.said_of(of, &passes),
            "less_one_needle_with_all_60": self.less(
                &format!("{of} less one Needle with all 60"),
                &passes,
                &yes_no(&self.one),
            ),
            "less_the_real_team": self.less(&format!("{of} less the real team"), &passes, real),
            "by_where_what_the_specialist_does_is_known_from": from
                .iter()
                .map(|(from, (tasks, pass))| {
                    ((*from).to_owned(), json!({ "tasks": tasks, "pass": pass }))
                })
                .collect::<Map<String, Value>>(),
            "blame": KEYS
                .iter()
                .map(|key| (key.as_str().to_owned(), self.said_of_blame(&lines, *key)))
                .collect::<Map<String, Value>>(),
        });
        (said, passes)
    }

    /// The calls of the specialists that have a cost on record: one
    /// for each such cell of the table.
    fn specialists_calls(&self) -> impl Iterator<Item = &Spent> {
        self.cells_spent.iter().flatten().flatten()
    }

    /// What a structure costs: its calls, and what the records say
    /// those calls cost. Its first call for a task is one Needle's or
    /// the router's. Where it has routes, the specialist of a route's
    /// domain is asked, which is a second call.
    fn said_of_cost(&self, first: &[Option<Spent>], routes: Option<&[Route]>) -> Value {
        let tasks = self.count();
        let mut seconds = 0_usize;
        let mut without = 0_usize;
        let mut sums = [0_u64; 3];
        // The tasks whose every call has a cost on record.
        let mut whole_tasks: Vec<[u64; 3]> = Vec::new();
        for task in 0..tasks {
            let mut calls = vec![first[task]];
            if let Some(domain) = routes.and_then(|routes| routes[task].domain()) {
                calls.push(self.cells_spent[task][place_of(domain)]);
                seconds += 1;
            }
            without += calls.iter().filter(|call| call.is_none()).count();
            let (of_task, on_record) = summed(calls.iter().flatten());
            for (sum, part) in sums.iter_mut().zip(of_task) {
                *sum += part;
            }
            if on_record == calls.len() {
                whole_tasks.push(of_task);
            }
        }
        let calls = tasks + seconds;
        let (of_a_specialist, specialists) = summed(self.specialists_calls());
        let mut said = json!({
            "calls": calls,
            "first_calls": tasks,
            "calls_of_a_specialist": seconds,
            "calls_a_task": written(Exact::new(count(calls), count(tasks))),
            "calls_with_no_cost_on_record": without,
            "tasks_whose_every_call_has_a_cost_on_record": whole_tasks.len(),
        });
        for (at, name) in SPENT.iter().enumerate() {
            let mut part = json!({
                "on_record": sums[at],
                "a_task": written(Exact::new(whole(sums[at]), count(tasks))),
                "the_middle_task": middle(whole_tasks.iter().map(|task| task[at]).collect())
                    .map(written),
            });
            // The calls with no cost on record, each taken at the mean
            // of the specialists' calls that have one.
            if without > 0 && specialists > 0 {
                part["a_task_with_the_rest_at_the_mean_of_a_specialists_call"] =
                    written(Exact::new(whole(sums[at]), count(tasks)).plus(Exact::new(
                        count(without) * whole(of_a_specialist[at]),
                        count(specialists) * count(tasks),
                    )));
            }
            said[*name] = part;
        }
        said
    }
}

/// Read the lines of the real team: a results file as the team's
/// runner writes one.
fn read_team(results: &Results, tasks: &[WorldTask]) -> Result<Vec<TeamLine>, RunError> {
    let refused = |why: String| RunError::Plan(format!("`{}`: {why}", results.path.display()));
    let lines: BTreeMap<&str, &Value> = results.value["tasks"]
        .as_array()
        .ok_or_else(|| refused("it has no tasks of a team".to_owned()))?
        .iter()
        .filter_map(|line| Some((line["task"].as_str()?, line)))
        .collect();
    let lines = results.checked("team", lines, tasks, &|_| true)?;
    tasks
        .iter()
        .map(|task| {
            let line = lines[task.name.as_str()];
            let route = line["dispatch"]["route"]
                .as_str()
                .and_then(Route::from_word)
                .ok_or_else(|| {
                    refused(format!("task `{}` has no route the team read", task.name))
                })?;
            let asked = match &line["specialist"] {
                Value::Null => None,
                specialist => Some(
                    specialist["domain"]
                        .as_str()
                        .and_then(|domain| DOMAINS.iter().copied().find(|own| *own == domain))
                        .ok_or_else(|| {
                            refused(format!(
                                "task `{}` was answered by a specialist of no domain",
                                task.name
                            ))
                        })?,
                ),
            };
            if asked != route.domain() {
                return Err(refused(format!(
                    "task `{}` has the route `{}`, and the specialist asked is not that route's",
                    task.name,
                    route.as_str()
                )));
            }
            Ok(TeamLine {
                route,
                asked,
                passed: passed(line),
                failure: failure_of(line),
                spent: Spent::of(&line["specialist"]),
            })
        })
        .collect()
}

/// Work out the credit of a team that a plan names, and write it.
#[allow(clippy::too_many_lines)]
pub fn team_credit(plan: &TeamCreditPlan, out: &Path) -> Result<TeamCreditReport, RunError> {
    if plan.resamples == 0 {
        return plan_error("it asks for the tasks to be drawn again no times at all".into());
    }
    if plan.team.is_some() && plan.table.is_none() {
        return plan_error(
            "it names the real team and no table of the specialists; the team's credit needs both"
                .into(),
        );
    }
    let set = WorldSet::load(&plan.tasks)?;
    let seed = seed_of(&set)?;
    let tasks = &set.tasks;
    let every = |_: &WorldTask| true;

    let one_results = Results::read(&plan.one_needle.results)?;
    let one_lines = one_results.lines(&plan.one_needle.store, tasks, &every)?;
    let own_results = Results::read(&plan.own_lists.results)?;
    let own_lines = own_results.lines(&plan.own_lists.store, tasks, &every)?;
    let router_results = Results::read(&plan.router.results)?;
    let router_lines = router_results.lines(&plan.router.store, tasks, &every)?;

    let right: Vec<RightRoutes> = tasks.iter().map(RightRoutes::of).collect();
    let mut routes = Vec::new();
    let mut confidence = Vec::new();
    let mut withheld = Vec::new();
    for task in tasks {
        let line = router_lines[task.name.as_str()];
        let route = line["route"]
            .as_str()
            .and_then(Route::from_word)
            .ok_or_else(|| {
                RunError::Plan(format!(
                    "`{}`: task `{}` of its store `{}` has no route; it is not a router's",
                    plan.router.results.display(),
                    task.name,
                    plan.router.store
                ))
            })?;
        routes.push(route);
        confidence.push(line["confidence"].as_f64());
        withheld.push(
            line["withheld"]
                .as_array()
                .map(|calls| {
                    calls
                        .iter()
                        .filter_map(|call| call["name"].as_str().map(str::to_owned))
                        .collect()
                })
                .unwrap_or_default(),
        );
    }

    // The table: the cells on record with their own list, the cells
    // the table's run asked, and the rest taken as failed.
    let table_results = plan.table.as_deref().map(Results::read).transpose()?;
    let team_results = plan.team.as_deref().map(Results::read).transpose()?;
    let team = team_results
        .as_ref()
        .map(|results| read_team(results, tasks))
        .transpose()?;
    let mut cells = vec![[None; 6]; tasks.len()];
    let mut cells_from = vec![[NOT_KNOWN; 6]; tasks.len()];
    let mut cells_failure: Vec<[Option<String>; 6]> = vec![Default::default(); tasks.len()];
    let mut cells_spent = vec![[None; 6]; tasks.len()];
    for (at, domain) in DOMAINS.iter().enumerate() {
        let asked = table_results
            .as_ref()
            .map(|results| {
                results.lines(&at_arm(domain), tasks, &|task| {
                    cell(task, domain) == Cell::Asked
                })
            })
            .transpose()?;
        for (task_at, task) in tasks.iter().enumerate() {
            // The line of a record the cell is read from, where it is
            // read from one.
            let on_record =
                |line: &Value, from| (Some(passed(line)), from, failure_of(line), Spent::of(line));
            let (passes, from, failure, spent) = match cell(task, domain) {
                Cell::OwnList => on_record(own_lines[task.name.as_str()], OWN_LIST),
                Cell::Asked => match &asked {
                    Some(lines) => on_record(lines[task.name.as_str()], ASKED_IN_THE_TABLE),
                    None => (None, NOT_KNOWN, None, None),
                },
                Cell::TakenAsFailed => match team.as_ref().map(|team| &team[task_at]) {
                    // The kind of its failure is not kept: the cell is
                    // no task's own list, and a failure's kind is said
                    // only of a task at its own list.
                    Some(line) if line.asked == Some(*domain) => {
                        (Some(line.passed), ASKED_BY_THE_TEAM, None, line.spent)
                    }
                    _ => (Some(false), TAKEN_AS_FAILED, None, None),
                },
            };
            cells[task_at][at] = passes;
            cells_from[task_at][at] = from;
            cells_failure[task_at][at] = failure;
            cells_spent[task_at][at] = spent;
        }
    }

    let known = Known {
        plan,
        tasks,
        seed,
        right,
        one: tasks
            .iter()
            .map(|task| passed(one_lines[task.name.as_str()]))
            .collect(),
        one_route: tasks
            .iter()
            .map(|task| read_as_a_router(one_lines[task.name.as_str()]))
            .collect(),
        routes,
        confidence,
        withheld,
        cells,
        cells_from,
        cells_failure,
        cells_spent,
        one_spent: tasks
            .iter()
            .map(|task| Spent::of(one_lines[task.name.as_str()]))
            .collect(),
        router_spent: tasks
            .iter()
            .map(|task| Spent::of(router_lines[task.name.as_str()]))
            .collect(),
        team,
    };

    // What the real team did is what the table gives at the router's
    // routes: the router's reply is the one the router's run holds,
    // and a cell on record is the reply the team was given.
    if let Some(team) = &known.team {
        for (at, line) in team.iter().enumerate() {
            let task = &tasks[at];
            if line.route != known.routes[at] {
                return plan_error(format!(
                    "the team read the route `{}` for `{}`, and the router alone gave `{}`; the two are to be one reply",
                    line.route.as_str(),
                    task.name,
                    known.routes[at].as_str()
                ));
            }
            if line.passed != known.passes_at(at, line.route, ALL_SIX) {
                return plan_error(format!(
                    "the team's `{}` did not come out as the specialists' table gives it at the route `{}`",
                    task.name,
                    line.route.as_str()
                ));
            }
        }
    }

    let none: Vec<i64> = (0..tasks.len())
        .map(|task| 7 * i64::from(!known.served(task)))
        .collect();
    let one = yes_no(&known.one);
    let perfect_by_domain = known.with_routes(&known.right_by(Key::ByDomain), ALL_SIX);
    let perfect_by_service = known.with_routes(&known.right_by(Key::ByService), ALL_SIX);

    let read_from = |results: &Results, store: Option<&str>| results.said(store);
    let mut said = json!({
        "name": plan.name,
        "rule": TEAM_CREDIT_RULE,
        "tasks": tasks.len(),
        "set": set.said,
        "resamples": plan.resamples,
        "seed": plan.seed,
        "read": {
            "one_needle": read_from(&one_results, Some(&plan.one_needle.store)),
            "own_lists": read_from(&own_results, Some(&plan.own_lists.store)),
            "router": read_from(&router_results, Some(&plan.router.store)),
            "table": table_results.as_ref().map(|results| read_from(results, None)),
            "team": team_results.as_ref().map(|results| read_from(results, None)),
        },
        "the_router": known.said_of_the_router(),
        "predicted_from_two_numbers": known.predicted(),
        "structures": {
            "no_call_ever": known.said_of("no call ever", &none),
            "one_needle_with_all_60": known.said_of("one Needle with all 60", &one),
            "a_perfect_router_by_domain": known.said_of("a perfect router by domain", &perfect_by_domain),
            "a_perfect_router_by_service": known.said_of("a perfect router by service", &perfect_by_service),
            "a_perfect_router_by_domain_less_one_needle": known.less(
                "a perfect router by domain less one Needle with all 60",
                &perfect_by_domain,
                &one,
            ),
        },
    });

    if table_results.is_some() {
        // The table, counted by where each cell is known from.
        let mut from: BTreeMap<&str, (usize, usize)> = BTreeMap::new();
        for task in 0..tasks.len() {
            for domain in 0..6 {
                let counted = from.entry(known.cells_from[task][domain]).or_default();
                counted.0 += 1;
                counted.1 += usize::from(known.cells[task][domain] == Some(true));
            }
        }
        said["the_specialists_table"] = json!({
            "cells": tasks.len() * 6,
            "by_where_a_cell_is_known_from": from
                .iter()
                .map(|(from, (cells, pass))| ((*from).to_owned(), json!({ "cells": cells, "pass": pass })))
                .collect::<Map<String, Value>>(),
        });
        let random = known.at_random(ALL_SIX);
        // The most any router could pass: for each task, whether some
        // route passes it.
        let best: Vec<i64> = (0..tasks.len())
            .map(|task| 7 * i64::from(known.sevenths_at_random(task, ALL_SIX) > 0))
            .collect();
        said["structures"]["a_random_router"] = known.said_of("a random router", &random);
        said["structures"]["the_most_any_router_could_pass"] =
            known.said_of("the most any router could pass", &best);
    }

    if let Some(team) = &known.team {
        let real: Vec<i64> = team.iter().map(|line| 7 * i64::from(line.passed)).collect();
        let random = known.at_random(ALL_SIX);
        said["structures"]["the_real_team"] = known.said_of("the real team", &real);
        said["the_team_against_one_needle_with_all_60"] =
            known.less("the real team less one Needle with all 60", &real, &one);
        said["routing"] = json!({
            "a_perfect_router_by_domain_less_the_real": known.less(
                "a perfect router by domain less the real team", &perfect_by_domain, &real),
            "a_perfect_router_by_service_less_the_real": known.less(
                "a perfect router by service less the real team", &perfect_by_service, &real),
            "the_real_less_a_random_router": known.less(
                "the real team less a random router", &real, &random),
        });

        // The games. A set is its players as bits: the router first.
        let two = vec![ROUTER_NODE.to_owned(), "the six specialists".to_owned()];
        let seven = model_nodes();
        let worth = |with_the_router: bool, there: usize, task: usize| {
            if with_the_router {
                7 * i64::from(known.passes_at(task, known.routes[task], there))
            } else {
                known.sevenths_at_random(task, there)
            }
        };
        said["games"] = json!({
            "in_the_routers_place": "a random router: each of the seven routes with the same chance, and its worth the mean over the seven",
            "in_a_specialists_place": "nothing: a task sent there ends with no call made",
            "the_router_and_the_specialists_as_one": known.said_of_a_game(
                "two players",
                &two,
                &|set, task| worth(set & 1 != 0, if set & 2 != 0 { ALL_SIX } else { 0 }, task),
            ),
            "the_router_and_each_specialist": known.said_of_a_game(
                "seven players",
                &seven,
                &|set, task| worth(set & 1 != 0, set >> 1, task),
            ),
        });
        said["each_specialists_worth"] = json!({
            "behind_a_perfect_router_by_domain": known.worth_behind(
                "behind a perfect router by domain",
                &|there| known.with_routes(&known.right_by(Key::ByDomain), there),
            ),
            "behind_a_perfect_router_by_service": known.worth_behind(
                "behind a perfect router by service",
                &|there| known.with_routes(&known.right_by(Key::ByService), there),
            ),
            "behind_the_real_router": known.worth_behind(
                "behind the real router",
                &|there| known.with_routes(&known.routes, there),
            ),
            "behind_a_random_router": known.worth_behind(
                "behind a random router",
                &|there| known.at_random(there),
            ),
        });
        said["blame"] = KEYS
            .iter()
            .map(|key| (key.as_str().to_owned(), known.said_of_blame(team, *key)))
            .collect::<Map<String, Value>>()
            .into();

        // The two teams that were not run, and a third beside them
        // that was not asked for.
        let perfect = known.with_perfect_specialists();
        let (one_as_the_router, with_one) = known.said_of_a_team_not_run(
            "a team whose router is one Needle with all 60",
            &known.one_route,
            &real,
        );
        let (perfect_specialists, with_perfect) = perfect.said_of_a_team_not_run(
            "the real router with perfect specialists",
            &known.routes,
            &real,
        );
        let both = perfect.with_routes(&known.one_route, ALL_SIX);
        said["teams_that_were_not_run"] = json!({
            "one_needle_as_the_router": "the route of a task is the domain of the tools one Needle with all 60 called for it, and none where it made no call; calls of tools of two domains, or of a tool the world has not, are no route and no specialist is asked. Then the specialist of that domain does what the specialists' table says",
            "a_perfect_specialist": "it passes each task at the domain its own list is of, and it makes no call for a request that no tool serves, which passes; for a request that a tool of another domain serves it has no right tool, and the cell stays as the table has it",
            "a_team_whose_router_is_one_needle_with_all_60": one_as_the_router,
            "the_real_router_with_perfect_specialists": perfect_specialists,
            "the_first_less_the_second": known.less(
                "a team whose router is one Needle with all 60 less the real router with perfect specialists",
                &with_one,
                &with_perfect,
            ),
            "not_asked_for": {
                "one_needle_as_the_router_with_perfect_specialists": {
                    "passes": known.said_of(
                        "one Needle as the router with perfect specialists",
                        &both,
                    ),
                    "less_a_team_whose_router_is_one_needle_with_all_60": known.less(
                        "one Needle as the router with perfect specialists less the same router with the real specialists",
                        &both,
                        &with_one,
                    ),
                },
            },
        });

        let of_the_real_team = known.said_of_cost(&known.router_spent, Some(&known.routes));
        said["cost"] = json!({
            "a_call": "one request to the model: one Needle's, the router's, or a specialist's. A reply that a team took from a record is counted as the call that first made it, at what that call cost",
            "the_time_of_a_call": "engine_ms is the engine's two parts: over the facts and the tools, and over the answer. The time with the container is beside it. Each is as the run that made the call recorded it, and the runs were not made under one load",
            "one_call_by_the_mean": {
                "of_one_needle_with_all_60": said_of_a_call(known.one_spent.iter().flatten()),
                "of_the_router": said_of_a_call(known.router_spent.iter().flatten()),
                "of_a_specialist": said_of_a_call(known.specialists_calls()),
            },
            "one_needle_with_all_60": known.said_of_cost(&known.one_spent, None),
            "a_team_whose_router_is_one_needle_with_all_60": known.said_of_cost(
                &known.one_spent,
                Some(&known.one_route),
            ),
            "the_real_router_with_perfect_specialists": {
                "calls": of_the_real_team["calls"],
                "calls_a_task": of_the_real_team["calls_a_task"],
                "the_time": "a perfect specialist is no model and none was timed; the calls are the real team's",
            },
            "the_real_team": of_the_real_team,
        });
    }

    std::fs::create_dir_all(out).map_err(io(out))?;
    let credit = out.join(TEAM_CREDIT);
    write_whole(&credit, &said)?;
    Ok(TeamCreditReport {
        credit,
        tasks: tasks.len(),
        with_the_table: table_results.is_some(),
        with_the_team: known.team.is_some(),
    })
}
