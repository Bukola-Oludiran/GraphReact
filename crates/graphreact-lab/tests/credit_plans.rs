//! The plans of the credit line, as they stand in `experiments/credit`:
//! what each states is held to what Bukola asked for on 6 December.
//!
//! "On run C's recorded stripped answers, with four nodes: the three
//! families and the selecting gate. Replay without a node. Run the
//! selecting gate on every subset of the three families (seven subsets)
//! and judge each. For the gate: each subset with the first answer
//! taken in its place."
//!
//! The fourteen were run on 6 December, and what they left is held to
//! their plans here too: their manifests, their results, and the credit
//! worked out from them.
//!
//! No model is called, no container is run and no store is opened. A
//! plan here is read as the runner reads it, and what a run left is
//! read from its files. The credit is worked out again from those
//! files, which reads them and no more.

use std::path::{Path, PathBuf};

use graphreact_lab::credit::{credit, CreditPlan, CREDIT_RULE};
use graphreact_lab::needle::digest_of;
use graphreact_lab::{turn_of, Experiment, Plan, StructureSpec, FIRST_ANSWER_KIND};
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

/// What stands in `experiments/credit` beside the fourteen: the plans
/// of the shares, and the plan of the checks made on 7 December.
const OTHERS: [&str; 4] = ["shares", "shares-2", "shares-3", "checks-pqs"];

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
    // Fourteen, and one other plan of a run beside them, which has a
    // test of its own: the checks made on 7 December. The plans of the
    // shares run nothing.
    let mut there: Vec<String> = std::fs::read_dir(experiments().join("credit"))
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .filter(|name| !OTHERS.contains(&name.as_str()) && !name.starts_with('.'))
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

/// The plan that made the checks no record held, by Bukola's word of 7
/// December: "you have my word to make the 29 missing gate checks."
///
/// It is the structure of all three with the selecting gate, word for
/// word, but for three things: its name, the order it names the
/// families in, and its tasks. The tasks are the 29 that the second
/// credit lists as never checked. Under this order each of them shows
/// first the answer whose check was missing, so the gate checks it
/// before any other.
#[test]
fn the_plan_of_the_missing_checks_is_the_structure_of_all_three_named_in_another_order() {
    let path = experiments().join("credit/checks-pqs/plan.json");
    let stated = written(&path);
    let all = written(&experiments().join("credit/gate-qsp/plan.json"));
    assert_eq!(stated["name"], "credit-checks-pqs");
    // Phi-4-mini, then Qwen3.5 2B, then SmolLM3-3B: the stores and the
    // solvers both, each as the structure of all three states it.
    let moved = |under: &Value| json!([under[2], under[0], under[1]]);
    assert_eq!(stated["experiment"]["of"], moved(&all["experiment"]["of"]));
    assert_eq!(
        stated["structure"]["solvers"],
        moved(&all["structure"]["solvers"])
    );
    let mut as_all = stated.clone();
    as_all["name"] = all["name"].clone();
    as_all["experiment"]["of"] = all["experiment"]["of"].clone();
    as_all["structure"]["solvers"] = all["structure"]["solvers"].clone();
    as_all.as_object_mut().unwrap().remove("only_tasks");
    assert_eq!(as_all, all);
    // No store is left out, and the kind is the selecting gate's.
    let read = Plan::load(&path).unwrap();
    let Experiment::RecordedAnswers { of, .. } = &read.experiment else {
        panic!("it is of recorded answers");
    };
    assert!(of.iter().all(|of| !of.left_out));
    assert!(matches!(
        read.structure,
        Some(StructureSpec::SelectingGate { .. })
    ));
    // Its tasks are the 29 of the second credit, and for each the
    // family first under this order is the one whose check was missing.
    let credit = json_of(&experiments().join("credit/shares-2/out/credit.json"));
    let never = credit["under_every_order"]["checks"]["never_checked"]
        .as_array()
        .unwrap();
    assert_eq!(never.len(), 29);
    let tasks: Vec<&str> = never
        .iter()
        .map(|one| one["task"].as_str().unwrap())
        .collect();
    assert_eq!(json!(read.only_tasks), json!(tasks));
    let named = ["Phi-4-mini", "Qwen3.5 2B", "SmolLM3-3B"];
    let mut first = [0; 3];
    for one in never {
        let turn = turn_of(one["task"].as_str().unwrap(), 3);
        assert_eq!(one["the_answer_of"], json!([named[turn]]), "{one}");
        first[turn] += 1;
    }
    assert_eq!(first, [26, 3, 0]);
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

/// The commit the fourteen replays were made from.
const COMMIT_OF_THE_REPLAYS: &str = "76fce682a1143cf6359174ed9e325198615ab129";

/// What each structure passed of the 331 tasks: with the selecting
/// gate, and with the first answer taken.
const PASSED: [(&str, u64, u64); 7] = [
    ("q", 158, 158),
    ("s", 191, 191),
    ("p", 221, 221),
    ("qs", 198, 177),
    ("qp", 233, 203),
    ("sp", 228, 204),
    ("qsp", 228, 196),
];

fn json_of(path: &Path) -> Value {
    serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap()
}

/// A file a replay left in its `out`.
fn left(name: &str, file: &str) -> Value {
    json_of(
        &experiments()
            .join("credit")
            .join(name)
            .join("out")
            .join(file),
    )
}

fn tasks_of(results: &Value) -> &Vec<Value> {
    let stores = results["stores"].as_array().unwrap();
    assert_eq!(stores.len(), 1);
    stores[0]["tasks"].as_array().unwrap()
}

/// Each of the fourteen replays, by its own manifest and results: made
/// from the lab's code as committed, of its plan, with every task taken
/// up and finished, the families its name has not left out of every
/// task, and no model asked anything. What passed in each is what the
/// record reports.
#[test]
fn the_fourteen_replays_were_made_as_their_plans_say_and_asked_no_model() {
    let code = json!([{ "commit": COMMIT_OF_THE_REPLAYS, "differs_from_it": [] }]);
    for (taker, kind) in TAKERS {
        for (set, with_the_gate, with_the_first_answer) in PASSED {
            let name = format!("{taker}-{set}");
            let plan = plan(&name);
            let manifest = left(&name, "manifest.json");
            assert_eq!(manifest["experiment"], plan.name.as_str(), "{name}");
            assert_eq!(manifest["code"], code, "{name}");
            // No model's server was asked anything, not even what it is.
            for model in manifest["models"].as_array().unwrap() {
                assert_eq!(model["runtime"], Value::Null, "{name}");
            }
            let handed_in = &manifest["stores"][0]["answers_handed_in"];
            assert_eq!(handed_in["tasks_taken_up"], 331, "{name}");
            assert_eq!(handed_in["taken"], "without_appended_tests", "{name}");
            assert_eq!(handed_in["rule"], "appended/1", "{name}");
            let there: Vec<bool> = FAMILIES
                .iter()
                .map(|(letter, _)| set.contains(*letter))
                .collect();
            for (at, there) in there.iter().enumerate() {
                let from = &handed_in["from"][at];
                assert_eq!(from["node"], format!("solver-{}", at + 1), "{name}");
                assert_eq!(from.get("left_out").is_none(), *there, "{name}");
            }
            let results = left(&name, "results.json");
            let store = &results["stores"][0];
            assert_eq!(store["structure"]["kind"], kind, "{name}");
            assert_eq!(store["tasks_left_out"], json!({}), "{name}");
            // The nodes in the solvers' places made no call.
            for (node, said) in store["nodes"].as_object().unwrap() {
                if node.starts_with("solver-") {
                    assert_eq!(said["calls_made"].as_u64().unwrap_or(0), 0, "{name}");
                }
            }
            let tasks = tasks_of(&results);
            assert_eq!(tasks.len(), 331, "{name}");
            let mut passed = 0;
            for task in tasks {
                assert_eq!(task["finished"], true, "{name}");
                passed += u64::from(task["measures"]["passed"] == true);
                // A family left out handed in nothing, and says so. One
                // that was not says nothing of it.
                for (at, there) in there.iter().enumerate() {
                    let handed = &task["handed_in"]["by_node"][format!("solver-{}", at + 1)];
                    if *there {
                        assert!(handed.get("left_out").is_none(), "{name}");
                    } else {
                        assert_eq!(
                            (
                                &handed["outcome"],
                                &handed["text_sha256"],
                                &handed["left_out"]
                            ),
                            (&json!("no_answer"), &Value::Null, &json!(true)),
                            "{name}"
                        );
                    }
                }
            }
            let wanted = if taker == "gate" {
                with_the_gate
            } else {
                with_the_first_answer
            };
            assert_eq!(passed, wanted, "{name}");
        }
    }
}

/// The structure of all three families with the selecting gate, made
/// again on 6 December, is run C's of 4 December task for task: the same
/// answers in the same order, the same checks with the same verdicts,
/// the same answer taken, and the same verdict of the judge.
#[test]
fn the_structure_of_all_three_made_again_is_run_cs_task_for_task() {
    let c = json_of(&experiments().join("slice-2/c-three-gate-stripped/out/results.json"));
    let again = left("gate-qsp", "results.json");
    let (c, again) = (tasks_of(&c), tasks_of(&again));
    assert_eq!((c.len(), again.len()), (331, 331));
    for (one, other) in c.iter().zip(again) {
        let task = &one["task"];
        assert_eq!(task, &other["task"]);
        for word in ["digest", "answer_sha256", "outcome"] {
            assert_eq!(one[word], other[word], "{task}: {word}");
        }
        assert_eq!(one["measures"], other["measures"], "{task}");
        let (first, second) = (
            one["trail"].as_array().unwrap().last().unwrap(),
            other["trail"].as_array().unwrap().last().unwrap(),
        );
        for word in [
            "chosen",
            "chosen_from",
            "of",
            "turn",
            "shown",
            "checked",
            "passed_the_gate",
        ] {
            assert_eq!(first[word], second[word], "{task}: {word}");
        }
    }
}

/// The stores the second plan of the shares reads checks from too,
/// one for each family in the families' order: where its results are,
/// from `experiments`, and its store.
const CHECKS_ALSO_FROM: [(&str, &str); 3] = [
    (
        "slice-2/b-gate-qwen/out/results.json",
        "model-0-qwen3.5-2b-q4-K-M",
    ),
    (
        "slice-2/b-gate/out/results.json",
        "model-0-hf.co-ggml-org-SmolLM3-3B-GGUF-Q4-K-M",
    ),
    (
        "slice-2/b-gate/out/results.json",
        "model-1-phi4-mini-3.8b-q4-K-M",
    ),
];

/// The second plan of the shares, for point 282: "from the recorded
/// checks and verdicts". It is the first plan word for word, its name
/// too, so that what was drawn for the first is drawn again. And it
/// names three more stores to read checks from: for each family, the
/// store of 3 December in which a gate was added to the very store its
/// answers were recorded in. The first draft the gate checked there is
/// the answer that was recorded.
#[test]
fn the_second_credit_plan_is_the_first_and_names_the_gate_added_to_each_familys_own_store() {
    let first = written(&experiments().join("credit/shares/plan.json"));
    let mut second = written(&experiments().join("credit/shares-2/plan.json"));
    let also = second
        .as_object_mut()
        .unwrap()
        .remove("checks_also_from")
        .unwrap();
    assert_eq!(second, first);
    assert_eq!(
        also,
        json!(CHECKS_ALSO_FROM.map(
            |(results, store)| json!({ "results": format!("../../{results}"), "store": store })
        ))
    );
    let read = CreditPlan::load(&experiments().join("credit/shares-2/plan.json")).unwrap();
    assert_eq!(read.checks_also_from.len(), 3);
    // Where each family's answers were handed in from, as the
    // structure of all three says.
    let whole = left("gate-qsp", "results.json");
    for (at, (named, (results, store))) in read
        .checks_also_from
        .iter()
        .zip(CHECKS_ALSO_FROM)
        .enumerate()
    {
        assert_eq!(
            std::fs::canonicalize(&named.results).unwrap(),
            std::fs::canonicalize(experiments().join(results)).unwrap()
        );
        let from = &whole["stores"][0]["answers_handed_in_from"][format!("solver-{}", at + 1)];
        assert_eq!(from["store"], store, "{store}");
        let elsewhere = json_of(&named.results);
        assert_eq!(elsewhere["kind"]["kind"], "add_nodes", "{store}");
        assert_eq!(elsewhere["kind"]["to"], from["experiment"], "{store}");
        let made = elsewhere["stores"]
            .as_array()
            .unwrap()
            .iter()
            .find(|one| one["store"] == store)
            .unwrap();
        assert_eq!(made["made"], true, "{store}");
        assert_eq!(made["structure"]["kind"], "solver_gate", "{store}");
        // The solver's first call to each task was not made again: it
        // is the one the answers were recorded from.
        assert_eq!(made["nodes"]["solver"]["calls_reused"], 331, "{store}");
    }
}

/// The third plan of the shares, after Bukola's word of 7 December:
/// "you have my word to make the 29 missing gate checks. Then give the
/// figures as single numbers." It is the second plan word for word,
/// its name too, so that what was drawn for the first two is drawn
/// again. And it names one store more to read checks from: the one
/// the plan of the missing checks made.
#[test]
fn the_third_credit_plan_is_the_second_and_names_the_store_of_the_checks_that_were_missing() {
    let second = written(&experiments().join("credit/shares-2/plan.json"));
    let mut third = written(&experiments().join("credit/shares-3/plan.json"));
    let added = third["checks_also_from"].as_array_mut().unwrap().pop();
    assert_eq!(third, second);
    assert_eq!(
        added,
        Some(json!({ "results": "../checks-pqs/out/results.json", "store": "first" }))
    );
    let read = CreditPlan::load(&experiments().join("credit/shares-3/plan.json")).unwrap();
    assert_eq!(read.checks_also_from.len(), 4);
    let named = &read.checks_also_from[3];
    assert_eq!(
        std::fs::canonicalize(&named.results).unwrap(),
        std::fs::canonicalize(experiments().join("credit/checks-pqs/out/results.json")).unwrap()
    );
    // It is what the plan of the missing checks left: its one store,
    // made, of a selecting gate.
    let left_there = left("checks-pqs", "results.json");
    assert_eq!(left_there["experiment"], "credit-checks-pqs");
    let stores = left_there["stores"].as_array().unwrap();
    assert_eq!(stores.len(), 1);
    assert_eq!(
        (
            &stores[0]["store"],
            &stores[0]["made"],
            &stores[0]["structure"]["kind"]
        ),
        (&json!(named.store), &json!(true), &json!("selecting_gate"))
    );
}

/// With one family the selecting gate has one answer and makes no
/// check, so it takes what the first-answer node takes: the two
/// structures of each family alone are one, task for task.
#[test]
fn with_one_family_the_gate_and_the_first_answer_take_and_pass_the_same() {
    for (letter, _) in FAMILIES {
        let gate = left(&format!("gate-{letter}"), "results.json");
        let first = left(&format!("first-{letter}"), "results.json");
        for (one, other) in tasks_of(&gate).iter().zip(tasks_of(&first)) {
            let task = &one["task"];
            assert_eq!(task, &other["task"]);
            assert_eq!(one["answer_sha256"], other["answer_sha256"], "{task}");
            assert_eq!(one["measures"], other["measures"], "{task}");
            let last = one["trail"].as_array().unwrap().last().unwrap();
            assert_eq!(last["passed_the_gate"], Value::Null, "{task}");
            assert!(last
                .get("checked")
                .is_none_or(|checked| checked == &json!([])));
        }
    }
}

/// What is said in `one` and not said the same in `other`, which may
/// say more: a word `other` has not, a list of another length, or
/// another value. Each is named by where it stands.
fn not_said_the_same(one: &Value, other: &Value, at: &str, found: &mut Vec<String>) {
    match (one, other) {
        (Value::Object(one), Value::Object(other)) => {
            for (word, said) in one {
                match other.get(word) {
                    Some(too) => not_said_the_same(said, too, &format!("{at}/{word}"), found),
                    None => found.push(format!("{at}/{word} is not said")),
                }
            }
        }
        (Value::Array(one), Value::Array(other)) => {
            if one.len() != other.len() {
                found.push(format!(
                    "{at}: a list of {} is now one of {}",
                    one.len(),
                    other.len()
                ));
                return;
            }
            for (place, (said, too)) in one.iter().zip(other).enumerate() {
                not_said_the_same(said, too, &format!("{at}[{place}]"), found);
            }
        }
        _ if one == other => {}
        _ => found.push(format!("{at}: {one} is now {other}")),
    }
}

/// A file read is named by where it is on the machine that read it,
/// which is no part of what was worked out.
fn without_places(mut said: Value) -> Value {
    for which in ["with_the_taker", "with_the_first_answer"] {
        for read in said["read"][which].as_array_mut().unwrap() {
            read.as_object_mut().unwrap().remove("results");
        }
    }
    // A file of `credit/1` says nothing under every order, and is not
    // made to.
    if let Some(also) = said
        .pointer_mut("/under_every_order/checks/read_also_from")
        .and_then(Value::as_array_mut)
    {
        for read in also {
            read.as_object_mut().unwrap().remove("results");
        }
    }
    said
}

/// What `grx-lab credit` wrote from the fourteen on 6 December, under
/// `credit/1`, it writes from them now: the rule has changed its name
/// and says more, and nothing that was said is said otherwise. Each
/// file it read is the file that stands in the repository, by its
/// digest.
#[test]
fn everything_the_first_credit_said_of_the_fourteen_is_said_the_same_now() {
    let plan = CreditPlan::load(&experiments().join("credit/shares/plan.json")).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let report = credit(&plan, dir.path()).unwrap();
    assert_eq!((report.structures, report.tasks), (14, 331));
    let stands = json_of(&experiments().join("credit/shares/out/credit.json"));
    let mut said_then = without_places(stands.clone());
    let said_now = without_places(json_of(&report.credit));
    assert_eq!(said_then["rule"], "credit/1");
    assert_eq!(said_now["rule"], CREDIT_RULE);
    said_then.as_object_mut().unwrap().remove("rule");
    let mut found = Vec::new();
    not_said_the_same(&said_then, &said_now, "", &mut found);
    assert_eq!(found, Vec::<String>::new());
    // The comparison does find what is not the same.
    let mut other = said_now.clone();
    other["shares"]["of_the_families_with_the_taker_in_every_structure"]["by_node"][1]["shapley"]
        ["exactly"] = json!("70");
    other["fitted_weights"]
        .as_object_mut()
        .unwrap()
        .remove("weights");
    other["success_and_blame"]["tasks"]
        .as_array_mut()
        .unwrap()
        .pop();
    not_said_the_same(&said_then, &other, "", &mut found);
    found.sort();
    assert_eq!(
        found,
        [
            "/fitted_weights/weights is not said",
            "/shares/of_the_families_with_the_taker_in_every_structure/by_node[1]/shapley/exactly: \"419/6\" is now \"70\"",
            "/success_and_blame/tasks: a list of 331 is now one of 330",
        ]
    );
    for (which, taker) in [
        ("with_the_taker", "gate"),
        ("with_the_first_answer", "first"),
    ] {
        let read = stands["read"][which].as_array().unwrap();
        assert_eq!(read.len(), 7);
        for (read, set) in read.iter().zip(SETS) {
            let name = format!("{taker}-{set}");
            let file = experiments()
                .join("credit")
                .join(&name)
                .join("out/results.json");
            assert_eq!(
                read["sha256"],
                digest_of(&std::fs::read(&file).unwrap()),
                "{name}"
            );
            assert!(
                read["results"]
                    .as_str()
                    .unwrap()
                    .ends_with(&format!("{name}/out/results.json")),
                "{name}"
            );
            assert_eq!(read["experiment"], format!("credit-{name}"));
        }
    }
}

/// The figures the record reports, as `grx-lab credit` wrote them: the
/// passes of the fourteen structures, what is lost when a node is left
/// out and its Shapley value in both games, the fitted weights, the
/// counts of success and blame, and the ranks.
#[test]
fn the_shares_the_weights_and_the_counts_of_success_and_blame_are_what_the_record_reports() {
    let said = json_of(&experiments().join("credit/shares/out/credit.json"));
    assert_eq!(
        (
            &said["rule"],
            &said["tasks"],
            &said["seed"],
            &said["tasks_drawn_again"]
        ),
        (
            &json!("credit/1"),
            &json!(331),
            &json!(20_261_206),
            &json!(10_000)
        )
    );
    let names = |set: &str| -> Vec<&str> {
        FAMILIES
            .iter()
            .filter(|(letter, _)| set.contains(*letter))
            .map(|(_, name)| *name)
            .collect()
    };

    // 1. Replay without a node. The gate lost no task that the first
    // answer passes, and no answer was judged two ways.
    let structures = said["replay_without_a_node"]["structures"]
        .as_array()
        .unwrap();
    assert_eq!(structures.len(), 7);
    for (structure, (set, with_the_gate, with_the_first_answer)) in structures.iter().zip(PASSED) {
        assert_eq!(structure["families"], json!(names(set)), "{set}");
        assert_eq!(structure["with_the_taker"], with_the_gate, "{set}");
        assert_eq!(
            structure["with_the_first_answer"], with_the_first_answer,
            "{set}"
        );
        let adds = &structure["the_taker_adds"];
        assert_eq!(
            adds["passes"],
            with_the_gate - with_the_first_answer,
            "{set}"
        );
        assert_eq!(adds["passed_only_with_it"], adds["passes"], "{set}");
        assert_eq!(adds["passed_only_with_the_first_answer"], 0, "{set}");
    }
    assert_eq!(
        said["replay_without_a_node"]["the_same_answer_judged_otherwise"],
        json!([])
    );

    // 2. Shares: what is lost, with its interval, and the Shapley value.
    let of_a_game = |game: &Value| -> Vec<(String, i64, Value, String)> {
        game["by_node"]
            .as_array()
            .unwrap()
            .iter()
            .map(|node| {
                (
                    node["node"].as_str().unwrap().to_owned(),
                    node["lost_when_left_out"]["lost"].as_i64().unwrap(),
                    node["lost_when_left_out"]["interval"].clone(),
                    node["shapley"]["exactly"].as_str().unwrap().to_owned(),
                )
            })
            .collect()
    };
    let one = |node: &str, lost: i64, interval: Value, value: &str| {
        (node.to_owned(), lost, interval, value.to_owned())
    };
    let families = &said["shares"]["of_the_families_with_the_taker_in_every_structure"];
    assert_eq!(
        of_a_game(families),
        [
            one("Qwen3.5 2B", 0, json!([-7.0, 7.0]), "335/6"),
            one("SmolLM3-3B", -5, json!([-14.0, 4.0]), "419/6"),
            one("Phi-4-mini", 30, json!([18.0, 42.0]), "307/3"),
        ]
    );
    assert_eq!(families["the_values_add_up_to"], "228");
    let every_node =
        &said["shares"]["of_every_node_with_the_first_answer_taken_where_the_taker_is_not"];
    assert_eq!(
        of_a_game(every_node),
        [
            one("Qwen3.5 2B", 0, json!([-7.0, 7.0]), "611/12"),
            one("SmolLM3-3B", -5, json!([-14.0, 4.0]), "791/12"),
            one("Phi-4-mini", 30, json!([18.0, 43.0]), "1163/12"),
            one("the selecting gate", 32, json!([22.0, 43.0]), "57/4"),
        ]
    );
    assert_eq!(every_node["the_values_add_up_to"], "228");

    // 3. Fitted weights, and what they say of all three.
    let fitted = &said["fitted_weights"];
    let weights: Vec<&str> = fitted["weights"]
        .as_array()
        .unwrap()
        .iter()
        .map(|weight| weight["exactly"].as_str().unwrap())
        .collect();
    assert_eq!(weights, ["1057/10", "1197/10", "761/5"]);
    assert_eq!(fitted["fitted_to"].as_array().unwrap().len(), 6);
    assert_eq!(
        (
            &fitted["all_together"]["predicted_exactly"],
            &fitted["all_together"]["really_passed"],
            &fitted["all_together"]["predicted_over_by"]
        ),
        (&json!("1888/5"), &json!(228), &json!(149.6))
    );

    // 4. Success and blame, from the structure of all three.
    let blamed = &said["success_and_blame"];
    assert_eq!(blamed["read_from"]["experiment"], "credit-gate-qsp");
    assert_eq!(
        (
            &blamed["passed"],
            &blamed["failed_where_a_family_passes_alone"],
            &blamed["failed_where_no_family_passes_alone"],
            &blamed["no_answer_to_take"]
        ),
        (&json!(228), &json!(32), &json!(71), &json!(0))
    );
    let counts: Vec<(&str, i64, i64)> = blamed["by_node"]
        .as_array()
        .unwrap()
        .iter()
        .map(|node| {
            (
                node["node"].as_str().unwrap(),
                node["success"].as_i64().unwrap(),
                node["blame"].as_i64().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        counts,
        [
            ("Qwen3.5 2B", 58, 9),
            ("SmolLM3-3B", 81, 15),
            ("Phi-4-mini", 89, 8),
            ("the selecting gate", 221, 32),
        ]
    );
    // On every task that failed where a family passes alone, the gate
    // had checked the failing answer it took, and passed it.
    let tasks = blamed["tasks"].as_array().unwrap();
    assert_eq!(tasks.len(), 331);
    for task in tasks {
        if task["outcome"] == "failed_where_a_family_passes_alone" {
            assert_eq!(task["the_taker"], "passed_the_answer_taken", "{task}");
        }
    }

    // The ranks, each the most first.
    let ranks = &said["ranks"];
    let rank = |nodes: [&str; 3]| json!(nodes.map(|node| [node]));
    assert_eq!(
        ranks["families_by_what_is_lost_when_left_out"],
        rank(["Phi-4-mini", "Qwen3.5 2B", "SmolLM3-3B"])
    );
    assert_eq!(
        ranks["families_by_shapley_value"],
        rank(["Phi-4-mini", "SmolLM3-3B", "Qwen3.5 2B"])
    );
    assert_eq!(
        ranks["families_by_fitted_weight"],
        rank(["Phi-4-mini", "SmolLM3-3B", "Qwen3.5 2B"])
    );
    assert_eq!(
        ranks["nodes_by_success"],
        json!([
            ["the selecting gate"],
            ["Phi-4-mini"],
            ["SmolLM3-3B"],
            ["Qwen3.5 2B"]
        ])
    );
    assert_eq!(
        ranks["nodes_by_blame"],
        json!([
            ["the selecting gate"],
            ["SmolLM3-3B"],
            ["Qwen3.5 2B"],
            ["Phi-4-mini"]
        ])
    );
    assert_eq!(
        (
            &ranks["fitted_weights_rank_the_families_as_what_is_lost_does"],
            &ranks["fitted_weights_rank_the_families_as_shapley_values_do"],
            &ranks["success_and_blame_rank_the_nodes_alike"]
        ),
        (&json!(false), &json!(true), &json!(false))
    );
}

/// The three things `credit/3` says of an order of two families or
/// more, which `credit/2` did not.
const SAID_OF_AN_ORDER_SINCE: [&str; 3] = [
    "its_first_family_passes_most_alone",
    "every_family_stands_before_those_that_pass_fewer_alone",
    "against_its_first_family_alone",
];

/// What `grx-lab credit` wrote from the second plan on 6 December,
/// under `credit/2`, it writes from it now: the rule has changed its
/// name, it says three things more of each order of two families or
/// more, and nothing that was said is said otherwise. Each store of
/// checks it read is the file that stands in the repository, by its
/// digest. And it is the first credit and more: nothing the first
/// said is said otherwise.
#[test]
fn everything_the_second_credit_said_is_said_the_same_now() {
    let plan = CreditPlan::load(&experiments().join("credit/shares-2/plan.json")).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let report = credit(&plan, dir.path()).unwrap();
    assert_eq!((report.structures, report.tasks), (14, 331));
    let stands = json_of(&experiments().join("credit/shares-2/out/credit.json"));
    let mut said_then = without_places(stands.clone());
    let mut said_now = without_places(json_of(&report.credit));
    assert_eq!(said_then["rule"], "credit/2");
    assert_eq!(said_now["rule"], CREDIT_RULE);
    said_then.as_object_mut().unwrap().remove("rule");
    said_now.as_object_mut().unwrap().remove("rule");
    let mut found = Vec::new();
    not_said_the_same(&said_then, &said_now, "", &mut found);
    assert_eq!(found, Vec::<String>::new());
    // What is said now and was not then: the three things, of each of
    // the twelve orders of the four structures of two families or
    // more, and nothing else.
    not_said_the_same(&said_now, &said_then, "", &mut found);
    let mut more = Vec::new();
    for (structure, orders) in [(3, 2), (4, 2), (5, 2), (6, 6)] {
        for order in 0..orders {
            for word in SAID_OF_AN_ORDER_SINCE {
                more.push(format!(
                    "/under_every_order/structures[{structure}]/orders[{order}]/{word} is not said"
                ));
            }
        }
    }
    found.sort();
    more.sort();
    assert_eq!(found, more);
    let read = stands["under_every_order"]["checks"]["read_also_from"]
        .as_array()
        .unwrap();
    assert_eq!(read.len(), 3);
    for (read, ((results, store), (experiment, checks))) in
        read.iter().zip(CHECKS_ALSO_FROM.into_iter().zip([
            ("slice-2-b-gate-qwen", 299),
            ("slice-2-b-gate", 319),
            ("slice-2-b-gate", 166),
        ]))
    {
        assert_eq!(
            read["sha256"],
            digest_of(&std::fs::read(experiments().join(results)).unwrap()),
            "{store}"
        );
        assert!(
            read["results"].as_str().unwrap().ends_with(results),
            "{store}"
        );
        assert_eq!(
            (
                &read["experiment"],
                &read["store"],
                &read["checks_of_a_text_handed_in_here"]
            ),
            (&json!(experiment), &json!(store), &json!(checks))
        );
    }
    let mut first = without_places(json_of(
        &experiments().join("credit/shares/out/credit.json"),
    ));
    first.as_object_mut().unwrap().remove("rule");
    let mut found = Vec::new();
    not_said_the_same(&first, &without_places(stands), "", &mut found);
    assert_eq!(found, Vec::<String>::new());
}

/// Every place a value says whether the records fix a number, in the
/// order they stand in.
fn said_to_be_fixed(said: &Value, found: &mut Vec<bool>) {
    match said {
        Value::Object(parts) => {
            for (name, part) in parts {
                if name == "fixed_by_the_records" {
                    found.push(part == &json!(true));
                } else {
                    said_to_be_fixed(part, found);
                }
            }
        }
        Value::Array(listed) => {
            for one in listed {
                said_to_be_fixed(one, found);
            }
        }
        _ => {}
    }
}

/// A number's two ends, each as it is said exactly.
fn two_ends(said: &Value) -> (&str, &str) {
    (
        said["lowest"]["exactly"].as_str().unwrap(),
        said["highest"]["exactly"].as_str().unwrap(),
    )
}

/// The two intervals of a number's two ends.
fn two_intervals(said: &Value) -> (Vec<f64>, Vec<f64>) {
    let of = |end: &str| -> Vec<f64> {
        said[end]["interval"]
            .as_array()
            .unwrap()
            .iter()
            .map(|one| one.as_f64().unwrap())
            .collect()
    };
    (of("lowest"), of("highest"))
}

/// One structure under every order, as the record reports it: its
/// letters, what it passed as it was run with the first answer and
/// with the gate, the mean of the orders with the first answer, the two
/// ends of the mean with the gate, the two ends of what the gate adds,
/// their two intervals, and how many tasks the records do not fix.
type Line<'a> = (
    &'a str,
    u64,
    u64,
    &'a str,
    (&'a str, &'a str),
    (&'a str, &'a str),
    ([f64; 2], [f64; 2]),
    u64,
);

/// One node under every order: its name, the two ends of what is lost
/// without it, the two ends of its Shapley value, and the intervals of
/// those two ends.
type Owed<'a> = (
    &'a str,
    (&'a str, &'a str),
    (&'a str, &'a str),
    ([f64; 2], [f64; 2]),
);

/// Two families as the structures were run: the one, the other, the
/// one's Shapley value less the other's, and its interval.
type Two<'a> = (&'a str, &'a str, &'a str, [f64; 2]);

/// Two families under every order: the one, the other, the two ends
/// of the one's Shapley value less the other's, and their intervals.
type Ends<'a> = (&'a str, &'a str, (&'a str, &'a str), ([f64; 2], [f64; 2]));

/// The figures the record reports for point 282, as `grx-lab credit`
/// wrote them from the second plan: what the recorded checks cover,
/// each structure under every order of its families, and the gate's
/// figures on that baseline.
#[test]
fn under_every_order_the_checks_the_means_and_the_gates_figures_are_what_the_record_reports() {
    let credit = json_of(&experiments().join("credit/shares-2/out/credit.json"));
    let every = &credit["under_every_order"];
    // The checks on record: 907 of the 936 texts, and 29 that no gate
    // was ever shown, each a text that stripping changed.
    let checks = &every["checks"];
    assert_eq!(
        (
            &checks["texts"],
            &checks["checked_in_the_structures"],
            &checks["of_them_checked_elsewhere_too_and_alike"],
            &checks["checked_only_elsewhere"],
            &checks["checked_two_ways"],
        ),
        (
            &json!(936),
            &json!(721),
            &json!(561),
            &json!(186),
            &json!([])
        )
    );
    let never = checks["never_checked"].as_array().unwrap();
    assert_eq!(never.len(), 29);
    let of = |family: &str| {
        never
            .iter()
            .filter(|one| one["the_answer_of"] == json!([family]))
            .count()
    };
    assert_eq!(
        (of("Qwen3.5 2B"), of("SmolLM3-3B"), of("Phi-4-mini")),
        (3, 0, 26)
    );
    let whole = left("gate-qsp", "results.json");
    for one in never {
        let line = tasks_of(&whole)
            .iter()
            .find(|line| line["task"] == one["task"])
            .unwrap();
        let (_, family) = FAMILIES
            .iter()
            .enumerate()
            .find(|(_, (_, name))| one["the_answer_of"] == json!([name]))
            .unwrap();
        let node = format!(
            "solver-{}",
            FAMILIES.iter().position(|f| f == family).unwrap() + 1
        );
        assert_eq!(
            line["handed_in"]["by_node"][&node]["taken"]["changed"], true,
            "{one}"
        );
    }
    assert_eq!(
        checks["the_check"],
        json!({
            "script_sha256": "69df8553675efa60571911714f43aab34f60c018c7ff6b1fa13d6366685bc0e3",
            "image": "python@sha256:c5ba3deef00c7758561a0f03c26f44f10589263d40e732b8748e0d1f38f6dd89",
            "limits": { "cpus": 1.0, "memory_mb": 256, "pids": 64, "time_ms": 10_000 },
        })
    );
    // Every one of the fourteen replays as it was run: 14 times 331.
    assert_eq!(
        every["replayed_as_it_was_run"],
        json!({
            "structures": 14,
            "tasks_over_them_all": 4634,
            "every_one_came_out_as_it_was_recorded": true,
        })
    );
    // Each structure: as it was run with the first answer and with the
    // gate, the mean of the orders with the first answer, the two ends
    // of the mean with the gate and of what the gate adds, the two
    // intervals, and how many tasks the records do not fix.
    let wanted: [Line; 7] = [
        (
            "q",
            158,
            158,
            "158",
            ("158", "158"),
            ("0", "0"),
            ([0.0, 0.0], [0.0, 0.0]),
            0,
        ),
        (
            "s",
            191,
            191,
            "191",
            ("191", "191"),
            ("0", "0"),
            ([0.0, 0.0], [0.0, 0.0]),
            0,
        ),
        (
            "p",
            221,
            221,
            "221",
            ("221", "221"),
            ("0", "0"),
            ([0.0, 0.0], [0.0, 0.0]),
            0,
        ),
        (
            "qs",
            177,
            198,
            "175",
            ("397/2", "399/2"),
            ("47/2", "49/2"),
            ([17.5, 29.5], [18.5, 31.0]),
            2,
        ),
        (
            "qp",
            203,
            233,
            "192",
            ("447/2", "455/2"),
            ("63/2", "71/2"),
            ([24.0, 39.0], [28.5, 43.0]),
            8,
        ),
        (
            "sp",
            204,
            228,
            "209",
            ("455/2", "459/2"),
            ("37/2", "41/2"),
            ([12.5, 24.5], [14.5, 26.5]),
            4,
        ),
        (
            "qsp",
            196,
            228,
            "577/3",
            ("1351/6", "455/2"),
            ("197/6", "211/6"),
            ([26.0, 40.0], [28.5, 42.5]),
            9,
        ),
    ];
    let structures = every["structures"].as_array().unwrap();
    assert_eq!(structures.len(), 7);
    for (made, (set, first, gate, mean_first, mean_gate, adds, intervals, not_fixed)) in
        structures.iter().zip(wanted)
    {
        let families: Vec<&str> = FAMILIES
            .iter()
            .filter(|(letter, _)| set.contains(*letter))
            .map(|(_, name)| *name)
            .collect();
        assert_eq!(made["families"], json!(families));
        assert_eq!(
            made["as_it_was_run"],
            json!({ "with_the_first_answer": first, "with_the_taker": gate }),
            "{set}"
        );
        let mean = &made["mean_of_the_orders"];
        assert_eq!(
            mean["with_the_first_answer"]["exactly"], mean_first,
            "{set}"
        );
        assert_eq!(two_ends(&mean["with_the_taker"]), mean_gate, "{set}");
        assert_eq!(two_ends(&made["the_taker_adds"]), adds, "{set}");
        assert_eq!(
            two_intervals(&made["the_taker_adds"]),
            (intervals.0.to_vec(), intervals.1.to_vec()),
            "{set}"
        );
        assert_eq!(made["tasks_the_records_do_not_fix"], not_fixed, "{set}");
        assert_eq!(
            made["the_taker_adds"]["fixed_by_the_records"],
            not_fixed == 0,
            "{set}"
        );
    }
    // No share is fixed by the records. There are twenty: what is lost
    // and the value of each player in both games, and each two of the
    // families in both.
    let mut fixed = Vec::new();
    said_to_be_fixed(&every["shares"], &mut fixed);
    assert_eq!(fixed, [false; 20]);
    // Each order by itself: the families' letters in their order, what
    // the first answer passes, and the two ends of what the gate does.
    let orders = |at: usize| -> Vec<(String, u64, u64, u64)> {
        structures[at]["orders"]
            .as_array()
            .unwrap()
            .iter()
            .map(|order| {
                (
                    order["order"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .map(|name| {
                            FAMILIES
                                .iter()
                                .find(|(_, family)| name == family)
                                .unwrap()
                                .0
                        })
                        .collect(),
                    order["with_the_first_answer"].as_u64().unwrap(),
                    order["with_the_taker"]["lowest"].as_u64().unwrap(),
                    order["with_the_taker"]["highest"].as_u64().unwrap(),
                )
            })
            .collect()
    };
    let order =
        |of: &str, first: u64, lowest: u64, highest: u64| (of.to_owned(), first, lowest, highest);
    assert_eq!(
        orders(3),
        [order("qs", 159, 194, 196), order("sq", 191, 203, 203)]
    );
    assert_eq!(
        orders(4),
        [order("qp", 161, 215, 217), order("pq", 223, 232, 238)]
    );
    assert_eq!(
        orders(5),
        [order("sp", 196, 220, 220), order("ps", 222, 235, 239)]
    );
    assert_eq!(
        orders(6),
        [
            order("qsp", 160, 212, 214),
            order("qps", 161, 220, 222),
            order("sqp", 192, 221, 221),
            order("spq", 196, 223, 223),
            order("pqs", 223, 237, 243),
            order("psq", 222, 238, 242),
        ]
    );
    // The nine tasks the records do not fix, each by the one family
    // whose answer no gate was shown.
    let not_fixed: Vec<(&str, &str)> = every["tasks_the_records_do_not_fix"]
        .as_array()
        .unwrap()
        .iter()
        .map(|one| {
            let of = one["no_record_fixes_the_check_of"].as_array().unwrap();
            assert_eq!(of.len(), 1);
            (one["task"].as_str().unwrap(), of[0].as_str().unwrap())
        })
        .collect();
    assert_eq!(
        not_fixed,
        [
            ("humaneval-plus/077", "Phi-4-mini"),
            ("humaneval-plus/087", "Phi-4-mini"),
            ("humaneval-plus/099", "Phi-4-mini"),
            ("humaneval-plus/144", "Phi-4-mini"),
            ("mbpp-plus/0142", "Qwen3.5 2B"),
            ("mbpp-plus/0172", "Qwen3.5 2B"),
            ("mbpp-plus/0262", "Phi-4-mini"),
            ("mbpp-plus/0629", "Phi-4-mini"),
            ("mbpp-plus/0751", "Phi-4-mini"),
        ]
    );

    // The shares on that baseline. For each node: the two ends of what
    // is lost without it and of its Shapley value, and the intervals
    // of the value's two ends.
    let owed = |game: &str, wanted: &[Owed]| {
        let said = every["shares"][game]["by_node"].as_array().unwrap();
        assert_eq!(said.len(), wanted.len());
        for (said, (node, lost, shapley, intervals)) in said.iter().zip(wanted) {
            assert_eq!(said["node"], *node);
            assert_eq!(
                two_ends(&said["lost_when_left_out"]["lost"]),
                *lost,
                "{node}"
            );
            assert_eq!(two_ends(&said["shapley"]), *shapley, "{node}");
            assert_eq!(
                two_intervals(&said["shapley"]),
                (intervals.0.to_vec(), intervals.1.to_vec()),
                "{node}"
            );
        }
        assert_eq!(
            two_ends(&every["shares"][game]["all_together"]),
            ("1351/6", "455/2")
        );
    };
    owed(
        "of_every_node_with_the_first_answer_taken_where_the_taker_is_not",
        &[
            (
                "Qwen3.5 2B",
                ("-19/6", "-7/6"),
                ("1717/36", "1741/36"),
                ([38.805_556, 56.694_444], [39.555_556, 57.222_222]),
            ),
            (
                "SmolLM3-3B",
                ("-1/6", "11/6"),
                ("2455/36", "2467/36"),
                ([59.222_222, 77.25], [59.5, 77.583_333]),
            ),
            (
                "Phi-4-mini",
                ("79/3", "85/3"),
                ("1703/18", "859/9"),
                ([84.75, 104.25], [85.666_667, 105.055_556]),
            ),
            // The gate, on the mean of the orders: 14.33 to 15.5,
            // where it was 14.25 as the structures were run.
            (
                "the selecting gate",
                ("197/6", "211/6"),
                ("43/3", "31/2"),
                ([11.5, 17.25], [12.75, 18.416_667]),
            ),
        ],
    );
    owed(
        "of_the_families_with_the_taker_in_every_structure",
        &[
            (
                "Qwen3.5 2B",
                ("-19/6", "-7/6"),
                ("481/9", "983/18"),
                ([44.694_444, 62.194_444], [46.0, 63.25]),
            ),
            (
                "SmolLM3-3B",
                ("-1/6", "11/6"),
                ("1291/18", "217/3"),
                ([62.777_778, 80.833_333], [63.305_556, 81.5]),
            ),
            (
                "Phi-4-mini",
                ("79/3", "85/3"),
                ("896/9", "101"),
                ([89.166_667, 110.0], [90.805_556, 111.388_889]),
            ),
        ],
    );
    // What is lost without the gate is what it adds to all three, and
    // its interval is drawn under a name of its own.
    let gate = &every["shares"]["of_every_node_with_the_first_answer_taken_where_the_taker_is_not"]
        ["by_node"][3];
    assert_eq!(
        two_intervals(&gate["lost_when_left_out"]["lost"]),
        (vec![26.166_667, 40.166_667], vec![28.5, 42.333_333])
    );
    assert_eq!(
        two_ends(&gate["lost_when_left_out"]["without_it"]),
        ("577/3", "577/3")
    );
}

/// The figures the record reports for the two things asked after
/// point 282: what is between two families' Shapley values, and the
/// second fit.
#[test]
fn between_two_families_and_the_second_fit_are_what_the_record_reports() {
    let credit = json_of(&experiments().join("credit/shares-2/out/credit.json"));
    // As the structures were run. Each pair: the one, the other, the
    // one's value less the other's, and its interval.
    let between = |game: &str, wanted: [Two; 3]| {
        let said = credit["shares"][game]["between_two_families"]
            .as_array()
            .unwrap();
        assert_eq!(said.len(), 3);
        for (said, (one, other, less, interval)) in said.iter().zip(wanted) {
            let of = &said["shapley_of_one_less_that_of_the_other"];
            assert_eq!(
                (
                    &said["one"],
                    &said["other"],
                    &of["exactly"],
                    &of["interval"]
                ),
                (&json!(one), &json!(other), &json!(less), &json!(interval)),
                "{game}"
            );
        }
    };
    // SmolLM3-3B's value is 14 over Qwen3.5 2B's, and the interval on
    // the 14 does not hold nought: 1.5 to 26.
    between(
        "of_the_families_with_the_taker_in_every_structure",
        [
            ("Qwen3.5 2B", "SmolLM3-3B", "-14", [-26.0, -1.5]),
            ("Qwen3.5 2B", "Phi-4-mini", "-93/2", [-62.0, -31.0]),
            ("SmolLM3-3B", "Phi-4-mini", "-65/2", [-48.5, -17.0]),
        ],
    );
    between(
        "of_every_node_with_the_first_answer_taken_where_the_taker_is_not",
        [
            ("Qwen3.5 2B", "SmolLM3-3B", "-15", [-27.5, -2.5]),
            ("Qwen3.5 2B", "Phi-4-mini", "-46", [-61.666_667, -30.5]),
            ("SmolLM3-3B", "Phi-4-mini", "-31", [-46.333_333, -15.5]),
        ],
    );
    // Under every order, at the two ends.
    let between = |game: &str, wanted: [Ends; 3]| {
        let said = credit["under_every_order"]["shares"][game]["between_two_families"]
            .as_array()
            .unwrap();
        assert_eq!(said.len(), 3);
        for (said, (one, other, less, intervals)) in said.iter().zip(wanted) {
            let of = &said["shapley_of_one_less_that_of_the_other"];
            assert_eq!((&said["one"], &said["other"]), (&json!(one), &json!(other)));
            assert_eq!(two_ends(of), less, "{game}");
            assert_eq!(
                two_intervals(of),
                (intervals.0.to_vec(), intervals.1.to_vec()),
                "{game}"
            );
        }
    };
    between(
        "of_the_families_with_the_taker_in_every_structure",
        [
            (
                "Qwen3.5 2B",
                "SmolLM3-3B",
                ("-75/4", "-69/4"),
                ([-31.0, -6.5], [-29.5, -5.25]),
            ),
            (
                "Qwen3.5 2B",
                "Phi-4-mini",
                ("-47", "-91/2"),
                ([-61.75, -32.25], [-60.25, -30.75]),
            ),
            (
                "SmolLM3-3B",
                "Phi-4-mini",
                ("-29", "-55/2"),
                ([-44.0, -14.25], [-42.5, -12.75]),
            ),
        ],
    );
    between(
        "of_every_node_with_the_first_answer_taken_where_the_taker_is_not",
        [
            (
                "Qwen3.5 2B",
                "SmolLM3-3B",
                ("-125/6", "-119/6"),
                ([-33.5, -8.5], [-32.333_333, -7.666_667]),
            ),
            (
                "Qwen3.5 2B",
                "Phi-4-mini",
                ("-95/2", "-93/2"),
                ([-62.25, -32.833_333], [-61.416_667, -31.75]),
            ),
            (
                "SmolLM3-3B",
                "Phi-4-mini",
                ("-163/6", "-157/6"),
                ([-41.333_333, -12.833_333], [-40.416_667, -11.833_333]),
            ),
        ],
    );

    // The second fit, to the six structures of one family and of two.
    let fit = &credit["second_fit"];
    assert_eq!(
        fit["weights"],
        json!([
            { "family": "Qwen3.5 2B", "weight": 0.407_256 },
            { "family": "SmolLM3-3B", "weight": 0.481_147 },
            { "family": "Phi-4-mini", "weight": 0.587_007 },
        ])
    );
    let fitted: Vec<(u64, f64, f64)> = fit["fitted_to"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| {
            (
                row["passed"].as_u64().unwrap(),
                row["fitted"].as_f64().unwrap(),
                row["left_over"].as_f64().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        fitted,
        [
            (158, 134.801_697, 23.198_303),
            (191, 159.259_584, 31.740_416),
            (221, 194.299_359, 26.700_641),
            (198, 229.201_879, -31.201_879),
            (233, 249.971_499, -16.971_499),
            (228, 260.072_432, -32.072_432),
        ]
    );
    // It says all three pass 289 where they passed 228: over by 61,
    // where the first fit was over by 149.6.
    assert_eq!(
        fit["all_together"],
        json!({
            "predicted_share": 0.872_985,
            "predicted": 288.958_101,
            "really_passed": 228,
            "predicted_over_by": 60.958_101,
        })
    );
    assert_eq!(
        (&fit["squares_left_over"], &fit["rounds"]),
        (&json!(0.041_518), &json!(10))
    );
    let ranks = &credit["ranks"];
    assert_eq!(
        ranks["families_by_weight_of_the_second_fit"],
        json!([["Phi-4-mini"], ["SmolLM3-3B"], ["Qwen3.5 2B"]])
    );
    assert_eq!(
        (
            &ranks["the_second_fit_ranks_the_families_as_what_is_lost_does"],
            &ranks["the_second_fit_ranks_the_families_as_shapley_values_do"],
        ),
        (&json!(false), &json!(true))
    );
}

/// The commit the checks of 7 December were made from.
const COMMIT_OF_THE_CHECKS: &str = "532d41ea158fa0a9abe59b3edb46356aed99abd8";

/// The families as the plan of the missing checks names its solvers:
/// for each, where it stands among [`FAMILIES`]. Phi-4-mini, then
/// Qwen3.5 2B, then SmolLM3-3B.
const NAMED_FOR_THE_CHECKS: [usize; 3] = [2, 0, 1];

/// What each family's own structure holds of each task: the text the
/// family handed in, and what the judge made of it.
fn each_family_alone() -> Vec<std::collections::BTreeMap<String, (Option<String>, bool)>> {
    FAMILIES
        .iter()
        .enumerate()
        .map(|(at, (letter, _))| {
            tasks_of(&left(&format!("gate-{letter}"), "results.json"))
                .iter()
                .map(|line| {
                    let handed = &line["handed_in"]["by_node"][format!("solver-{}", at + 1)];
                    (
                        line["task"].as_str().unwrap().to_owned(),
                        (
                            handed["text_sha256"].as_str().map(str::to_owned),
                            line["measures"]["passed"].as_bool().unwrap(),
                        ),
                    )
                })
                .collect()
        })
        .collect()
}

/// The run that made the checks no record held, by its own manifest
/// and results: made from the lab's code as committed, of its plan, on
/// the 29 tasks, with no model asked. For each task the gate checked
/// first the answer whose check was missing. 27 passed and two failed,
/// and for those two it went on to an answer whose check was on record
/// already. What the judge made of each answer taken is what it made
/// of that text in the family's own structure.
#[test]
fn the_checks_that_were_missing_were_made_as_their_plan_says_and_asked_no_model() {
    let plan = plan("checks-pqs");
    let manifest = left("checks-pqs", "manifest.json");
    assert_eq!(manifest["experiment"], plan.name.as_str());
    assert_eq!(
        manifest["code"],
        json!([{ "commit": COMMIT_OF_THE_CHECKS, "differs_from_it": [] }])
    );
    for model in manifest["models"].as_array().unwrap() {
        assert_eq!(model["runtime"], Value::Null);
    }
    let handed_in = &manifest["stores"][0]["answers_handed_in"];
    assert_eq!(
        (
            &handed_in["tasks_taken_up"],
            &handed_in["tasks_left_out"],
            &handed_in["taken"],
            &handed_in["rule"],
        ),
        (
            &json!(29),
            &json!({}),
            &json!("without_appended_tests"),
            &json!("appended/1"),
        )
    );
    let results = left("checks-pqs", "results.json");
    let store = &results["stores"][0];
    // The nodes in the solvers' places made no call. The gate made 31,
    // each a check in a container, and it is no model.
    for (node, said) in store["nodes"].as_object().unwrap() {
        if node.starts_with("solver-") {
            assert_eq!(said["calls_made"].as_u64().unwrap_or(0), 0, "{node}");
        }
    }
    let gate = &store["nodes"]["selecting-gate"];
    assert_eq!(
        (&gate["calls_made"], &gate["calls_reused"], &gate["model"]),
        (&json!(31), &json!(0), &Value::Null)
    );
    // Whose check the second credit said was missing, task by task.
    let second = json_of(&experiments().join("credit/shares-2/out/credit.json"));
    let missing: std::collections::BTreeMap<&str, &Value> = second["under_every_order"]["checks"]
        ["never_checked"]
        .as_array()
        .unwrap()
        .iter()
        .map(|one| (one["task"].as_str().unwrap(), &one["the_answer_of"]))
        .collect();
    let alone = each_family_alone();
    let whole = left("gate-qsp", "results.json");
    let tasks = tasks_of(&results);
    assert_eq!(tasks.len(), 29);
    let (mut checks, mut first_passed, mut passed) = (0, 0, 0);
    let mut failed = Vec::new();
    for line in tasks {
        let task = line["task"].as_str().unwrap();
        assert_eq!(line["finished"], true, "{task}");
        let in_the_whole = tasks_of(&whole)
            .iter()
            .find(|there| there["task"] == line["task"])
            .unwrap();
        assert_eq!(line["digest"], in_the_whole["digest"], "{task}");
        // Each solver here hands in the text its family handed in to
        // the structure of all three.
        let text_here = |solver: usize| {
            &line["handed_in"]["by_node"][format!("solver-{}", solver + 1)]["text_sha256"]
        };
        for (solver, family) in NAMED_FOR_THE_CHECKS.into_iter().enumerate() {
            assert_eq!(
                text_here(solver),
                &in_the_whole["handed_in"]["by_node"][format!("solver-{}", family + 1)]
                    ["text_sha256"],
                "{task}"
            );
        }
        let last = line["trail"].as_array().unwrap().last().unwrap();
        let turn = turn_of(task, 3);
        assert_eq!(last["turn"], turn, "{task}");
        // The first answer checked is the one shown first, and it is
        // of the family whose check was missing.
        let checked = last["checked"].as_array().unwrap();
        assert_eq!(checked[0]["from"], format!("solver-{}", turn + 1), "{task}");
        let family = FAMILIES[NAMED_FOR_THE_CHECKS[turn]].1;
        assert_eq!(missing[task], &json!([family]), "{task}");
        checks += checked.len();
        if checked[0]["passed"] == true {
            first_passed += 1;
            assert_eq!(checked.len(), 1, "{task}");
        } else {
            failed.push((task, family));
            // It went on to one answer more, which passed.
            assert_eq!(checked.len(), 2, "{task}");
            assert_eq!(checked[1]["passed"], true, "{task}");
        }
        // The answer taken is a family's text, and the judge made of it
        // what it made of that text in the family's own structure.
        let taken = (0..3)
            .find(|solver| last["chosen_from"] == format!("solver-{}", solver + 1))
            .unwrap();
        let (text, verdict) = &alone[NAMED_FOR_THE_CHECKS[taken]][task];
        assert_eq!(line["answer_sha256"], json!(text), "{task}");
        assert_eq!(line["measures"]["passed"], *verdict, "{task}");
        passed += u64::from(*verdict);
    }
    assert_eq!((checks, first_passed, passed), (31, 27, 22));
    assert_eq!(
        failed,
        [
            ("mbpp-plus/0172", "Qwen3.5 2B"),
            ("mbpp-plus/0629", "Phi-4-mini")
        ]
    );
}

/// A number as a credit file gives it: plain, or under `value`.
fn number(said: &Value) -> Option<f64> {
    said.as_f64().or_else(|| said["value"].as_f64())
}

/// Every place under `then` that gives a number at two ends, with the
/// two ends `now` gives there: where it stands, and the four numbers.
fn two_ends_then_and_now(
    then: &Value,
    now: &Value,
    at: &str,
    found: &mut Vec<(String, [f64; 2], [f64; 2])>,
) {
    match then {
        Value::Object(parts) => {
            let ends = |of: &Value| Some([number(&of["lowest"])?, number(&of["highest"])?]);
            if let Some(ends_then) = ends(then) {
                let ends_now =
                    ends(now).unwrap_or_else(|| panic!("{at} has no two ends now: {now}"));
                found.push((at.to_owned(), ends_then, ends_now));
                return;
            }
            for (word, part) in parts {
                two_ends_then_and_now(part, &now[word], &format!("{at}/{word}"), found);
            }
        }
        Value::Array(listed) => {
            for (place, part) in listed.iter().enumerate() {
                two_ends_then_and_now(part, &now[place], &format!("{at}[{place}]"), found);
            }
        }
        _ => {}
    }
}

/// What `grx-lab credit` wrote from the third plan is what it writes
/// from it now, and the store of checks it reads beside the three is
/// the file that stands in the repository, by its digest. Outside what
/// is said under every order, it is the second credit: the 29 checks
/// change nothing there. Under every order, each number the second
/// gave at two ends is one number now, and it lies between those ends.
#[test]
fn the_third_credit_that_was_written_is_what_the_records_give() {
    let plan = CreditPlan::load(&experiments().join("credit/shares-3/plan.json")).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let report = credit(&plan, dir.path()).unwrap();
    assert_eq!((report.structures, report.tasks), (14, 331));
    let stands = json_of(&experiments().join("credit/shares-3/out/credit.json"));
    assert_eq!(stands["rule"], CREDIT_RULE);
    assert_eq!(
        without_places(json_of(&report.credit)),
        without_places(stands.clone())
    );
    let read = stands["under_every_order"]["checks"]["read_also_from"]
        .as_array()
        .unwrap();
    assert_eq!(read.len(), 4);
    let second = json_of(&experiments().join("credit/shares-2/out/credit.json"));
    // The three stores of the second plan are read as they were.
    let mut the_three = without_places(stands.clone());
    let the_three = the_three["under_every_order"]["checks"]["read_also_from"]
        .as_array_mut()
        .unwrap();
    the_three.pop();
    assert_eq!(
        json!(the_three),
        without_places(second.clone())["under_every_order"]["checks"]["read_also_from"]
    );
    // The fourth is the store of the checks made on 7 December.
    let made = experiments().join("credit/checks-pqs/out/results.json");
    assert!(read[3]["results"]
        .as_str()
        .unwrap()
        .ends_with("checks-pqs/out/results.json"));
    assert_eq!(
        (
            &read[3]["experiment"],
            &read[3]["store"],
            &read[3]["sha256"],
            &read[3]["checks_of_a_text_handed_in_here"],
            &read[3]["of_a_selecting_gate"],
        ),
        (
            &json!("credit-checks-pqs"),
            &json!("first"),
            &json!(digest_of(&std::fs::read(&made).unwrap())),
            &json!(31),
            &json!({ "tasks": 29, "every_one_came_out_as_it_was_recorded": true }),
        )
    );

    // Outside what is said under every order, nothing has changed but
    // the rule's name.
    let rest = |said: &Value| {
        let mut said = without_places(said.clone());
        let parts = said.as_object_mut().unwrap();
        parts.remove("rule");
        parts.remove("under_every_order").unwrap();
        said
    };
    assert_eq!(second["rule"], "credit/2");
    assert_eq!(rest(&second), rest(&stands));

    // Under every order: 65 numbers were given at two ends, 51 of them
    // with two ends that differ. Each is one number now, between the
    // two.
    let mut found = Vec::new();
    two_ends_then_and_now(
        &second["under_every_order"],
        &stands["under_every_order"],
        "",
        &mut found,
    );
    assert_eq!(found.len(), 65);
    let mut were_open = 0;
    for (at, then, now) in &found {
        assert!(
            now[0] == now[1] && then[0] - 1e-6 <= now[0] && now[0] <= then[1] + 1e-6,
            "{at}: {then:?} is now {now:?}"
        );
        were_open += usize::from(then[0] != then[1]);
    }
    assert_eq!(were_open, 51);
}

/// The figures the record reports under every order with the 29
/// checks made, as `grx-lab credit` wrote them from the third plan:
/// every check is on record, no task is left open, and each figure is
/// one number.
#[test]
fn with_every_check_on_record_each_figure_under_every_order_is_one_number() {
    let credit = json_of(&experiments().join("credit/shares-3/out/credit.json"));
    let every = &credit["under_every_order"];
    let checks = &every["checks"];
    // 936 texts: 721 checked in the structures, and 215 only in the
    // four other stores. 215 is the 186 of the second credit and the
    // 29 that were missing.
    assert_eq!(
        (
            &checks["texts"],
            &checks["checked_in_the_structures"],
            &checks["of_them_checked_elsewhere_too_and_alike"],
            &checks["checked_only_elsewhere"],
            &checks["checked_two_ways"],
            &checks["never_checked"],
        ),
        (
            &json!(936),
            &json!(721),
            &json!(561),
            &json!(215),
            &json!([]),
            &json!([]),
        )
    );
    assert_eq!(every["tasks_the_records_do_not_fix"], json!([]));
    // Every number says the records fix it. There are 39: what the
    // gate adds to each of the seven structures, each of the twelve
    // orders less its first family alone, and the twenty of the shares.
    let mut fixed = Vec::new();
    said_to_be_fixed(every, &mut fixed);
    assert_eq!(fixed, [true; 39]);

    // Each structure: as it was run with the first answer and with the
    // gate, the mean of the orders with the first answer and with the
    // gate, what the gate adds, and its interval.
    let wanted: [(&str, u64, u64, &str, &str, &str, [f64; 2]); 7] = [
        ("q", 158, 158, "158", "158", "0", [0.0, 0.0]),
        ("s", 191, 191, "191", "191", "0", [0.0, 0.0]),
        ("p", 221, 221, "221", "221", "0", [0.0, 0.0]),
        ("qs", 177, 198, "175", "199", "24", [18.0, 30.5]),
        ("qp", 203, 233, "192", "226", "34", [27.0, 41.0]),
        ("sp", 204, 228, "209", "457/2", "39/2", [13.5, 25.5]),
        (
            "qsp",
            196,
            228,
            "577/3",
            "453/2",
            "205/6",
            [27.333_333, 41.333_333],
        ),
    ];
    let structures = every["structures"].as_array().unwrap();
    assert_eq!(structures.len(), 7);
    for (made, (set, first, gate, mean_first, mean_gate, adds, interval)) in
        structures.iter().zip(wanted)
    {
        let families: Vec<&str> = FAMILIES
            .iter()
            .filter(|(letter, _)| set.contains(*letter))
            .map(|(_, name)| *name)
            .collect();
        assert_eq!(made["families"], json!(families));
        assert_eq!(
            made["as_it_was_run"],
            json!({ "with_the_first_answer": first, "with_the_taker": gate }),
            "{set}"
        );
        let mean = &made["mean_of_the_orders"];
        assert_eq!(
            mean["with_the_first_answer"]["exactly"], mean_first,
            "{set}"
        );
        assert_eq!(
            two_ends(&mean["with_the_taker"]),
            (mean_gate, mean_gate),
            "{set}"
        );
        assert_eq!(two_ends(&made["the_taker_adds"]), (adds, adds), "{set}");
        assert_eq!(
            two_intervals(&made["the_taker_adds"]),
            (interval.to_vec(), interval.to_vec()),
            "{set}"
        );
        assert_eq!(made["tasks_the_records_do_not_fix"], 0, "{set}");
    }

    // The shares on that baseline. For each node: what is lost without
    // it, its Shapley value, and the value's interval.
    let owed = |game: &str, wanted: &[(&str, &str, &str, [f64; 2])]| {
        let said = every["shares"][game]["by_node"].as_array().unwrap();
        assert_eq!(said.len(), wanted.len());
        for (said, (node, lost, shapley, interval)) in said.iter().zip(wanted) {
            assert_eq!(said["node"], *node);
            assert_eq!(
                two_ends(&said["lost_when_left_out"]["lost"]),
                (*lost, *lost),
                "{node}"
            );
            assert_eq!(two_ends(&said["shapley"]), (*shapley, *shapley), "{node}");
            assert_eq!(
                two_intervals(&said["shapley"]),
                (interval.to_vec(), interval.to_vec()),
                "{node}"
            );
        }
        assert_eq!(
            two_ends(&every["shares"][game]["all_together"]),
            ("453/2", "453/2")
        );
    };
    owed(
        "of_every_node_with_the_first_answer_taken_where_the_taker_is_not",
        &[
            ("Qwen3.5 2B", "-2", "433/9", [39.305_556, 57.0]),
            ("SmolLM3-3B", "1/2", "1229/18", [59.277_778, 77.305_556]),
            ("Phi-4-mini", "55/2", "856/9", [85.25, 104.805_556]),
            // The gate, on the mean of the orders: 15, where it was
            // 14.25 as the structures were run.
            ("the selecting gate", "205/6", "15", [12.25, 17.916_667]),
        ],
    );
    owed(
        "of_the_families_with_the_taker_in_every_structure",
        &[
            ("Qwen3.5 2B", "-2", "325/6", [45.555_556, 62.833_333]),
            ("SmolLM3-3B", "1/2", "863/12", [62.944_444, 81.0]),
            ("Phi-4-mini", "55/2", "1205/12", [90.222_222, 110.777_778]),
        ],
    );
    let gate = &every["shares"]["of_every_node_with_the_first_answer_taken_where_the_taker_is_not"]
        ["by_node"][3];
    assert_eq!(
        two_intervals(&gate["lost_when_left_out"]["lost"]),
        (vec![27.5, 41.333_333], vec![27.5, 41.333_333])
    );
    assert_eq!(
        two_ends(&gate["lost_when_left_out"]["without_it"]),
        ("577/3", "577/3")
    );
    // Each two of the families, in both games: the one's Shapley value
    // less the other's, and its interval.
    let between = |game: &str, wanted: [(&str, &str, &str, [f64; 2]); 3]| {
        let said = every["shares"][game]["between_two_families"]
            .as_array()
            .unwrap();
        assert_eq!(said.len(), 3);
        for (said, (one, other, less, interval)) in said.iter().zip(wanted) {
            assert_eq!((&said["one"], &said["other"]), (&json!(one), &json!(other)));
            let less_said = &said["shapley_of_one_less_that_of_the_other"];
            assert_eq!(two_ends(less_said), (less, less), "{one}, {other}");
            assert_eq!(
                two_intervals(less_said),
                (interval.to_vec(), interval.to_vec()),
                "{one}, {other}"
            );
        }
    };
    between(
        "of_the_families_with_the_taker_in_every_structure",
        [
            ("Qwen3.5 2B", "SmolLM3-3B", "-71/4", [-29.75, -5.75]),
            ("Qwen3.5 2B", "Phi-4-mini", "-185/4", [-61.0, -31.5]),
            ("SmolLM3-3B", "Phi-4-mini", "-57/2", [-43.5, -13.75]),
        ],
    );
    between(
        "of_every_node_with_the_first_answer_taken_where_the_taker_is_not",
        [
            (
                "Qwen3.5 2B",
                "SmolLM3-3B",
                "-121/6",
                [-32.666_667, -7.916_667],
            ),
            ("Qwen3.5 2B", "Phi-4-mini", "-47", [-61.916_667, -32.25]),
            ("SmolLM3-3B", "Phi-4-mini", "-161/6", [-41.083_333, -12.5]),
        ],
    );
}

/// One order of the third credit against its first family alone, as
/// the record reports it: the families' letters in their order, what
/// the order passes with the gate, what its first family passes alone,
/// the tasks only the order passes, the tasks only the family alone
/// passes, the interval on the one less the other, and the two words
/// said of where the families stand.
type Against<'a> = (&'a str, u64, u64, u64, u64, [f64; 2], bool, bool);

/// What Bukola asked for on 7 December, with no model asked: "all
/// three families with the gate, Phi-4-mini first, against Phi-4-mini
/// alone, task by task, with an interval. And the same for the rule
/// 'the family that passes most alone goes first' on each pair."
///
/// Alone Qwen3.5 2B passes 158, SmolLM3-3B 191 and Phi-4-mini 221. So
/// Phi-4-mini goes first with all three and in two of the pairs, and
/// SmolLM3-3B goes first before Qwen3.5 2B. With all three there are
/// two orders in which Phi-4-mini is first, and both are given.
#[test]
fn an_order_with_the_family_that_passes_most_alone_first_is_what_the_record_reports() {
    let credit = json_of(&experiments().join("credit/shares-3/out/credit.json"));
    let structures = credit["under_every_order"]["structures"]
        .as_array()
        .unwrap();
    let said = |at: usize| -> Vec<Against> {
        structures[at]["orders"]
            .as_array()
            .unwrap()
            .iter()
            .map(|order| {
                let letters: String = order["order"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|name| {
                        FAMILIES
                            .iter()
                            .find(|(_, family)| name == family)
                            .unwrap()
                            .0
                    })
                    .collect();
                let against = &order["against_its_first_family_alone"];
                let less = &against["the_structure_less_the_family_alone"];
                let count = |under: &str| {
                    let said = &against[under];
                    assert_eq!(said["lowest"], said["highest"], "{letters}: {under}");
                    said["lowest"].as_u64().unwrap()
                };
                let (gained, lost) = (
                    count("only_the_structure_passes"),
                    count("only_the_family_alone_passes"),
                );
                let with_the_gate = order["with_the_taker"]["lowest"].as_u64().unwrap();
                let alone = against["the_family_alone_passes"].as_u64().unwrap();
                // The counts are one count of the 331 tasks, and the
                // one less the other is what the order passes less
                // what the family does.
                assert_eq!(
                    count("both_pass") + gained + lost + count("neither_passes"),
                    331,
                    "{letters}"
                );
                assert_eq!(count("both_pass") + gained, with_the_gate, "{letters}");
                assert_eq!(count("both_pass") + lost, alone, "{letters}");
                assert_eq!(
                    less["lowest"]["value"].as_i64().unwrap(),
                    i64::try_from(gained).unwrap() - i64::try_from(lost).unwrap(),
                    "{letters}"
                );
                assert_eq!(less["lowest"], less["highest"], "{letters}");
                assert_eq!(less["fixed_by_the_records"], true, "{letters}");
                // The tasks are named, as many as are counted.
                for (under, many) in [
                    ("tasks_only_the_structure_passes", gained),
                    ("tasks_only_the_family_alone_passes", lost),
                    ("tasks_the_records_do_not_fix", 0),
                ] {
                    assert_eq!(
                        against[under].as_array().unwrap().len() as u64,
                        many,
                        "{letters}: {under}"
                    );
                }
                assert_eq!(
                    against["family"], order["order"][0],
                    "{letters}: the family is the first"
                );
                let interval = two_intervals(less).0;
                (
                    // The letters live as long as the test.
                    &*Box::leak(letters.into_boxed_str()),
                    with_the_gate,
                    alone,
                    gained,
                    lost,
                    [interval[0], interval[1]],
                    order["its_first_family_passes_most_alone"]
                        .as_bool()
                        .unwrap(),
                    order["every_family_stands_before_those_that_pass_fewer_alone"]
                        .as_bool()
                        .unwrap(),
                )
            })
            .collect()
    };
    // The pairs. In each, the order with the family that passes most
    // alone first is marked, and it is the second of the two.
    assert_eq!(
        said(3),
        [
            ("qs", 195, 158, 37, 0, [26.0, 48.0], false, false),
            ("sq", 203, 191, 12, 0, [6.0, 19.0], true, true),
        ]
    );
    assert_eq!(
        said(4),
        [
            ("qp", 216, 158, 58, 0, [45.0, 72.0], false, false),
            ("pq", 236, 221, 15, 0, [8.0, 23.0], true, true),
        ]
    );
    assert_eq!(
        said(5),
        [
            ("sp", 220, 191, 29, 0, [19.0, 39.0], false, false),
            ("ps", 237, 221, 16, 0, [9.0, 24.0], true, true),
        ]
    );
    // All three. Phi-4-mini is first in the last two orders: 241 and
    // 240, where alone it passes 221. Only in the last does every
    // family stand before those that pass fewer alone.
    assert_eq!(
        said(6),
        [
            ("qsp", 213, 158, 55, 0, [42.0, 68.0], false, false),
            ("qps", 221, 158, 63, 0, [49.0, 77.0], false, false),
            ("sqp", 221, 191, 30, 0, [20.0, 41.0], false, false),
            ("spq", 223, 191, 32, 0, [22.0, 43.0], false, false),
            ("pqs", 241, 221, 20, 0, [12.0, 29.0], true, false),
            ("psq", 240, 221, 19, 0, [11.0, 28.0], true, true),
        ]
    );
}

/// Every check of a text that is on record, read here by the test and
/// not by the lab's reading: the checks the gate made in the four
/// structures of two families or more and in the run of 7 December,
/// and the checks of the three gates of 3 December. A text that one
/// record passed and another failed would stop the test.
fn checks_on_record() -> std::collections::BTreeMap<(String, String), bool> {
    let mut checks = std::collections::BTreeMap::new();
    let mut put = |task: &Value, text: &Value, passed: bool| {
        let key = (
            task.as_str().unwrap().to_owned(),
            text.as_str().unwrap().to_owned(),
        );
        if let Some(before) = checks.insert(key.clone(), passed) {
            assert_eq!(before, passed, "{key:?} was checked two ways");
        }
    };
    for name in ["gate-qs", "gate-qp", "gate-sp", "gate-qsp", "checks-pqs"] {
        for line in tasks_of(&left(name, "results.json")) {
            let last = line["trail"].as_array().unwrap().last().unwrap();
            for check in last["checked"].as_array().map_or(&[][..], Vec::as_slice) {
                let from = check["from"].as_str().unwrap();
                put(
                    &line["task"],
                    &line["handed_in"]["by_node"][from]["text_sha256"],
                    check["passed"].as_bool().unwrap(),
                );
            }
        }
    }
    for (results, store) in CHECKS_ALSO_FROM {
        let results = json_of(&experiments().join(results));
        let made = results["stores"]
            .as_array()
            .unwrap()
            .iter()
            .find(|one| one["store"] == store)
            .unwrap();
        for line in made["tasks"].as_array().unwrap() {
            for step in line["trail"].as_array().unwrap() {
                if step["from"] != "gate" || !step["text_sha256"].is_string() {
                    continue;
                }
                // A draft sent back failed the check. One handed on
                // says what the check made of it.
                let passed = if step["what"] == "returned" {
                    Some(false)
                } else {
                    step["gate"]["passed"].as_bool()
                };
                if let Some(passed) = passed {
                    put(&line["task"], &step["text_sha256"], passed);
                }
            }
        }
    }
    checks
}

/// Each of the twelve orders of two families or more, replayed here
/// from the records by the gate's rule as the test writes it, passes
/// the tasks the third credit says it does. So the figures of the
/// orders rest on two workings that share no code: the lab's, and
/// this one.
///
/// The rule: the answers are shown in the order, each text once. With
/// one answer it is taken. With more, the first that passed the check
/// is taken, or the first of all if none did. The task passes where
/// the judge passed the text taken in its family's own structure.
#[test]
fn each_order_replayed_apart_from_the_lab_passes_what_the_third_credit_says() {
    let alone = each_family_alone();
    let checks = checks_on_record();
    let names: Vec<String> = tasks_of(&left("gate-qsp", "results.json"))
        .iter()
        .map(|line| line["task"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(names.len(), 331);
    let with_the_gate = |task: &str, order: &[usize]| -> bool {
        let mut shown: Vec<(&str, bool)> = Vec::new();
        for family in order {
            let (text, verdict) = &alone[*family][task];
            if let Some(text) = text {
                if !shown.iter().any(|(before, _)| before == text) {
                    shown.push((text, *verdict));
                }
            }
        }
        match shown.as_slice() {
            [] => false,
            [(_, verdict)] => *verdict,
            more => more
                .iter()
                .find(|(text, _)| checks[&(task.to_owned(), (*text).to_owned())])
                .map_or(more[0].1, |(_, verdict)| *verdict),
        }
    };
    let credit = json_of(&experiments().join("credit/shares-3/out/credit.json"));
    let mut orders = 0;
    for made in &credit["under_every_order"]["structures"]
        .as_array()
        .unwrap()[3..]
    {
        for said in made["orders"].as_array().unwrap() {
            let order: Vec<usize> = said["order"]
                .as_array()
                .unwrap()
                .iter()
                .map(|name| {
                    FAMILIES
                        .iter()
                        .position(|(_, family)| name == family)
                        .unwrap()
                })
                .collect();
            let (mut passes, mut gained, mut lost) = (0, Vec::new(), Vec::new());
            for task in &names {
                let structure = with_the_gate(task, &order);
                let first_alone = alone[order[0]][task].1;
                passes += u64::from(structure);
                if structure && !first_alone {
                    gained.push(task.as_str());
                }
                if !structure && first_alone {
                    lost.push(task.as_str());
                }
            }
            let against = &said["against_its_first_family_alone"];
            assert_eq!(
                said["with_the_taker"],
                json!({ "lowest": passes, "highest": passes }),
                "{order:?}"
            );
            assert_eq!(against["tasks_only_the_structure_passes"], json!(gained));
            assert_eq!(against["tasks_only_the_family_alone_passes"], json!(lost));
            orders += 1;
        }
    }
    assert_eq!(orders, 12);
}
