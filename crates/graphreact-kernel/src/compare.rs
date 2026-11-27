//! Comparing replays: what runs came to under different changes.
//!
//! This module only reads stores. It is given the stores to compare: an
//! original recording and the branches that replayed its runs. It groups
//! runs by what was tested, which a branch's origin record states as a
//! label the caller supplied and the digest of the changeset. Branches
//! with the same label and the same changeset are repeats of one test and
//! make one group; the same label over a different changeset is a
//! different group. A store that is not a branch is the original
//! recording, in a group of its own.
//!
//! For each group it gives, across the group's runs: each measure's
//! average and range, steps, calls, how many calls ran fresh and how many
//! were reused, each counter with the reused part shown, how many runs
//! were stopped at their cap, the digest lists the runs ran under, and the
//! judge's own spread where one subject has several scores from the same
//! judge in one store.
//!
//! It also says what should make a reader doubt a group's figures: a
//! replay that was interrupted, a replay that never finished, and a group
//! in which no repeat made any call afresh, whose range then says nothing
//! about how much a result varies.
//!
//! Nothing here says whether a difference means anything. Five repeats
//! give an average and a range, not a test of significance.

use std::collections::{BTreeMap, HashSet};
use std::path::PathBuf;

use graphreact_persistence::{
    DeploymentDigest, Judge, PersistenceError, RunId, RunStatus, Score, ScoreSubject,
};

use crate::kernel::KernelError;
use crate::model::Model;
use crate::snapshot::StorePlace;

/// What a group of runs was a test of.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Tested {
    /// The original recording: a store that is not a branch.
    Original,
    /// A change: the label the caller gave the branches that tested it,
    /// and the digest of the changeset they applied. Both, so that one
    /// label used for two different changes is two groups.
    Change { label: String, changeset: [u8; 32] },
}

impl Tested {
    /// A change, by its label and the digest of its changeset.
    #[must_use]
    pub fn change(label: impl Into<String>, changeset: DeploymentDigest) -> Self {
        Self::Change {
            label: label.into(),
            changeset: changeset.0,
        }
    }

    /// The caller's label, for a change.
    #[must_use]
    pub fn label(&self) -> Option<&str> {
        match self {
            Self::Original => None,
            Self::Change { label, .. } => Some(label),
        }
    }

    /// The digest of the changeset, for a change.
    #[must_use]
    pub fn changeset(&self) -> Option<DeploymentDigest> {
        match self {
            Self::Original => None,
            Self::Change { changeset, .. } => Some(DeploymentDigest(*changeset)),
        }
    }
}

impl std::fmt::Display for Tested {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Original => f.write_str("the original recording"),
            Self::Change { label, changeset } => {
                let digest = DeploymentDigest(*changeset).hex();
                write!(f, "{label} (changeset {})", &digest[..12])
            }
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

/// How a group's calls were settled, counted over all its runs.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CallCounts {
    /// Calls that were made here: by the registered adapter or by a
    /// stand-in. Only these can differ from one repeat to the next.
    pub fresh: u64,
    /// Calls settled with a result the recording already had. Nothing was
    /// called, and every repeat gets the same result.
    pub reused: u64,
    /// Calls that were not made because the store is a branch and the
    /// adapter may change the outside world.
    pub not_made: u64,
}

impl CallCounts {
    fn add(&mut self, other: Self) {
        self.fresh += other.fresh;
        self.reused += other.reused;
        self.not_made += other.not_made;
    }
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

/// Something about a group that should make a reader doubt its figures.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Warning {
    /// No repeat in the group made any call afresh: every result it got
    /// from outside was one the recording already had. The repeats are
    /// then the same by construction, and the range across them says
    /// nothing about how much a result varies.
    EveryRepeatReused,
    /// The replay in this store was interrupted, as its log records: it
    /// gave up waiting, or a kernel found it part-way on opening the
    /// store. What it wrote is not one unbroken replay, even where it
    /// went on to finish.
    ReplayInterrupted {
        store: PathBuf,
        /// How many times the log says so.
        times: usize,
    },
    /// The replay in this store had not finished when it was read: some
    /// chosen runs were never sent, or had begun and not ended. Runs that
    /// were never sent are not in the group's figures at all.
    ReplayIncomplete {
        store: PathBuf,
        unsent: usize,
        unfinished: usize,
    },
}

impl std::fmt::Display for Warning {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::EveryRepeatReused => f.write_str(
                "no repeat made any call afresh, so the range across repeats says nothing about variance",
            ),
            Self::ReplayInterrupted { store, times } => write!(
                f,
                "the replay in {} was interrupted {times} time(s); it is not one unbroken replay",
                store.display()
            ),
            Self::ReplayIncomplete {
                store,
                unsent,
                unfinished,
            } => write!(
                f,
                "the replay in {} did not finish: {unsent} run(s) never sent, {unfinished} begun and not ended",
                store.display()
            ),
        }
    }
}

/// The runs that tested one thing, and what they came to.
#[derive(Debug, Clone, PartialEq)]
pub struct Group {
    pub tested: Tested,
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
    /// Of those, per run, the ones settled by reusing a recorded result.
    pub reused_calls: Spread,
    /// How many calls ran fresh, were reused, or were not made, over all
    /// the group's runs.
    pub call_counts: CallCounts,
    /// Each counter per run.
    pub counters: BTreeMap<String, CounterSpread>,
    pub stopped_at_cap: usize,
    pub failed: usize,
    /// Runs that had not ended when the store was read.
    pub unfinished: usize,
    pub judge_spread: Vec<JudgeSpread>,
    /// What should make a reader doubt these figures.
    pub warnings: Vec<Warning>,
}

/// What a set of stores came to, group by group. The original recording
/// comes first, then each test in the order it was first met.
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

    /// Every group whose branches carry this label. More than one means
    /// the label was used for different changesets.
    #[must_use]
    pub fn labelled(&self, label: &str) -> Vec<&Group> {
        self.groups
            .iter()
            .filter(|group| group.tested.label() == Some(label))
            .collect()
    }

    /// The group with this label, if exactly one group has it.
    #[must_use]
    pub fn one_labelled(&self, label: &str) -> Option<&Group> {
        match self.labelled(label).as_slice() {
            [only] => Some(only),
            _ => None,
        }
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
            for warning in &group.warnings {
                writeln!(f, "  warning: {warning}")?;
            }
            for (name, spread) in &group.measures {
                writeln!(f, "  measure {name}: {spread}")?;
            }
            writeln!(f, "  steps: {}", group.steps)?;
            writeln!(f, "  calls: {}", group.calls)?;
            writeln!(
                f,
                "  calls in all: {} ran fresh, {} were reused, {} were not made",
                group.call_counts.fresh, group.call_counts.reused, group.call_counts.not_made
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
    call_counts: CallCounts,
    counters: BTreeMap<String, (f64, f64)>,
    digests: Vec<DeploymentDigest>,
}

#[derive(Default)]
struct Collected {
    stores: usize,
    runs: Vec<RunFigures>,
    measures: BTreeMap<String, Vec<f64>>,
    judge_spread: Vec<JudgeSpread>,
    warnings: Vec<Warning>,
    /// Whether every store so far made no call afresh and reused at
    /// least one result.
    every_repeat_reused: bool,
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
        call_counts: CallCounts {
            // Whatever was neither reused nor held back was made here,
            // by the registered adapter or by a stand-in.
            fresh: meter
                .calls
                .saturating_sub(meter.reused_calls)
                .saturating_sub(meter.unavailable_calls),
            reused: meter.reused_calls,
            not_made: meter.unavailable_calls,
        },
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
/// Every store is read through a reader that changes nothing, as a
/// kernel reads one on starting: from its newest snapshot that can be
/// used and the records after it. So a store whose old segments are
/// archived, and even gone, can still be compared.
pub fn compare<P: Into<StorePlace>>(
    stores: impl IntoIterator<Item = P>,
) -> Result<Comparison, CompareError> {
    let mut read = Vec::new();
    for store in stores {
        let place: StorePlace = store.into();
        let reader = place.reader()?;
        let model = crate::snapshot::load(&reader)?.model;
        read.push((place.root.clone(), reader.deployment_id().clone(), model));
    }

    let mut order: Vec<Tested> = Vec::new();
    let mut collected: BTreeMap<Tested, Collected> = BTreeMap::new();
    for (root, store, model) in &read {
        let (tested, chosen): (Tested, Vec<RunId>) = match model.origin() {
            Some(origin) => (
                Tested::change(origin.label.clone(), origin.changeset_digest),
                origin.chosen.clone(),
            ),
            None => {
                // The runs that the given branches of this store chose.
                let mut chosen: Vec<RunId> = Vec::new();
                for (_, _, other) in &read {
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
                (Tested::Original, chosen)
            }
        };
        // Only runs that began here: a chosen run a replay never got to
        // send has no record in the branch.
        let runs: Vec<RunId> = chosen
            .iter()
            .filter(|run| model.run_status(run).is_some())
            .cloned()
            .collect();
        let run_set: HashSet<RunId> = runs.iter().cloned().collect();
        let run_figures: Vec<RunFigures> = runs.iter().map(|run| figures(model, run)).collect();

        if !order.contains(&tested) {
            order.push(tested.clone());
        }
        let is_branch = model.is_branch();
        let group = collected.entry(tested).or_insert_with(|| Collected {
            every_repeat_reused: true,
            ..Collected::default()
        });
        group.stores += 1;

        // A repeat that made no call afresh, and reused at least one
        // result, cannot differ from another such repeat.
        let mut of_this_store = CallCounts::default();
        for run in &run_figures {
            of_this_store.add(run.call_counts);
        }
        group.every_repeat_reused &=
            is_branch && of_this_store.fresh == 0 && of_this_store.reused > 0;

        if is_branch {
            // What the log itself says about the replay, and what can be
            // seen of it: runs never sent, and runs not ended.
            let times = model.replay_interruptions().len();
            if times > 0 {
                group.warnings.push(Warning::ReplayInterrupted {
                    store: root.clone(),
                    times,
                });
            }
            let unsent = chosen.len() - runs.len();
            let unfinished = run_figures
                .iter()
                .filter(|run| !run.status.is_some_and(RunStatus::is_terminal))
                .count();
            if unsent > 0 || unfinished > 0 {
                group.warnings.push(Warning::ReplayIncomplete {
                    store: root.clone(),
                    unsent,
                    unfinished,
                });
            }
        }

        group.runs.extend(run_figures);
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

    // The original recording first, then each test as first met.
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
    let mut call_counts = CallCounts::default();
    for run in &group.runs {
        if !digest_lists.contains(&run.digests) {
            digest_lists.push(run.digests.clone());
        }
        call_counts.add(run.call_counts);
    }
    let ended_as = |status: RunStatus| {
        group
            .runs
            .iter()
            .filter(|run| run.status == Some(status))
            .count()
    };
    // The warning about the group as a whole comes before those about
    // single stores.
    let mut warnings = Vec::new();
    if group.every_repeat_reused && !group.runs.is_empty() {
        warnings.push(Warning::EveryRepeatReused);
    }
    warnings.extend(group.warnings.iter().cloned());
    Group {
        tested,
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
        call_counts,
        counters,
        stopped_at_cap: ended_as(RunStatus::StoppedAtCap),
        failed: ended_as(RunStatus::Failed),
        unfinished: group
            .runs
            .iter()
            .filter(|run| !run.status.is_some_and(RunStatus::is_terminal))
            .count(),
        judge_spread: group.judge_spread,
        warnings,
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

    #[test]
    fn one_label_over_two_changesets_is_two_things_tested() {
        let (one, two) = (DeploymentDigest::of(b"one"), DeploymentDigest::of(b"two"));
        assert_ne!(Tested::change("a try", one), Tested::change("a try", two));
        assert_eq!(Tested::change("a try", one), Tested::change("a try", one));
        assert_ne!(Tested::change("a try", one), Tested::change("another", one));
        assert_eq!(Tested::change("a try", one).label(), Some("a try"));
        assert_eq!(Tested::change("a try", two).changeset(), Some(two));
        assert_eq!(Tested::Original.label(), None);
        assert_eq!(Tested::Original.changeset(), None);
        assert!(Tested::change("a try", one)
            .to_string()
            .starts_with("a try (changeset "));
    }
}
