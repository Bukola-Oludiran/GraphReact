//! The plans of the credit line, as they stand in `experiments/credit`:
//! what each states is held to what Bukola asked for on 6 December.
//!
//! "On run C's recorded stripped answers, with four nodes: the three
//! families and the selecting gate. Replay without a node. Run the
//! selecting gate on every subset of the three families (seven subsets)
//! and judge each. For the gate: each subset with the first answer
//! taken in its place."
//!
//! No model is called, no container is run and no store is opened. A
//! plan here is read as the runner reads it, and no more is done with
//! it.

use std::path::{Path, PathBuf};

use graphreact_lab::credit::CreditPlan;
use graphreact_lab::{Experiment, Plan, StructureSpec, FIRST_ANSWER_KIND};
use serde_json::{json, Value};

fn experiments() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../experiments")
}

fn plan(name: &str) -> Plan {
    Plan::load(&experiments().join("credit").join(name).join("plan.json")).unwrap()
}

/// Where run C's plan is: the selecting gate on the stripped answers of
/// the three families, as it was made on 4 December.
fn run_c() -> PathBuf {
    experiments().join("slice-2/c-three-gate-stripped/plan.json")
}

/// A plan as its file states it, with nothing read into it.
fn written(path: &Path) -> Value {
    serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap()
}

/// The folders of a plan's task sets, as they are on this machine.
fn task_sets_of(plan: &Plan) -> Vec<PathBuf> {
    plan.task_sets
        .iter()
        .map(|set| std::fs::canonicalize(set).unwrap())
        .collect()
}

/// The three families, in the order run C names its solvers: the letter
/// a plan's name has for each, and what the credit plan calls it.
const FAMILIES: [(char, &str); 3] = [
    ('q', "Qwen3.5 2B"),
    ('s', "SmolLM3-3B"),
    ('p', "Phi-4-mini"),
];

/// The seven sets of the families that are not empty, smallest first,
/// each as the letters of its families.
const SETS: [&str; 7] = ["q", "s", "p", "qs", "qp", "sp", "qsp"];

/// The two takers: the word a plan's name begins with, and the kind of
/// its structure.
const TAKERS: [(&str, &str); 2] = [("gate", "selecting_gate"), ("first", FIRST_ANSWER_KIND)];

#[test]
fn each_of_the_fourteen_is_run_c_with_families_left_out_and_for_seven_the_first_answer_taken() {
    let c = written(&run_c());
    let c_read = Plan::load(&run_c()).unwrap();
    let mut seen = Vec::new();
    for (taker, kind) in TAKERS {
        for set in SETS {
            let name = format!("{taker}-{set}");
            let read = plan(&name);
            let stated = written(&experiments().join("credit").join(&name).join("plan.json"));
            assert_eq!(stated["name"], format!("credit-{name}"));
            assert_eq!(read.name, format!("credit-{name}"));
            // The same three recorded stores in the same order, handed
            // in without the tests their models appended. A family
            // whose letter the name has not is left out.
            let Experiment::RecordedAnswers { of, .. } = &read.experiment else {
                panic!("`{name}` is of recorded answers");
            };
            let left_out: Vec<bool> = of.iter().map(|of| of.left_out).collect();
            let wanted: Vec<bool> = FAMILIES
                .iter()
                .map(|(letter, _)| !set.contains(*letter))
                .collect();
            assert_eq!(left_out, wanted, "{name}");
            // Three solvers, whatever is left out: the order a task
            // turns them in is run C's.
            let solvers = match read.structure.as_ref().unwrap() {
                StructureSpec::SelectingGate { solvers } => {
                    assert_eq!(taker, "gate", "{name}");
                    solvers
                }
                StructureSpec::FirstAnswer { solvers } => {
                    assert_eq!(taker, "first", "{name}");
                    solvers
                }
                other => panic!("`{name}` is a {other:?}"),
            };
            assert_eq!(solvers.len(), 3, "{name}");
            // But for its name, what is left out and the kind of its
            // structure, its file is run C's word for word, and its
            // tasks are those of the same two folders.
            assert_eq!(task_sets_of(&read), task_sets_of(&c_read), "{name}");
            let mut as_c = stated.clone();
            as_c["name"] = c["name"].clone();
            as_c["structure"]["kind"] = c["structure"]["kind"].clone();
            for of in as_c["experiment"]["of"].as_array_mut().unwrap() {
                of.as_object_mut().unwrap().remove("left_out");
            }
            assert_eq!(as_c, c, "{name}");
            assert_eq!(stated["structure"]["kind"], kind, "{name}");
            seen.push(name);
        }
    }
    // Fourteen, and no other plan of a run beside them.
    let mut there: Vec<String> = std::fs::read_dir(experiments().join("credit"))
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .filter(|name| name != "shares" && !name.starts_with('.'))
        .collect();
    there.sort();
    seen.sort();
    assert_eq!(there, seen);
    // The structure of all three with the selecting gate is run C's
    // own, under another name.
    let mut all = written(&experiments().join("credit/gate-qsp/plan.json"));
    all["name"] = c["name"].clone();
    assert_eq!(all, c);
}

#[test]
fn the_credit_plan_names_every_one_of_the_fourteen_once_by_its_families() {
    let path = experiments().join("credit/shares/plan.json");
    let credit = CreditPlan::load(&path).unwrap();
    assert_eq!(credit.name, "credit-c-stripped");
    assert_eq!(
        credit.families,
        FAMILIES.map(|(_, name)| name.to_owned()).to_vec()
    );
    assert_eq!(credit.taker, "the selecting gate");
    assert_eq!((credit.resamples, credit.seed), (10_000, 20_261_206));
    for (made, taker) in [
        (&credit.with_the_taker, "gate"),
        (&credit.with_the_first_answer, "first"),
    ] {
        let named: Vec<(Vec<&str>, String, &str)> = made
            .iter()
            .map(|made| {
                (
                    made.families.iter().map(String::as_str).collect(),
                    made.results
                        .strip_prefix(experiments().join("credit/shares"))
                        .unwrap()
                        .to_str()
                        .unwrap()
                        .to_owned(),
                    made.store.as_str(),
                )
            })
            .collect();
        let wanted: Vec<(Vec<&str>, String, &str)> = SETS
            .iter()
            .map(|set| {
                (
                    FAMILIES
                        .iter()
                        .filter(|(letter, _)| set.contains(*letter))
                        .map(|(_, name)| *name)
                        .collect(),
                    format!("../{taker}-{set}/out/results.json"),
                    "first",
                )
            })
            .collect();
        assert_eq!(named, wanted, "{taker}");
    }
    // The plan as it is written says nothing else.
    let written: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    assert_eq!(
        written.as_object().unwrap().keys().collect::<Vec<_>>(),
        [
            "name",
            "families",
            "taker",
            "with_the_taker",
            "with_the_first_answer",
            "resamples",
            "seed"
        ]
    );
    assert_eq!(
        written["with_the_taker"][0],
        json!({
            "families": ["Qwen3.5 2B"],
            "results": "../gate-q/out/results.json",
        })
    );
}

/// Nothing of the line has been run. This test fails on the first
/// results, and is then to be replaced by one that holds what the runs
/// left to their plans.
#[test]
fn nothing_of_the_credit_line_has_been_run() {
    for entry in std::fs::read_dir(experiments().join("credit")).unwrap() {
        let dir = entry.unwrap().path();
        assert!(
            !dir.join("out").exists(),
            "`{}` has an `out`: hold what it left to its plan",
            dir.display()
        );
    }
}
