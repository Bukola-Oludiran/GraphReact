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
//!
//! Since `credit/2` three more things are worked out, and nothing that
//! `credit/1` said is said otherwise:
//!
//! - **Between two families.** The Shapley value of one family less
//!   that of another, in each game, with an interval of its own. The
//!   two values are of the same tasks, so the interval on what is
//!   between them cannot be read off their two intervals.
//! - **A second fit.** One weight for a family, from nought to one. A
//!   structure is taken to pass a share of the tasks: 1 less the
//!   product, over its families, of 1 less the family's weight. It is
//!   fitted by least squares on the shares to the structures the first
//!   fit is fitted to, and set against the same whole.
//! - **Under every order.** A taker that is a selecting gate takes the
//!   first answer its check passes, so what a structure passes hangs
//!   on the order its answers stand in, and each structure was run in
//!   one order a task. Here the taker's rule, and the first answer
//!   taken, are replayed on every order of a structure's families,
//!   from what the records say: each answer's verdict, and what the
//!   check made of each text. What a structure is worth is the mean
//!   over its orders. The checks are read from the structures and,
//!   where a plan names them, from other stores whose gate made the
//!   same check of the same texts. Where no record says what the
//!   check makes of a text, both are tried, and a number is given at
//!   its two ends: the lowest and the highest it can be. The two ends
//!   of one number are its own: the ends of two numbers need not come
//!   of the same checks. Before any of it every structure is replayed
//!   in the order it was run in, and one that does not come out as it
//!   was recorded is refused.
//!
//! Since `credit/3` two more things, and nothing that `credit/2` said
//! is said otherwise:
//!
//! - **Checks from a selecting gate's own store.** Another store a
//!   plan names for its checks may be of a selecting gate too: the
//!   same answers under another order, where the gate checks an answer
//!   it never reached in the structures. Each of its tasks is replayed
//!   by the rule in its own order first, and one that does not come
//!   out as it was recorded refuses the whole. So does a task of any
//!   other store that has another digest than the task of that name
//!   has in the structures.
//! - **An order against its first family alone.** For each order of a
//!   structure of two families or more, with the taker: the tasks that
//!   order passes and the family shown first passes alone, the tasks
//!   only the one or only the other passes, and the one less the other
//!   with an interval of its own. An order is marked where its first
//!   family is the one that passes most alone, and where every family
//!   stands before those that pass fewer alone.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::compare::{interval, DEFAULT_RESAMPLES, LOWER, UPPER};
use crate::needle::file_digest;
use crate::runner::{io, RunError, MANIFEST};
use crate::solver::RETURNED;
use crate::structures::{FIRST_ANSWER_KIND, GATE_NODE, SELECTING_GATE_NODE, SOLVER_NODE};

/// The file credit is written to.
pub const CREDIT: &str = "credit.json";
/// The rule credit is worked out by.
pub const CREDIT_RULE: &str = "credit/3";
/// The kind of the structure whose taker is a selecting gate: the one
/// taker whose rule is replayed under every order.
const SELECTING_GATE_KIND: &str = "selecting_gate";
/// The kind of the structure of a solver and a gate: the other
/// structure whose checks are read.
const SOLVER_GATE_KIND: &str = "solver_gate";
/// The most rounds the second fit is given to settle in.
const MOST_ROUNDS: u32 = 100_000;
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

/// A store whose gate checked answers to the same tasks, as a plan
/// names it: a structure of a solver and a gate, or of a selecting
/// gate.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChecksSpec {
    /// The results of the run. A path that does not start at the root
    /// is beside the plan. The run's manifest is beside its results.
    pub results: PathBuf,
    /// The store of those results.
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
    /// Other stores whose gate made the taker's check: what it said of
    /// a text that was handed in here is read from them too.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub checks_also_from: Vec<ChecksSpec>,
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
        for also in &mut plan.checks_also_from {
            if also.results.is_relative() {
                also.results = beside.join(&also.results);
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

    pub(crate) fn plus(self, other: Self) -> Self {
        Self::new(
            self.over * other.under + other.over * self.under,
            self.under * other.under,
        )
    }

    pub(crate) fn less(self, other: Self) -> Self {
        self.plus(Self::new(-other.over, other.under))
    }

    pub(crate) fn times(self, other: Self) -> Self {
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
    /// How far the order of the answers was turned, where the results
    /// say.
    turn: Option<usize>,
    /// The families whose answers stood to be taken, in their order.
    shown: Vec<usize>,
    /// The checks the taker made, in their order: the family whose
    /// answer it was, and whether it passed.
    checked: Vec<(usize, bool)>,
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
    /// Where it was read from: its manifest is beside its results.
    results: PathBuf,
    store: String,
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

/// One structure of a plan, read: a store whose solvers are the plan's
/// families, with those the plan names handed in and the others left
/// out.
fn read_made(spec: &MadeSpec, families: &[String]) -> Result<Made, RunError> {
    let made = read_store(
        &spec.results,
        &spec.store,
        "credit",
        Some((families, &spec.families)),
    )?;
    Ok(made)
}

/// A store of a structure whose taker takes one of its solvers'
/// recorded answers, read. `named` is the plan's families and those of
/// them the plan says were handed in: the solvers are to be as many,
/// and left out as the plan says. With none, the store says both.
fn read_store(
    path: &Path,
    store_named: &str,
    read_for: &str,
    named: Option<(&[String], &[String])>,
) -> Result<Made, RunError> {
    let refuse = |why: String| {
        RunError::Plan(format!(
            "`{}` cannot be read for {read_for}: {why}",
            path.display()
        ))
    };
    let bytes = std::fs::read(path).map_err(io(path))?;
    let results: Value = serde_json::from_slice(&bytes)
        .map_err(|error| refuse(format!("it is not JSON: {error}")))?;
    let store = results["stores"]
        .as_array()
        .and_then(|stores| stores.iter().find(|store| store["store"] == store_named))
        .ok_or_else(|| refuse(format!("it has no store `{store_named}`")))?;
    if store["made"] != true {
        return Err(refuse(format!("its store `{store_named}` was not made")));
    }
    let kind = store["structure"]["kind"]
        .as_str()
        .ok_or_else(|| refuse("its store says nothing of a structure".to_owned()))?;
    let solvers = store["structure"]["solvers"].as_array().map_or(0, Vec::len);
    if let Some((families, _)) = named {
        if solvers != families.len() {
            return Err(refuse(format!(
                "its structure has {solvers} solvers, and the plan names {} families",
                families.len()
            )));
        }
    }
    let families = solvers;
    let mut present = 0_usize;
    let mut from = Vec::new();
    for at in 0..families {
        let node = node_of(at);
        let handed = &store["answers_handed_in_from"][&node];
        if !handed.is_object() {
            return Err(refuse(format!(
                "it does not say where the answers of `{node}` are from"
            )));
        }
        let left_out = handed["left_out"] == true;
        if let Some((names, handed_in)) = named {
            let family = &names[at];
            if left_out == handed_in.contains(family) {
                return Err(refuse(format!(
                    "`{family}` is {} in it, and the plan says otherwise",
                    if left_out { "left out" } else { "handed in" }
                )));
            }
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
        let texts: Vec<Option<String>> = (0..families)
            .map(|at| {
                line["handed_in"]["by_node"][node_of(at)]["text_sha256"]
                    .as_str()
                    .map(str::to_owned)
            })
            .collect();
        let last = line["trail"].as_array().and_then(|trail| trail.last());
        let family_of = |node: &Value, why: &str| {
            (0..families)
                .find(|at| node.as_str() == Some(node_of(*at).as_str()))
                .ok_or_else(|| of_task(why))
        };
        let taken_from = match last.map(|step| &step["chosen_from"]) {
            Some(node) if node.is_string() => Some(family_of(
                node,
                "took the answer of a node that is no family's",
            )?),
            _ => None,
        };
        let listed = |under: &str| {
            last.and_then(|step| step[under].as_array())
                .map_or(&[][..], Vec::as_slice)
        };
        let shown = listed("shown")
            .iter()
            .map(|node| family_of(node, "was shown the answer of a node that is no family's"))
            .collect::<Result<Vec<usize>, RunError>>()?;
        let checked = listed("checked")
            .iter()
            .map(|check| {
                let family = family_of(
                    &check["from"],
                    "had a check made of the answer of a node that is no family's",
                )?;
                let passed = check["passed"]
                    .as_bool()
                    .ok_or_else(|| of_task("has a check that does not say whether it passed"))?;
                Ok((family, passed))
            })
            .collect::<Result<Vec<(usize, bool)>, RunError>>()?;
        let turn = last
            .and_then(|step| step["turn"].as_u64())
            .and_then(|turn| usize::try_from(turn).ok());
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
            turn,
            shown,
            checked,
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
        sha256: file_digest(path).map_err(io(path))?,
        results: path.to_owned(),
        store: store_named.to_owned(),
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
pub(crate) fn members(set: usize) -> usize {
    (0..usize::BITS)
        .filter(|at| set & (1_usize << at) != 0)
        .count()
}

/// `n!`
pub(crate) fn factorial(n: usize) -> i64 {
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

/// The second fit: one weight for a family, from nought to one, where
/// a structure is taken to pass the share of the tasks that is 1 less
/// the product, over its families, of 1 less the family's weight. Each
/// row is the set of the families in a structure and the share of the
/// tasks the structure passed. The weights are those that leave the
/// least sum of squares between the shares and what the weights say.
///
/// It is found one weight at a time. With the others held, the sum of
/// squares is a square in what is left of one weight, 1 less it, and
/// its least is at one place, which is taken, or the nearest end of
/// nought to one. The rounds go on until no weight moves. With the
/// weights, the rounds made: `None` where they did not settle.
fn fitted_as_chances(families: usize, rows: &[(usize, f64)]) -> Option<(Vec<f64>, u32)> {
    // What is left of each weight. It starts at what the family fails
    // alone, where a row says, and at a half where none does.
    let mut left: Vec<f64> = (0..families)
        .map(|family| {
            rows.iter()
                .find(|(set, _)| *set == 1_usize << family)
                .map_or(0.5, |(_, share)| 1.0 - share)
        })
        .collect();
    for round in 1..=MOST_ROUNDS {
        let mut moved: f64 = 0.0;
        for family in 0..families {
            let own = 1_usize << family;
            let (mut over, mut under) = (0.0, 0.0);
            for (set, share) in rows.iter().filter(|(set, _)| set & own != 0) {
                let of_the_others: f64 = (0..families)
                    .filter(|other| *other != family && set & (1_usize << other) != 0)
                    .map(|other| left[other])
                    .product();
                over += (1.0 - share) * of_the_others;
                under += of_the_others * of_the_others;
            }
            if under > 0.0 {
                let next = (over / under).clamp(0.0, 1.0);
                moved = moved.max((next - left[family]).abs());
                left[family] = next;
            }
        }
        if moved < 1e-13 {
            return Some((left.iter().map(|left| 1.0 - left).collect(), round));
        }
    }
    None
}

/// The share of the tasks the second fit says a set of families
/// passes.
fn chance_of(set: usize, weights: &[f64]) -> f64 {
    1.0 - weights
        .iter()
        .enumerate()
        .filter(|(at, _)| set & (1_usize << *at) != 0)
        .map(|(_, weight)| 1.0 - weight)
        .product::<f64>()
}

/// A number with a point as a fraction, to its sixth place: what it is
/// ranked by.
#[allow(clippy::cast_possible_truncation)]
fn to_the_sixth_place(number: f64) -> Exact {
    Exact::new((number * 1e6).round() as i64, 1_000_000)
}

/// What the manifest beside a results file says of the check a node of
/// one of its stores made: the script, the image it ran in, and its
/// limits. Two nodes that say the same made the same check.
fn check_said(results: &Path, store: &str, node: &str) -> Result<Value, RunError> {
    let path = results.parent().unwrap_or(Path::new(".")).join(MANIFEST);
    let refuse = |why: String| {
        RunError::Plan(format!(
            "`{}` cannot be read for the check that was made: {why}",
            path.display()
        ))
    };
    let bytes = std::fs::read(&path).map_err(io(&path))?;
    let manifest: Value = serde_json::from_slice(&bytes)
        .map_err(|error| refuse(format!("it is not JSON: {error}")))?;
    let props = manifest["stores"]
        .as_array()
        .and_then(|stores| stores.iter().find(|one| one["store"] == store))
        .map(|one| &one["nodes"][node]["props"])
        .ok_or_else(|| refuse(format!("it has no store `{store}`")))?;
    let script = &manifest["gate"]["script_sha256"];
    if script.is_null() || props["image"].is_null() || props["limits"].is_null() {
        return Err(refuse(format!(
            "it does not say the script, the image and the limits of the check `{node}` made in `{store}`"
        )));
    }
    Ok(json!({
        "script_sha256": script,
        "image": props["image"],
        "limits": props["limits"],
    }))
}

/// The checks a gate made in another store, read.
struct Elsewhere {
    experiment: String,
    sha256: String,
    /// The node that made them: its props say the check.
    node: &'static str,
    /// For a selecting gate's store: how many of its tasks were
    /// replayed by the rule, and came out as they were recorded.
    replayed: Option<usize>,
    /// What the gate made of a task's text. Nothing where it passed it
    /// once and failed it once.
    checks: BTreeMap<(String, String), Option<bool>>,
    /// The digest of each task, where its line says one: a check of a
    /// task that has another digest here is a check of another task.
    digests: BTreeMap<String, String>,
}

/// The checks a selecting gate made in a store of its own: of each
/// answer it reached, in the order that store shows them. Every task
/// is replayed by the rule first.
fn read_checks_of_a_selecting_gate(spec: &ChecksSpec) -> Result<Elsewhere, RunError> {
    let made = read_store(&spec.results, &spec.store, "its checks", None)?;
    // Every task's line has a text, or none, for each solver.
    let solvers = made
        .lines
        .values()
        .next()
        .map_or(0, |line| line.texts.len());
    let mut checks: BTreeMap<(String, String), Option<bool>> = BTreeMap::new();
    let mut digests = BTreeMap::new();
    for (task, line) in &made.lines {
        digests.insert(task.clone(), line.digest.clone());
        as_the_rule_gives(line, solvers, true).map_err(|why| {
            RunError::Plan(format!(
                "`{}` cannot be read for its checks: task `{task}` of its store `{}` {why}",
                spec.results.display(),
                spec.store
            ))
        })?;
        for (solver, passed) in &line.checked {
            let text = line.texts[*solver]
                .as_deref()
                .expect("an answer that was shown");
            put(&mut checks, (task, text), Some(*passed));
        }
    }
    Ok(Elsewhere {
        experiment: made.experiment,
        sha256: made.sha256,
        node: SELECTING_GATE_NODE,
        replayed: Some(made.lines.len()),
        checks,
        digests,
    })
}

fn read_checks(spec: &ChecksSpec) -> Result<Elsewhere, RunError> {
    let refuse = |why: String| {
        RunError::Plan(format!(
            "`{}` cannot be read for its checks: {why}",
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
    if store["structure"]["kind"] == SELECTING_GATE_KIND {
        return read_checks_of_a_selecting_gate(spec);
    }
    if store["structure"]["kind"] != SOLVER_GATE_KIND {
        return Err(refuse(format!(
            "its store `{}` is not of a solver and a gate, nor of a selecting gate",
            spec.store
        )));
    }
    let mut checks: BTreeMap<(String, String), Option<bool>> = BTreeMap::new();
    let mut digests = BTreeMap::new();
    for line in store["tasks"].as_array().map_or(&[][..], Vec::as_slice) {
        let task = line["task"]
            .as_str()
            .ok_or_else(|| refuse("a task's line has no `task`".to_owned()))?;
        if let Some(digest) = line["digest"].as_str() {
            digests.insert(task.to_owned(), digest.to_owned());
        }
        for step in line["trail"].as_array().map_or(&[][..], Vec::as_slice) {
            if step["from"] != GATE_NODE {
                continue;
            }
            // A draft sent back failed the check. A draft handed on
            // says what the check made of it.
            let passed = if step["what"] == RETURNED {
                Some(false)
            } else {
                step["gate"]["passed"].as_bool()
            };
            let (Some(text), Some(passed)) = (step["text_sha256"].as_str(), passed) else {
                continue;
            };
            checks
                .entry((task.to_owned(), text.to_owned()))
                .and_modify(|said| {
                    if *said != Some(passed) {
                        *said = None;
                    }
                })
                .or_insert(Some(passed));
        }
    }
    Ok(Elsewhere {
        experiment: results["experiment"]
            .as_str()
            .unwrap_or_default()
            .to_owned(),
        sha256: file_digest(&spec.results).map_err(io(&spec.results))?,
        node: GATE_NODE,
        replayed: None,
        checks,
        digests,
    })
}

/// The families whose answers stand to be taken, of those in `order`:
/// each text once, as the first in the order to give it.
fn shown_in(order: &[usize], texts: &[Option<String>]) -> Vec<usize> {
    let mut shown: Vec<usize> = Vec::new();
    for family in order {
        let Some(text) = &texts[*family] else {
            continue;
        };
        if !shown
            .iter()
            .any(|before| texts[*before].as_ref() == Some(text))
        {
            shown.push(*family);
        }
    }
    shown
}

/// The family whose answer a selecting gate takes of those shown: the
/// one there is, or the first its check passes, or the first of all.
fn taken_by_the_gate(shown: &[usize], passes: &dyn Fn(usize) -> bool) -> Option<usize> {
    match shown {
        [] => None,
        [one] => Some(*one),
        [first, ..] => Some(
            shown
                .iter()
                .copied()
                .find(|family| passes(*family))
                .unwrap_or(*first),
        ),
    }
}

/// Every order the families of a set can stand in.
fn orders_of(set: usize, families: usize) -> Vec<Vec<usize>> {
    fn grow(left: &mut Vec<usize>, so_far: &mut Vec<usize>, all: &mut Vec<Vec<usize>>) {
        if left.is_empty() {
            all.push(so_far.clone());
            return;
        }
        for at in 0..left.len() {
            let family = left.remove(at);
            so_far.push(family);
            grow(left, so_far, all);
            so_far.pop();
            left.insert(at, family);
        }
    }
    let mut left: Vec<usize> = (0..families)
        .filter(|family| set & (1_usize << family) != 0)
        .collect();
    let mut all = Vec::new();
    if !left.is_empty() {
        grow(&mut left, &mut Vec::new(), &mut all);
    }
    all
}

/// One task, replayed under every order of every set of the families.
struct Replayed {
    /// Whether the first answer passes: by set, then by order.
    first: Vec<Vec<bool>>,
    /// Whether the answer the taker takes passes: by what the checks
    /// no record fixes are taken to say, then by set, then by order.
    taker: Vec<Vec<Vec<bool>>>,
}

/// Replay one task. `verdict` is whether the judge passes each
/// family's answer, and `check` what the records say the taker's check
/// makes of it: nothing where they do not say. Every way the checks
/// they do not fix can fall is tried.
fn replayed(
    texts: &[Option<String>],
    verdict: &[bool],
    check: &[Option<bool>],
    orders: &[Vec<Vec<usize>>],
) -> Replayed {
    // The texts whose check no record fixes, each once.
    let mut open: Vec<&String> = Vec::new();
    for (family, text) in texts.iter().enumerate() {
        if let Some(text) = text {
            if check[family].is_none() && !open.contains(&text) {
                open.push(text);
            }
        }
    }
    let first = orders
        .iter()
        .map(|of_a_set| {
            of_a_set
                .iter()
                .map(|order| {
                    shown_in(order, texts)
                        .first()
                        .is_some_and(|family| verdict[*family])
                })
                .collect()
        })
        .collect();
    let taker = (0..1_usize << open.len())
        .map(|falls| {
            let passes = |family: usize| {
                check[family].unwrap_or_else(|| {
                    let at = open
                        .iter()
                        .position(|text| texts[family].as_ref() == Some(*text))
                        .expect("a text whose check is not fixed");
                    falls & (1_usize << at) != 0
                })
            };
            orders
                .iter()
                .map(|of_a_set| {
                    of_a_set
                        .iter()
                        .map(|order| {
                            taken_by_the_gate(&shown_in(order, texts), &passes)
                                .is_some_and(|family| verdict[family])
                        })
                        .collect()
                })
                .collect()
        })
        .collect();
    Replayed { first, taker }
}

/// A sum of what structures are worth, each times a number: the set of
/// the families in a structure, whether it has the taker, and the
/// number.
type Form = Vec<(usize, bool, Exact)>;

fn times(form: &Form, by: Exact) -> Form {
    form.iter()
        .map(|(set, with_the_taker, number)| (*set, *with_the_taker, number.times(by)))
        .collect()
}

/// One sum less another.
fn form_less(one: &Form, other: &Form) -> Form {
    let mut less = one.clone();
    less.extend(times(other, Exact::whole(-1)));
    less
}

/// A number at its two ends: the lowest and the highest it can be,
/// whatever the checks no record fixes would say. With each, what
/// every task adds to it.
struct Ends {
    lowest: Exact,
    highest: Exact,
    lowest_by_task: Vec<f64>,
    highest_by_task: Vec<f64>,
}

/// What is owed to one player of a game under every order, as sums of
/// what structures are worth.
struct OwedForms {
    all: Form,
    without: Form,
    shapley: Form,
    /// Every set the player can join: the set, what it is worth before
    /// and after, and the weight of that set.
    working: Vec<(usize, Form, Form, Exact)>,
}

/// The sums that are owed to the players of a game. `structure_of`
/// gives the structure a set of players is: nothing for a set that
/// passes nothing.
fn owed_forms(
    players: usize,
    structure_of: &dyn Fn(usize) -> Option<(usize, bool)>,
) -> Vec<OwedForms> {
    let every = (1_usize << players) - 1;
    let worth = |set: usize| -> Form {
        structure_of(set).map_or_else(Vec::new, |(families, with_the_taker)| {
            vec![(families, with_the_taker, Exact::whole(1))]
        })
    };
    (0..players)
        .map(|player| {
            let own = 1_usize << player;
            let mut sets: Vec<usize> = (0..=every).filter(|set| set & own == 0).collect();
            sets.sort_by_key(|set| (members(*set), *set));
            let mut shapley = Form::new();
            let mut working = Vec::new();
            for set in sets {
                let before = members(set);
                let weight = Exact::new(
                    factorial(before) * factorial(players - before - 1),
                    factorial(players),
                );
                let (was, is) = (worth(set), worth(set | own));
                shapley.extend(times(&form_less(&is, &was), weight));
                working.push((set, was, is, weight));
            }
            OwedForms {
                all: worth(every),
                without: worth(every & !own),
                shapley,
                working,
            }
        })
        .collect()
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
pub(crate) fn rounded(number: f64) -> f64 {
    (number * 1e6).round() / 1e6
}

/// A count of tasks as a number with a point.
#[allow(clippy::cast_precision_loss)]
fn count_of(tasks: usize) -> f64 {
    tasks as f64
}

/// The share of the tasks that some of them are.
#[allow(clippy::cast_precision_loss)]
fn share_of(passed: i64, tasks: usize) -> f64 {
    passed as f64 / count_of(tasks)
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
        let between: Vec<Value> = pairs(self.families())
            .into_iter()
            .map(|(one, other)| {
                let less = owed[one].shapley.less(owed[other].shapley);
                let by_task: Vec<f64> = owed[one]
                    .shapley_by_task
                    .iter()
                    .zip(&owed[other].shapley_by_task)
                    .map(|(of_one, of_the_other)| of_one - of_the_other)
                    .collect();
                json!({
                    "one": players[one],
                    "other": players[other],
                    "shapley_of_one_less_that_of_the_other": {
                        "value": rounded(less.value()),
                        "exactly": less.written(),
                        "interval": self.interval(
                            &by_task,
                            &between_named(game, players[one], players[other]),
                        ),
                    },
                })
            })
            .collect();
        (
            json!({
                "all_together": owed.first().map_or(0, |share| share.all),
                "by_node": by,
                "the_values_add_up_to": sum.written(),
                "between_two_families": between,
            }),
            owed,
        )
    }
}

/// Every two of the families: the earlier in the plan first.
fn pairs(families: usize) -> Vec<(usize, usize)> {
    (0..families)
        .flat_map(|one| ((one + 1)..families).map(move |other| (one, other)))
        .collect()
}

/// What the draws for the interval between two families' Shapley
/// values are named by.
fn between_named(game: &str, one: &str, other: &str) -> String {
    format!("{game}: Shapley value of {one} less that of {other}")
}

/// A number as it is written: its value, and exactly.
pub(crate) fn written(number: Exact) -> Value {
    json!({ "value": rounded(number.value()), "exactly": number.written() })
}

/// The structures of a plan, replayed under every order.
struct EveryOrder<'a> {
    read: &'a Read<'a>,
    /// Every order of each set of the families, by the set.
    of_each_set: Vec<Vec<Vec<usize>>>,
    /// Each task, replayed.
    tasks: Vec<Replayed>,
}

impl EveryOrder<'_> {
    /// What a structure is worth in one task: the share of its orders
    /// in which it passes, with the checks no record fixes falling one
    /// way.
    fn worth(task: &Replayed, falls: usize, set: usize, with_the_taker: bool) -> Exact {
        let passed = if with_the_taker {
            &task.taker[falls][set]
        } else {
            &task.first[set]
        };
        if passed.is_empty() {
            return Exact::whole(0);
        }
        let count = |number: usize| i64::try_from(number).expect("a count of orders");
        Exact::new(
            count(passed.iter().filter(|passed| **passed).count()),
            count(passed.len()),
        )
    }

    /// A sum at its two ends. The tasks do not hang on one another, so
    /// the lowest the sum can be is each task's lowest, added up.
    fn ends(&self, form: &Form) -> Ends {
        let mut ends = Ends {
            lowest: Exact::whole(0),
            highest: Exact::whole(0),
            lowest_by_task: Vec::with_capacity(self.tasks.len()),
            highest_by_task: Vec::with_capacity(self.tasks.len()),
        };
        for task in &self.tasks {
            let of = |falls: usize| {
                form.iter()
                    .fold(Exact::whole(0), |sum, (set, with_the_taker, number)| {
                        sum.plus(number.times(Self::worth(task, falls, *set, *with_the_taker)))
                    })
            };
            let (mut lowest, mut highest) = (of(0), of(0));
            for falls in 1..task.taker.len() {
                let sum = of(falls);
                if lowest.is_over(sum) {
                    lowest = sum;
                }
                if sum.is_over(highest) {
                    highest = sum;
                }
            }
            ends.lowest = ends.lowest.plus(lowest);
            ends.highest = ends.highest.plus(highest);
            ends.lowest_by_task.push(lowest.value());
            ends.highest_by_task.push(highest.value());
        }
        ends
    }

    /// A sum at its two ends, as it is written.
    fn plain(&self, form: &Form) -> Value {
        let ends = self.ends(form);
        json!({ "lowest": written(ends.lowest), "highest": written(ends.highest) })
    }

    /// A sum at its two ends, each with its interval. The two ends are
    /// drawn alike, under one name: where the records fix the sum the
    /// two are one.
    fn said_of(&self, form: &Form, of: &str) -> Value {
        let ends = self.ends(form);
        let named = format!("every order: {of}");
        let end = |number: Exact, by_task: &[f64]| {
            json!({
                "value": rounded(number.value()),
                "exactly": number.written(),
                "interval": self.read.interval(by_task, &named),
            })
        };
        json!({
            "lowest": end(ends.lowest, &ends.lowest_by_task),
            "highest": end(ends.highest, &ends.highest_by_task),
            "fixed_by_the_records": ends.lowest == ends.highest,
        })
    }

    /// One order of a structure with the taker, set against the family
    /// it shows first, alone, task by task. A count that hangs on a
    /// check no record fixes is given at its two ends.
    fn against_the_first(&self, set: usize, at: usize, order: &[usize]) -> Value {
        let read = self.read;
        let first = order[0];
        // Both pass, only the structure, only the family alone, and
        // neither: each at its lowest and its highest.
        let mut counts = [[0_u64; 2]; 4];
        let (mut gained, mut lost, mut not_fixed) = (Vec::new(), Vec::new(), Vec::new());
        let (mut lowest, mut highest) = (0_i64, 0_i64);
        let mut lowest_by_task = Vec::with_capacity(self.tasks.len());
        let mut highest_by_task = Vec::with_capacity(self.tasks.len());
        for (task, replay) in self.tasks.iter().enumerate() {
            let alone = read.passed(1_usize << first, task, true);
            // Whether the structure passes whatever the open checks
            // say, and whether it passes under some way of them.
            let always = replay.taker.iter().all(|falls| falls[set][at]);
            let ever = replay.taker.iter().any(|falls| falls[set][at]);
            let ends = [
                (always && alone, ever && alone),
                (always && !alone, ever && !alone),
                (!ever && alone, !always && alone),
                (!ever && !alone, !always && !alone),
            ];
            for (count, (at_the_least, at_the_most)) in counts.iter_mut().zip(ends) {
                count[0] += u64::from(at_the_least);
                count[1] += u64::from(at_the_most);
            }
            let name = read.tasks[task].as_str();
            if always != ever {
                not_fixed.push(name);
            } else if always && !alone {
                gained.push(name);
            } else if !always && alone {
                lost.push(name);
            }
            let less = |passes: bool| i64::from(passes) - i64::from(alone);
            lowest += less(always);
            highest += less(ever);
            #[allow(clippy::cast_precision_loss)]
            {
                lowest_by_task.push(less(always) as f64);
                highest_by_task.push(less(ever) as f64);
            }
        }
        let names: Vec<&str> = order
            .iter()
            .map(|family| read.plan.families[*family].as_str())
            .collect();
        let named = format!(
            "every order: {} against {} alone",
            names.join(", "),
            names[0]
        );
        let ends = |count: [u64; 2]| json!({ "lowest": count[0], "highest": count[1] });
        let end = |number: i64, by_task: &[f64]| json!({ "value": number, "interval": read.interval(by_task, &named) });
        json!({
            "family": names[0],
            "the_family_alone_passes": counts[0][0] + counts[2][1],
            "both_pass": ends(counts[0]),
            "only_the_structure_passes": ends(counts[1]),
            "only_the_family_alone_passes": ends(counts[2]),
            "neither_passes": ends(counts[3]),
            "tasks_only_the_structure_passes": gained,
            "tasks_only_the_family_alone_passes": lost,
            "tasks_the_records_do_not_fix": not_fixed,
            "the_structure_less_the_family_alone": {
                "lowest": end(lowest, &lowest_by_task),
                "highest": end(highest, &highest_by_task),
                "fixed_by_the_records": lowest == highest,
            },
        })
    }

    /// One structure: what it passes in each order of its families,
    /// the mean of them, and what the taker adds to that mean.
    fn said_of_a_structure(&self, set: usize) -> Value {
        let read = self.read;
        let names = names_of(set, &read.plan.families);
        let as_run = |with_the_taker: bool| {
            (0..self.tasks.len())
                .filter(|task| read.passed(set, *task, with_the_taker))
                .count()
        };
        let orders: Vec<Value> = self.of_each_set[set]
            .iter()
            .enumerate()
            .map(|(at, order)| {
                let passes = |of: &dyn Fn(&Replayed) -> bool| {
                    self.tasks.iter().filter(|task| of(task)).count()
                };
                let mut said = json!({
                    "order": order
                        .iter()
                        .map(|family| read.plan.families[*family].as_str())
                        .collect::<Vec<_>>(),
                    "with_the_first_answer": passes(&|task| task.first[set][at]),
                    "with_the_taker": {
                        "lowest": passes(&|task| task.taker.iter().all(|falls| falls[set][at])),
                        "highest": passes(&|task| task.taker.iter().any(|falls| falls[set][at])),
                    },
                });
                if order.len() > 1 {
                    // How many tasks each family passes alone.
                    let alone = |family: usize| {
                        (0..self.tasks.len())
                            .filter(|task| read.passed(1_usize << family, *task, true))
                            .count()
                    };
                    let most = order.iter().map(|family| alone(*family)).max();
                    said["its_first_family_passes_most_alone"] =
                        json!(Some(alone(order[0])) == most);
                    said["every_family_stands_before_those_that_pass_fewer_alone"] =
                        json!(order.windows(2).all(|two| alone(two[0]) >= alone(two[1])));
                    said["against_its_first_family_alone"] = self.against_the_first(set, at, order);
                }
                said
            })
            .collect();
        let first: Form = vec![(set, false, Exact::whole(1))];
        let taker: Form = vec![(set, true, Exact::whole(1))];
        let not_fixed = self
            .tasks
            .iter()
            .filter(|task| {
                task.taker
                    .iter()
                    .any(|falls| falls[set] != task.taker[0][set])
            })
            .count();
        json!({
            "families": names,
            "as_it_was_run": {
                "with_the_first_answer": as_run(false),
                "with_the_taker": as_run(true),
            },
            "orders": orders,
            "mean_of_the_orders": {
                "with_the_first_answer": written(self.ends(&first).lowest),
                "with_the_taker": self.plain(&taker),
            },
            "the_taker_adds": self.said_of(
                &form_less(&taker, &first),
                &format!("the taker adds to {}", names.join(", ")),
            ),
            "tasks_the_records_do_not_fix": not_fixed,
        })
    }

    /// The shares of a game, each structure worth the mean of its
    /// orders. With the taker as a player, a set without it takes the
    /// first answer; otherwise the taker is in every set.
    fn said_of_a_game(&self, with_the_taker_as_one: bool) -> Value {
        let families = self.read.families();
        let players = self.read.players(with_the_taker_as_one);
        let all: Vec<String> = players.iter().map(|name| (*name).to_owned()).collect();
        let taker = 1_usize << families;
        let (game, owed) = if with_the_taker_as_one {
            (
                "every node",
                owed_forms(families + 1, &|set| {
                    let of = set & !taker;
                    (of != 0).then_some((of, set & taker != 0))
                }),
            )
        } else {
            (
                "the families",
                owed_forms(families, &|set| (set != 0).then_some((set, true))),
            )
        };
        let by: Vec<Value> = players
            .iter()
            .zip(&owed)
            .map(|(player, share)| {
                let mut shapley = self.said_of(
                    &share.shapley,
                    &format!("{game}: Shapley value of {player}"),
                );
                shapley["working"] = share
                    .working
                    .iter()
                    .map(|(joins, was, is, weight)| {
                        json!({
                            "joins": names_of(*joins, &all),
                            "passes_before": self.plain(was),
                            "passes_after": self.plain(is),
                            "adds": self.plain(&form_less(is, was)),
                            "weight": weight.written(),
                        })
                    })
                    .collect();
                json!({
                    "node": player,
                    "lost_when_left_out": {
                        "all_together": self.plain(&share.all),
                        "without_it": self.plain(&share.without),
                        "lost": self.said_of(
                            &form_less(&share.all, &share.without),
                            &format!("{game}: lost without {player}"),
                        ),
                    },
                    "shapley": shapley,
                })
            })
            .collect();
        let between: Vec<Value> = pairs(families)
            .into_iter()
            .map(|(one, other)| {
                json!({
                    "one": players[one],
                    "other": players[other],
                    "shapley_of_one_less_that_of_the_other": self.said_of(
                        &form_less(&owed[one].shapley, &owed[other].shapley),
                        &between_named(game, players[one], players[other]),
                    ),
                })
            })
            .collect();
        json!({
            "all_together": owed.first().map_or(Value::Null, |share| self.plain(&share.all)),
            "by_node": by,
            "between_two_families": between,
        })
    }
}

/// Whether one task of a structure came out as the rule gives: its
/// answers shown in the order of the solvers, turned as it says, each
/// text once; with a taker that checks, the checks the rule makes of
/// them and no others; and the answer the rule takes. An error says
/// what does not.
fn as_the_rule_gives(line: &Line, solvers: usize, of_the_taker: bool) -> Result<(), &'static str> {
    let shown = match line.turn {
        Some(turn) => {
            let order: Vec<usize> = (0..solvers).map(|at| (turn + at) % solvers).collect();
            shown_in(&order, &line.texts)
        }
        None if line.texts.iter().any(Option::is_some) => {
            return Err("does not say how far the order of its answers was turned");
        }
        None => Vec::new(),
    };
    if shown != line.shown {
        return Err("was not shown its answers in the order the rule gives");
    }
    let taken = if of_the_taker && shown.len() > 1 {
        // The rule checks the answers in their order, and stops at
        // the first that passes.
        let mut checks = 0;
        let mut passed = None;
        for family in &shown {
            match line.checked.get(checks) {
                Some((of, check)) if of == family => {
                    checks += 1;
                    if *check {
                        passed = Some(*family);
                        break;
                    }
                }
                _ => return Err("does not hold the checks the rule makes"),
            }
        }
        if checks != line.checked.len() {
            return Err("holds a check the rule does not make");
        }
        if line.passed_the_check != Some(passed.is_some()) {
            return Err("says otherwise than its checks whether the answer taken passed");
        }
        passed.or(shown.first().copied())
    } else {
        if !line.checked.is_empty() || line.passed_the_check.is_some() {
            return Err("holds a check where the rule makes none");
        }
        shown.first().copied()
    };
    if taken != line.taken_from {
        return Err("did not take the answer the rule takes");
    }
    Ok(())
}

/// Replay every structure in the order it was run in, and see that it
/// comes out as it was recorded: the same answers shown in the same
/// order, the checks the rule makes and no others, and the same answer
/// taken. How many tasks were replayed, over all the structures.
fn replay_as_run(read: &Read) -> Result<usize, RunError> {
    let families = read.families();
    let full = &read.with[&((1_usize << families) - 1)];
    let mut replayed = 0;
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
        for (task, line) in &made.lines {
            let refuse = |why: &str| {
                RunError::Plan(format!(
                    "task `{task}` of the structure of {} in `{which}` {why}",
                    names_of(made.present, &read.plan.families).join(", ")
                ))
            };
            let whole = &full.lines[task];
            if (0..families).any(|family| {
                made.present & (1_usize << family) != 0 && line.texts[family] != whole.texts[family]
            }) {
                return Err(refuse(
                    "was handed another answer than the structure of them all was",
                ));
            }
            as_the_rule_gives(line, families, of_the_taker).map_err(refuse)?;
            replayed += 1;
        }
    }
    Ok(replayed)
}

/// What one record or more makes of a text, put with what another
/// does: nothing once two have said otherwise.
fn put(
    checks: &mut BTreeMap<(String, String), Option<bool>>,
    of: (&str, &str),
    said: Option<bool>,
) {
    checks
        .entry((of.0.to_owned(), of.1.to_owned()))
        .and_modify(|before| {
            if *before != said {
                *before = None;
            }
        })
        .or_insert(said);
}

/// The structures replayed under every order of their families, from
/// what the records say of each answer's verdict and of the taker's
/// check. `sets` is every set of the families, smallest first.
fn under_every_order(read: &Read, sets: &[usize]) -> Result<Value, RunError> {
    let plan = read.plan;
    let families = read.families();
    let every = (1_usize << families) - 1;
    let full = &read.with[&every];
    if full.kind != SELECTING_GATE_KIND {
        return Ok(json!({
            "not_worked_out": format!(
                "the taker is that of a `{}`, and only a selecting gate's rule is replayed",
                full.kind
            ),
        }));
    }
    // Every structure's taker made one check: the same script, in the
    // same image, under the same limits.
    let the_check = check_said(&full.results, &full.store, SELECTING_GATE_NODE)?;
    for made in read.with.values() {
        if check_said(&made.results, &made.store, SELECTING_GATE_NODE)? != the_check {
            return plan_error(format!(
                "the taker of the structure of {} did not make the check that the taker of them all made",
                names_of(made.present, &plan.families).join(", ")
            ));
        }
    }
    let lines = replay_as_run(read)?;

    // What the check made of each text: in the structures, and in the
    // other stores the plan names.
    let mut here: BTreeMap<(String, String), Option<bool>> = BTreeMap::new();
    for made in read.with.values() {
        for (task, line) in &made.lines {
            for (family, passed) in &line.checked {
                let text = line.texts[*family]
                    .as_deref()
                    .expect("an answer that was shown");
                put(&mut here, (task, text), Some(*passed));
            }
        }
    }
    let handed_in = |task: &str, text: &str| {
        full.lines
            .get(task)
            .is_some_and(|line| line.texts.iter().any(|own| own.as_deref() == Some(text)))
    };
    let mut there: BTreeMap<(String, String), Option<bool>> = BTreeMap::new();
    let mut also_from = Vec::new();
    for spec in &plan.checks_also_from {
        let also = read_checks(spec)?;
        if check_said(&spec.results, &spec.store, also.node)? != the_check {
            return plan_error(format!(
                "the gate of `{}` in `{}` did not make the check that the taker made",
                spec.store,
                spec.results.display()
            ));
        }
        // A task under the same name with another digest is another
        // task, and what its gate made of a text says nothing here.
        for (task, digest) in &also.digests {
            if full
                .lines
                .get(task)
                .is_some_and(|line| line.digest != *digest)
            {
                return plan_error(format!(
                    "task `{task}` of `{}` in `{}` is not the task the structures were given: its digest is another",
                    spec.store,
                    spec.results.display()
                ));
            }
        }
        let mut of_a_text_handed_in_here = 0;
        for ((task, text), said) in &also.checks {
            if handed_in(task, text) {
                of_a_text_handed_in_here += 1;
                put(&mut there, (task, text), *said);
            }
        }
        let mut read_from = json!({
            "experiment": also.experiment,
            "results": crate::runner::shown(&spec.results),
            "store": spec.store,
            "sha256": also.sha256,
            "checks_of_a_text_handed_in_here": of_a_text_handed_in_here,
        });
        if let Some(replayed) = also.replayed {
            read_from["of_a_selecting_gate"] = json!({
                "tasks": replayed,
                "every_one_came_out_as_it_was_recorded": true,
            });
        }
        also_from.push(read_from);
    }
    let mut said: BTreeMap<(String, String), Option<bool>> = BTreeMap::new();
    let (mut texts, mut in_the_structures, mut in_both_alike, mut only_elsewhere) = (0, 0, 0, 0);
    let (mut two_ways, mut never) = (Vec::new(), Vec::new());
    for task in &read.tasks {
        let line = &full.lines[task];
        for (family, text) in line.texts.iter().enumerate() {
            let Some(text) = text else {
                continue;
            };
            // Each text once, under the first family to give it.
            if line.texts[..family]
                .iter()
                .any(|before| before.as_ref() == Some(text))
            {
                continue;
            }
            texts += 1;
            let key = (task.clone(), text.clone());
            let of: Vec<&str> = (0..families)
                .filter(|other| line.texts[*other].as_ref() == Some(text))
                .map(|other| plan.families[other].as_str())
                .collect();
            let fixed = match (here.get(&key), there.get(&key)) {
                (Some(Some(in_a_structure)), None) => {
                    in_the_structures += 1;
                    Some(*in_a_structure)
                }
                (Some(Some(in_a_structure)), Some(Some(elsewhere)))
                    if in_a_structure == elsewhere =>
                {
                    in_the_structures += 1;
                    in_both_alike += 1;
                    Some(*in_a_structure)
                }
                (None, Some(Some(elsewhere))) => {
                    only_elsewhere += 1;
                    Some(*elsewhere)
                }
                (None, None) => {
                    never.push(json!({ "task": task, "the_answer_of": of }));
                    None
                }
                _ => {
                    two_ways.push(json!({ "task": task, "the_answer_of": of }));
                    None
                }
            };
            said.insert(key, fixed);
        }
    }

    let check_of = |task: &String, text: &Option<String>| {
        text.as_ref()
            .and_then(|text| said[&(task.clone(), text.clone())])
    };
    let of_each_set: Vec<Vec<Vec<usize>>> =
        (0..=every).map(|set| orders_of(set, families)).collect();
    let tasks: Vec<Replayed> = read
        .tasks
        .iter()
        .enumerate()
        .map(|(at, task)| {
            let texts = &full.lines[task].texts;
            let verdict: Vec<bool> = (0..families)
                .map(|family| texts[family].is_some() && read.passed(1_usize << family, at, true))
                .collect();
            let check: Vec<Option<bool>> = texts.iter().map(|text| check_of(task, text)).collect();
            replayed(texts, &verdict, &check, &of_each_set)
        })
        .collect();
    let orders = EveryOrder {
        read,
        of_each_set,
        tasks,
    };
    let not_fixed: Vec<Value> = orders
        .tasks
        .iter()
        .zip(&read.tasks)
        .filter(|(replay, _)| replay.taker.iter().any(|falls| *falls != replay.taker[0]))
        .map(|(_, task)| {
            let texts = &full.lines[task].texts;
            json!({
                "task": task,
                "no_record_fixes_the_check_of": (0..families)
                    .filter(|family| {
                        texts[*family].is_some() && check_of(task, &texts[*family]).is_none()
                    })
                    .map(|family| plan.families[family].as_str())
                    .collect::<Vec<_>>(),
            })
        })
        .collect();
    Ok(json!({
        "checks": {
            "the_check": the_check,
            "read_also_from": also_from,
            "texts": texts,
            "checked_in_the_structures": in_the_structures,
            "of_them_checked_elsewhere_too_and_alike": in_both_alike,
            "checked_only_elsewhere": only_elsewhere,
            "checked_two_ways": two_ways,
            "never_checked": never,
        },
        "replayed_as_it_was_run": {
            "structures": read.with.len() + read.first.len(),
            "tasks_over_them_all": lines,
            "every_one_came_out_as_it_was_recorded": true,
        },
        "structures": sets
            .iter()
            .map(|set| orders.said_of_a_structure(*set))
            .collect::<Vec<_>>(),
        "shares": {
            "of_the_families_with_the_taker_in_every_structure": orders.said_of_a_game(false),
            "of_every_node_with_the_first_answer_taken_where_the_taker_is_not":
                orders.said_of_a_game(true),
        },
        "tasks_the_records_do_not_fix": not_fixed,
    }))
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

    // The second fit: to the same structures, as shares of the tasks.
    let shares_passed: Vec<(usize, f64)> = rows
        .iter()
        .map(|(set, passed)| (*set, share_of(*passed, tasks)))
        .collect();
    let (chances, rounds) = fitted_as_chances(families, &shares_passed)
        .ok_or_else(|| RunError::Plan("the second fit did not settle".to_owned()))?;
    let predicted_share = chance_of(every, &chances);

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
    let by_chance = ranked(
        &family_names,
        &chances
            .iter()
            .map(|weight| to_the_sixth_place(*weight))
            .collect::<Vec<_>>(),
    );
    let every_order = under_every_order(&read, &sets)?;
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
        "second_fit": {
            "fitted_to": shares_passed.iter().zip(&rows).map(|((set, share), (_, passed))| {
                let fitted = chance_of(*set, &chances);
                json!({
                    "families": names_of(*set, &plan.families),
                    "passed": passed,
                    "share": rounded(*share),
                    "fitted_share": rounded(fitted),
                    "fitted": rounded(fitted * count_of(tasks)),
                    "left_over": rounded(count_of(tasks) * (share - fitted)),
                })
            }).collect::<Vec<_>>(),
            "weights": family_names.iter().zip(&chances).map(|(family, weight)| json!({
                "family": family,
                "weight": rounded(*weight),
            })).collect::<Vec<_>>(),
            "all_together": {
                "predicted_share": rounded(predicted_share),
                "predicted": rounded(predicted_share * count_of(tasks)),
                "really_passed": really,
                "predicted_over_by": rounded(count_of(tasks) * (predicted_share - share_of(really, tasks))),
            },
            "squares_left_over": rounded(
                shares_passed
                    .iter()
                    .map(|(set, share)| (share - chance_of(*set, &chances)).powi(2))
                    .sum(),
            ),
            "rounds": rounds,
        },
        "under_every_order": every_order,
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
            "families_by_weight_of_the_second_fit": by_chance,
            "the_second_fit_ranks_the_families_as_what_is_lost_does": by_chance == by_lost,
            "the_second_fit_ranks_the_families_as_shapley_values_do": by_chance == by_shapley,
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

#[cfg(test)]
mod tests {
    use super::*;

    fn close(one: &[f64], other: &[f64]) -> bool {
        one.len() == other.len()
            && one
                .iter()
                .zip(other)
                .all(|(one, other)| (one - other).abs() < 1e-9)
    }

    /// Where each family fails by a chance of its own, and no more is
    /// in it, the second fit finds the chances.
    #[test]
    fn the_second_fit_finds_the_weights_that_made_the_rows() {
        // A passes a half and B a quarter: both fail 3/8 of the tasks.
        let rows = [(0b01, 0.5), (0b10, 0.25), (0b11, 0.625)];
        let (weights, rounds) = fitted_as_chances(2, &rows).unwrap();
        assert!(close(&weights, &[0.5, 0.25]), "{weights:?}");
        // It starts where each family stands alone, and nothing moves.
        assert_eq!(rounds, 1);
        assert!((chance_of(0b11, &weights) - 0.625).abs() < 1e-9);
        assert!((chance_of(0b01, &weights) - 0.5).abs() < 1e-9);
        assert!(chance_of(0, &weights).abs() < 1e-12);
        // Three families, and no row of C alone: C starts at a half
        // and is found from the two pairs it is in.
        let rows = [
            (0b001, 0.5),
            (0b010, 0.25),
            (0b011, 0.625),
            (0b101, 0.9),
            (0b110, 0.85),
        ];
        let (weights, rounds) = fitted_as_chances(3, &rows).unwrap();
        assert!(close(&weights, &[0.5, 0.25, 0.8]), "{weights:?}");
        assert!(rounds > 1);
    }

    /// A weight is kept from nought to one: where the least sum of
    /// squares is past an end, the end is taken.
    #[test]
    fn the_second_fit_keeps_a_weight_from_nought_to_one() {
        // With B, A passes less than B does alone: the least is at a
        // weight under nought for A.
        let rows = [(0b01, 0.0), (0b10, 0.5), (0b11, 0.2)];
        let (weights, _) = fitted_as_chances(2, &rows).unwrap();
        assert!(weights[0].abs() < 1e-12, "{weights:?}");
        assert!((0.0..=1.0).contains(&weights[1]));
        // A passes every task alone, and with B more than there are.
        let rows = [(0b01, 1.0), (0b10, 0.5), (0b11, 1.5)];
        let (weights, _) = fitted_as_chances(2, &rows).unwrap();
        assert!((weights[0] - 1.0).abs() < 1e-12, "{weights:?}");
        // No rows: nothing to fit, and every weight is left at a half.
        let (weights, rounds) = fitted_as_chances(2, &[]).unwrap();
        assert!(close(&weights, &[0.5, 0.5]));
        assert_eq!(rounds, 1);
    }

    #[test]
    fn every_order_of_a_set_is_each_way_its_families_can_stand() {
        assert_eq!(orders_of(0, 3), Vec::<Vec<usize>>::new());
        assert_eq!(orders_of(0b010, 3), [[1]]);
        assert_eq!(orders_of(0b101, 3), [[0, 2], [2, 0]]);
        assert_eq!(
            orders_of(0b111, 3),
            [
                [0, 1, 2],
                [0, 2, 1],
                [1, 0, 2],
                [1, 2, 0],
                [2, 0, 1],
                [2, 1, 0]
            ]
        );
        let of_four = orders_of(0b1111, 4);
        assert_eq!(of_four.len(), 24);
        let distinct: BTreeSet<&Vec<usize>> = of_four.iter().collect();
        assert_eq!(distinct.len(), 24);
        // A family outside the plan's is in no order.
        assert_eq!(orders_of(0b1111, 2), [[0, 1], [1, 0]]);
    }

    #[test]
    fn a_text_is_shown_once_as_the_first_in_the_order_to_give_it() {
        let text = |of: &str| Some(of.to_owned());
        let texts = [text("x"), None, text("x"), text("y")];
        assert_eq!(shown_in(&[0, 1, 2, 3], &texts), [0, 3]);
        assert_eq!(shown_in(&[2, 3, 0, 1], &texts), [2, 3]);
        assert_eq!(shown_in(&[3, 2], &texts), [3, 2]);
        assert_eq!(shown_in(&[1], &texts), Vec::<usize>::new());
    }

    #[test]
    fn the_gate_takes_the_one_answer_or_the_first_that_passes_or_the_first() {
        let passes = |family: usize| family == 2;
        assert_eq!(taken_by_the_gate(&[], &passes), None);
        // One answer is taken, though it would fail the check.
        assert_eq!(taken_by_the_gate(&[1], &passes), Some(1));
        assert_eq!(taken_by_the_gate(&[1, 2, 0], &passes), Some(2));
        assert_eq!(taken_by_the_gate(&[1, 0], &passes), Some(1));
        let all = |_: usize| true;
        assert_eq!(taken_by_the_gate(&[1, 2, 0], &all), Some(1));
    }

    /// A task is replayed once for each way the checks no record fixes
    /// can fall: once where the records fix them all. A check that a
    /// record fixes is not tried the other way.
    #[test]
    fn a_task_is_replayed_once_for_each_way_its_open_checks_can_fall() {
        let text = |of: &str| Some(of.to_owned());
        let orders: Vec<Vec<Vec<usize>>> = (0..8).map(|set| orders_of(set, 3)).collect();
        let ways = |texts: &[Option<String>], check: &[Option<bool>]| {
            replayed(texts, &[true, false, true], check, &orders)
                .taker
                .len()
        };
        let apart = [text("x"), text("y"), text("z")];
        assert_eq!(ways(&apart, &[Some(true), Some(false), Some(true)]), 1);
        assert_eq!(ways(&apart, &[Some(true), None, Some(true)]), 2);
        assert_eq!(ways(&apart, &[None, None, None]), 8);
        // One text from two families has one check.
        let shared = [text("x"), text("y"), text("x")];
        assert_eq!(ways(&shared, &[None, Some(false), None]), 2);
        // A family that gave nothing has no check to be open.
        let two = [text("x"), None, text("z")];
        assert_eq!(ways(&two, &[Some(true), None, None]), 2);
    }
}
