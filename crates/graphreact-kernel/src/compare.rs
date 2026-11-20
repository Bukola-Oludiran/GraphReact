//! Comparing replays: what runs came to under different changes.
//!
//! This module only reads stores. It is given the stores to compare: an
//! original recording and the branches that replayed its runs. It groups
//! runs by what was tested, which a branch's origin record states as a
//! label the caller supplied and the digest of the changeset. Branches
//! with the same label are repeats of one test and make one group. A
//! store that is not a branch is the original recording, in a group of
//! its own.
//!
//! For each group it gives, across the group's runs: each measure's
//! average and range, steps, calls, each counter with the reused part
//! shown, how many runs were stopped at their cap, the digest lists the
//! runs ran under, and the judge's own spread where one subject has
//! several scores from the same judge in one store.
//!
//! Nothing here says whether a difference means anything. Five repeats
//! give an average and a range, not a test of significance.

use std::collections::{BTreeMap, HashSet};
use std::path::Path;

use graphreact_persistence::{
    DeploymentDigest, Judge, PersistenceError, RunId, RunStatus, Score, ScoreSubject, StoreReader,
};

use crate::kernel::{read_model_from, KernelError};
use crate::model::Model;

/// What a group of runs was a test of.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Tested {
    /// The original recording: a store that is not a branch.
    Original,
    /// A change, by the label the caller gave the branches that tested it.
    Change { label: String },
}

impl std::fmt::Display for Tested {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Original => f.write_str("the original recording"),
            Self::Change { label } => write!(f, "{label}"),
        }
    }
}

/// The average and the range of one figure across a group.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spread {
    /// How many values went into it.
    pub count: usize,
    pub average: f64,
    pub least: f64,
    pub most: f64,
}

impl Spread {
    fn of(values: &[f64]) -> Self {
        if values.is_empty() {
            return Self {
                count: 0,
                average: 0.0,
                least: 0.0,
                most: 0.0,
            };
        }
        #[allow(clippy::cast_precision_loss)]
        let count = values.len() as f64;
        Self {
            count: values.len(),
            average: values.iter().sum::<f64>() / count,
            least: values.iter().copied().fold(f64::INFINITY, f64::min),
            most: values.iter().copied().fold(f64::NEG_INFINITY, f64::max),
        }
    }
}

impl std::fmt::Display for Spread {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{:.3} ({:.3} to {:.3}, n={})",
            self.average, self.least, self.most, self.count
        )
    }
}

/// One counter across a group's runs: what each run counted in all, and
/// how much of that came with reused results.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CounterSpread {
    pub total: Spread,
    pub reused: Spread,
}

/// One judge's scores of one subject, where it scored it more than once
/// in one store: how far apart they were.
#[derive(Debug, Clone, PartialEq)]
pub struct JudgeSpread {
    pub subject: ScoreSubject,
    pub judge: Judge,
    pub measure: String,
    /// How many times the judge scored the subject on this measure.
    pub count: usize,
    pub least: f64,
    pub most: f64,
}

/// The runs that tested one thing, and what they came to.
#[derive(Debug, Clone, PartialEq)]
pub struct Group {
    pub tested: Tested,
    /// The digests of the changesets tested under this label. More than
    /// one means the label was used for different changes.
    pub changesets: Vec<DeploymentDigest>,
    /// How many stores the group's runs came from: the repeats.
    pub stores: usize,
    pub runs: usize,
    /// The distinct lists of structure digests the runs ran under.
    pub digest_lists: Vec<Vec<DeploymentDigest>>,
    /// Each measure across every score of the group's runs and of their
    /// messages. A yes counts as one and a no as nought.
    pub measures: BTreeMap<String, Spread>,
    /// Steps per run.
    pub steps: Spread,
    /// Calls per run: every effect dispatch, however it was settled.
    pub calls: Spread,
    /// Of those, the ones settled by reusing a recorded result.
    pub reused_calls: Spread,
    /// Each counter per run.
    pub counters: BTreeMap<String, CounterSpread>,
    pub stopped_at_cap: usize,
    pub failed: usize,
    /// Runs that had not ended when the store was read.
    pub unfinished: usize,
    pub judge_spread: Vec<JudgeSpread>,
}

/// What a set of stores came to, group by group. The original recording
/// comes first, then each label in the order it was first met.
#[derive(Debug, Clone, PartialEq)]
pub struct Comparison {
    pub groups: Vec<Group>,
}

impl Comparison {
    /// The group for the original recording.
    #[must_use]
    pub fn original(&self) -> Option<&Group> {
        self.groups
            .iter()
            .find(|group| group.tested == Tested::Original)
    }

    /// The group of branches that share a label.
    #[must_use]
    pub fn labelled(&self, label: &str) -> Option<&Group> {
        self.groups.iter().find(
            |group| matches!(&group.tested, Tested::Change { label: found } if found == label),
        )
    }
}

impl std::fmt::Display for Comparison {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        for group in &self.groups {
            writeln!(
                f,
                "{}: {} run(s) from {} store(s)",
                group.tested, group.runs, group.stores
            )?;
            for (name, spread) in &group.measures {
                writeln!(f, "  measure {name}: {spread}")?;
            }
            writeln!(f, "  steps: {}", group.steps)?;
            writeln!(
                f,
                "  calls: {} of which reused {}",
                group.calls, group.reused_calls
            )?;
            for (name, counter) in &group.counters {
                writeln!(
                    f,
                    "  counter {name}: {} of which reused {}",
                    counter.total, counter.reused
                )?;
            }
            writeln!(
                f,
                "  stopped at the cap: {}, failed: {}, unfinished: {}",
                group.stopped_at_cap, group.failed, group.unfinished
            )?;
            for list in &group.digest_lists {
                let digests: Vec<String> = list
                    .iter()
                    .map(|digest| digest.hex()[..12].to_owned())
                    .collect();
                writeln!(f, "  ran under: {}", digests.join(" then "))?;
            }
            for spread in &group.judge_spread {
                writeln!(
                    f,
                    "  judge's own spread on {} of {}: {:.3} to {:.3} over {} scores",
                    spread.measure, spread.subject, spread.least, spread.most, spread.count
                )?;
            }
        }
        Ok(())
    }
}

#[derive(Debug, thiserror::Error)]
pub enum CompareError {
    #[error(transparent)]
    Kernel(#[from] KernelError),
    #[error(transparent)]
    Persistence(#[from] PersistenceError),
}

/// What one run came to, taken from its store.
struct RunFigures {
    status: Option<RunStatus>,
    steps: f64,
    calls: f64,
    reused_calls: f64,
    counters: BTreeMap<String, (f64, f64)>,
    digests: Vec<DeploymentDigest>,
}

#[derive(Default)]
struct Collected {
    changesets: Vec<DeploymentDigest>,
    stores: usize,
    runs: Vec<RunFigures>,
    measures: BTreeMap<String, Vec<f64>>,
    judge_spread: Vec<JudgeSpread>,
}

#[allow(clippy::cast_precision_loss)]
fn as_figure(count: u64) -> f64 {
    count as f64
}

fn figures(model: &Model, run: &RunId) -> RunFigures {
    let meter = model.run_meter(run).cloned().unwrap_or_default();
    RunFigures {
        status: model.run_status(run),
        steps: as_figure(model.run_steps(run).map_or(0, |steps| steps.steps)),
        calls: as_figure(meter.calls),
        reused_calls: as_figure(meter.reused_calls),
        counters: meter
            .counters
            .iter()
            .map(|(name, total)| {
                let reused = meter.reused_counters.get(name).copied().unwrap_or(0);
                (name.clone(), (as_figure(*total), as_figure(reused)))
            })
            .collect(),
        digests: model
            .ran_under(&ScoreSubject::Run(run.clone()))
            .unwrap_or_default(),
    }
}

/// The scores in a store that are about one of `runs`, or about a message
/// of one of them.
fn scores_of<'a>(model: &'a Model, runs: &'a HashSet<RunId>) -> impl Iterator<Item = &'a Score> {
    model.scores().iter().filter(move |score| {
        let run = match &score.subject {
            ScoreSubject::Run(run) => Some(run),
            ScoreSubject::Message(message) => model.run_of_message(message),
        };
        run.is_some_and(|run| runs.contains(run))
    })
}

/// Where one judge scored one subject more than once in this store, how
/// far apart its scores were on each measure.
fn judge_spread(model: &Model, runs: &HashSet<RunId>) -> Vec<JudgeSpread> {
    let mut by_subject_and_judge: BTreeMap<(&ScoreSubject, &Judge), Vec<&Score>> = BTreeMap::new();
    for score in scores_of(model, runs) {
        by_subject_and_judge
            .entry((&score.subject, &score.judge))
            .or_default()
            .push(score);
    }
    let mut spread = Vec::new();
    for ((subject, judge), scores) in by_subject_and_judge {
        let mut by_measure: BTreeMap<&String, Vec<f64>> = BTreeMap::new();
        for score in scores {
            for (name, measure) in &score.measures {
                by_measure
                    .entry(name)
                    .or_default()
                    .push(measure.as_number());
            }
        }
        for (measure, values) in by_measure {
            if values.len() < 2 {
                continue;
            }
            let of = Spread::of(&values);
            spread.push(JudgeSpread {
                subject: subject.clone(),
                judge: judge.clone(),
                measure: measure.clone(),
                count: of.count,
                least: of.least,
                most: of.most,
            });
        }
    }
    spread
}

/// Compare the runs in a set of stores, group by group.
///
/// Give it the original recording and the branches that replayed its
/// runs, in any order. From a branch it takes the runs the branch
/// replayed. From a store that is not a branch it takes the runs those
/// branches chose from it, so that like is compared with like, or every
/// run it holds if none of the given branches was taken from it.
///
/// Every store is read through a reader that changes nothing.
pub fn compare<P: AsRef<Path>>(
    stores: impl IntoIterator<Item = P>,
) -> Result<Comparison, CompareError> {
    let mut read = Vec::new();
    for root in stores {
        let reader = StoreReader::open(root.as_ref())?;
        let log = reader.read_log()?;
        let model = read_model_from(&reader, &log.records)?;
        read.push((reader.deployment_id().clone(), model));
    }

    let mut order: Vec<Tested> = Vec::new();
    let mut collected: BTreeMap<Tested, Collected> = BTreeMap::new();
    for (store, model) in &read {
        let (tested, changeset, runs): (Tested, Option<DeploymentDigest>, Vec<RunId>) =
            match model.origin() {
                Some(origin) => (
                    Tested::Change {
                        label: origin.label.clone(),
                    },
                    Some(origin.changeset_digest),
                    origin.chosen.clone(),
                ),
                None => {
                    // The runs that the given branches of this store chose.
                    let mut chosen: Vec<RunId> = Vec::new();
                    for (_, other) in &read {
                        let Some(origin) = other.origin().filter(|origin| origin.parent == *store)
                        else {
                            continue;
                        };
                        for run in &origin.chosen {
                            if !chosen.contains(run) {
                                chosen.push(run.clone());
                            }
                        }
                    }
                    if chosen.is_empty() {
                        chosen = model.known_runs().to_vec();
                    }
                    (Tested::Original, None, chosen)
                }
            };
        // Only runs that began here: a chosen run a replay never got to
        // send has no record in the branch.
        let runs: Vec<RunId> = runs
            .into_iter()
            .filter(|run| model.run_status(run).is_some())
            .collect();
        let run_set: HashSet<RunId> = runs.iter().cloned().collect();

        if !order.contains(&tested) {
            order.push(tested.clone());
        }
        let group = collected.entry(tested).or_default();
        group.stores += 1;
        if let Some(digest) = changeset {
            if !group.changesets.contains(&digest) {
                group.changesets.push(digest);
            }
        }
        group
            .runs
            .extend(runs.iter().map(|run| figures(model, run)));
        for score in scores_of(model, &run_set) {
            for (name, measure) in &score.measures {
                group
                    .measures
                    .entry(name.clone())
                    .or_default()
                    .push(measure.as_number());
            }
        }
        group.judge_spread.extend(judge_spread(model, &run_set));
    }

    // The original recording first, then each label as first met.
    order.sort_by_key(|tested| *tested != Tested::Original);
    let groups = order
        .into_iter()
        .filter_map(|tested| {
            let group = collected.remove(&tested)?;
            Some(summarise(tested, group))
        })
        .collect();
    Ok(Comparison { groups })
}

fn summarise(tested: Tested, group: Collected) -> Group {
    let across = |figure: fn(&RunFigures) -> f64| -> Spread {
        Spread::of(&group.runs.iter().map(figure).collect::<Vec<_>>())
    };
    let mut names: Vec<&String> = group
        .runs
        .iter()
        .flat_map(|run| run.counters.keys())
        .collect();
    names.sort();
    names.dedup();
    let counters = names
        .into_iter()
        .map(|name| {
            // A run that never counted this counts as nought.
            let per_run: Vec<(f64, f64)> = group
                .runs
                .iter()
                .map(|run| run.counters.get(name).copied().unwrap_or((0.0, 0.0)))
                .collect();
            let total: Vec<f64> = per_run.iter().map(|(total, _)| *total).collect();
            let reused: Vec<f64> = per_run.iter().map(|(_, reused)| *reused).collect();
            (
                name.clone(),
                CounterSpread {
                    total: Spread::of(&total),
                    reused: Spread::of(&reused),
                },
            )
        })
        .collect();
    let mut digest_lists: Vec<Vec<DeploymentDigest>> = Vec::new();
    for run in &group.runs {
        if !digest_lists.contains(&run.digests) {
            digest_lists.push(run.digests.clone());
        }
    }
    let ended_as = |status: RunStatus| {
        group
            .runs
            .iter()
            .filter(|run| run.status == Some(status))
            .count()
    };
    Group {
        tested,
        changesets: group.changesets.clone(),
        stores: group.stores,
        runs: group.runs.len(),
        digest_lists,
        measures: group
            .measures
            .iter()
            .map(|(name, values)| (name.clone(), Spread::of(values)))
            .collect(),
        steps: across(|run| run.steps),
        calls: across(|run| run.calls),
        reused_calls: across(|run| run.reused_calls),
        counters,
        stopped_at_cap: ended_as(RunStatus::StoppedAtCap),
        failed: ended_as(RunStatus::Failed),
        unfinished: group
            .runs
            .iter()
            .filter(|run| !run.status.is_some_and(RunStatus::is_terminal))
            .count(),
        judge_spread: group.judge_spread,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_spread_is_the_average_and_the_range() {
        let spread = Spread::of(&[0.7, 0.8, 0.9, 0.8, 0.7]);
        assert_eq!(spread.count, 5);
        assert!((spread.average - 0.78).abs() < 1e-9);
        assert!((spread.least - 0.7).abs() < 1e-9);
        assert!((spread.most - 0.9).abs() < 1e-9);
        // Of nothing, it is nothing, and says how many that was.
        assert_eq!(Spread::of(&[]).count, 0);
        assert!(spread
            .to_string()
            .starts_with("0.780 (0.700 to 0.900, n=5)"));
    }
}
