//! Judging a store's recorded answers again, under another set's
//! checkers.
//!
//! An experiment's stores hold each task as it was put, the answer that
//! came of it, and the judge's score. A set of tasks may have another
//! beside it that asks the same of a model and checks the answer
//! otherwise: the same prompts under other tests. This puts each
//! recorded answer to the checker of the task of the same name in that
//! other set, and sets what comes of it beside the score the store
//! holds.
//!
//! No model is called, and none could be: nothing here opens a kernel,
//! builds a node or holds an adapter. The stores are read through a
//! reader, which cannot write, so an experiment's stores are after a
//! judging what they were before it.
//!
//! What is judged is kept in the judging's own directory. There is a
//! line for each check, written as the check is made, so that a second
//! run finds its place and checks nothing twice. The results and the
//! manifest are worked out from those lines and the stores, and hold
//! nothing read off the clock: a second run of a finished judging runs
//! no container and writes the same bytes.
//!
//! An answer was written to a prompt. It is put to another set's task
//! only if that task's prompt is, byte for byte, the prompt the store
//! says was sent.

use std::collections::{BTreeMap, BTreeSet};
use std::io::Write as _;
use std::path::{Path, PathBuf};

use graphreact_persistence::{Judge, Measure, RunId, RuntimeRecordV1, Score, ScoreSubject};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

use crate::chat::{ChatRequest, ModelIdentity};
use crate::judge::{CodeJudge, Verdict, JUDGE_LABEL, PASSED};
use crate::model::MODEL;
use crate::outcome::Outcome;
use crate::runner::{
    code_version, hex, io, outcome_of, prompt_of, read_json, set_and_own, shown, tokens_of,
    write_whole, Read, RunError, MANIFEST, RESULTS, SETUP,
};
use crate::task::{Task, TaskSet};

/// The file of checks made, one to a line, in the judging's directory.
pub const CHECKS: &str = "checks.jsonl";

/// How much of what a checker said is kept with a check.
const SAID: usize = 200;

/// A set whose tasks the stores hold, and the set whose checkers their
/// answers are put to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Under {
    /// The set as the stores name it: the part of a task's name before
    /// the stroke.
    pub recorded: String,
    /// The directory of the other set.
    pub under: PathBuf,
}

/// A judging again, as the host states it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RejudgePlan {
    pub name: String,
    /// The experiment whose stores are read, by its plan's name.
    pub of: String,
    /// The label the stores' own scores are under: the verdict that
    /// each new one is set beside.
    pub recorded_judge: String,
    pub sets: Vec<Under>,
}

impl RejudgePlan {
    /// Read a plan from a JSON file. A set named by a path that does
    /// not start at the root is looked for beside the file.
    pub fn load(path: &Path) -> Result<Self, RunError> {
        let bytes = std::fs::read(path).map_err(io(path))?;
        let mut plan: Self = serde_json::from_slice(&bytes).map_err(|error| {
            RunError::Plan(format!(
                "`{}` is not a plan for judging again: {error}",
                path.display()
            ))
        })?;
        let beside = path.parent().unwrap_or(Path::new("."));
        for set in &mut plan.sets {
            if set.under.is_relative() {
                set.under = beside.join(&set.under);
            }
        }
        Ok(plan)
    }
}

/// What a run of a judging did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RejudgeReport {
    pub results: PathBuf,
    pub manifest: PathBuf,
    /// How many answers this run put to a checker.
    pub checked: usize,
    /// The stores that were read, in order.
    pub stores: Vec<String>,
}

/// One check that was made: an answer in a store, put to a task of the
/// other set. It holds what the judge's verdict does, four true/falses
/// among it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[allow(clippy::struct_excessive_bools)]
pub struct Checked {
    pub store: String,
    /// The task as the store names it.
    pub task: String,
    /// The task whose checker the answer was put to, and that task's
    /// digest.
    pub under: String,
    pub under_digest: String,
    /// The SHA-256 of the answer.
    pub answer: String,
    pub passed: bool,
    pub reached_the_end: bool,
    pub timed_out: bool,
    pub out_of_memory: bool,
    pub exit_code: i64,
    /// The last line the checker printed, where the answer did not
    /// pass.
    pub said: String,
}

impl Checked {
    /// Whether this is a check of that answer under that task as it now
    /// stands. A task whose checker has changed, and an answer that is
    /// another, are checked again.
    fn is_of(&self, task: &Task, answer: &str) -> bool {
        self.under == task.name && self.under_digest == task.digest && self.answer == answer
    }
}

/// The SHA-256 of an answer's text.
#[must_use]
pub fn answer_digest(text: &str) -> String {
    hex(&Sha256::digest(text.as_bytes()))
}

/// The last line a checker printed, where the answer did not pass. A
/// line of thirty-two hex digits is a marker and says nothing.
fn said_by(verdict: &Verdict) -> String {
    if verdict.passed {
        return String::new();
    }
    let a_marker = |line: &str| line.len() == 32 && line.bytes().all(|b| b.is_ascii_hexdigit());
    verdict
        .stdout
        .lines()
        .map(str::trim)
        .rfind(|line| !line.is_empty() && !a_marker(line))
        .unwrap_or_default()
        .chars()
        .take(SAID)
        .collect()
}

/// The checks a file holds, by store and task. A later line for the
/// same store and task takes the place of an earlier one. Gives too
/// whether any line of the file is no check, as the last is when a
/// kill has cut it short.
fn checks_in(text: &str) -> (BTreeMap<(String, String), Checked>, bool) {
    let mut checks = BTreeMap::new();
    let mut not_whole = false;
    for line in text.lines().filter(|line| !line.trim().is_empty()) {
        match serde_json::from_str::<Checked>(line) {
            Ok(check) => {
                checks.insert((check.store.clone(), check.task.clone()), check);
            }
            Err(_) => not_whole = true,
        }
    }
    (checks, not_whole)
}

/// The model a store's tasks were put to: the one its first call names.
fn model_of(log: &[RuntimeRecordV1]) -> Option<ModelIdentity> {
    log.iter()
        .filter_map(|record| match record {
            RuntimeRecordV1::ActivationCommitted(commit) => Some(commit),
            _ => None,
        })
        .flat_map(|commit| &commit.effect_intents)
        .filter(|intent| intent.adapter == MODEL)
        .find_map(|intent| ChatRequest::from_input(&intent.input).ok())
        .map(|request| request.model().clone())
}

/// The score a store holds for a run under one label of the host's.
fn score_under<'a>(scores: &'a [Score], run: &RunId, label: &str) -> Option<&'a Score> {
    scores.iter().find(|score| {
        score.subject == ScoreSubject::Run(run.clone())
            && matches!(&score.judge, Judge::Host { label: under } if under == label)
    })
}

/// What was read of this machine and of the code when checks were first
/// made, kept so that a second run need ask nothing again.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
struct Looked {
    code: Vec<Value>,
    judge: Option<Value>,
    images: BTreeMap<String, String>,
}

/// How one task of a store stands.
enum Standing<'a> {
    /// The store has no score for it under the label the plan names.
    /// A run that has not ended has none: a run is scored once it has.
    NoRecordedScore,
    /// The other set has no task of its name.
    NotInTheOtherSet,
    /// The other set's task of its name has another prompt.
    AnotherPrompt,
    /// It can be judged again.
    Compared {
        task: &'a Task,
        image: &'a str,
        outcome: Outcome,
        passed_recorded: bool,
    },
}

/// One set's sums for one store.
#[derive(Default)]
struct Tally {
    /// The tasks of the set that the store holds.
    recorded: u64,
    no_recorded_score: Vec<String>,
    not_in_the_other_set: Vec<String>,
    another_prompt: Vec<String>,
    /// The tasks compared: finished, in both sets, under one prompt.
    compared: u64,
    usable: u64,
    passed_recorded: u64,
    passed_under: u64,
    recorded_and_not_under: Vec<String>,
    under_and_not_recorded: Vec<String>,
    timed_out: u64,
    out_of_memory: u64,
    /// The tasks the store's own judge passed, of all it scored: what
    /// the experiment's own results say.
    passed_recorded_of_all: u64,
    scored: u64,
}

#[allow(clippy::cast_precision_loss)]
fn share(count: u64, of: u64) -> Value {
    if of == 0 {
        Value::Null
    } else {
        json!(count as f64 / of as f64)
    }
}

impl Tally {
    /// Count one task that is compared: whether its answer could be
    /// used, what the store's own judge said of it, and the check made
    /// of it now. An answer that could not be used was put to no
    /// checker, then or now, and has none.
    fn count(&mut self, task: &str, usable: bool, passed_recorded: bool, check: Option<&Checked>) {
        let passed_under = check.is_some_and(|check| check.passed);
        self.compared += 1;
        self.usable += u64::from(usable);
        self.passed_recorded += u64::from(passed_recorded);
        self.passed_under += u64::from(passed_under);
        self.timed_out += u64::from(check.is_some_and(|check| check.timed_out));
        self.out_of_memory += u64::from(check.is_some_and(|check| check.out_of_memory));
        if passed_recorded && !passed_under {
            self.recorded_and_not_under.push(task.to_owned());
        }
        if passed_under && !passed_recorded {
            self.under_and_not_recorded.push(task.to_owned());
        }
    }

    /// Add another set's sums to these.
    fn add(&mut self, other: &Self) {
        self.recorded += other.recorded;
        self.no_recorded_score
            .extend(other.no_recorded_score.iter().cloned());
        self.not_in_the_other_set
            .extend(other.not_in_the_other_set.iter().cloned());
        self.another_prompt
            .extend(other.another_prompt.iter().cloned());
        self.compared += other.compared;
        self.usable += other.usable;
        self.passed_recorded += other.passed_recorded;
        self.passed_under += other.passed_under;
        self.recorded_and_not_under
            .extend(other.recorded_and_not_under.iter().cloned());
        self.under_and_not_recorded
            .extend(other.under_and_not_recorded.iter().cloned());
        self.timed_out += other.timed_out;
        self.out_of_memory += other.out_of_memory;
        self.passed_recorded_of_all += other.passed_recorded_of_all;
        self.scored += other.scored;
    }

    fn value(&self) -> Value {
        json!({
            "tasks_recorded": self.recorded,
            "left_out": {
                "no_recorded_score": self.no_recorded_score,
                "not_in_the_other_set": self.not_in_the_other_set,
                "another_prompt": self.another_prompt,
            },
            // Every figure below is over the tasks compared, and no
            // others: the recorded verdicts too.
            "tasks_compared": self.compared,
            "usable": self.usable,
            "passed_recorded": self.passed_recorded,
            "passed_recorded_rate": share(self.passed_recorded, self.compared),
            "passed_under": self.passed_under,
            "passed_under_rate": share(self.passed_under, self.compared),
            "passed_recorded_and_not_under": self.recorded_and_not_under,
            "passed_under_and_not_recorded": self.under_and_not_recorded,
            "timed_out_under": self.timed_out,
            "out_of_memory_under": self.out_of_memory,
            // And the recorded verdicts over every task the store's
            // own judge scored, compared or not.
            "recorded_over_all_it_scored": {
                "tasks": self.scored,
                "passed": self.passed_recorded_of_all,
                "rate": share(self.passed_recorded_of_all, self.scored),
            },
        })
    }
}

/// The other sets, as loaded: each with the set of the stores it
/// stands beside.
struct Others {
    sets: Vec<(String, TaskSet)>,
}

impl Others {
    fn load(plan: &RejudgePlan) -> Result<Self, RunError> {
        if plan.sets.is_empty() {
            return Err(RunError::Plan("it names no set to judge under".into()));
        }
        let mut seen = BTreeSet::new();
        let mut sets = Vec::new();
        for set in &plan.sets {
            if !seen.insert(set.recorded.as_str()) {
                return Err(RunError::Plan(format!(
                    "it names two sets to judge `{}` under",
                    set.recorded
                )));
            }
            sets.push((set.recorded.clone(), TaskSet::load(&set.under)?));
        }
        Ok(Self { sets })
    }

    /// The other set for a set of the stores, if the plan names one.
    fn beside(&self, recorded: &str) -> Option<&TaskSet> {
        self.sets
            .iter()
            .find(|(name, _)| name == recorded)
            .map(|(_, set)| set)
    }
}

/// The task of a set with this name of its own.
fn task_named<'a>(set: &'a TaskSet, own: &str) -> Option<&'a Task> {
    set.tasks
        .iter()
        .find(|task| set_and_own(&task.name).1 == own)
}

/// How a task of a store stands against the other set.
fn standing<'a>(
    read: &Read,
    run: &RunId,
    own: &str,
    other: &'a TaskSet,
    recorded_judge: &str,
) -> Standing<'a> {
    let Some(score) = score_under(read.model.scores(), run, recorded_judge) else {
        return Standing::NoRecordedScore;
    };
    let Some(task) = task_named(other, own) else {
        return Standing::NotInTheOtherSet;
    };
    if prompt_of(&read.log, run) != Some(task.prompt.as_str()) {
        return Standing::AnotherPrompt;
    }
    Standing::Compared {
        task,
        image: &other.image,
        outcome: outcome_of(read, run),
        passed_recorded: score.measures.get(PASSED) == Some(&Measure::YesNo(true)),
    }
}

/// The one that judges again.
#[derive(Debug, Clone)]
pub struct Rejudger {
    plan: RejudgePlan,
    out: PathBuf,
    stores: PathBuf,
    judge: CodeJudge,
}

impl Rejudger {
    /// One that reads the stores in `stores`, a directory with a store
    /// in each directory under it, and writes its files under `out`.
    #[must_use]
    pub fn new(plan: RejudgePlan, out: impl Into<PathBuf>, stores: impl Into<PathBuf>) -> Self {
        Self {
            plan,
            out: out.into(),
            stores: stores.into(),
            judge: CodeJudge::new(),
        }
    }

    /// Judge with this judge, in place of one that calls `docker`.
    #[must_use]
    pub fn with_judge(mut self, judge: CodeJudge) -> Self {
        self.judge = judge;
        self
    }

    /// The stores in the directory, by name, in order.
    fn read_stores(&self) -> Result<Vec<(String, Read)>, RunError> {
        let mut names: Vec<String> = std::fs::read_dir(&self.stores)
            .map_err(io(&self.stores))?
            .filter_map(Result::ok)
            .filter(|entry| entry.path().is_dir())
            .filter_map(|entry| entry.file_name().into_string().ok())
            .collect();
        names.sort();
        let mut stores = Vec::new();
        for name in names {
            if let Some(read) = Read::of(&self.stores.join(&name))? {
                stores.push((name, read));
            }
        }
        if stores.is_empty() {
            return Err(RunError::Plan(format!(
                "`{}` holds no store",
                self.stores.display()
            )));
        }
        Ok(stores)
    }

    /// The checks already made, with the file put right if a kill left
    /// its last line cut short, or without its end.
    fn checks_made(&self) -> Result<BTreeMap<(String, String), Checked>, RunError> {
        let path = self.out.join(CHECKS);
        let text = match std::fs::read_to_string(&path) {
            Ok(text) => text,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => String::new(),
            Err(error) => return Err(io(&path)(error)),
        };
        let (checks, not_whole) = checks_in(&text);
        if not_whole || (!text.is_empty() && !text.ends_with('\n')) {
            // Keep every whole line, in order, and drop what is not one.
            let whole: String = text
                .lines()
                .filter(|line| serde_json::from_str::<Checked>(line).is_ok())
                .fold(String::new(), |mut whole, line| {
                    whole.push_str(line);
                    whole.push('\n');
                    whole
                });
            let beside = path.with_extension("writing");
            std::fs::write(&beside, whole).map_err(io(&beside))?;
            std::fs::rename(&beside, &path).map_err(io(&path))?;
        }
        Ok(checks)
    }

    /// Read what this code is and what the judge runs in, once, before
    /// the first check of a run.
    fn look(&self, looked: &mut Looked, others: &Others) -> Result<(), RunError> {
        let code = code_version();
        if looked.code.last() != Some(&code) {
            looked.code.push(code);
        }
        let version = self.judge.ready()?;
        looked.judge = Some(json!({ "runtime": "docker", "version": version }));
        for (_, set) in &others.sets {
            looked
                .images
                .insert(set.image.clone(), self.judge.image_id(&set.image)?);
        }
        write_whole(
            &self.out.join(SETUP),
            &serde_json::to_value(&*looked).expect("valid JSON"),
        )
    }

    /// Judge again what has not been, and write the results and the
    /// manifest.
    pub fn run(&self) -> Result<RejudgeReport, RunError> {
        let others = Others::load(&self.plan)?;
        let stores = self.read_stores()?;
        std::fs::create_dir_all(&self.out).map_err(io(&self.out))?;
        let mut checks = self.checks_made()?;
        let mut looked: Looked = read_json(&self.out.join(SETUP))?.unwrap_or_default();
        let mut have_looked = false;
        let mut checked = 0;

        let path = self.out.join(CHECKS);
        for (name, read) in &stores {
            for (task, run) in read.runs() {
                let (set, own) = set_and_own(&task);
                let Some(other) = others.beside(set) else {
                    continue;
                };
                let Standing::Compared {
                    task: under,
                    image,
                    outcome: Outcome::Answer { text },
                    ..
                } = standing(read, &run, own, other, &self.plan.recorded_judge)
                else {
                    continue;
                };
                let answer = answer_digest(&text);
                let key = (name.clone(), task.clone());
                if checks
                    .get(&key)
                    .is_some_and(|check| check.is_of(under, &answer))
                {
                    continue;
                }
                if !have_looked {
                    self.look(&mut looked, &others)?;
                    have_looked = true;
                }
                let verdict = self.judge.check(image, under, &text)?;
                let check = Checked {
                    store: name.clone(),
                    task: task.clone(),
                    under: under.name.clone(),
                    under_digest: under.digest.clone(),
                    answer,
                    passed: verdict.passed,
                    reached_the_end: verdict.reached_the_end,
                    timed_out: verdict.timed_out,
                    out_of_memory: verdict.out_of_memory,
                    exit_code: verdict.exit_code,
                    said: said_by(&verdict),
                };
                let mut line = serde_json::to_string(&check).expect("valid JSON");
                line.push('\n');
                std::fs::OpenOptions::new()
                    .create(true)
                    .append(true)
                    .open(&path)
                    .and_then(|mut file| file.write_all(line.as_bytes()))
                    .map_err(io(&path))?;
                checks.insert(key, check);
                checked += 1;
            }
        }

        let results = self.out.join(RESULTS);
        let manifest = self.out.join(MANIFEST);
        write_whole(&results, &self.results(&stores, &others, &checks))?;
        write_whole(&manifest, &self.manifest(&stores, &others, &looked))?;
        Ok(RejudgeReport {
            results,
            manifest,
            checked,
            stores: stores.into_iter().map(|(name, _)| name).collect(),
        })
    }

    /// The results, worked out from the stores and the checks made.
    fn results(
        &self,
        stores: &[(String, Read)],
        others: &Others,
        checks: &BTreeMap<(String, String), Checked>,
    ) -> Value {
        let mut listed = Vec::new();
        for (name, read) in stores {
            let mut by_set: BTreeMap<String, Tally> = BTreeMap::new();
            let mut tasks = Vec::new();
            for (task, run) in read.runs() {
                let (set, own) = set_and_own(&task);
                let Some(other) = others.beside(set) else {
                    continue;
                };
                let tally = by_set.entry(set.to_owned()).or_default();
                tally.recorded += 1;
                if let Some(score) =
                    score_under(read.model.scores(), &run, &self.plan.recorded_judge)
                {
                    tally.scored += 1;
                    tally.passed_recorded_of_all +=
                        u64::from(score.measures.get(PASSED) == Some(&Measure::YesNo(true)));
                }
                let stands = standing(read, &run, own, other, &self.plan.recorded_judge);
                let (under, outcome, passed_recorded) = match stands {
                    Standing::NoRecordedScore => {
                        tally.no_recorded_score.push(task);
                        continue;
                    }
                    Standing::NotInTheOtherSet => {
                        tally.not_in_the_other_set.push(task);
                        continue;
                    }
                    Standing::AnotherPrompt => {
                        tally.another_prompt.push(task);
                        continue;
                    }
                    Standing::Compared {
                        task: under,
                        outcome,
                        passed_recorded,
                        ..
                    } => (under, outcome, passed_recorded),
                };
                // Every answer that could be used has its check by
                // now, and it is of this answer under this task: the
                // results are written when the last check is made.
                let check = match &outcome {
                    Outcome::Answer { .. } => checks.get(&(name.clone(), task.clone())),
                    Outcome::Unusable { .. } | Outcome::NoAnswer { .. } => None,
                };
                tally.count(&task, outcome.is_usable(), passed_recorded, check);
                let mut line = json!({
                    "task": task,
                    "under": under.name,
                    // The task the answer was judged as, exactly: its
                    // digest. A line of another store or another
                    // experiment can be set beside this one only if
                    // the two were judged by the same checker.
                    "under_digest": under.digest,
                    "outcome": outcome.message_type(),
                    // The answer that was judged, by its digest, so
                    // that it can be seen whether another store holds
                    // the same one.
                    "answer_sha256": match &outcome {
                        Outcome::Answer { text } => Some(answer_digest(text)),
                        Outcome::Unusable { .. } | Outcome::NoAnswer { .. } => None,
                    },
                    "passed_recorded": passed_recorded,
                    "passed_under": check.is_some_and(|check| check.passed),
                    "timed_out_under": check.is_some_and(|check| check.timed_out),
                    "out_of_memory_under": check.is_some_and(|check| check.out_of_memory),
                    "said_under": check.map(|check| check.said.clone()),
                });
                // What the answer cost to write, as the store counted
                // it: the same whichever tests judge it.
                for (name, counted) in tokens_of(read, &run) {
                    line[name] = counted;
                }
                tasks.push(line);
            }
            let mut all = Tally::default();
            for tally in by_set.values() {
                all.add(tally);
            }
            let by_set: BTreeMap<String, Value> = by_set
                .into_iter()
                .map(|(set, tally)| {
                    let mut value = tally.value();
                    value["under"] = json!(others.beside(&set).map(|other| &other.name));
                    (set, value)
                })
                .collect();
            listed.push(json!({
                "store": name,
                "model": model_of(&read.log),
                "by_set": by_set,
                "all_sets": all.value(),
                "tasks": tasks,
            }));
        }
        json!({
            "judging_again": self.plan.name,
            "of": self.plan.of,
            "recorded_judge": self.plan.recorded_judge,
            "judge": JUDGE_LABEL,
            "stores": listed,
        })
    }

    /// The manifest: what was read, and what it was judged under.
    fn manifest(&self, stores: &[(String, Read)], others: &Others, looked: &Looked) -> Value {
        json!({
            "judging_again": self.plan.name,
            "of": self.plan.of,
            "code": looked.code,
            // No model is asked anything: there is no adapter here to
            // ask one with.
            "models_called": 0,
            "stores_read_at": shown(&self.stores),
            "stores": stores.iter().map(|(name, read)| json!({
                "store": name,
                "model": model_of(&read.log),
                "records": read.log.len(),
            })).collect::<Vec<_>>(),
            "recorded_judge": self.plan.recorded_judge,
            "judge": { "label": JUDGE_LABEL, "container_runtime": looked.judge },
            "sets": others.sets.iter().map(|(recorded, set)| json!({
                "recorded": recorded,
                "under": {
                    "set": set.name,
                    "image": set.image,
                    "image_digest": looked.images.get(&set.image),
                    "tasks": set.tasks.iter().map(|task| json!({
                        "task": task.name,
                        "digest": task.digest,
                    })).collect::<Vec<_>>(),
                },
            })).collect::<Vec<_>>(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn check(store: &str, task: &str, passed: bool) -> Checked {
        Checked {
            store: store.into(),
            task: task.into(),
            under: format!("strict/{}", set_and_own(task).1),
            under_digest: "sha256:1".into(),
            answer: answer_digest("def add(a, b):\n    return a + b\n"),
            passed,
            reached_the_end: passed,
            timed_out: false,
            out_of_memory: false,
            exit_code: i64::from(!passed),
            said: String::new(),
        }
    }

    fn line(check: &Checked) -> String {
        serde_json::to_string(check).unwrap()
    }

    #[test]
    fn checks_are_read_a_line_each_and_a_later_line_takes_an_earlier_ones_place() {
        let first = check("one", "sums/add", false);
        let other = check("two", "sums/add", true);
        let again = check("one", "sums/add", true);
        let text = format!("{}\n{}\n\n{}\n", line(&first), line(&other), line(&again));
        let (checks, not_whole) = checks_in(&text);
        assert!(!not_whole);
        assert_eq!(checks.len(), 2);
        assert_eq!(checks[&("one".into(), "sums/add".into())], again);
        assert_eq!(checks[&("two".into(), "sums/add".into())], other);
    }

    #[test]
    fn a_last_line_that_a_kill_cut_short_is_no_check_and_is_seen() {
        let whole = check("one", "sums/add", true);
        let half = &line(&check("one", "sums/double", true))[..40];
        let (checks, not_whole) = checks_in(&format!("{}\n{half}", line(&whole)));
        assert!(not_whole);
        assert_eq!(checks.len(), 1);
        assert!(checks.contains_key(&("one".into(), "sums/add".into())));
        // A line that is no check is seen wherever it is, and the
        // lines after it are read.
        let other = check("two", "sums/add", true);
        let (checks, not_whole) =
            checks_in(&format!("{}\n{half}\n{}\n", line(&whole), line(&other)));
        assert!(not_whole);
        assert_eq!(checks.len(), 2);
        // A file of whole lines, and one of none, are whole.
        assert!(!checks_in(&format!("{}\n", line(&whole))).1);
        assert!(!checks_in("").1);
    }

    #[test]
    fn a_check_stands_only_for_the_task_and_the_answer_it_was_of() {
        let made = check("one", "sums/add", true);
        let task = |name: &str, digest: &str| Task {
            name: name.into(),
            prompt: "Add.".into(),
            run: vec!["python3".into(), "/checker/check.py".into()],
            limits: crate::task::Limits::default(),
            checker: PathBuf::from("/tasks/strict/add/checker"),
            digest: digest.into(),
        };
        let answer = made.answer.clone();
        assert!(made.is_of(&task("strict/add", "sha256:1"), &answer));
        // The checker has changed.
        assert!(!made.is_of(&task("strict/add", "sha256:2"), &answer));
        // Another task.
        assert!(!made.is_of(&task("strict/double", "sha256:1"), &answer));
        // Another answer.
        assert!(!made.is_of(
            &task("strict/add", "sha256:1"),
            &answer_digest("def add(a, b):\n    return a - b\n")
        ));
    }

    fn verdict(passed: bool, stdout: &str) -> Verdict {
        Verdict {
            passed,
            reached_the_end: passed,
            timed_out: false,
            out_of_memory: false,
            exit_code: i64::from(!passed),
            named: BTreeMap::new(),
            stdout: stdout.into(),
            stderr: String::new(),
        }
    }

    #[test]
    fn what_a_checker_said_is_its_last_line_that_is_no_marker_and_nothing_for_a_pass() {
        let marker = "0123456789abcdef0123456789abcdef";
        assert_eq!(
            said_by(&verdict(false, "one\nAssertionError\n")),
            "AssertionError"
        );
        assert_eq!(
            said_by(&verdict(false, &format!("{{\"cases\": 3}}\n{marker}\n\n"))),
            "{\"cases\": 3}"
        );
        assert_eq!(said_by(&verdict(true, &format!("fine\n{marker}\n"))), "");
        assert_eq!(said_by(&verdict(false, "")), "");
        let long = "x".repeat(SAID + 50);
        assert_eq!(said_by(&verdict(false, &long)).len(), SAID);
    }

    #[test]
    fn a_task_compared_is_counted_by_what_was_said_of_it_then_and_what_is_said_now() {
        let passes = check("one", "sums/add", true);
        let fails = check("one", "sums/add", false);
        let slow = Checked {
            timed_out: true,
            ..fails.clone()
        };
        let greedy = Checked {
            out_of_memory: true,
            ..fails.clone()
        };
        let mut tally = Tally::default();
        tally.count("sums/both", true, true, Some(&passes));
        tally.count("sums/then", true, true, Some(&fails));
        tally.count("sums/now", true, false, Some(&passes));
        tally.count("sums/neither", true, false, Some(&fails));
        tally.count("sums/slow", true, true, Some(&slow));
        tally.count("sums/slower", true, false, Some(&slow));
        tally.count("sums/greedy", true, false, Some(&greedy));
        // An answer that could not be used has no check.
        tally.count("sums/unusable", false, false, None);
        assert_eq!(tally.compared, 8);
        assert_eq!(tally.usable, 7);
        assert_eq!(tally.passed_recorded, 3);
        assert_eq!(tally.passed_under, 2);
        assert_eq!(tally.recorded_and_not_under, ["sums/then", "sums/slow"]);
        assert_eq!(tally.under_and_not_recorded, ["sums/now"]);
        assert_eq!((tally.timed_out, tally.out_of_memory), (2, 1));
        let value = tally.value();
        assert_eq!(value["tasks_compared"], 8);
        assert_eq!(value["passed_recorded_rate"], json!(3.0 / 8.0));
        assert_eq!(value["passed_under_rate"], json!(2.0 / 8.0));
        assert_eq!(value["passed_under_and_not_recorded"], json!(["sums/now"]));
        assert_eq!(
            (&value["timed_out_under"], &value["out_of_memory_under"]),
            (&json!(2), &json!(1))
        );

        // Two sets' sums together.
        let mut other = Tally {
            recorded: 2,
            scored: 2,
            passed_recorded_of_all: 1,
            not_in_the_other_set: vec!["words/left".into()],
            no_recorded_score: vec!["words/unscored".into()],
            another_prompt: vec!["words/reworded".into()],
            ..Tally::default()
        };
        other.count("words/both", true, true, Some(&passes));
        other.count("words/slow", true, true, Some(&slow));
        other.count("words/greedy", true, false, Some(&greedy));
        let mut all = Tally::default();
        all.add(&tally);
        all.add(&other);
        assert_eq!(
            (all.recorded, all.scored, all.passed_recorded_of_all),
            (2, 2, 1)
        );
        assert_eq!((all.compared, all.usable), (11, 10));
        assert_eq!((all.passed_recorded, all.passed_under), (5, 3));
        assert_eq!((all.timed_out, all.out_of_memory), (3, 2));
        assert_eq!(
            all.recorded_and_not_under,
            ["sums/then", "sums/slow", "words/slow"]
        );
        assert_eq!(all.under_and_not_recorded, ["sums/now"]);
        assert_eq!(all.not_in_the_other_set, ["words/left"]);
        assert_eq!(all.no_recorded_score, ["words/unscored"]);
        assert_eq!(all.another_prompt, ["words/reworded"]);
    }

    #[test]
    fn a_task_is_of_a_set_and_has_a_name_of_its_own() {
        assert_eq!(set_and_own("humaneval/007"), ("humaneval", "007"));
        assert_eq!(set_and_own("alone"), ("", "alone"));
    }

    #[test]
    fn a_share_is_of_what_was_compared_and_of_nothing_is_no_share() {
        assert_eq!(share(1, 4), json!(0.25));
        assert_eq!(share(0, 0), Value::Null);
    }

    #[test]
    fn a_plan_is_read_from_a_file_with_its_sets_beside_it() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("plan.json");
        std::fs::write(
            &file,
            r#"{"name": "again", "of": "first", "recorded_judge": "code-judge/3",
                "sets": [{"recorded": "sums", "under": "sets/strict"},
                         {"recorded": "words", "under": "/elsewhere/words"}]}"#,
        )
        .unwrap();
        let plan = RejudgePlan::load(&file).unwrap();
        assert_eq!(plan.sets[0].under, dir.path().join("sets/strict"));
        assert_eq!(plan.sets[1].under, PathBuf::from("/elsewhere/words"));
        // A word the plan has no place for is refused.
        std::fs::write(
            &file,
            r#"{"name": "again", "of": "first", "sets": [], "models": []}"#,
        )
        .unwrap();
        assert!(matches!(RejudgePlan::load(&file), Err(RunError::Plan(_))));
    }
}
