//! Credit: how much of what a structure passes is owed to each of its
//! nodes, worked out four ways from structures that were run and
//! judged.
//!
//! The structure is a taker, the node that takes one answer of several,
//! and the families whose answers it takes from. A plan names, for
//! every set of the families that is not empty, the results of that set
//! with the taker, and the results of the same set with the first
//! answer taken in the taker's place. Each is a run of recorded
//! answers, with the families outside the set left out. Nothing is run
//! here and no model is called: the results are read, and what they do
//! not say alike is refused.
//!
//! Four things are worked out, under the name [`CREDIT_RULE`]:
//!
//! - **Replay without a node.** How many tasks each structure passed.
//!   For each set of families, what the taker adds: the passes with it
//!   less the passes with the first answer taken.
//! - **Shares.** For each family, what is lost when it is left out of
//!   the structure of them all, and its Shapley value: what it adds to
//!   the passes of the families before it, as a mean over every order
//!   the families can join in. It is given in two games. In the first
//!   the players are the families, and the taker is in every
//!   structure. In the second the taker is a player too, and a
//!   structure without it takes the first answer. A structure of no
//!   family passes nothing. Each value comes with its working: every
//!   set a player can join, the passes before and after, and the
//!   weight of that set.
//! - **Fitted weights.** One weight for a family, fitted by least
//!   squares to the passes of every structure with the taker but the
//!   one of all the families: a structure's passes are taken to be the
//!   sum of its families' weights. The sum of all the weights is what
//!   the fit says the structure of all the families passes, and it is
//!   set against what that structure did pass.
//! - **Success and blame.** Read from the structure of all the
//!   families with the taker, task by task. A task that passed is a
//!   success of the family whose answer was taken, and of the taker
//!   where it had checked that answer and passed it. A task that
//!   failed, where one family or more passes it alone, is blamed on
//!   the family whose answer was taken, and on the taker where it had
//!   checked that answer and passed it. A task that failed where no
//!   family passes it alone is blamed on nobody.
//!
//! An interval is given for what is lost when a family is left out,
//! for each Shapley value and for what the taker adds. Each is a sum
//! over the tasks of what one task adds to it. The tasks are drawn
//! again with replacement, as many as there are, and the sum is made
//! each time, by [`crate::compare::interval`]: the same draws from the
//! same seed, and the same two ends.
//!
//! The numbers are exact: a Shapley value and a weight are written as
//! a fraction in its lowest terms beside its value.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::compare::{interval, DEFAULT_RESAMPLES, LOWER, UPPER};
use crate::needle::file_digest;
use crate::runner::{io, RunError};
use crate::structures::{FIRST_ANSWER_KIND, SOLVER_NODE};

/// The file credit is written to.
pub const CREDIT: &str = "credit.json";
/// The rule credit is worked out by.
pub const CREDIT_RULE: &str = "credit/1";
/// The most families a plan may name: every set of them is a structure
/// that was run twice.
pub const MOST_FAMILIES: usize = 6;

fn default_resamples() -> u32 {
    DEFAULT_RESAMPLES
}

fn first_store() -> String {
    "first".to_owned()
}

/// One structure that was run, as a plan names it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MadeSpec {
    /// The families whose answers were handed in, by their names. The
    /// others were left out.
    pub families: Vec<String>,
    /// The results of the run. A path that does not start at the root
    /// is beside the plan.
    pub results: PathBuf,
    /// The store of those results.
    #[serde(default = "first_store")]
    pub store: String,
}

/// A plan for credit.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CreditPlan {
    pub name: String,
    /// The families, in the order the structures name their solvers:
    /// the first is the node `solver-1`.
    pub families: Vec<String>,
    /// What the node that takes an answer is called.
    pub taker: String,
    /// One structure with the taker for each set of the families that
    /// is not empty.
    pub with_the_taker: Vec<MadeSpec>,
    /// The same sets, each with the first answer taken in the taker's
    /// place.
    pub with_the_first_answer: Vec<MadeSpec>,
    /// How many times the tasks are drawn again for an interval.
    #[serde(default = "default_resamples")]
    pub resamples: u32,
    /// What the draws are made from.
    pub seed: u64,
}

impl CreditPlan {
    /// Read a plan from a JSON file. A results file named by a path
    /// that does not start at the root is looked for beside the file.
    pub fn load(path: &Path) -> Result<Self, RunError> {
        let bytes = std::fs::read(path).map_err(io(path))?;
        let mut plan: Self = serde_json::from_slice(&bytes).map_err(|error| {
            RunError::Plan(format!(
                "`{}` is not a plan for credit: {error}",
                path.display()
            ))
        })?;
        let beside = path.parent().unwrap_or(Path::new("."));
        for made in plan
            .with_the_taker
            .iter_mut()
            .chain(&mut plan.with_the_first_answer)
        {
            if made.results.is_relative() {
                made.results = beside.join(&made.results);
            }
        }
        Ok(plan)
    }
}

fn plan_error<T>(why: String) -> Result<T, RunError> {
    Err(RunError::Plan(why))
}

/// A number as one whole number over another, in lowest terms: what a
/// share or a weight is, with nothing rounded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Exact {
    over: i64,
    under: i64,
}

impl Exact {
    /// A whole number.
    #[must_use]
    pub fn whole(number: i64) -> Self {
        Self {
            over: number,
            under: 1,
        }
    }

    /// `over` divided by `under`, which is not nought.
    #[must_use]
    pub fn new(over: i64, under: i64) -> Self {
        assert!(under != 0, "a number over nought");
        let (mut one, mut other) = (over.abs(), under.abs());
        while other != 0 {
            (one, other) = (other, one % other);
        }
        let by = one.max(1) * under.signum();
        Self {
            over: over / by,
            under: under / by,
        }
    }

    fn plus(self, other: Self) -> Self {
        Self::new(
            self.over * other.under + other.over * self.under,
            self.under * other.under,
        )
    }

    fn less(self, other: Self) -> Self {
        self.plus(Self::new(-other.over, other.under))
    }

    fn times(self, other: Self) -> Self {
        Self::new(self.over * other.over, self.under * other.under)
    }

    fn divided_by(self, other: Self) -> Self {
        Self::new(self.over * other.under, self.under * other.over)
    }

    fn is_nought(self) -> bool {
        self.over == 0
    }

    /// Whether it is the larger of the two.
    fn is_over(self, other: Self) -> bool {
        self.over * other.under > other.over * self.under
    }

    /// Its value as a number with a point.
    #[must_use]
    #[allow(clippy::cast_precision_loss)]
    pub fn value(self) -> f64 {
        self.over as f64 / self.under as f64
    }

    /// As it is written: `143/2`, or `228` for a whole number.
    #[must_use]
    pub fn written(self) -> String {
        if self.under == 1 {
            self.over.to_string()
        } else {
            format!("{}/{}", self.over, self.under)
        }
    }
}

/// One task of a structure that was run.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Line {
    digest: String,
    passed: bool,
    /// The family whose answer was taken, where one was.
    taken_from: Option<usize>,
    /// Whether the answer taken had passed the taker's check. Nothing
    /// where no check was made of it.
    passed_the_check: Option<bool>,
    /// The digest of each family's answer as it was handed in. Nothing
    /// for a family that was left out or gave no answer.
    texts: Vec<Option<String>>,
}

/// A structure that was run, read.
#[derive(Debug, Clone, PartialEq)]
struct Made {
    /// The families whose answers were handed in: bit `n` is the
    /// family at `n`.
    present: usize,
    experiment: String,
    kind: String,
    sha256: String,
    /// What the results say alike in every structure of a plan: where
    /// each family's answers are from, how they were handed in, and
    /// the judge.
    said: Value,
    lines: BTreeMap<String, Line>,
}

/// The node a family is in the structures: the first is `solver-1`.
fn node_of(family: usize) -> String {
    format!("{SOLVER_NODE}-{}", family + 1)
}

fn read_made(spec: &MadeSpec, families: &[String]) -> Result<Made, RunError> {
    let refuse = |why: String| {
        RunError::Plan(format!(
            "`{}` cannot be read for credit: {why}",
            spec.results.display()
        ))
    };
    let bytes = std::fs::read(&spec.results).map_err(io(&spec.results))?;
    let results: Value = serde_json::from_slice(&bytes)
        .map_err(|error| refuse(format!("it is not JSON: {error}")))?;
    let store = results["stores"]
        .as_array()
        .and_then(|stores| stores.iter().find(|store| store["store"] == spec.store))
        .ok_or_else(|| refuse(format!("it has no store `{}`", spec.store)))?;
    if store["made"] != true {
        return Err(refuse(format!("its store `{}` was not made", spec.store)));
    }
    let kind = store["structure"]["kind"]
        .as_str()
        .ok_or_else(|| refuse("its store says nothing of a structure".to_owned()))?;
    let solvers = store["structure"]["solvers"].as_array().map_or(0, Vec::len);
    if solvers != families.len() {
        return Err(refuse(format!(
            "its structure has {solvers} solvers, and the plan names {} families",
            families.len()
        )));
    }
    let mut present = 0_usize;
    let mut from = Vec::new();
    for (at, family) in families.iter().enumerate() {
        let node = node_of(at);
        let handed = &store["answers_handed_in_from"][&node];
        if !handed.is_object() {
            return Err(refuse(format!(
                "it does not say where the answers of `{node}` are from"
            )));
        }
        let left_out = handed["left_out"] == true;
        if left_out == spec.families.contains(family) {
            return Err(refuse(format!(
                "`{family}` is {} in it, and the plan says otherwise",
                if left_out { "left out" } else { "handed in" }
            )));
        }
        if !left_out {
            present |= 1_usize << at;
        }
        from.push(json!({ "experiment": handed["experiment"], "store": handed["store"] }));
    }
    let mut lines = BTreeMap::new();
    for line in store["tasks"].as_array().map_or(&[][..], Vec::as_slice) {
        let task = line["task"]
            .as_str()
            .ok_or_else(|| refuse("a task's line has no `task`".to_owned()))?;
        let of_task = |why: &str| refuse(format!("task `{task}` {why}"));
        if line["finished"] != true {
            return Err(of_task("is not finished in it"));
        }
        let passed = line["measures"]["passed"]
            .as_bool()
            .ok_or_else(|| of_task("has no verdict"))?;
        let digest = line["digest"]
            .as_str()
            .ok_or_else(|| of_task("has no digest"))?;
        let texts: Vec<Option<String>> = (0..families.len())
            .map(|at| {
                line["handed_in"]["by_node"][node_of(at)]["text_sha256"]
                    .as_str()
                    .map(str::to_owned)
            })
            .collect();
        let last = line["trail"].as_array().and_then(|trail| trail.last());
        let taken_from = match last.and_then(|step| step["chosen_from"].as_str()) {
            Some(node) => Some(
                (0..families.len())
                    .find(|at| node_of(*at) == node)
                    .ok_or_else(|| of_task("took the answer of a node that is no family's"))?,
            ),
            None => None,
        };
        if let Some(family) = taken_from {
            if present & (1_usize << family) == 0 {
                return Err(of_task("took the answer of a family that was left out"));
            }
            // What was judged is the answer that was taken.
            if texts[family].is_none() || line["answer_sha256"].as_str() != texts[family].as_deref()
            {
                return Err(of_task("was judged on another answer than the one taken"));
            }
        }
        if texts
            .iter()
            .enumerate()
            .any(|(at, text)| text.is_some() && present & (1_usize << at) == 0)
        {
            return Err(of_task(
                "was handed the answer of a family that was left out",
            ));
        }
        let line = Line {
            digest: digest.to_owned(),
            passed,
            taken_from,
            passed_the_check: last.and_then(|step| step["passed_the_gate"].as_bool()),
            texts,
        };
        if lines.insert(task.to_owned(), line).is_some() {
            return Err(refuse(format!("it has task `{task}` twice")));
        }
    }
    Ok(Made {
        present,
        experiment: results["experiment"]
            .as_str()
            .unwrap_or_default()
            .to_owned(),
        kind: kind.to_owned(),
        sha256: file_digest(&spec.results).map_err(io(&spec.results))?,
        said: json!({
            "answers_handed_in_from": from,
            "answers_handed_in_as": {
                "taken": store["answers_handed_in_as"]["taken"],
                "rule": store["answers_handed_in_as"]["rule"],
            },
            "judge": results["judge"],
        }),
        lines,
    })
}

/// The families of a set, by their names, in the plan's order.
fn names_of(set: usize, names: &[String]) -> Vec<&str> {
    names
        .iter()
        .enumerate()
        .filter(|(at, _)| set & (1_usize << *at) != 0)
        .map(|(_, name)| name.as_str())
        .collect()
}

/// The structures of one kind, read: one for each set of the families
/// that is not empty, by its set.
fn read_all(
    which: &str,
    specs: &[MadeSpec],
    families: &[String],
) -> Result<BTreeMap<usize, Made>, RunError> {
    let mut read = BTreeMap::new();
    for spec in specs {
        let mut named = BTreeSet::new();
        for family in &spec.families {
            if !families.contains(family) {
                return plan_error(format!(
                    "`{which}` names `{family}`, which is not one of the plan's families"
                ));
            }
            if !named.insert(family) {
                return plan_error(format!("`{which}` names `{family}` twice in one structure"));
            }
        }
        if named.is_empty() {
            return plan_error(format!("`{which}` has a structure of no family"));
        }
        let made = read_made(spec, families)?;
        let set = made.present;
        if read.insert(set, made).is_some() {
            return plan_error(format!(
                "`{which}` has two structures of {}",
                names_of(set, families).join(", ")
            ));
        }
    }
    let every = (1_usize << families.len()) - 1;
    if let Some(missing) = (1..=every).find(|set| !read.contains_key(set)) {
        return plan_error(format!(
            "`{which}` has no structure of {}",
            names_of(missing, families).join(", ")
        ));
    }
    Ok(read)
}

/// One set a player can join, in the working of its Shapley value.
#[derive(Debug, Clone, PartialEq)]
struct Step {
    /// The players already there.
    joins: usize,
    before: i64,
    after: i64,
    weight: Exact,
}

/// What is owed to one player of a game.
#[derive(Debug, Clone, PartialEq)]
struct Share {
    /// What the structure of every player passes, and what it passes
    /// without this one.
    all: i64,
    without: i64,
    /// What each task adds to what is lost without the player.
    lost_by_task: Vec<f64>,
    shapley: Exact,
    /// What each task adds to the player's Shapley value.
    shapley_by_task: Vec<f64>,
    working: Vec<Step>,
}

/// How many players a set holds.
fn members(set: usize) -> usize {
    (0..usize::BITS)
        .filter(|at| set & (1_usize << at) != 0)
        .count()
}

/// `n!`
fn factorial(n: usize) -> i64 {
    (1..=i64::try_from(n).expect("a small number")).product()
}

/// The shares of the players of a game: `players` of them, in which
/// the set `set` passes task `task` where `passed(set, task)`.
fn shares(players: usize, tasks: usize, passed: &dyn Fn(usize, usize) -> bool) -> Vec<Share> {
    let every = (1_usize << players) - 1;
    let count = |set: usize| -> i64 {
        i64::try_from((0..tasks).filter(|task| passed(set, *task)).count())
            .expect("a count of tasks")
    };
    let counted: Vec<i64> = (0..=every).map(count).collect();
    (0..players)
        .map(|player| {
            let own = 1_usize << player;
            let without = every & !own;
            let mut working = Vec::new();
            let mut shapley = Exact::whole(0);
            let mut shapley_by_task = vec![0.0; tasks];
            // Every set of the other players, smallest first.
            let mut sets: Vec<usize> = (0..=every).filter(|set| set & own == 0).collect();
            sets.sort_by_key(|set| (members(*set), *set));
            for set in sets {
                let before = members(set);
                let weight = Exact::new(
                    factorial(before) * factorial(players - before - 1),
                    factorial(players),
                );
                let (was, is) = (counted[set], counted[set | own]);
                shapley = shapley.plus(weight.times(Exact::whole(is - was)));
                for (task, adds) in shapley_by_task.iter_mut().enumerate() {
                    let step = f64::from(u8::from(passed(set | own, task)))
                        - f64::from(u8::from(passed(set, task)));
                    *adds += weight.value() * step;
                }
                working.push(Step {
                    joins: set,
                    before: was,
                    after: is,
                    weight,
                });
            }
            Share {
                all: counted[every],
                without: counted[without],
                lost_by_task: (0..tasks)
                    .map(|task| {
                        f64::from(u8::from(passed(every, task)))
                            - f64::from(u8::from(passed(without, task)))
                    })
                    .collect(),
                shapley,
                shapley_by_task,
                working,
            }
        })
        .collect()
}

/// The weights that fit `rows` best by least squares: each row is the
/// set of the families in a structure and what the structure passed,
/// and a structure's passes are taken to be the sum of its families'
/// weights. `None` where the rows do not fix every weight.
fn fitted(families: usize, rows: &[(usize, i64)]) -> Option<Vec<Exact>> {
    // The normal equations: for each family, the sum over the rows it
    // is in of the row's fitted passes is the sum of their passes.
    let mut table: Vec<Vec<Exact>> = (0..families)
        .map(|family| {
            let mut row: Vec<Exact> = (0..families)
                .map(|other| {
                    let both = (1_usize << family) | (1_usize << other);
                    Exact::whole(
                        i64::try_from(rows.iter().filter(|(set, _)| *set & both == both).count())
                            .expect("a count of rows"),
                    )
                })
                .collect();
            row.push(Exact::whole(
                rows.iter()
                    .filter(|(set, _)| *set & (1_usize << family) != 0)
                    .map(|(_, passed)| *passed)
                    .sum(),
            ));
            row
        })
        .collect();
    for at in 0..families {
        let pivot = (at..families).find(|row| !table[*row][at].is_nought())?;
        table.swap(at, pivot);
        let by = table[at][at];
        for cell in &mut table[at] {
            *cell = cell.divided_by(by);
        }
        let pivot_row = table[at].clone();
        for (row, cells) in table.iter_mut().enumerate() {
            if row == at || cells[at].is_nought() {
                continue;
            }
            let times = cells[at];
            for (cell, of_the_pivot) in cells.iter_mut().zip(&pivot_row) {
                *cell = cell.less(of_the_pivot.times(times));
            }
        }
    }
    Some(table.into_iter().map(|row| row[families]).collect())
}

/// Names in the order of what each is given, the most first. Names
/// given the same stand together.
fn ranked(names: &[&str], values: &[Exact]) -> Vec<Vec<String>> {
    let mut order: Vec<usize> = (0..names.len()).collect();
    order.sort_by(|one, other| {
        if values[*one].is_over(values[*other]) {
            std::cmp::Ordering::Less
        } else if values[*other].is_over(values[*one]) {
            std::cmp::Ordering::Greater
        } else {
            one.cmp(other)
        }
    });
    let mut ranks: Vec<Vec<String>> = Vec::new();
    let mut last: Option<Exact> = None;
    for at in order {
        if last == Some(values[at]) {
            ranks
                .last_mut()
                .expect("a rank before it")
                .push(names[at].to_owned());
        } else {
            ranks.push(vec![names[at].to_owned()]);
        }
        last = Some(values[at]);
    }
    ranks
}

/// A number with a point, less the noise of its last places.
fn rounded(number: f64) -> f64 {
    (number * 1e6).round() / 1e6
}

/// What a run of credit did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CreditReport {
    pub credit: PathBuf,
    /// How many structures were read.
    pub structures: usize,
    /// How many tasks each of them finished.
    pub tasks: usize,
}

/// Everything read for a plan, set in order: the structures of both
/// kinds, by their sets, and the tasks they all finished.
struct Read<'a> {
    plan: &'a CreditPlan,
    with: BTreeMap<usize, Made>,
    first: BTreeMap<usize, Made>,
    tasks: Vec<String>,
}

impl Read<'_> {
    fn families(&self) -> usize {
        self.plan.families.len()
    }

    /// Whether a set of families passes a task, with the taker or with
    /// the first answer taken. No family passes nothing.
    fn passed(&self, set: usize, task: usize, with_the_taker: bool) -> bool {
        let made = if with_the_taker {
            &self.with
        } else {
            &self.first
        };
        made.get(&set)
            .is_some_and(|made| made.lines[&self.tasks[task]].passed)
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

    /// The players of a game, by their names: the families, and after
    /// them the taker where it is a player.
    fn players(&self, with_the_taker_as_one: bool) -> Vec<&str> {
        let mut players: Vec<&str> = self.plan.families.iter().map(String::as_str).collect();
        if with_the_taker_as_one {
            players.push(&self.plan.taker);
        }
        players
    }

    /// The shares of a game. With the taker as a player, a set without
    /// it takes the first answer; otherwise the taker is in every set.
    fn game(&self, with_the_taker_as_one: bool) -> Vec<Share> {
        let families = self.families();
        if with_the_taker_as_one {
            let taker = 1_usize << families;
            shares(families + 1, self.tasks.len(), &|set, task| {
                self.passed(set & !taker, task, set & taker != 0)
            })
        } else {
            shares(families, self.tasks.len(), &|set, task| {
                self.passed(set, task, true)
            })
        }
    }

    fn said_of_a_game(&self, with_the_taker_as_one: bool) -> (Value, Vec<Share>) {
        let players = self.players(with_the_taker_as_one);
        let owed = self.game(with_the_taker_as_one);
        let game = if with_the_taker_as_one {
            "every node"
        } else {
            "the families"
        };
        let all: Vec<String> = players.iter().map(|name| (*name).to_owned()).collect();
        let by: Vec<Value> = players
            .iter()
            .zip(&owed)
            .map(|(player, share)| {
                json!({
                    "node": player,
                    "lost_when_left_out": {
                        "all_together": share.all,
                        "without_it": share.without,
                        "lost": share.all - share.without,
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
                        "working": share.working.iter().map(|step| json!({
                            "joins": names_of(step.joins, &all),
                            "passes_before": step.before,
                            "passes_after": step.after,
                            "adds": step.after - step.before,
                            "weight": step.weight.written(),
                        })).collect::<Vec<_>>(),
                    },
                })
            })
            .collect();
        let sum = owed
            .iter()
            .fold(Exact::whole(0), |sum, share| sum.plus(share.shapley));
        (
            json!({
                "all_together": owed.first().map_or(0, |share| share.all),
                "by_node": by,
                "the_values_add_up_to": sum.written(),
            }),
            owed,
        )
    }
}

/// Work out credit as a plan says and write it to `out`.
pub fn credit(plan: &CreditPlan, out: &Path) -> Result<CreditReport, RunError> {
    let families = plan.families.len();
    if !(2..=MOST_FAMILIES).contains(&families) {
        return plan_error(format!(
            "credit is shared between 2 to {MOST_FAMILIES} families, and it names {families}"
        ));
    }
    let mut names = BTreeSet::new();
    for name in plan.families.iter().chain([&plan.taker]) {
        if name.trim().is_empty() {
            return plan_error("it has a node with no name".into());
        }
        if !names.insert(name) {
            return plan_error(format!("it names `{name}` twice"));
        }
    }
    if plan.resamples == 0 {
        return plan_error("it asks for the tasks to be drawn again no times at all".into());
    }
    let with = read_all("with_the_taker", &plan.with_the_taker, &plan.families)?;
    let first = read_all(
        "with_the_first_answer",
        &plan.with_the_first_answer,
        &plan.families,
    )?;
    let every = (1_usize << families) - 1;
    let read = Read {
        plan,
        tasks: with[&every].lines.keys().cloned().collect(),
        with,
        first,
    };
    let full = &read.with[&every];
    // Every structure is of the same tasks, the same recorded answers
    // handed in the same way, and the same judge. A structure with the
    // taker is of the taker's kind, and one without it takes the first
    // answer.
    for (which, made, of_the_taker) in read
        .with
        .values()
        .map(|made| ("with_the_taker", made, true))
        .chain(
            read.first
                .values()
                .map(|made| ("with_the_first_answer", made, false)),
        )
    {
        let of = format!(
            "the structure of {} in `{which}`",
            names_of(made.present, &plan.families).join(", ")
        );
        if (made.kind == FIRST_ANSWER_KIND) == of_the_taker
            || (of_the_taker && made.kind != full.kind)
        {
            return plan_error(format!("{of} is a `{}`", made.kind));
        }
        if made.said != full.said {
            return plan_error(format!(
                "{of} was not handed the same recorded answers in the same way, or not judged by the same judge, as the structure of them all"
            ));
        }
        let same_tasks = made.lines.len() == full.lines.len()
            && made.lines.iter().all(|(task, line)| {
                full.lines
                    .get(task)
                    .is_some_and(|own| own.digest == line.digest)
            });
        if !same_tasks {
            return plan_error(format!(
                "{of} is not of the same tasks as the structure of them all"
            ));
        }
    }
    if full.lines.is_empty() {
        return plan_error("the structures finished no task".into());
    }
    let tasks = read.tasks.len();
    let count = |set: usize, with_the_taker: bool| -> i64 {
        i64::try_from(
            (0..tasks)
                .filter(|task| read.passed(set, *task, with_the_taker))
                .count(),
        )
        .expect("a count of tasks")
    };
    // Every set of the families, smallest first.
    let mut sets: Vec<usize> = (1..=every).collect();
    sets.sort_by_key(|set| (members(*set), *set));

    // 1. Replay without a node.
    let structures: Vec<Value> = sets
        .iter()
        .map(|set| {
            let of = names_of(*set, &plan.families);
            let adds: Vec<f64> = (0..tasks)
                .map(|task| {
                    f64::from(u8::from(read.passed(*set, task, true)))
                        - f64::from(u8::from(read.passed(*set, task, false)))
                })
                .collect();
            let only = |with_it: bool| {
                (0..tasks)
                    .filter(|task| {
                        read.passed(*set, *task, with_it) && !read.passed(*set, *task, !with_it)
                    })
                    .count()
            };
            json!({
                "families": of,
                "with_the_taker": count(*set, true),
                "with_the_first_answer": count(*set, false),
                "the_taker_adds": {
                    "passes": count(*set, true) - count(*set, false),
                    "interval": read.interval(&adds, &format!("the taker adds to {}", of.join(", "))),
                    "passed_only_with_it": only(true),
                    "passed_only_with_the_first_answer": only(false),
                },
            })
        })
        .collect();

    // The same answer is judged in several structures. Where it passed
    // in one and failed in another, the judge did not repeat itself.
    let mut judged_otherwise = Vec::new();
    for (with_the_taker, made) in read
        .with
        .values()
        .map(|made| (true, made))
        .chain(read.first.values().map(|made| (false, made)))
    {
        for (task, line) in &made.lines {
            let Some(family) = line.taken_from else {
                continue;
            };
            let alone = &read.with[&(1_usize << family)].lines[task];
            if alone.texts[family] == line.texts[family] && alone.passed != line.passed {
                judged_otherwise.push(json!({
                    "task": task,
                    "families": names_of(made.present, &plan.families),
                    "with_the_taker": with_the_taker,
                    "taken_from": plan.families[family],
                    "passed_here": line.passed,
                    "passed_alone": alone.passed,
                }));
            }
        }
    }

    // 2. Shares.
    let (of_the_families, owed) = read.said_of_a_game(false);
    let (of_every_node, owed_of_all) = read.said_of_a_game(true);

    // 3. Fitted weights.
    let rows: Vec<(usize, i64)> = sets
        .iter()
        .filter(|set| **set != every)
        .map(|set| (*set, count(*set, true)))
        .collect();
    let weights = fitted(families, &rows).ok_or_else(|| {
        RunError::Plan("the structures do not fix a weight for every family".to_owned())
    })?;
    let fit_of = |set: usize| {
        weights
            .iter()
            .enumerate()
            .filter(|(at, _)| set & (1_usize << *at) != 0)
            .fold(Exact::whole(0), |sum, (_, weight)| sum.plus(*weight))
    };
    let predicted = fit_of(every);
    let really = count(every, true);

    // 4. Success and blame.
    let mut success = vec![0_i64; families + 1];
    let mut blame = vec![0_i64; families + 1];
    let mut taken = vec![0_i64; families];
    let mut failed_where_none_passes = vec![0_i64; families];
    let mut shared = vec![0_i64; families];
    let mut the_taker: BTreeMap<&'static str, i64> = BTreeMap::new();
    let (mut failed_with_one_that_passes, mut failed_with_none, mut nothing_taken) = (0, 0, 0);
    let mut by_task = Vec::new();
    for (at, task) in read.tasks.iter().enumerate() {
        let line = &full.lines[task];
        let alone: Vec<usize> = (0..families)
            .filter(|family| read.passed(1_usize << *family, at, true))
            .collect();
        let also: Vec<usize> = line.taken_from.map_or_else(Vec::new, |family| {
            (0..families)
                .filter(|other| *other != family && line.texts[*other] == line.texts[family])
                .collect()
        });
        let check = match line.passed_the_check {
            Some(true) => "passed_the_answer_taken",
            Some(false) => "passed_none_and_took_the_first",
            None => "made_no_check",
        };
        let outcome = if line.passed {
            "passed"
        } else if alone.is_empty() {
            failed_with_none += 1;
            "failed_where_no_family_passes_alone"
        } else {
            failed_with_one_that_passes += 1;
            "failed_where_a_family_passes_alone"
        };
        match line.taken_from {
            Some(family) => {
                taken[family] += 1;
                shared[family] += i64::from(!also.is_empty());
                match outcome {
                    "passed" => success[family] += 1,
                    "failed_where_a_family_passes_alone" => blame[family] += 1,
                    _ => failed_where_none_passes[family] += 1,
                }
                *the_taker
                    .entry(match (outcome, check) {
                        ("passed", "passed_the_answer_taken") => {
                            success[families] += 1;
                            "success: passed the answer taken, and the task passed"
                        }
                        ("passed", "made_no_check") => "made no check, and the task passed",
                        ("passed", _) => "passed no answer, took the first, and the task passed",
                        ("failed_where_a_family_passes_alone", "passed_the_answer_taken") => {
                            blame[families] += 1;
                            "blame: passed the answer taken, and the task failed where a family passes alone"
                        }
                        ("failed_where_a_family_passes_alone", "made_no_check") => {
                            "made no check, and the task failed where a family passes alone"
                        }
                        ("failed_where_a_family_passes_alone", _) => {
                            "passed no answer, took the first, and the task failed where a family passes alone"
                        }
                        (_, "passed_the_answer_taken") => {
                            "passed the answer taken, and the task failed where no family passes alone"
                        }
                        (_, "made_no_check") => {
                            "made no check, and the task failed where no family passes alone"
                        }
                        _ => "passed no answer, took the first, and the task failed where no family passes alone",
                    })
                    .or_default() += 1;
            }
            None => nothing_taken += 1,
        }
        by_task.push(json!({
            "task": task,
            "outcome": outcome,
            "taken_from": line.taken_from.map(|family| plan.families[family].as_str()),
            "the_taker": line.taken_from.map(|_| check),
            "pass_alone": alone.iter().map(|family| plan.families[*family].as_str()).collect::<Vec<_>>(),
            "also_gave_the_answer_taken": also.iter().map(|family| plan.families[*family].as_str()).collect::<Vec<_>>(),
        }));
    }
    let nodes = read.players(true);
    let whole = |counts: &[i64]| -> Vec<Exact> {
        counts.iter().map(|count| Exact::whole(*count)).collect()
    };
    let by_node: Vec<Value> = nodes
        .iter()
        .enumerate()
        .map(|(at, node)| {
            let mut said = json!({ "node": node, "success": success[at], "blame": blame[at] });
            if at < families {
                said["answers_taken"] = json!(taken[at]);
                said["taken_and_failed_where_no_family_passes_alone"] =
                    json!(failed_where_none_passes[at]);
                said["taken_where_another_family_gave_the_same_answer"] = json!(shared[at]);
            }
            said
        })
        .collect();

    // The ranks, each the most first.
    let family_names: Vec<&str> = read.players(false);
    let lost: Vec<Exact> = owed
        .iter()
        .map(|share| Exact::whole(share.all - share.without))
        .collect();
    let values: Vec<Exact> = owed.iter().map(|share| share.shapley).collect();
    let values_of_all: Vec<Exact> = owed_of_all.iter().map(|share| share.shapley).collect();
    let by_lost = ranked(&family_names, &lost);
    let by_shapley = ranked(&family_names, &values);
    let by_weight = ranked(&family_names, &weights);
    let by_success = ranked(&nodes, &whole(&success));
    let by_blame = ranked(&nodes, &whole(&blame));

    std::fs::create_dir_all(out).map_err(io(out))?;
    let path = out.join(CREDIT);
    let read_from = |made: &BTreeMap<usize, Made>, specs: &[MadeSpec]| -> Vec<Value> {
        sets.iter()
            .map(|set| {
                let spec = specs
                    .iter()
                    .find(|spec| {
                        plan.families.iter().enumerate().all(|(at, family)| {
                            spec.families.contains(family) == (*set & (1_usize << at) != 0)
                        })
                    })
                    .expect("a structure for every set");
                json!({
                    "families": names_of(*set, &plan.families),
                    "experiment": made[set].experiment,
                    "structure": made[set].kind,
                    "results": crate::runner::shown(&spec.results),
                    "store": spec.store,
                    "sha256": made[set].sha256,
                })
            })
            .collect()
    };
    let written = json!({
        "credit": plan.name,
        "rule": CREDIT_RULE,
        "families": plan.families,
        "taker": plan.taker,
        "tasks": tasks,
        "said_alike_by_every_structure": full.said,
        "read": {
            "with_the_taker": read_from(&read.with, &plan.with_the_taker),
            "with_the_first_answer": read_from(&read.first, &plan.with_the_first_answer),
        },
        "seed": plan.seed,
        "tasks_drawn_again": plan.resamples,
        "interval": { "from": LOWER, "to": UPPER },
        "replay_without_a_node": {
            "structures": structures,
            "the_same_answer_judged_otherwise": judged_otherwise,
        },
        "shares": {
            "of_the_families_with_the_taker_in_every_structure": of_the_families,
            "of_every_node_with_the_first_answer_taken_where_the_taker_is_not": of_every_node,
        },
        "fitted_weights": {
            "fitted_to": rows.iter().map(|(set, passed)| json!({
                "families": names_of(*set, &plan.families),
                "passed": passed,
                "fitted": rounded(fit_of(*set).value()),
                "fitted_exactly": fit_of(*set).written(),
                "left_over": rounded(Exact::whole(*passed).less(fit_of(*set)).value()),
            })).collect::<Vec<_>>(),
            "weights": family_names.iter().zip(&weights).map(|(family, weight)| json!({
                "family": family,
                "weight": rounded(weight.value()),
                "exactly": weight.written(),
            })).collect::<Vec<_>>(),
            "all_together": {
                "predicted": rounded(predicted.value()),
                "predicted_exactly": predicted.written(),
                "really_passed": really,
                "predicted_over_by": rounded(predicted.less(Exact::whole(really)).value()),
            },
        },
        "success_and_blame": {
            "read_from": {
                "families": names_of(every, &plan.families),
                "experiment": full.experiment,
            },
            "passed": count(every, true),
            "failed_where_a_family_passes_alone": failed_with_one_that_passes,
            "failed_where_no_family_passes_alone": failed_with_none,
            "no_answer_to_take": nothing_taken,
            "by_node": by_node,
            "the_taker_by_what_it_did": the_taker,
            "tasks": by_task,
        },
        "ranks": {
            "families_by_what_is_lost_when_left_out": by_lost,
            "families_by_shapley_value": by_shapley,
            "nodes_by_shapley_value_of_every_node": ranked(&nodes, &values_of_all),
            "families_by_fitted_weight": by_weight,
            "nodes_by_success": by_success,
            "nodes_by_blame": by_blame,
            "fitted_weights_rank_the_families_as_what_is_lost_does": by_weight == by_lost,
            "fitted_weights_rank_the_families_as_shapley_values_do": by_weight == by_shapley,
            "success_and_blame_rank_the_nodes_alike": by_success == by_blame,
        },
    });
    let mut text = serde_json::to_string_pretty(&written).expect("valid JSON");
    text.push('\n');
    std::fs::write(&path, text).map_err(io(&path))?;
    Ok(CreditReport {
        credit: path,
        structures: read.with.len() + read.first.len(),
        tasks,
    })
}
