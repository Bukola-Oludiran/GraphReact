//! Setting two arms against each other over the same tasks.
//!
//! An arm is what one way of answering came to, task by task: a store's
//! verdicts, or several stores' where one plan was run under several
//! offsets. It is read from a results file, of a run or of a judging
//! again: both give, for each task, the task it was judged as with that
//! task's digest, whether it passed, and the tokens that were written.
//! Nothing here opens a store, calls a model or runs a checker.
//!
//! Two arms are compared over the tasks that both finished and that
//! were judged, in both, by the same checker of the same task: the same
//! name and the same digest. What is left out is counted, by why.
//!
//! For each two arms:
//!
//! - **How many tasks each passed that the other failed**, and which,
//!   where each arm is one store.
//! - **An exact test on those two counts**: were a task that only one
//!   arm passed as likely to fall to either, how often the split would
//!   be at least as uneven as the one seen. Both sides.
//! - **An interval on the difference between the pass rates**, found by
//!   drawing the tasks again with replacement, many times, from a seed
//!   the plan states. So the same results give the same interval.
//! - **Tokens written for a task**, for each arm: all of them, and the
//!   thinking and the answer apart, with on how many tasks the thinking
//!   was an estimate and not a count.
//!
//! And where each arm is one store:
//!
//! - **On how many tasks the two hold the same answer**, character for
//!   character, and on which they do not.
//! - **On how many tasks the two agree** in everything a task's line
//!   says of its run but its times, and in what the rest differ: the
//!   solver's draft, the answer, the review, the judge's verdict, how
//!   many calls it took and tokens it wrote, or what passed between
//!   the nodes.
//! - **What a reviewer made of its drafts**, for an arm that has one:
//!   how many it approved, how many it revised, and how many reviews
//!   could not be read. And, set against the other arm as the drafts
//!   alone, how many revisions fixed a draft that had failed and how
//!   many broke one that had passed.
//!
//! Where an arm is several stores, a task's score in it is the share of
//! its stores that passed the task, and the interval is of the
//! difference between those. The two counts and the exact test are
//! given only for two arms of one store each.
//!
//! An arm may instead be several stores taken together as one, of one
//! results file or of several: a task is then passed in it where any of
//! the stores passed it, and what was written for it is what all of them
//! wrote. That is the most any way of choosing between those stores'
//! answers could pass. It stands as an arm of one store.
//!
//! Where a task's answers were handed in from recorded stores, what
//! they cost to write there is counted with what the arm's own store
//! wrote: the tokens written for a task are all that were written to
//! come by its answer, wherever.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

use crate::runner::{io, shown, write_whole, RunError};

/// The file a comparison is written to, in its directory.
pub const COMPARISON: &str = "comparison.json";

/// How many times the tasks are drawn again unless the plan says.
pub const DEFAULT_RESAMPLES: u32 = 10_000;

/// The interval's two ends, as shares of the way along the differences
/// the draws gave, put in order: the 2.5th hundredth and the 97.5th.
pub const LOWER: f64 = 0.025;
pub const UPPER: f64 = 0.975;

fn default_resamples() -> u32 {
    DEFAULT_RESAMPLES
}

/// An arm, as a plan states it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ArmSpec {
    /// What the arm is called in the comparison.
    pub name: String,
    /// The results file it is read from: a run's, or a judging again's.
    pub results: PathBuf,
    /// The stores of that file that are the arm: one, or several where
    /// a plan was run under several offsets.
    pub stores: Vec<String>,
    /// Stores of other results files that are part of the arm too.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub and: Vec<StoresOf>,
    /// Whether the arm is its stores taken together as one: a task is
    /// passed in it where any of them passed it, and what was written
    /// for it is what all of them wrote. Left out, a task's score in an
    /// arm of several stores is the share of them that passed it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub passed_by_any: bool,
}

/// Stores of one results file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StoresOf {
    pub results: PathBuf,
    pub stores: Vec<String>,
}

impl ArmSpec {
    /// An arm of stores of one results file, each a store of its own.
    #[must_use]
    pub fn of(name: impl Into<String>, results: impl Into<PathBuf>, stores: &[&str]) -> Self {
        Self {
            name: name.into(),
            results: results.into(),
            stores: stores.iter().map(|store| (*store).to_owned()).collect(),
            and: Vec::new(),
            passed_by_any: false,
        }
    }
}

/// A comparison, as the host states it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ComparePlan {
    pub name: String,
    /// Two arms or more. Each two of them are compared.
    pub arms: Vec<ArmSpec>,
    /// How many times the tasks are drawn again for an interval.
    #[serde(default = "default_resamples")]
    pub resamples: u32,
    /// What the draws are made from.
    pub seed: u64,
    /// The pairs of arms named before the run as the comparisons that
    /// matter, each as its two arms' names. Every pair is still
    /// compared and shown: the others decide nothing. Left out, no pair
    /// is named, and a comparison says nothing of it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub named: Vec<[String; 2]>,
}

impl ComparePlan {
    /// Read a plan from a JSON file. A results file named by a path
    /// that does not start at the root is looked for beside the file.
    pub fn load(path: &Path) -> Result<Self, RunError> {
        let bytes = std::fs::read(path).map_err(io(path))?;
        let mut plan: Self = serde_json::from_slice(&bytes).map_err(|error| {
            RunError::Plan(format!(
                "`{}` is not a plan for a comparison: {error}",
                path.display()
            ))
        })?;
        let beside = path.parent().unwrap_or(Path::new("."));
        for arm in &mut plan.arms {
            let files = std::iter::once(&mut arm.results)
                .chain(arm.and.iter_mut().map(|more| &mut more.results));
            for results in files {
                if results.is_relative() {
                    *results = beside.join(&*results);
                }
            }
        }
        Ok(plan)
    }
}

/// One task of one store of an arm.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Judged {
    /// The digest of the task it was judged as.
    pub digest: String,
    pub passed: bool,
    /// Everything written for the task, on every node: thinking and
    /// answer together.
    pub written: u64,
    pub thinking: u64,
    pub answer: u64,
    /// How many calls the task took.
    pub calls: u64,
    /// Whether the thinking is a count and not an estimate.
    pub thinking_exact: bool,
    /// The answer that was judged, by its digest, where there was one
    /// and the results give it.
    pub answer_digest: Option<String>,
    /// What a reviewer made of the draft, where the outcome is a
    /// reviewer's: `approved`, `revised` or `unreadable`.
    pub review: Option<String>,
    /// The kind of outcome: `answer`, `unusable` or `no_answer`.
    pub outcome: Option<String>,
    /// The solver's own answer, by its digest, before any other node
    /// had it: the text of the first step of the task's trail. Where
    /// the results give no trail, as a judging again's do not, it is
    /// the answer that was judged, which is then the solver's.
    pub draft_digest: Option<String>,
    /// What passed between the nodes, step by step: each step of the
    /// task's trail whole, as the results give it. A step says who sent
    /// what to whom, the digest of the text it carried, and what it
    /// said of a review, a check or a choice; it holds no time. Empty
    /// where the results give no trail.
    pub trail: Vec<String>,
}

/// An arm, read: for each of its stores, its finished tasks by the name
/// of the task each was judged as.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Arm {
    pub name: String,
    pub stores: Vec<BTreeMap<String, Judged>>,
    /// Whether it was read from a judging again, and not from a run.
    pub judged_again: bool,
}

fn plan_error<T>(why: String) -> Result<T, RunError> {
    Err(RunError::Plan(why))
}

/// Read one task's line of a results file. `None` for a task that is
/// not finished, which is no part of an arm.
fn judged(line: &Value, judged_again: bool) -> Result<Option<(String, Judged)>, String> {
    let text = |name: &str| {
        line[name]
            .as_str()
            .map(str::to_owned)
            .ok_or_else(|| format!("a task's line has no `{name}`"))
    };
    // What the store counted for the task, and with it what the answers
    // handed in to it had counted where they were recorded.
    let count = |name: &str| {
        line[name].as_u64().unwrap_or(0) + line["handed_in"][name].as_u64().unwrap_or(0)
    };
    let (task, digest, passed) = if judged_again {
        // Every task a judging again lists is one it compared: its run
        // had ended and been scored.
        (
            text("under")?,
            text("under_digest")?,
            line["passed_under"].as_bool(),
        )
    } else {
        if line["finished"] != json!(true) {
            return Ok(None);
        }
        (
            text("task")?,
            text("digest")?,
            line["measures"]["passed"].as_bool(),
        )
    };
    let passed =
        passed.ok_or_else(|| format!("the line of `{task}` does not say whether it passed"))?;
    let steps: &[Value] = line["trail"].as_array().map_or(&[], Vec::as_slice);
    let thinking_exact = line["thinking_exact"].as_bool().ok_or_else(|| {
        format!(
            "the line of `{task}` does not say how its thinking was counted; the results were written before that was kept, and are to be written again"
        )
    })?;
    Ok(Some((
        task,
        Judged {
            digest,
            passed,
            written: count("completion_tokens"),
            thinking: count("thinking_tokens"),
            answer: count("answer_tokens"),
            calls: count("calls"),
            thinking_exact: thinking_exact && line["handed_in"]["thinking_exact"] != json!(false),
            answer_digest: line["answer_sha256"].as_str().map(str::to_owned),
            review: line["review"].as_str().map(str::to_owned),
            outcome: line["outcome"].as_str().map(str::to_owned),
            draft_digest: match steps.first() {
                Some(first) => first["text_sha256"].as_str().map(str::to_owned),
                None => line["answer_sha256"].as_str().map(str::to_owned),
            },
            trail: steps.iter().map(Value::to_string).collect(),
        },
    )))
}

/// Read the stores of one results file that an arm names. Gives too
/// whether the file is a judging again's.
fn read_stores(
    arm: &str,
    results: &Path,
    names: &[String],
) -> Result<(Vec<BTreeMap<String, Judged>>, bool), RunError> {
    let bytes = std::fs::read(results).map_err(io(results))?;
    let read: Value = serde_json::from_slice(&bytes).map_err(|error| {
        RunError::Plan(format!(
            "`{}` is not a results file: {error}",
            results.display()
        ))
    })?;
    let judged_again = read.get("judging_again").is_some();
    let mut stores = Vec::new();
    for name in names {
        let Some(store) = read["stores"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|store| store["store"] == name.as_str())
        else {
            return plan_error(format!(
                "`{}` has no store `{name}`, which arm `{arm}` names",
                results.display(),
            ));
        };
        let mut tasks = BTreeMap::new();
        for line in store["tasks"].as_array().into_iter().flatten() {
            let read = judged(line, judged_again).map_err(|why| {
                RunError::Plan(format!("store `{name}` of `{}`: {why}", results.display()))
            })?;
            if let Some((task, judged)) = read {
                tasks.insert(task, judged);
            }
        }
        stores.push(tasks);
    }
    Ok((stores, judged_again))
}

/// Several stores taken together as one: the tasks every one of them
/// finished under one digest, each passed where any of them passed it,
/// with what all of them wrote for it.
///
/// It holds no answer and no trail: it is no store's own. What it says
/// is how many tasks at least one of the stores passed.
fn together(stores: &[BTreeMap<String, Judged>]) -> BTreeMap<String, Judged> {
    let Some(first) = stores.first() else {
        return BTreeMap::new();
    };
    first
        .iter()
        .filter_map(|(task, judged)| {
            let lines: Vec<&Judged> = stores
                .iter()
                .filter_map(|store| store.get(task))
                .filter(|other| other.digest == judged.digest)
                .collect();
            if lines.len() != stores.len() {
                return None;
            }
            let sum = |of: fn(&Judged) -> u64| lines.iter().map(|line| of(line)).sum::<u64>();
            Some((
                task.clone(),
                Judged {
                    digest: judged.digest.clone(),
                    passed: lines.iter().any(|line| line.passed),
                    written: sum(|line| line.written),
                    thinking: sum(|line| line.thinking),
                    answer: sum(|line| line.answer),
                    calls: sum(|line| line.calls),
                    thinking_exact: lines.iter().all(|line| line.thinking_exact),
                    answer_digest: None,
                    review: None,
                    outcome: None,
                    draft_digest: None,
                    trail: Vec::new(),
                },
            ))
        })
        .collect()
}

/// Read an arm from its results file, or files.
pub fn read_arm(spec: &ArmSpec) -> Result<Arm, RunError> {
    let (mut stores, mut judged_again) = read_stores(&spec.name, &spec.results, &spec.stores)?;
    if spec.stores.is_empty() {
        return plan_error(format!("arm `{}` names no store", spec.name));
    }
    for more in &spec.and {
        if more.stores.is_empty() {
            return plan_error(format!(
                "arm `{}` names no store of `{}`",
                spec.name,
                more.results.display()
            ));
        }
        let (further, again) = read_stores(&spec.name, &more.results, &more.stores)?;
        stores.extend(further);
        judged_again |= again;
    }
    if spec.passed_by_any {
        stores = vec![together(&stores)];
    }
    Ok(Arm {
        name: spec.name.clone(),
        stores,
        judged_again,
    })
}

/// The chance, were a task that only one arm passed as likely to fall
/// to either, of a split at least as uneven as `one` to `other`: twice
/// the lower tail of a fair coin thrown `one + other` times, and one at
/// most. With no such task there is nothing to tell the arms apart by,
/// and it is one.
#[must_use]
#[allow(clippy::cast_precision_loss)]
pub fn exact_two_sided(one: u64, other: u64) -> f64 {
    let (throws, fewer) = (one + other, one.min(other));
    if throws == 0 {
        return 1.0;
    }
    // The natural logarithm of (throws choose k), built up from k = 0,
    // and each term of the tail as e to that, less throws times ln 2.
    let half = (throws as f64) * std::f64::consts::LN_2;
    let (mut ln_choose, mut tail) = (0.0_f64, 0.0_f64);
    for k in 0..=fewer {
        if k > 0 {
            ln_choose += (((throws - k + 1) as f64) / (k as f64)).ln();
        }
        tail += (ln_choose - half).exp();
    }
    (2.0 * tail).min(1.0)
}

/// Numbers drawn from a seed: the same seed, the same numbers.
#[derive(Debug, Clone)]
pub(crate) struct Draws {
    state: u64,
}

impl Draws {
    /// Draws for one pair of arms: from the plan's seed and the two
    /// names, so that an interval does not turn on which other arms a
    /// plan holds or in what order.
    fn for_pair(seed: u64, one: &str, other: &str) -> Self {
        Self::named(seed, &[one, other])
    }

    /// Draws of their own for whatever `names` name, from a seed: the
    /// same seed and names, the same numbers, whatever else is drawn.
    pub(crate) fn named(seed: u64, names: &[&str]) -> Self {
        let mut hash = Sha256::new();
        hash.update(seed.to_be_bytes());
        for name in names {
            hash.update(u64::try_from(name.len()).unwrap_or(u64::MAX).to_be_bytes());
            hash.update(name.as_bytes());
        }
        let mut first = [0_u8; 8];
        first.copy_from_slice(&hash.finalize()[..8]);
        Self {
            state: u64::from_be_bytes(first),
        }
    }

    /// One of `from`, each as likely as any other.
    pub(crate) fn pick<'a, T>(&mut self, from: &'a [T]) -> &'a T {
        let at = self.below(from.len() as u64);
        &from[usize::try_from(at).expect("an index into a slice")]
    }

    /// Whether, as a fair coin falls.
    pub(crate) fn coin(&mut self) -> bool {
        self.below(2) == 1
    }

    /// `items` in an order drawn afresh: each order as likely as any
    /// other.
    pub(crate) fn shuffled<T>(&mut self, mut items: Vec<T>) -> Vec<T> {
        for at in (1..items.len()).rev() {
            let with = usize::try_from(self.below(at as u64 + 1)).expect("an index into a list");
            items.swap(at, with);
        }
        items
    }

    /// The next sixty-four bits: SplitMix64.
    fn next(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut mixed = self.state;
        mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        mixed ^ (mixed >> 31)
    }

    /// A number below `bound`, each as likely as any other.
    pub(crate) fn below(&mut self, bound: u64) -> u64 {
        let halves = |wide: u128| {
            (
                u64::try_from(wide >> 64).expect("the high half of a product of two such numbers"),
                u64::try_from(wide & u128::from(u64::MAX)).expect("the low half"),
            )
        };
        // Multiply and take the high half, throwing again where the
        // low half says the draw fell in the uneven part.
        let uneven = bound.wrapping_neg() % bound;
        loop {
            let (high, low) = halves(u128::from(self.next()) * u128::from(bound));
            if low >= uneven {
                return high;
            }
        }
    }
}

/// The interval on the mean of `differences`, one for each task: the
/// tasks are drawn again with replacement `resamples` times, as many as
/// there are each time, and the means that gives are put in order. The
/// ends are the mean [`LOWER`] of the way along and the one [`UPPER`]
/// of the way along: of `r` means in order, counting from nought, the
/// one at the whole part of `LOWER * r`, and the one before the first
/// whole number at or above `UPPER * r`.
///
/// `pair` is the two arms' names, which the draws are made from with
/// the seed. `None` with no task or no draw.
#[must_use]
#[allow(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss
)]
pub fn interval(
    differences: &[f64],
    resamples: u32,
    seed: u64,
    pair: (&str, &str),
) -> Option<(f64, f64)> {
    if differences.is_empty() || resamples == 0 {
        return None;
    }
    let mut draws = Draws::for_pair(seed, pair.0, pair.1);
    let tasks = differences.len() as u64;
    let mut means: Vec<f64> = (0..resamples)
        .map(|_| {
            let sum: f64 = (0..tasks)
                .map(|_| differences[draws.below(tasks) as usize])
                .sum();
            sum / tasks as f64
        })
        .collect();
    means.sort_by(f64::total_cmp);
    let count = means.len();
    let lower = ((LOWER * count as f64).floor() as usize).min(count - 1);
    let upper = ((UPPER * count as f64).ceil() as usize)
        .saturating_sub(1)
        .min(count - 1);
    Some((means[lower], means[upper]))
}

/// A task's score in an arm, and what was written for it there: each
/// the mean over the arm's stores.
#[derive(Debug, Clone, Copy, PartialEq)]
struct InArm {
    passed: f64,
    written: f64,
    thinking: f64,
    answer: f64,
    calls: f64,
    exact: bool,
}

#[allow(clippy::cast_precision_loss)]
fn in_arm(arm: &Arm, task: &str) -> InArm {
    let lines: Vec<&Judged> = arm
        .stores
        .iter()
        .filter_map(|store| store.get(task))
        .collect();
    let stores = lines.len().max(1) as f64;
    let mean =
        |of: fn(&Judged) -> u64| lines.iter().map(|line| of(line) as f64).sum::<f64>() / stores;
    InArm {
        passed: lines.iter().filter(|line| line.passed).count() as f64 / stores,
        written: mean(|line| line.written),
        thinking: mean(|line| line.thinking),
        answer: mean(|line| line.answer),
        calls: mean(|line| line.calls),
        exact: lines.iter().all(|line| line.thinking_exact),
    }
}

/// The tasks an arm finished in every one of its stores, each under one
/// digest, with that digest.
fn finished_in(arm: &Arm) -> BTreeMap<&str, &str> {
    let Some(first) = arm.stores.first() else {
        return BTreeMap::new();
    };
    first
        .iter()
        .filter(|(task, judged)| {
            arm.stores.iter().all(|store| {
                store
                    .get(*task)
                    .is_some_and(|other| other.digest == judged.digest)
            })
        })
        .map(|(task, judged)| (task.as_str(), judged.digest.as_str()))
        .collect()
}

/// What an arm wrote for a task, over the tasks compared.
#[allow(clippy::cast_precision_loss)]
fn tokens(lines: &[InArm]) -> Value {
    let tasks = lines.len().max(1) as f64;
    let mean = |of: fn(&InArm) -> f64| lines.iter().map(of).sum::<f64>() / tasks;
    let estimated = lines.iter().filter(|line| !line.exact).count();
    json!({
        "all": mean(|line| line.written),
        "thinking": mean(|line| line.thinking),
        "answer": mean(|line| line.answer),
        "calls": mean(|line| line.calls),
        // Whether the thinking is a count on every task, and on how
        // many it is an estimate.
        "thinking_counted_exactly": estimated == 0,
        "tasks_with_thinking_estimated": estimated,
    })
}

/// Set two arms against each other.
#[must_use]
#[allow(clippy::cast_precision_loss, clippy::float_cmp)]
pub fn pair(one: &Arm, other: &Arm, resamples: u32, seed: u64) -> Value {
    let (ours, theirs) = (finished_in(one), finished_in(other));
    let names: BTreeSet<&str> = ours.keys().chain(theirs.keys()).copied().collect();
    let (mut only_ours, mut only_theirs, mut another_checker) = (0_u64, 0_u64, 0_u64);
    let mut compared: Vec<&str> = Vec::new();
    for task in names {
        match (ours.get(task), theirs.get(task)) {
            (Some(_), None) => only_ours += 1,
            (None, Some(_)) => only_theirs += 1,
            (Some(ours), Some(theirs)) if ours != theirs => another_checker += 1,
            _ => compared.push(task),
        }
    }
    let lines: Vec<(InArm, InArm)> = compared
        .iter()
        .map(|task| (in_arm(one, task), in_arm(other, task)))
        .collect();
    let tasks = lines.len();
    let rate = |of: fn(&(InArm, InArm)) -> f64| {
        (tasks > 0).then(|| lines.iter().map(of).sum::<f64>() / tasks as f64)
    };
    let differences: Vec<f64> = lines
        .iter()
        .map(|(ours, theirs)| ours.passed - theirs.passed)
        .collect();
    let between = interval(&differences, resamples, seed, (&one.name, &other.name));
    let mut said = json!({
        "a": one.name,
        "b": other.name,
        "tasks_compared": tasks,
        "tasks_left_out": {
            "finished_in_a_alone": only_ours,
            "finished_in_b_alone": only_theirs,
            "judged_by_another_checker": another_checker,
        },
        "pass_rate": {
            "a": rate(|(ours, _)| ours.passed),
            "b": rate(|(_, theirs)| theirs.passed),
        },
        // The first arm's rate less the second's, and the interval on
        // that.
        "difference": rate(|(ours, theirs)| ours.passed - theirs.passed),
        "interval": between.map(|(lower, upper)| json!([lower, upper])),
        "tokens_written_for_a_task": {
            "a": tokens(&lines.iter().map(|(ours, _)| *ours).collect::<Vec<_>>()),
            "b": tokens(&lines.iter().map(|(_, theirs)| *theirs).collect::<Vec<_>>()),
        },
    });
    // The counts, and the test on them, where each arm is one store: a
    // task then passed or failed in each, and nothing between.
    if one.stores.len() == 1 && other.stores.len() == 1 {
        let which = |ours: f64, theirs: f64| -> Vec<&str> {
            compared
                .iter()
                .zip(&lines)
                .filter(|(_, (a, b))| a.passed == ours && b.passed == theirs)
                .map(|(task, _)| *task)
                .collect()
        };
        let (a_alone, b_alone) = (which(1.0, 0.0), which(0.0, 1.0));
        let both = which(1.0, 1.0).len();
        said["passed"] = json!({
            "a": both + a_alone.len(),
            "b": both + b_alone.len(),
        });
        said["passed_by_both"] = json!(both);
        said["passed_by_neither"] = json!(which(0.0, 0.0).len());
        said["a_passed_and_b_failed"] = json!(a_alone.len());
        said["b_passed_and_a_failed"] = json!(b_alone.len());
        said["exact_test_two_sided"] =
            json!(exact_two_sided(a_alone.len() as u64, b_alone.len() as u64));
        said["tasks_a_passed_and_b_failed"] = json!(a_alone);
        said["tasks_b_passed_and_a_failed"] = json!(b_alone);
        let (ours, theirs) = (&one.stores[0], &other.stores[0]);
        said["answers"] = same_answers(&compared, ours, theirs);
        said["agreement"] = agreement(&compared, ours, theirs);
        said["reviews"] = json!({
            "a": reviews(&compared, ours, theirs),
            "b": reviews(&compared, theirs, ours),
        });
    }
    said
}

/// On how many of the tasks compared two stores hold the same answer,
/// character for character, and on which they hold two. A task for
/// which either holds no answer, or gives no digest of it, is counted
/// apart.
fn same_answers(
    compared: &[&str],
    ours: &BTreeMap<String, Judged>,
    theirs: &BTreeMap<String, Judged>,
) -> Value {
    let (mut same, mut no_answer) = (0_u64, 0_u64);
    let mut different = Vec::new();
    for task in compared {
        match (&ours[*task].answer_digest, &theirs[*task].answer_digest) {
            (Some(one), Some(other)) if one == other => same += 1,
            (Some(_), Some(_)) => different.push(*task),
            _ => no_answer += 1,
        }
    }
    json!({
        "the_same": same,
        "different": different.len(),
        "one_or_both_gave_none": no_answer,
        "tasks_with_different_answers": different,
    })
}

/// On how many of the tasks compared two stores agree, and in what the
/// rest differ. Two stores agree on a task where they hold the same
/// kind of outcome, the same draft of the solver's, the same answer,
/// the same review, the same verdict of the judge, the same number of
/// calls and of tokens written, and the same things said between their
/// nodes, step for step and in the same order.
///
/// A reply that was not usable has no text in the results, so no digest
/// tells two of them apart: what does is why each was not usable, and
/// how many tokens each wrote.
///
/// It is for two makings of one structure, as a store grown by replay
/// and the same structure run from scratch. Two arms of two structures
/// differ in their trails on every task, and that is all it says of
/// them. Where nodes of a structure work side by side, two makings may
/// hold the same steps in another order, and that too is a trail that
/// differs.
fn agreement(
    compared: &[&str],
    ours: &BTreeMap<String, Judged>,
    theirs: &BTreeMap<String, Judged>,
) -> Value {
    let mut agree = 0_u64;
    let mut by_what: BTreeMap<&str, u64> = BTreeMap::new();
    let mut differing = Vec::new();
    for task in compared {
        let (a, b) = (&ours[*task], &theirs[*task]);
        let differs: Vec<&str> = [
            ("outcome", a.outcome != b.outcome),
            ("draft", a.draft_digest != b.draft_digest),
            ("answer", a.answer_digest != b.answer_digest),
            ("review", a.review != b.review),
            ("verdict", a.passed != b.passed),
            ("calls", a.calls != b.calls),
            ("tokens", a.written != b.written),
            ("trail", a.trail != b.trail),
        ]
        .into_iter()
        .filter(|(_, differs)| *differs)
        .map(|(what, _)| what)
        .collect();
        if differs.is_empty() {
            agree += 1;
            continue;
        }
        for what in &differs {
            *by_what.entry(what).or_default() += 1;
        }
        differing.push(json!({ "task": task, "in": differs }));
    }
    json!({
        "tasks_that_agree": agree,
        "tasks_that_differ": differing.len(),
        // On how many tasks the two differ in each thing. A task that
        // differs in its draft differs in all that follows from it.
        "differ_in": by_what,
        "tasks": differing,
    })
}

/// What the reviewer of one store made of its drafts, over the tasks
/// compared, and what its revisions came to against the other store's
/// verdicts. `Null` for a store whose outcomes are no reviewer's.
///
/// Where the other store is the drafts alone, a revision of a draft
/// that had failed, which then passes, has fixed it, and a revision of
/// one that had passed, which then fails, has broken it.
fn reviews(
    compared: &[&str],
    reviewed: &BTreeMap<String, Judged>,
    drafts: &BTreeMap<String, Judged>,
) -> Value {
    if compared.iter().all(|task| reviewed[*task].review.is_none()) {
        return Value::Null;
    }
    let mut by_kind: BTreeMap<&str, u64> = BTreeMap::new();
    let (mut fixed, mut broke, mut still_right, mut still_wrong) = (0_u64, 0_u64, 0_u64, 0_u64);
    let (mut tasks_fixed, mut tasks_broken) = (Vec::new(), Vec::new());
    for task in compared {
        let (after, before) = (&reviewed[*task], &drafts[*task]);
        let kind = after.review.as_deref().unwrap_or("not_reviewed");
        *by_kind.entry(kind).or_default() += 1;
        if kind == "revised" {
            match (before.passed, after.passed) {
                (false, true) => {
                    fixed += 1;
                    tasks_fixed.push(*task);
                }
                (true, false) => {
                    broke += 1;
                    tasks_broken.push(*task);
                }
                (true, true) => still_right += 1,
                (false, false) => still_wrong += 1,
            }
        }
    }
    json!({
        // How many drafts it approved, how many it revised, how many
        // reviews could not be read, and on how many tasks there was no
        // draft for it to be shown.
        "of_the_tasks_compared": by_kind,
        // What its revisions came to, set against the other arm's
        // verdict on the same task.
        "revisions": {
            "fixed": fixed,
            "broke": broke,
            "passed_before_and_after": still_right,
            "failed_before_and_after": still_wrong,
            "tasks_fixed": tasks_fixed,
            "tasks_broken": tasks_broken,
        },
    })
}

/// What a comparison did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompareReport {
    pub comparison: PathBuf,
    /// How many pairs of arms were compared.
    pub pairs: usize,
}

/// Carry out a comparison and write it to `out`.
pub fn compare(plan: &ComparePlan, out: &Path) -> Result<CompareReport, RunError> {
    if plan.arms.len() < 2 {
        return plan_error("a comparison is of two arms or more".into());
    }
    let mut names = BTreeSet::new();
    for arm in &plan.arms {
        if !names.insert(&arm.name) {
            return plan_error(format!("it names arm `{}` twice", arm.name));
        }
    }
    if plan.resamples == 0 {
        return plan_error("it asks for the tasks to be drawn again no times at all".into());
    }
    for [one, other] in &plan.named {
        if one == other {
            return plan_error(format!("it names arm `{one}` against itself"));
        }
        for arm in [one, other] {
            if !names.contains(arm) {
                return plan_error(format!(
                    "it names a pair with `{arm}`, which is not one of its arms"
                ));
            }
        }
    }
    let is_named = |a: &str, b: &str| {
        plan.named
            .iter()
            .any(|[one, other]| (one == a && other == b) || (one == b && other == a))
    };
    let arms: Vec<Arm> = plan.arms.iter().map(read_arm).collect::<Result<_, _>>()?;
    let mut pairs = Vec::new();
    for (at, one) in arms.iter().enumerate() {
        for other in &arms[at + 1..] {
            let mut said = pair(one, other, plan.resamples, plan.seed);
            // Where a plan names pairs, each pair says whether it is
            // one of them.
            if !plan.named.is_empty() {
                said["named_before_the_run"] = json!(is_named(&one.name, &other.name));
            }
            pairs.push(said);
        }
    }
    std::fs::create_dir_all(out).map_err(io(out))?;
    let comparison = out.join(COMPARISON);
    let mut written = json!({
        "comparison": plan.name,
        "arms": plan.arms.iter().zip(&arms).map(|(spec, arm)| {
            let mut said = json!({
                "name": spec.name,
                "results": shown(&spec.results),
                "stores": spec.stores,
                "read_from": if arm.judged_again { "a judging again" } else { "a run" },
                "tasks_finished_in_every_store": finished_in(arm).len(),
            });
            // An arm of one results file, each store its own, says
            // what it always said.
            if !spec.and.is_empty() {
                said["and"] = spec.and.iter().map(|more| json!({
                    "results": shown(&more.results),
                    "stores": more.stores,
                })).collect();
            }
            if spec.passed_by_any {
                said["passed_by_any"] = json!(true);
                said["tasks_passed_by_any"] = json!(arm
                    .stores
                    .iter()
                    .flat_map(BTreeMap::values)
                    .filter(|judged| judged.passed)
                    .count());
            }
            said
        }).collect::<Vec<_>>(),
        "tasks_drawn_again": {
            "times": plan.resamples,
            "seed": plan.seed,
            "interval": format!(
                "of the differences the draws gave, put in order, from the one {LOWER} of the way along to the one {UPPER} of the way along"
            ),
        },
        // Nothing is allowed for how many pairs were looked at.
        "pairs_compared": pairs.len(),
        "pairs": pairs,
    });
    // The pairs named before the run are the comparisons that matter.
    // The rest are shown, and decide nothing.
    if !plan.named.is_empty() {
        written["named_before_the_run"] = json!(plan.named);
        written["pairs_that_decide_nothing"] = json!(pairs.len() - plan.named.len());
    }
    write_whole(&comparison, &written)?;
    Ok(CompareReport {
        comparison,
        pairs: pairs.len(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(one: f64, other: f64) -> bool {
        (one - other).abs() < 1e-12
    }

    #[test]
    fn the_exact_test_is_twice_the_lower_tail_of_a_fair_coin() {
        // Ten tasks that only one arm passed, split eight to two:
        // (1 + 10 + 45) of 1,024 ways are that uneven or more on one
        // side, and as many on the other.
        assert!(close(exact_two_sided(8, 2), 2.0 * 56.0 / 1024.0));
        assert!(close(exact_two_sided(2, 8), exact_two_sided(8, 2)));
        // One to nought: either way round is as uneven, so it is one.
        assert!(close(exact_two_sided(1, 0), 1.0));
        // Five to nought: one way in 32 each side.
        assert!(close(exact_two_sided(5, 0), 2.0 / 32.0));
        // An even split is as even as can be.
        assert!(close(exact_two_sided(3, 3), 1.0));
        assert!(close(exact_two_sided(0, 0), 1.0));
        // Four to three: the tail is (1 + 7 + 21 + 35) of 128, which
        // doubled is one.
        assert!(close(exact_two_sided(4, 3), 1.0));
        // Stage 2's own: 45 to 17 was given as 0.0005, and 65 to 47 as
        // 0.11.
        assert!((exact_two_sided(45, 17) - 0.000_5).abs() < 0.000_05);
        assert!((exact_two_sided(65, 47) - 0.11).abs() < 0.005);
        // Counts far beyond what can be written out as a number of ways
        // are still a chance.
        let many = exact_two_sided(900, 1_100);
        assert!(many > 0.0 && many < 0.001, "{many}");
    }

    #[test]
    fn draws_from_a_seed_are_the_same_each_time_and_stay_below_their_bound() {
        let mut one = Draws::for_pair(7, "a", "b");
        let mut again = Draws::for_pair(7, "a", "b");
        let first: Vec<u64> = (0..50).map(|_| one.below(10)).collect();
        assert_eq!(first, (0..50).map(|_| again.below(10)).collect::<Vec<_>>());
        assert!(first.iter().all(|drawn| *drawn < 10));
        // Every number below the bound comes up.
        assert_eq!(first.iter().collect::<BTreeSet<_>>().len(), 10);
        // Another seed, or another pair, is other draws.
        for mut other in [Draws::for_pair(8, "a", "b"), Draws::for_pair(7, "a", "c")] {
            assert_ne!(first, (0..50).map(|_| other.below(10)).collect::<Vec<_>>());
        }
        // Where one name ends and the next begins is part of the seed.
        assert_ne!(
            Draws::for_pair(7, "ab", "c").next(),
            Draws::for_pair(7, "a", "bc").next()
        );
        // A bound of one has one number below it.
        assert_eq!(one.below(1), 0);
    }

    #[test]
    fn draws_fall_evenly() {
        let mut draws = Draws::for_pair(1, "a", "b");
        let mut counts = [0_u32; 6];
        for _ in 0..60_000 {
            counts[usize::try_from(draws.below(6)).unwrap()] += 1;
        }
        // Ten thousand each, give or take a few hundred.
        assert!(
            counts.iter().all(|count| (9_600..=10_400).contains(count)),
            "{counts:?}"
        );
    }

    #[test]
    fn an_interval_with_no_task_or_no_draw_is_none() {
        assert_eq!(interval(&[], 100, 1, ("a", "b")), None);
        assert_eq!(interval(&[1.0], 0, 1, ("a", "b")), None);
        // Where every task tells the same, so does every draw.
        assert_eq!(interval(&[1.0; 7], 500, 1, ("a", "b")), Some((1.0, 1.0)));
        assert_eq!(interval(&[0.0; 7], 500, 1, ("a", "b")), Some((0.0, 0.0)));
    }

    fn line(digest: &str, passed: bool, written: u64, thinking: u64) -> Judged {
        Judged {
            digest: digest.to_owned(),
            passed,
            written,
            thinking,
            answer: written - thinking,
            calls: 1,
            thinking_exact: true,
            answer_digest: Some(format!("answer-{digest}-{written}")),
            review: None,
            outcome: Some("answer".to_owned()),
            draft_digest: Some(format!("answer-{digest}-{written}")),
            trail: Vec::new(),
        }
    }

    fn arm(name: &str, stores: &[&[(&str, Judged)]]) -> Arm {
        Arm {
            name: name.to_owned(),
            stores: stores
                .iter()
                .map(|tasks| {
                    tasks
                        .iter()
                        .map(|(task, judged)| ((*task).to_owned(), judged.clone()))
                        .collect()
                })
                .collect(),
            judged_again: false,
        }
    }

    #[test]
    fn two_arms_are_compared_over_the_tasks_both_finished_under_the_same_checker() {
        let one = arm(
            "one",
            &[&[
                ("s/1", line("d1", true, 10, 0)),
                ("s/2", line("d2", true, 20, 0)),
                ("s/3", line("d3", false, 30, 0)),
                ("s/4", line("d4", true, 40, 0)),
            ]],
        );
        let other = arm(
            "other",
            &[&[
                ("s/1", line("d1", false, 100, 60)),
                ("s/2", line("d2", true, 200, 120)),
                // Judged by another checker: the same name under
                // another digest.
                ("s/3", line("d3-changed", true, 300, 0)),
                ("s/5", line("d5", true, 500, 0)),
            ]],
        );
        let said = pair(&one, &other, 200, 1);
        assert_eq!(said["tasks_compared"], 2);
        assert_eq!(
            said["tasks_left_out"],
            json!({
                "finished_in_a_alone": 1,
                "finished_in_b_alone": 1,
                "judged_by_another_checker": 1,
            })
        );
        assert_eq!(said["passed"], json!({"a": 2, "b": 1}));
        assert_eq!(said["pass_rate"], json!({"a": 1.0, "b": 0.5}));
        assert_eq!(said["difference"], 0.5);
        assert_eq!(said["a_passed_and_b_failed"], 1);
        assert_eq!(said["b_passed_and_a_failed"], 0);
        assert_eq!(said["tasks_a_passed_and_b_failed"], json!(["s/1"]));
        assert_eq!(said["passed_by_both"], 1);
        assert_eq!(said["passed_by_neither"], 0);
        // Tokens are over the tasks compared, and those alone.
        let tokens = &said["tokens_written_for_a_task"];
        assert_eq!(tokens["a"]["all"], 15.0);
        assert_eq!(tokens["b"]["all"], 150.0);
        assert_eq!(tokens["b"]["thinking"], 90.0);
        assert_eq!(tokens["b"]["answer"], 60.0);
        assert_eq!(tokens["a"]["thinking_counted_exactly"], true);
    }

    #[test]
    fn an_estimate_of_thinking_on_any_task_is_said() {
        let mut estimated = line("d1", true, 10, 4);
        estimated.thinking_exact = false;
        let one = arm(
            "one",
            &[&[("s/1", estimated), ("s/2", line("d2", true, 10, 0))]],
        );
        let other = arm(
            "other",
            &[&[
                ("s/1", line("d1", true, 10, 0)),
                ("s/2", line("d2", true, 10, 0)),
            ]],
        );
        let tokens = &pair(&one, &other, 10, 1)["tokens_written_for_a_task"];
        assert_eq!(tokens["a"]["thinking_counted_exactly"], false);
        assert_eq!(tokens["a"]["tasks_with_thinking_estimated"], 1);
        assert_eq!(tokens["b"]["thinking_counted_exactly"], true);
    }

    #[test]
    fn an_arm_of_several_stores_scores_a_task_by_the_share_that_passed_it() {
        // Three offsets: the first task passed in all, the second in
        // one, the third in none. The third store did not finish the
        // fourth task, so it is no task of the arm. Nor is the fifth:
        // the second store judged it by another checker than the
        // first, so the arm has no one verdict on one task to give.
        let several = arm(
            "several",
            &[
                &[
                    ("s/1", line("d1", true, 10, 0)),
                    ("s/2", line("d2", true, 10, 0)),
                    ("s/3", line("d3", false, 10, 0)),
                    ("s/4", line("d4", true, 10, 0)),
                    ("s/5", line("d5", true, 10, 0)),
                ],
                &[
                    ("s/1", line("d1", true, 20, 0)),
                    ("s/2", line("d2", false, 20, 0)),
                    ("s/3", line("d3", false, 20, 0)),
                    ("s/4", line("d4", true, 20, 0)),
                    ("s/5", line("d5-changed", true, 20, 0)),
                ],
                &[
                    ("s/1", line("d1", true, 30, 0)),
                    ("s/2", line("d2", false, 30, 0)),
                    ("s/3", line("d3", false, 30, 0)),
                    ("s/5", line("d5", true, 30, 0)),
                ],
            ],
        );
        let single = arm(
            "single",
            &[&[
                ("s/1", line("d1", true, 5, 0)),
                ("s/2", line("d2", false, 5, 0)),
                ("s/3", line("d3", true, 5, 0)),
                ("s/4", line("d4", true, 5, 0)),
                ("s/5", line("d5", true, 5, 0)),
            ]],
        );
        let said = pair(&several, &single, 100, 1);
        assert_eq!(said["tasks_compared"], 3);
        assert_eq!(said["tasks_left_out"]["finished_in_b_alone"], 2);
        // (1 + 1/3 + 0) / 3, against 2 of 3.
        assert!(close(said["pass_rate"]["a"].as_f64().unwrap(), 4.0 / 9.0));
        assert!(close(said["pass_rate"]["b"].as_f64().unwrap(), 2.0 / 3.0));
        assert!(close(said["difference"].as_f64().unwrap(), -2.0 / 9.0));
        assert_eq!(said["tokens_written_for_a_task"]["a"]["all"], 20.0);
        // Which offset of the one to set against the other is not a
        // thing anyone has said: no counts, and no test on them.
        for name in [
            "a_passed_and_b_failed",
            "b_passed_and_a_failed",
            "exact_test_two_sided",
            "passed",
        ] {
            assert!(said.get(name).is_none(), "{name}");
        }
        assert!(said["interval"].is_array());
    }

    fn reviewed(digest: &str, passed: bool, review: &str, answer: &str) -> Judged {
        Judged {
            review: Some(review.to_owned()),
            answer_digest: Some(answer.to_owned()),
            ..line(digest, passed, 30, 0)
        }
    }

    fn draft(digest: &str, passed: bool, answer: &str) -> Judged {
        Judged {
            answer_digest: Some(answer.to_owned()),
            ..line(digest, passed, 10, 0)
        }
    }

    #[test]
    fn a_reviewers_arm_says_what_it_made_of_its_drafts_and_what_its_revisions_came_to() {
        // Seven tasks, with the drafts alone as the other arm.
        let drafts = arm(
            "drafts",
            &[&[
                ("s/1", draft("d1", true, "a1")),
                ("s/2", draft("d2", false, "a2")),
                ("s/3", draft("d3", true, "a3")),
                ("s/4", draft("d4", false, "a4")),
                ("s/5", draft("d5", true, "a5")),
                ("s/6", draft("d6", false, "a6")),
                (
                    "s/7",
                    Judged {
                        answer_digest: None,
                        ..line("d7", false, 10, 0)
                    },
                ),
            ]],
        );
        let with_reviewer = arm(
            "reviewed",
            &[&[
                // Approved: the draft stands, and so does its verdict.
                ("s/1", reviewed("d1", true, "approved", "a1")),
                // Revised, and what had failed now passes.
                ("s/2", reviewed("d2", true, "revised", "b2")),
                // Revised, and what had passed now fails.
                ("s/3", reviewed("d3", false, "revised", "b3")),
                // Revised, and still wrong.
                ("s/4", reviewed("d4", false, "revised", "b4")),
                // Revised, and still right.
                ("s/5", reviewed("d5", true, "revised", "b5")),
                // A review that could not be read: the draft stood.
                ("s/6", reviewed("d6", false, "unreadable", "a6")),
                // No draft to review.
                (
                    "s/7",
                    Judged {
                        answer_digest: None,
                        ..line("d7", false, 10, 0)
                    },
                ),
            ]],
        );
        let said = pair(&with_reviewer, &drafts, 50, 1);
        let reviews = &said["reviews"]["a"];
        assert_eq!(
            reviews["of_the_tasks_compared"],
            json!({"approved": 1, "revised": 4, "unreadable": 1, "not_reviewed": 1})
        );
        assert_eq!(
            reviews["revisions"],
            json!({
                "fixed": 1,
                "broke": 1,
                "passed_before_and_after": 1,
                "failed_before_and_after": 1,
                "tasks_fixed": ["s/2"],
                "tasks_broken": ["s/3"],
            })
        );
        // The drafts alone are no reviewer's arm.
        assert_eq!(said["reviews"]["b"], Value::Null);
        // And the answers: the same where the draft stood, another
        // where it was revised, and none to set beside none.
        assert_eq!(
            said["answers"],
            json!({
                "the_same": 2,
                "different": 4,
                "one_or_both_gave_none": 1,
                "tasks_with_different_answers": ["s/2", "s/3", "s/4", "s/5"],
            })
        );
        // Set the other way round, it is the second arm that has the
        // reviewer, and its revisions are counted the same.
        let turned = pair(&drafts, &with_reviewer, 50, 1);
        assert_eq!(turned["reviews"]["a"], Value::Null);
        assert_eq!(turned["reviews"]["b"]["revisions"]["fixed"], 1);
        assert_eq!(
            turned["reviews"]["b"]["revisions"]["tasks_broken"],
            json!(["s/3"])
        );
    }

    /// A task's line as a run writes it, with a solver's draft and a
    /// reviewer's outcome in its trail.
    fn written(draft: &str, answer: Option<&str>, review: &str, passed: bool) -> Value {
        json!({
            "task": "s/1",
            "digest": "d1",
            "finished": true,
            "outcome": if answer.is_some() { "answer" } else { "no_answer" },
            "measures": { "passed": passed },
            "thinking_exact": true,
            "completion_tokens": 9,
            "answer_sha256": answer,
            "review": review,
            "trail": [
                { "from": "solver", "to": "reviewer", "what": "answer", "text_sha256": draft,
                  "try": 1 },
                { "from": "reviewer", "to": "answers", "what": "answer", "text_sha256": answer,
                  "review": review },
            ],
        })
    }

    #[test]
    fn two_makings_of_one_structure_agree_on_a_task_or_differ_in_what_the_pair_says() {
        let read = |line: &Value| judged(line, false).unwrap().unwrap().1;
        let one = read(&written("draft", Some("fixed"), "revised", true));
        // What is read of a line: its outcome, the solver's draft as
        // the first step of its trail carried it, and every step.
        assert_eq!(one.outcome.as_deref(), Some("answer"));
        assert_eq!(one.draft_digest.as_deref(), Some("draft"));
        assert_eq!(
            one.trail,
            [
                json!({ "from": "solver", "to": "reviewer", "what": "answer",
                        "text_sha256": "draft", "try": 1 })
                .to_string(),
                json!({ "from": "reviewer", "to": "answers", "what": "answer",
                        "text_sha256": "fixed", "review": "revised" })
                .to_string(),
            ]
        );
        // A line with no trail, as a judging again's has none: the
        // solver's answer is the one that was judged.
        let mut bare = written("draft", Some("draft"), "approved", true);
        bare.as_object_mut().unwrap().remove("trail");
        assert_eq!(read(&bare).draft_digest.as_deref(), Some("draft"));
        assert!(read(&bare).trail.is_empty());

        let arm_of = |name: &str, lines: &[(&str, &Value)]| Arm {
            name: name.to_owned(),
            stores: vec![lines
                .iter()
                .map(|(task, line)| ((*task).to_owned(), read(line)))
                .collect()],
            judged_again: false,
        };
        let same = written("draft", Some("fixed"), "revised", true);
        let another_draft = written("other", Some("fixed"), "revised", true);
        let another_review = written("draft", Some("draft"), "approved", false);
        let no_answer = written("draft", None, "revised", false);
        // The same in all but one thing its second step says.
        let mut another_step = same.clone();
        another_step["trail"][1]["why"] = json!("no verdict");
        // The same in all but how much was written, and in how many
        // calls: as two replies that were not usable may be, which have
        // no text for a digest to tell apart.
        let mut another_count = same.clone();
        another_count["completion_tokens"] = json!(10);
        let mut another_call = same.clone();
        another_call["calls"] = json!(3);
        let by_replay = arm_of(
            "by replay",
            &[
                ("s/1", &same),
                ("s/2", &same),
                ("s/3", &same),
                ("s/4", &same),
                ("s/5", &same),
                ("s/6", &same),
                ("s/7", &same),
            ],
        );
        let from_scratch = arm_of(
            "from scratch",
            &[
                ("s/1", &same),
                ("s/2", &another_draft),
                ("s/3", &another_review),
                ("s/4", &no_answer),
                ("s/5", &another_step),
                ("s/6", &another_count),
                ("s/7", &another_call),
            ],
        );
        let said = pair(&by_replay, &from_scratch, 10, 1);
        assert_eq!(
            said["agreement"],
            json!({
                "tasks_that_agree": 1,
                "tasks_that_differ": 6,
                "differ_in": {
                    "answer": 2, "calls": 1, "draft": 1, "outcome": 1, "review": 1, "tokens": 1,
                    "trail": 4, "verdict": 2,
                },
                "tasks": [
                    // The solver wrote another draft, and the reviewer
                    // made the same answer of it.
                    { "task": "s/2", "in": ["draft", "trail"] },
                    // The same draft, and another review of it.
                    { "task": "s/3", "in": ["answer", "review", "verdict", "trail"] },
                    // The same draft, and no answer came of it.
                    { "task": "s/4", "in": ["outcome", "answer", "verdict", "trail"] },
                    // The same in everything but what one step says.
                    { "task": "s/5", "in": ["trail"] },
                    // And in nothing but a count.
                    { "task": "s/6", "in": ["tokens"] },
                    { "task": "s/7", "in": ["calls"] },
                ],
            })
        );
        // An arm set against itself agrees on every task.
        let itself = pair(&from_scratch, &from_scratch, 10, 1);
        assert_eq!(itself["agreement"]["tasks_that_agree"], 7);
        assert_eq!(itself["agreement"]["tasks"], json!([]));
    }
}
