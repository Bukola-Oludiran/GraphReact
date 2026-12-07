//! Credit, worked out from results that are made here by hand: no
//! model is called, no container is run, and no store is opened.
//!
//! The results are those of a small world of three families and six
//! tasks, in which every number can be worked out on paper. The world
//! says, for each task, the order its answers are shown in, and for
//! each family's answer whether the judge passes it and whether the
//! taker's check does. What each structure made of a task is worked out
//! here by the taker's rule, as the lab's own nodes would: the first
//! answer that passes the check, or the first of all if none does; and,
//! with the first answer taken, the first.
//!
//! A structure's results say only the checks its taker made: it stops
//! at the first answer that passes. So the world's structures leave one
//! check unsaid, that of C's answer to task 1, and the tests of credit
//! under every order say it from another store, or leave it unsaid.

use std::path::{Path, PathBuf};

use graphreact_lab::compare::interval;
use graphreact_lab::credit::{credit, ChecksSpec, CreditPlan, MadeSpec, CREDIT_RULE};
use serde_json::{json, Value};

const FAMILIES: [&str; 3] = ["A", "B", "C"];
const TAKER: &str = "the gate";

/// One family's answer to a task: whether the judge passes it, and
/// whether the taker's check does.
#[derive(Clone, Copy)]
struct Answer {
    judge: bool,
    check: bool,
}

/// An answer that was given. It is wrapped so that it stands in a
/// task's row beside `None`, the answer that was not.
#[allow(clippy::unnecessary_wraps)]
const fn answer(judge: bool, check: bool) -> Option<Answer> {
    Some(Answer { judge, check })
}

/// A task of the world: the order its answers are shown in, and each
/// family's answer. `text_of` says whose text each family gave: its
/// own, unless a test lets one family give another's.
struct Task {
    text_of: [usize; 3],
    order: [usize; 3],
    answers: [Option<Answer>; 3],
}

/// Each family gave a text of its own.
const OWN: [usize; 3] = [0, 1, 2];

/// The six tasks.
///
/// 1. A is right and passes the check, and is shown first.
/// 2. C is wrong and passes the check, and is shown before A, which is
///    right. B, shown first, fails the check.
/// 3. B is right and passes the check, and is shown last, after two
///    that fail the check.
/// 4. Nobody is right and nothing passes the check.
/// 5. A and B are right and both fail the check. C gave no answer.
/// 6. C is right and fails the check, and is shown first. A is wrong
///    and passes it.
fn world() -> [Task; 6] {
    [
        Task {
            text_of: OWN,
            order: [0, 1, 2],
            answers: [
                answer(true, true),
                answer(false, true),
                answer(false, false),
            ],
        },
        Task {
            text_of: OWN,
            order: [1, 2, 0],
            answers: [
                answer(true, true),
                answer(false, false),
                answer(false, true),
            ],
        },
        Task {
            text_of: OWN,
            order: [2, 0, 1],
            answers: [
                answer(false, false),
                answer(true, true),
                answer(false, false),
            ],
        },
        Task {
            text_of: OWN,
            order: [0, 1, 2],
            answers: [
                answer(false, false),
                answer(false, false),
                answer(false, false),
            ],
        },
        Task {
            text_of: OWN,
            order: [1, 2, 0],
            answers: [answer(true, false), answer(true, false), None],
        },
        Task {
            text_of: OWN,
            order: [2, 0, 1],
            answers: [
                answer(false, true),
                answer(false, true),
                answer(true, false),
            ],
        },
    ]
}

fn node(family: usize) -> String {
    format!("solver-{}", family + 1)
}

fn text(task: usize, family: usize) -> String {
    format!("text-{}-{}", task + 1, FAMILIES[family])
}

/// The results of one structure of a world: the families of `set`
/// handed in and the others left out, with the taker or with the first
/// answer taken.
fn results_of(world: &[Task], set: [bool; 3], with_the_taker: bool) -> Value {
    let (kind, taker) = if with_the_taker {
        ("selecting_gate", "selecting-gate")
    } else {
        ("first_answer", "first-answer")
    };
    let tasks: Vec<Value> = world
        .iter()
        .enumerate()
        .map(|(at, task)| {
            // The order is the three families, turned.
            let turn = task.order[0];
            assert_eq!(task.order, [turn, (turn + 1) % 3, (turn + 2) % 3]);
            // Each text is shown once, as the first in the order to
            // give it.
            let mut shown: Vec<usize> = Vec::new();
            for family in task.order {
                if set[family]
                    && task.answers[family].is_some()
                    && !shown
                        .iter()
                        .any(|before| task.text_of[*before] == task.text_of[family])
                {
                    shown.push(family);
                }
            }
            let text = |at: usize, family: usize| text(at, task.text_of[family]);
            let of = |family: usize| task.answers[family].expect("an answer that is shown");
            // What the taker took, and what it says of its check.
            let (taken, passed_the_check) = if !with_the_taker || shown.len() < 2 {
                (shown.first().copied(), None)
            } else {
                match shown.iter().copied().find(|family| of(*family).check) {
                    Some(family) => (Some(family), Some(true)),
                    None => (shown.first().copied(), Some(false)),
                }
            };
            let names: Vec<String> = shown.iter().map(|family| node(*family)).collect();
            // The checks the taker made: of each answer in its order,
            // as far as the first that passed.
            let mut checked = Vec::new();
            if with_the_taker && shown.len() > 1 {
                for family in &shown {
                    let passed = of(*family).check;
                    checked.push(json!({
                        "answer": checked.len() + 1, "from": node(*family), "passed": passed,
                    }));
                    if passed {
                        break;
                    }
                }
            }
            let last = match taken {
                None => json!({ "from": taker, "to": "answers", "what": "unusable", "why": "none_usable" }),
                Some(family) => {
                    let mut step = json!({
                        "from": taker,
                        "to": "answers",
                        "what": "answer",
                        "chosen_from": node(family),
                        "of": names.len(),
                        "shown": names,
                        "turn": turn,
                        "text_sha256": text(at, family),
                    });
                    if with_the_taker {
                        step["passed_the_gate"] = json!(passed_the_check);
                        step["checked"] = json!(checked);
                    } else {
                        step["took"] = json!("the_first_shown");
                    }
                    step
                }
            };
            let by_node: serde_json::Map<String, Value> = (0..3)
                .map(|family| {
                    let handed = if !set[family] {
                        json!({ "outcome": "no_answer", "left_out": true, "text_sha256": null })
                    } else if task.answers[family].is_some() {
                        json!({ "outcome": "answer", "text_sha256": text(at, family) })
                    } else {
                        json!({ "outcome": "unusable", "text_sha256": null })
                    };
                    (node(family), handed)
                })
                .collect();
            json!({
                "task": format!("set/task-{}", at + 1),
                "digest": format!("sha256:task-{}", at + 1),
                "finished": true,
                "measures": { "passed": taken.is_some_and(|family| of(family).judge), "usable": taken.is_some() },
                "answer_sha256": taken.map(|family| text(at, family)),
                "handed_in": { "by_node": by_node },
                "trail": [last],
            })
        })
        .collect();
    let from: serde_json::Map<String, Value> = (0..3)
        .map(|family| {
            let mut from =
                json!({ "experiment": "solos", "store": format!("model-{}", FAMILIES[family]) });
            if !set[family] {
                from["left_out"] = json!(true);
            }
            (node(family), from)
        })
        .collect();
    json!({
        "experiment": format!("made-{}", name_of(set, with_the_taker)),
        "judge": "code-judge/3",
        "stores": [{
            "store": "first",
            "made": true,
            "structure": { "kind": kind, "solvers": [{ "model": "a" }, { "model": "b" }, { "model": "c" }] },
            "answers_handed_in_from": from,
            "answers_handed_in_as": { "taken": "without_appended_tests", "rule": "appended/1", "by_node": {} },
            "tasks": tasks,
        }],
    })
}

fn name_of(set: [bool; 3], with_the_taker: bool) -> String {
    let letters: String = (0..3)
        .filter(|family| set[*family])
        .map(|family| FAMILIES[family].to_lowercase())
        .collect();
    format!(
        "{}-{letters}",
        if with_the_taker { "gate" } else { "first" }
    )
}

/// The seven sets of the families that are not empty, smallest first.
fn sets() -> Vec<[bool; 3]> {
    let mut sets: Vec<[bool; 3]> = (1..8_usize)
        .map(|set| [set & 1 != 0, set & 2 != 0, set & 4 != 0])
        .collect();
    sets.sort_by_key(|set| set.iter().filter(|there| **there).count());
    sets
}

fn file_of(dir: &Path, set: [bool; 3], with_the_taker: bool) -> PathBuf {
    dir.join(name_of(set, with_the_taker)).join("results.json")
}

fn write(path: &Path, value: &Value) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, serde_json::to_vec_pretty(value).unwrap()).unwrap();
}

/// What a manifest says of the check a node of one store made.
fn manifest(store: &str, node: &str) -> Value {
    json!({
        "gate": { "script_sha256": "script-1", "version": "gate-1" },
        "stores": [{
            "store": store,
            "nodes": { node: { "props": { "image": "image-1", "limits": { "time_ms": 10_000 } } } },
        }],
    })
}

/// Write the results of all fourteen structures under `dir`, and give
/// the plan that names them.
fn made(dir: &Path) -> CreditPlan {
    made_of(dir, &world())
}

/// The same, of a world that is given. A structure with the taker has
/// its manifest beside its results: what it says of the taker's check.
fn made_of(dir: &Path, world: &[Task]) -> CreditPlan {
    let spec = |set: [bool; 3], with_the_taker: bool| {
        let path = file_of(dir, set, with_the_taker);
        write(&path, &results_of(world, set, with_the_taker));
        if with_the_taker {
            write(
                &path.with_file_name("manifest.json"),
                &manifest("first", "selecting-gate"),
            );
        }
        MadeSpec {
            families: (0..3)
                .filter(|family| set[*family])
                .map(|family| FAMILIES[family].to_owned())
                .collect(),
            results: file_of(dir, set, with_the_taker),
            store: "first".to_owned(),
        }
    };
    CreditPlan {
        name: "credit-test".to_owned(),
        families: FAMILIES.iter().map(|name| (*name).to_owned()).collect(),
        taker: TAKER.to_owned(),
        with_the_taker: sets().into_iter().map(|set| spec(set, true)).collect(),
        with_the_first_answer: sets().into_iter().map(|set| spec(set, false)).collect(),
        resamples: 200,
        seed: 11,
        checks_also_from: Vec::new(),
    }
}

/// Write, under `dir`, the results and the manifest of a store of a
/// solver and a gate, and give what names it. Each check is a task, a
/// text, and whether the gate passed it. A draft that failed is sent
/// back; one that passed is handed on.
fn gate_elsewhere(dir: &Path, name: &str, checks: &[(usize, &str, bool)]) -> ChecksSpec {
    let tasks: Vec<Value> = checks
        .iter()
        .map(|(task, text, passed)| {
            let draft = json!({ "from": "solver", "to": "gate", "try": 1, "what": "answer", "text_sha256": text });
            let verdict = if *passed {
                json!({
                    "from": "gate", "to": "answers", "try": 1, "what": "answer", "text_sha256": text,
                    "gate": { "passed": true, "stage": "passed", "examples": 2 },
                })
            } else {
                json!({ "from": "gate", "to": "solver", "what": "returned", "stage": "examples", "text_sha256": text })
            };
            json!({ "task": format!("set/task-{task}"), "trail": [draft, verdict] })
        })
        .collect();
    let path = dir.join(name).join("results.json");
    write(
        &path,
        &json!({
            "experiment": name,
            "stores": [{
                "store": "model-C",
                "made": true,
                "structure": { "kind": "solver_gate", "solver": { "model": "c" } },
                "tasks": tasks,
            }],
        }),
    );
    write(
        &path.with_file_name("manifest.json"),
        &manifest("model-C", "gate"),
    );
    ChecksSpec {
        results: path,
        store: "model-C".to_owned(),
    }
}

/// The world's plan, with the one check its structures leave unsaid
/// said by another store: C's answer to task 1 fails the check.
fn made_with_every_check(dir: &Path) -> CreditPlan {
    let mut plan = made(dir);
    plan.checks_also_from = vec![gate_elsewhere(dir, "gate-of-c", &[(1, "text-1-C", false)])];
    plan
}

/// The orders of one structure as they were counted: each order, what
/// it passes with the first answer taken, and what with the taker.
/// What an order is set against is left to the test of that.
fn counted(made: &Value) -> Value {
    made["orders"]
        .as_array()
        .unwrap()
        .iter()
        .map(|order| {
            json!({
                "order": order["order"],
                "with_the_first_answer": order["with_the_first_answer"],
                "with_the_taker": order["with_the_taker"],
            })
        })
        .collect()
}

/// Write, under `dir`, the results and the manifest of a store of a
/// selecting gate that was run elsewhere on some tasks of a world, and
/// give what names it. Its solvers are the world's families as `named`
/// says them, the first as `solver-1`; it shows each task's answers in
/// that order, turned by `turn`. So it checks answers that the world's
/// own structures never came to.
fn selecting_gate_elsewhere(
    dir: &Path,
    name: &str,
    world: &[Task],
    named: [usize; 3],
    turn: usize,
    tasks: &[usize],
) -> ChecksSpec {
    let there: Vec<Task> = world
        .iter()
        .map(|task| Task {
            text_of: named.map(|family| task.text_of[family]),
            order: [turn, (turn + 1) % 3, (turn + 2) % 3],
            answers: named.map(|family| task.answers[family]),
        })
        .collect();
    let mut results = results_of(&there, ALL, true);
    results["experiment"] = json!(name);
    results["stores"][0]["tasks"]
        .as_array_mut()
        .unwrap()
        .retain(|line| {
            tasks
                .iter()
                .any(|task| line["task"] == format!("set/task-{task}"))
        });
    let path = dir.join(name).join("results.json");
    write(&path, &results);
    write(
        &path.with_file_name("manifest.json"),
        &manifest("first", "selecting-gate"),
    );
    ChecksSpec {
        results: path,
        store: "first".to_owned(),
    }
}

fn worked_out(plan: &CreditPlan, out: &Path) -> Value {
    let report = credit(plan, out).unwrap();
    assert_eq!((report.structures, report.tasks), (14, 6));
    serde_json::from_slice(&std::fs::read(report.credit).unwrap()).unwrap()
}

fn refused(plan: &CreditPlan, out: &Path) -> String {
    credit(plan, out).unwrap_err().to_string()
}

/// Change the results of one structure where they stand.
fn change(dir: &Path, set: [bool; 3], with_the_taker: bool, change: impl FnOnce(&mut Value)) {
    let path = file_of(dir, set, with_the_taker);
    let mut value: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    change(&mut value);
    write(&path, &value);
}

const ALL: [bool; 3] = [true, true, true];
const A_AND_C: [bool; 3] = [true, false, true];

fn by_node<'a>(said: &'a Value, node: &str) -> &'a Value {
    said["by_node"]
        .as_array()
        .unwrap()
        .iter()
        .find(|one| one["node"] == node)
        .unwrap_or_else(|| panic!("no node `{node}` in {said}"))
}

#[test]
fn each_structure_is_counted_and_what_the_taker_adds_is_its_passes_less_the_first_answers() {
    let dir = tempfile::tempdir().unwrap();
    let plan = made(dir.path());
    let credit = worked_out(&plan, &dir.path().join("out"));
    assert_eq!(credit["credit"], "credit-test");
    // The rule by its name: the file says it, and it is the lab's.
    assert_eq!(
        (credit["rule"].as_str(), CREDIT_RULE),
        (Some("credit/3"), "credit/3")
    );
    assert_eq!(credit["tasks"], 6);
    assert_eq!(credit["families"], json!(FAMILIES));
    assert_eq!(credit["taker"], TAKER);
    // Worked out on paper from the six tasks: with the taker, then
    // with the first answer taken, then the tasks only one of the two
    // passes.
    let counted: Vec<(String, i64, i64, i64, u64, u64)> = credit["replay_without_a_node"]
        ["structures"]
        .as_array()
        .unwrap()
        .iter()
        .map(|made| {
            (
                made["families"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|name| name.as_str().unwrap())
                    .collect::<String>(),
                made["with_the_taker"].as_i64().unwrap(),
                made["with_the_first_answer"].as_i64().unwrap(),
                made["the_taker_adds"]["passes"].as_i64().unwrap(),
                made["the_taker_adds"]["passed_only_with_it"]
                    .as_u64()
                    .unwrap(),
                made["the_taker_adds"]["passed_only_with_the_first_answer"]
                    .as_u64()
                    .unwrap(),
            )
        })
        .collect();
    let line = |of: &str, with: i64, first: i64, only_with: u64, only_first: u64| {
        (
            of.to_owned(),
            with,
            first,
            with - first,
            only_with,
            only_first,
        )
    };
    assert_eq!(
        counted,
        [
            // One family: nothing to choose between, and no check.
            line("A", 3, 3, 0, 0),
            line("B", 2, 2, 0, 0),
            line("C", 1, 1, 0, 0),
            // A and B: the check turns B down for A in task 2, and A
            // down for B in task 3.
            line("AB", 4, 2, 2, 0),
            // A and C: in task 6 the check turns the right answer down.
            line("AC", 2, 3, 0, 1),
            line("BC", 2, 2, 1, 1),
            line("ABC", 3, 3, 1, 1),
        ]
    );
    // The interval on what the taker adds is drawn from what each task
    // adds: for A and B, one in tasks 2 and 3 and nothing in the rest.
    let (lower, upper) = interval(
        &[0.0, 1.0, 1.0, 0.0, 0.0, 0.0],
        200,
        11,
        ("credit-test", "the taker adds to A, B"),
    )
    .unwrap();
    let said = &credit["replay_without_a_node"]["structures"][3]["the_taker_adds"]["interval"];
    assert!(
        (said[0].as_f64().unwrap() - lower * 6.0).abs() < 1e-6,
        "{said}"
    );
    assert!(
        (said[1].as_f64().unwrap() - upper * 6.0).abs() < 1e-6,
        "{said}"
    );
    // Every answer was judged alike wherever it was taken.
    assert_eq!(
        credit["replay_without_a_node"]["the_same_answer_judged_otherwise"],
        json!([])
    );
    // What was read is said, with the digest of each file.
    let read = credit["read"]["with_the_taker"].as_array().unwrap();
    assert_eq!(read.len(), 7);
    assert_eq!(read[4]["families"], json!(["A", "C"]));
    assert_eq!(read[4]["experiment"], "made-gate-ac");
    assert_eq!(read[4]["structure"], "selecting_gate");
    assert_eq!(
        read[4]["sha256"],
        graphreact_lab::needle::file_digest(&file_of(dir.path(), A_AND_C, true)).unwrap()
    );
    assert_eq!(
        credit["read"]["with_the_first_answer"][6]["structure"],
        "first_answer"
    );
    assert_eq!(
        credit["said_alike_by_every_structure"]["answers_handed_in_as"],
        json!({ "taken": "without_appended_tests", "rule": "appended/1" })
    );
}

#[test]
fn a_family_is_owed_what_is_lost_without_it_and_its_shapley_value_with_the_working() {
    let dir = tempfile::tempdir().unwrap();
    let plan = made(dir.path());
    let credit = worked_out(&plan, &dir.path().join("out"));
    // The game of the three families, the taker in every structure:
    // A 3, B 2, C 1, AB 4, AC 2, BC 2, ABC 3.
    let game = &credit["shares"]["of_the_families_with_the_taker_in_every_structure"];
    assert_eq!(game["all_together"], 3);
    let owed = |node: &str| {
        let said = by_node(game, node);
        (
            said["lost_when_left_out"]["without_it"].as_i64().unwrap(),
            said["lost_when_left_out"]["lost"].as_i64().unwrap(),
            said["shapley"]["exactly"].as_str().unwrap().to_owned(),
        )
    };
    // Without A the others pass 2 of the 3; without C they pass 4:
    // C costs a pass. A's value is 3/3 + (4-2)/6 + (2-1)/6 + (3-2)/3.
    assert_eq!(owed("A"), (2, 1, "11/6".to_owned()));
    assert_eq!(owed("B"), (2, 1, "4/3".to_owned()));
    assert_eq!(owed("C"), (4, -1, "-1/6".to_owned()));
    assert_eq!(game["the_values_add_up_to"], "3");
    assert!((by_node(game, "A")["shapley"]["value"].as_f64().unwrap() - 11.0 / 6.0).abs() < 1e-6);
    // The working of A's value: each set it can join, smallest first.
    assert_eq!(
        by_node(game, "A")["shapley"]["working"],
        json!([
            { "joins": [], "passes_before": 0, "passes_after": 3, "adds": 3, "weight": "1/3" },
            { "joins": ["B"], "passes_before": 2, "passes_after": 4, "adds": 2, "weight": "1/6" },
            { "joins": ["C"], "passes_before": 1, "passes_after": 2, "adds": 1, "weight": "1/6" },
            { "joins": ["B", "C"], "passes_before": 2, "passes_after": 3, "adds": 1, "weight": "1/3" },
        ])
    );
    // The intervals are drawn from what each task adds. What is lost
    // without A: task 1 alone. A's value by task: in task 1 it adds a
    // pass to every set, and so on.
    let of = |by_task: &[f64], label: &str| {
        let (lower, upper) = interval(by_task, 200, 11, ("credit-test", label)).unwrap();
        (lower * 6.0, upper * 6.0)
    };
    let close = |said: &Value, wanted: (f64, f64)| {
        assert!(
            (said[0].as_f64().unwrap() - wanted.0).abs() < 1e-6
                && (said[1].as_f64().unwrap() - wanted.1).abs() < 1e-6,
            "{said} is not {wanted:?}"
        );
    };
    close(
        &by_node(game, "A")["lost_when_left_out"]["interval"],
        of(
            &[1.0, 0.0, 0.0, 0.0, 0.0, 0.0],
            "the families: lost without A",
        ),
    );
    // Task by task, A's value: 1; 1/3 + 1/6; -1/6 (it is shown before
    // B's right answer, and with C alone nothing changes); 0; 1/3 +
    // 1/6 (alone and with C, which gave no answer); -1/3 - 1/6 - 1/6
    // + ... worked out below from the sets.
    let third = 1.0 / 3.0;
    let sixth = 1.0 / 6.0;
    let by_task = [
        // 1: A alone passes; with B it passes where B alone fails;
        // with C the same; with both the same.
        third + sixth + sixth + third,
        // 2: alone it passes; B alone fails and A, B passes; C alone
        // fails and A, C fails; B, C fails and all fail.
        third + sixth,
        // 3: alone it fails; B alone passes and so does A, B; C alone
        // fails and so does A, C; B, C passes and so do all.
        0.0,
        // 4: nothing passes.
        0.0,
        // 5: alone it passes; B alone passes and so does A, B; C alone
        // gave nothing and A, C passes; B, C passes and so do all.
        third + sixth,
        // 6: alone it fails; A, B fails as B does; C alone passes and
        // A, C fails; B, C fails and all fail.
        -sixth,
    ];
    assert!((by_task.iter().sum::<f64>() - 11.0 / 6.0).abs() < 1e-9);
    close(
        &by_node(game, "A")["shapley"]["interval"],
        of(&by_task, "the families: Shapley value of A"),
    );

    // The game of every node: without the taker, the first answer is
    // taken. First answers: A 3, B 2, C 1, AB 2, AC 3, BC 2, ABC 3.
    let game =
        &credit["shares"]["of_every_node_with_the_first_answer_taken_where_the_taker_is_not"];
    let owed = |node: &str| {
        let said = by_node(game, node);
        (
            said["lost_when_left_out"]["lost"].as_i64().unwrap(),
            said["shapley"]["exactly"].as_str().unwrap().to_owned(),
        )
    };
    assert_eq!(owed("A"), (1, "7/4".to_owned()));
    assert_eq!(owed("B"), (1, "13/12".to_owned()));
    assert_eq!(owed("C"), (-1, "1/12".to_owned()));
    // The taker: nothing is lost without it among all three, and it
    // adds 2 - 1 + 0 over the three pairs, each at a weight of 1/12.
    assert_eq!(owed(TAKER), (0, "1/12".to_owned()));
    assert_eq!(game["the_values_add_up_to"], "3");
    let working = by_node(game, TAKER)["shapley"]["working"]
        .as_array()
        .unwrap();
    assert_eq!(working.len(), 8);
    assert_eq!(
        working[0],
        json!({ "joins": [], "passes_before": 0, "passes_after": 0, "adds": 0, "weight": "1/4" })
    );
    assert_eq!(
        working[4],
        json!({ "joins": ["A", "B"], "passes_before": 2, "passes_after": 4, "adds": 2, "weight": "1/12" })
    );
    assert_eq!(
        working[7],
        json!({ "joins": ["A", "B", "C"], "passes_before": 3, "passes_after": 3, "adds": 0, "weight": "1/4" })
    );
    // A family joins sets with the taker and without it.
    let working = by_node(game, "C")["shapley"]["working"].as_array().unwrap();
    assert_eq!(
        working[3],
        json!({ "joins": [TAKER], "passes_before": 0, "passes_after": 1, "adds": 1, "weight": "1/12" })
    );
    assert_eq!(
        working[7],
        json!({ "joins": ["A", "B", TAKER], "passes_before": 4, "passes_after": 3, "adds": -1, "weight": "1/4" })
    );
}

#[test]
fn one_weight_a_family_is_fitted_to_the_smaller_structures_and_set_against_the_whole() {
    let dir = tempfile::tempdir().unwrap();
    let plan = made(dir.path());
    let credit = worked_out(&plan, &dir.path().join("out"));
    let fitted = &credit["fitted_weights"];
    // Each family is in three of the six structures, and each two are
    // together in one: a weight is (4 x its own three - the others'
    // threes) / 10. A's three pass 3 + 4 + 2 = 9, B's 8 and C's 5.
    assert_eq!(
        fitted["weights"],
        json!([
            { "family": "A", "weight": 2.3, "exactly": "23/10" },
            { "family": "B", "weight": 1.8, "exactly": "9/5" },
            { "family": "C", "weight": 0.3, "exactly": "3/10" },
        ])
    );
    let rows: Vec<(String, i64, f64, f64)> = fitted["fitted_to"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| {
            (
                row["families"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|name| name.as_str().unwrap())
                    .collect(),
                row["passed"].as_i64().unwrap(),
                row["fitted"].as_f64().unwrap(),
                row["left_over"].as_f64().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        rows,
        [
            ("A".to_owned(), 3, 2.3, 0.7),
            ("B".to_owned(), 2, 1.8, 0.2),
            ("C".to_owned(), 1, 0.3, 0.7),
            ("AB".to_owned(), 4, 4.1, -0.1),
            ("AC".to_owned(), 2, 2.6, -0.6),
            ("BC".to_owned(), 2, 2.1, -0.1),
        ]
    );
    // The whole is not one of the six. The weights say 4.4 of 6, and
    // it passed 3.
    assert_eq!(
        fitted["all_together"],
        json!({
            "predicted": 4.4,
            "predicted_exactly": "22/5",
            "really_passed": 3,
            "predicted_over_by": 1.4,
        })
    );
    // The ranks: what is lost puts A and B together; the values and
    // the weights put A first.
    let ranks = &credit["ranks"];
    assert_eq!(
        ranks["families_by_what_is_lost_when_left_out"],
        json!([["A", "B"], ["C"]])
    );
    assert_eq!(
        ranks["families_by_shapley_value"],
        json!([["A"], ["B"], ["C"]])
    );
    assert_eq!(
        ranks["families_by_fitted_weight"],
        json!([["A"], ["B"], ["C"]])
    );
    assert_eq!(
        ranks["nodes_by_shapley_value_of_every_node"],
        json!([["A"], ["B"], ["C", TAKER]])
    );
    assert_eq!(
        ranks["fitted_weights_rank_the_families_as_what_is_lost_does"],
        false
    );
    assert_eq!(
        ranks["fitted_weights_rank_the_families_as_shapley_values_do"],
        true
    );
}

#[test]
fn success_and_blame_are_read_task_by_task_from_the_structure_of_them_all() {
    let dir = tempfile::tempdir().unwrap();
    // In task 1, let B have given A's own text, which is right and
    // passes the check: A's is still the one taken, as the first to
    // give it.
    let mut world = world();
    world[0].answers[1] = world[0].answers[0];
    world[0].text_of = [0, 0, 2];
    let plan = made_of(dir.path(), &world);
    let credit = worked_out(&plan, &dir.path().join("out"));
    // The text A and B gave to task 1 is one text: 16 in all, where
    // each family's own would be 17. The check of C's is still the one
    // that no taker came to.
    let checks = &credit["under_every_order"]["checks"];
    assert_eq!(
        (
            &checks["texts"],
            &checks["checked_in_the_structures"],
            &checks["never_checked"],
        ),
        (
            &json!(16),
            &json!(15),
            &json!([{ "task": "set/task-1", "the_answer_of": ["C"] }])
        )
    );
    let said = &credit["success_and_blame"];
    assert_eq!(said["read_from"]["experiment"], "made-gate-abc");
    assert_eq!(
        (
            &said["passed"],
            &said["failed_where_a_family_passes_alone"],
            &said["failed_where_no_family_passes_alone"],
            &said["no_answer_to_take"]
        ),
        (&json!(3), &json!(2), &json!(1), &json!(0))
    );
    // Task 1 passed on A's answer and task 6 failed on it, where C
    // passes alone; task 4 failed on it where nobody passes. Tasks 3
    // and 5 passed on B's. Task 2 failed on C's, where A passes alone.
    assert_eq!(
        said["by_node"],
        json!([
            {
                "node": "A", "success": 1, "blame": 1, "answers_taken": 3,
                "taken_and_failed_where_no_family_passes_alone": 1,
                "taken_where_another_family_gave_the_same_answer": 1,
            },
            {
                "node": "B", "success": 2, "blame": 0, "answers_taken": 2,
                "taken_and_failed_where_no_family_passes_alone": 0,
                "taken_where_another_family_gave_the_same_answer": 0,
            },
            {
                "node": "C", "success": 0, "blame": 1, "answers_taken": 1,
                "taken_and_failed_where_no_family_passes_alone": 0,
                "taken_where_another_family_gave_the_same_answer": 0,
            },
            // The taker passed the answer taken in tasks 1 and 3, which
            // passed, and in tasks 2 and 6, which failed where a family
            // passes alone. In task 5 it passed nothing, and in task 4
            // nothing could pass.
            { "node": TAKER, "success": 2, "blame": 2 },
        ])
    );
    assert_eq!(
        said["the_taker_by_what_it_did"],
        json!({
            "blame: passed the answer taken, and the task failed where a family passes alone": 2,
            "passed no answer, took the first, and the task failed where no family passes alone": 1,
            "passed no answer, took the first, and the task passed": 1,
            "success: passed the answer taken, and the task passed": 2,
        })
    );
    let tasks = said["tasks"].as_array().unwrap();
    assert_eq!(
        tasks[0],
        json!({
            "task": "set/task-1", "outcome": "passed", "taken_from": "A",
            "the_taker": "passed_the_answer_taken", "pass_alone": ["A", "B"],
            "also_gave_the_answer_taken": ["B"],
        })
    );
    assert_eq!(
        tasks[5],
        json!({
            "task": "set/task-6", "outcome": "failed_where_a_family_passes_alone", "taken_from": "A",
            "the_taker": "passed_the_answer_taken", "pass_alone": ["C"],
            "also_gave_the_answer_taken": [],
        })
    );
    assert_eq!(tasks[3]["outcome"], "failed_where_no_family_passes_alone");
    assert_eq!(tasks[4]["the_taker"], "passed_none_and_took_the_first");
    assert_eq!(tasks[4]["pass_alone"], json!(["A", "B"]));
    // By success B and the taker stand first; by blame the taker does
    // alone, and B is last.
    assert_eq!(
        credit["ranks"]["nodes_by_success"],
        json!([["B", TAKER], ["A"], ["C"]])
    );
    assert_eq!(
        credit["ranks"]["nodes_by_blame"],
        json!([[TAKER], ["A", "C"], ["B"]])
    );
    assert_eq!(
        credit["ranks"]["success_and_blame_rank_the_nodes_alike"],
        false
    );
}

/// A task on which nobody gave an answer has nothing to take. It is
/// counted aside: it is nobody's success and nobody's blame, and the
/// taker did nothing on it.
#[test]
fn a_task_with_no_answer_to_take_is_counted_aside_and_is_nobodys() {
    let dir = tempfile::tempdir().unwrap();
    // In task 4, where nobody is right, let nobody have answered.
    let mut world = world();
    world[3].answers = [None, None, None];
    let plan = made_of(dir.path(), &world);
    let whole: Value =
        serde_json::from_slice(&std::fs::read(file_of(dir.path(), ALL, true)).unwrap()).unwrap();
    assert_eq!(
        whole["stores"][0]["tasks"][3]["trail"],
        json!([{
            "from": "selecting-gate", "to": "answers", "what": "unusable", "why": "none_usable",
        }])
    );
    let credit = worked_out(&plan, &dir.path().join("out"));
    let said = &credit["success_and_blame"];
    assert_eq!(
        (
            &said["passed"],
            &said["failed_where_a_family_passes_alone"],
            &said["failed_where_no_family_passes_alone"],
            &said["no_answer_to_take"]
        ),
        (&json!(3), &json!(2), &json!(1), &json!(1))
    );
    // A's answer is no longer the one taken in task 4.
    assert_eq!(
        by_node(said, "A"),
        &json!({
            "node": "A", "success": 1, "blame": 1, "answers_taken": 2,
            "taken_and_failed_where_no_family_passes_alone": 0,
            "taken_where_another_family_gave_the_same_answer": 0,
        })
    );
    assert_eq!(
        by_node(said, TAKER),
        &json!({ "node": TAKER, "success": 2, "blame": 2 })
    );
    // The taker is said to have done nothing on it: five tasks are
    // under what it did, and not six.
    assert_eq!(
        said["the_taker_by_what_it_did"],
        json!({
            "blame: passed the answer taken, and the task failed where a family passes alone": 2,
            "passed no answer, took the first, and the task passed": 1,
            "success: passed the answer taken, and the task passed": 2,
        })
    );
    assert_eq!(
        said["tasks"][3],
        json!({
            "task": "set/task-4", "outcome": "failed_where_no_family_passes_alone",
            "taken_from": null, "the_taker": null, "pass_alone": [],
            "also_gave_the_answer_taken": [],
        })
    );
}

/// Each interval has draws of its own: the plan's name and what the
/// interval is of are what its draws are made from, with the plan's
/// seed. With the tasks drawn once, an interval's two ends are that one
/// draw's sum, so twelve seeds give twelve draws, and a quantity drawn
/// under another name gives another twelve.
#[test]
fn each_interval_is_drawn_under_the_plans_seed_and_a_name_of_its_own() {
    let dir = tempfile::tempdir().unwrap();
    let mut plan = made(dir.path());
    plan.resamples = 1;
    // What each task adds to four quantities. With A and B the taker
    // adds a pass in tasks 2 and 3. With all three it adds one in task
    // 3 and loses one in task 6, and what is lost without the taker in
    // the game of every node is the same thing under another name.
    // Without A in the game of the families, task 1 is lost.
    let with_a_and_b = [0.0, 1.0, 1.0, 0.0, 0.0, 0.0];
    let with_all = [0.0, 0.0, 1.0, 0.0, 0.0, -1.0];
    let without_a = [1.0, 0.0, 0.0, 0.0, 0.0, 0.0];
    let mut drawn: Vec<[Value; 4]> = Vec::new();
    for seed in 1..=12 {
        plan.seed = seed;
        let credit = worked_out(&plan, &dir.path().join("out"));
        let of = |by_task: &[f64], label: &str| {
            let (lower, upper) = interval(by_task, 1, seed, ("credit-test", label)).unwrap();
            assert!((lower - upper).abs() < 1e-12, "one draw has one sum");
            (lower * 6.0, upper * 6.0)
        };
        let close = |said: &Value, wanted: (f64, f64)| {
            assert!(
                (said[0].as_f64().unwrap() - wanted.0).abs() < 1e-6
                    && (said[1].as_f64().unwrap() - wanted.1).abs() < 1e-6,
                "seed {seed}: {said} is not {wanted:?}"
            );
        };
        let structures = &credit["replay_without_a_node"]["structures"];
        let families = &credit["shares"]["of_the_families_with_the_taker_in_every_structure"];
        let every_node =
            &credit["shares"]["of_every_node_with_the_first_answer_taken_where_the_taker_is_not"];
        let said = [
            structures[3]["the_taker_adds"]["interval"].clone(),
            structures[6]["the_taker_adds"]["interval"].clone(),
            by_node(families, "A")["lost_when_left_out"]["interval"].clone(),
            by_node(every_node, TAKER)["lost_when_left_out"]["interval"].clone(),
        ];
        close(&said[0], of(&with_a_and_b, "the taker adds to A, B"));
        close(&said[1], of(&with_all, "the taker adds to A, B, C"));
        close(&said[2], of(&without_a, "the families: lost without A"));
        close(
            &said[3],
            of(&with_all, &format!("every node: lost without {TAKER}")),
        );
        drawn.push(said);
    }
    // The seed is used: the twelve are not one draw said twelve times.
    for which in 0..4 {
        assert!(
            drawn.iter().any(|said| said[which] != drawn[0][which]),
            "every seed gave the same draw"
        );
    }
    // And the name is: one thing under two names is drawn twice.
    assert!(drawn.iter().any(|said| said[1] != said[3]));
}

#[test]
fn an_answer_judged_one_way_alone_and_another_where_it_was_taken_is_listed() {
    let dir = tempfile::tempdir().unwrap();
    let plan = made(dir.path());
    // Task 1 with A and C, the first answer taken: A's answer, which
    // passes alone, is said to have failed here.
    change(dir.path(), A_AND_C, false, |results| {
        results["stores"][0]["tasks"][0]["measures"]["passed"] = json!(false);
    });
    let credit = worked_out(&plan, &dir.path().join("out"));
    assert_eq!(
        credit["replay_without_a_node"]["the_same_answer_judged_otherwise"],
        json!([{
            "task": "set/task-1",
            "families": ["A", "C"],
            "with_the_taker": false,
            "taken_from": "A",
            "passed_here": false,
            "passed_alone": true,
        }])
    );
    // And it is counted as it was judged.
    assert_eq!(
        credit["replay_without_a_node"]["structures"][4]["with_the_first_answer"],
        2
    );
}

#[test]
fn results_that_are_not_what_the_plan_says_are_refused() {
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("out");
    let fresh = || made(dir.path());

    // A plan that cannot be one.
    let mut plan = fresh();
    plan.resamples = 0;
    assert!(refused(&plan, &out).contains("no times at all"));
    let mut plan = fresh();
    plan.families[1] = "A".to_owned();
    assert!(refused(&plan, &out).contains("names `A` twice"));
    let mut plan = fresh();
    plan.taker = "C".to_owned();
    assert!(refused(&plan, &out).contains("names `C` twice"));
    let mut plan = fresh();
    plan.taker = " ".to_owned();
    assert!(refused(&plan, &out).contains("a node with no name"));
    let mut plan = fresh();
    plan.families.truncate(1);
    assert!(refused(&plan, &out).contains("2 to 6 families"));
    // A set with no structure, a set with two, and a family unknown.
    let mut plan = fresh();
    plan.with_the_taker.remove(4);
    assert!(refused(&plan, &out).contains("`with_the_taker` has no structure of A, C"));
    let mut plan = fresh();
    let again = plan.with_the_first_answer[3].clone();
    plan.with_the_first_answer.push(again);
    assert!(refused(&plan, &out).contains("`with_the_first_answer` has two structures of A, B"));
    let mut plan = fresh();
    plan.with_the_taker[0].families = vec!["D".to_owned()];
    assert!(refused(&plan, &out).contains("`D`, which is not one of the plan's families"));
    let mut plan = fresh();
    plan.with_the_taker[0].families.clear();
    assert!(refused(&plan, &out).contains("a structure of no family"));
    let mut plan = fresh();
    plan.with_the_taker[0].families = vec!["A".to_owned(), "A".to_owned()];
    assert!(refused(&plan, &out).contains("names `A` twice in one structure"));
    // The plan says a family was handed in, and the results say it was
    // left out; and the other way.
    let mut plan = fresh();
    plan.with_the_taker[0].families = vec!["A".to_owned(), "B".to_owned()];
    assert!(refused(&plan, &out).contains("`B` is left out in it"));
    let mut plan = fresh();
    plan.with_the_taker[3].families = vec!["A".to_owned()];
    assert!(refused(&plan, &out).contains("`B` is handed in in it"));
    // The two kinds changed places.
    let mut plan = fresh();
    plan.with_the_taker[4].results = file_of(dir.path(), A_AND_C, false);
    assert!(refused(&plan, &out).contains("in `with_the_taker` is a `first_answer`"));
    let mut plan = fresh();
    plan.with_the_first_answer[4].results = file_of(dir.path(), A_AND_C, true);
    assert!(refused(&plan, &out).contains("in `with_the_first_answer` is a `selecting_gate`"));
    // No such store, and no such file.
    let mut plan = fresh();
    plan.with_the_taker[0].store = "second".to_owned();
    assert!(refused(&plan, &out).contains("has no store `second`"));
    let mut plan = fresh();
    plan.with_the_taker[0].results = dir.path().join("nowhere.json");
    assert!(refused(&plan, &out).contains("nowhere.json"));

    // Results that do not say alike.
    let broken = |change_it: &dyn Fn(&mut Value)| {
        let plan = fresh();
        change(dir.path(), A_AND_C, true, change_it);
        refused(&plan, &out)
    };
    assert!(broken(&|results| {
        results["stores"][0]["tasks"][2]["finished"] = json!(false);
    })
    .contains("task `set/task-3` is not finished in it"));
    assert!(broken(&|results| {
        results["stores"][0]["tasks"].as_array_mut().unwrap().pop();
    })
    .contains("is not of the same tasks"));
    assert!(broken(&|results| {
        results["stores"][0]["tasks"][1]["digest"] = json!("sha256:another");
    })
    .contains("is not of the same tasks"));
    assert!(broken(&|results| {
        results["stores"][0]["answers_handed_in_from"]["solver-1"]["store"] = json!("model-Z");
    })
    .contains("was not handed the same recorded answers"));
    assert!(broken(&|results| {
        results["stores"][0]["answers_handed_in_as"]["taken"] = Value::Null;
    })
    .contains("was not handed the same recorded answers"));
    assert!(broken(&|results| {
        results["judge"] = json!("code-judge/4");
    })
    .contains("not judged by the same judge"));
    assert!(broken(&|results| {
        results["stores"][0]["tasks"][0]["answer_sha256"] = json!("text-1-C");
    })
    .contains("task `set/task-1` was judged on another answer than the one taken"));
    assert!(broken(&|results| {
        let last = &mut results["stores"][0]["tasks"][0]["trail"][0];
        last["chosen_from"] = json!("solver-2");
    })
    .contains("took the answer of a family that was left out"));
    assert!(broken(&|results| {
        results["stores"][0]["tasks"][0]["handed_in"]["by_node"]["solver-2"]["text_sha256"] =
            json!("text-1-B");
    })
    .contains("was handed the answer of a family that was left out"));
    assert!(broken(&|results| {
        results["stores"][0]["structure"]["solvers"]
            .as_array_mut()
            .unwrap()
            .pop();
    })
    .contains("its structure has 2 solvers"));
    assert!(broken(&|results| {
        results["stores"][0]["made"] = json!(false);
    })
    .contains("was not made"));
    assert!(broken(&|results| {
        let tasks = results["stores"][0]["tasks"].as_array_mut().unwrap();
        let again = tasks[0].clone();
        tasks.push(again);
    })
    .contains("has task `set/task-1` twice"));
    // Structures that are alike in everything, and of no task at all.
    let plan = fresh();
    for set in sets() {
        for with_the_taker in [true, false] {
            change(dir.path(), set, with_the_taker, |results| {
                results["stores"][0]["tasks"] = json!([]);
            });
        }
    }
    assert!(refused(&plan, &out).contains("the structures finished no task"));
    // Nothing was written for any of them.
    assert!(!out.exists());
}

#[test]
fn a_plan_is_read_with_its_results_beside_it_and_takes_no_field_it_does_not_know() {
    let dir = tempfile::tempdir().unwrap();
    let plan = made(dir.path());
    let mut stated = serde_json::to_value(&plan).unwrap();
    for which in ["with_the_taker", "with_the_first_answer"] {
        for made in stated[which].as_array_mut().unwrap() {
            let whole = PathBuf::from(made["results"].as_str().unwrap());
            made["results"] = json!(whole.strip_prefix(dir.path()).unwrap());
            // The store is `first` where a plan does not say.
            made.as_object_mut().unwrap().remove("store");
        }
    }
    stated.as_object_mut().unwrap().remove("resamples");
    let path = dir.path().join("plan.json");
    write(&path, &stated);
    let read = CreditPlan::load(&path).unwrap();
    assert_eq!(read.resamples, 10_000);
    assert_eq!(read.with_the_taker, plan.with_the_taker);
    assert_eq!(read.with_the_first_answer, plan.with_the_first_answer);
    // A plan that names no other store of checks has none, and one
    // that names one has it looked for beside the plan too.
    assert_eq!(read.checks_also_from, []);
    let also = gate_elsewhere(dir.path(), "gate-of-c", &[(1, "text-1-C", false)]);
    stated["checks_also_from"] =
        json!([{ "results": "gate-of-c/results.json", "store": "model-C" }]);
    write(&path, &stated);
    assert_eq!(CreditPlan::load(&path).unwrap().checks_also_from, [also]);
    stated.as_object_mut().unwrap().remove("checks_also_from");
    // The same credit, whichever way the plan was come by.
    let mut same = read.clone();
    same.resamples = plan.resamples;
    assert_eq!(
        worked_out(&same, &dir.path().join("one")),
        worked_out(&plan, &dir.path().join("other"))
    );
    stated["weights"] = json!([1, 1, 1]);
    write(&path, &stated);
    assert!(CreditPlan::load(&path)
        .unwrap_err()
        .to_string()
        .contains("is not a plan for credit"));
}

/// A number as it is said exactly.
fn exactly(said: &Value) -> &str {
    said["exactly"]
        .as_str()
        .unwrap_or_else(|| panic!("no number in {said}"))
}

/// The two ends of a number, each as it is said exactly.
fn ends(said: &Value) -> (&str, &str) {
    (exactly(&said["lowest"]), exactly(&said["highest"]))
}

/// One structure under every order: the mean of what it passes with
/// the first answer taken, the two ends of the mean with the taker,
/// the two ends of what the taker adds, and whether the records fix
/// what it adds.
fn under_every_order(
    credit: &Value,
) -> Vec<(String, String, String, String, String, String, bool)> {
    credit["under_every_order"]["structures"]
        .as_array()
        .unwrap()
        .iter()
        .map(|made| {
            let mean = &made["mean_of_the_orders"];
            let (lowest, highest) = ends(&mean["with_the_taker"]);
            let (adds_least, adds_most) = ends(&made["the_taker_adds"]);
            (
                made["families"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|name| name.as_str().unwrap())
                    .collect::<String>(),
                exactly(&mean["with_the_first_answer"]).to_owned(),
                lowest.to_owned(),
                highest.to_owned(),
                adds_least.to_owned(),
                adds_most.to_owned(),
                made["the_taker_adds"]["fixed_by_the_records"]
                    .as_bool()
                    .unwrap(),
            )
        })
        .collect()
}

/// A structure that the records fix: its line in [`under_every_order`].
fn fixed(
    of: &str,
    first: &str,
    taker: &str,
    adds: &str,
) -> (String, String, String, String, String, String, bool) {
    (
        of.to_owned(),
        first.to_owned(),
        taker.to_owned(),
        taker.to_owned(),
        adds.to_owned(),
        adds.to_owned(),
        true,
    )
}

/// With every check on record, a structure is worth the mean of what
/// it passes over every order its families can stand in.
///
/// Worked out on paper, task by task. With A and B: in task 1 A is
/// taken when it stands first and B when B does, with the taker or
/// without, a half each. In tasks 2 and 3 the check turns the wrong
/// answer down in either order, a whole, where the first answer is
/// right in one order of two, a half. In task 5 both are right. So the
/// first answer makes 5/2 and the taker 7/2. With all three, in task 1
/// A and B both pass the check and C does not, so A is taken in the
/// three orders of six in which it stands before B.
#[test]
fn under_every_order_a_structure_is_worth_the_mean_of_what_it_passes_in_each() {
    let dir = tempfile::tempdir().unwrap();
    let plan = made_with_every_check(dir.path());
    let credit = worked_out(&plan, &dir.path().join("out"));
    let every = &credit["under_every_order"];
    // Every structure was first replayed in the order it was run in:
    // fourteen of six tasks.
    assert_eq!(
        every["replayed_as_it_was_run"],
        json!({
            "structures": 14,
            "tasks_over_them_all": 84,
            "every_one_came_out_as_it_was_recorded": true,
        })
    );
    assert_eq!(
        under_every_order(&credit),
        [
            fixed("A", "3", "3", "0"),
            fixed("B", "2", "2", "0"),
            fixed("C", "1", "1", "0"),
            fixed("AB", "5/2", "7/2", "1"),
            fixed("AC", "5/2", "5/2", "0"),
            fixed("BC", "2", "2", "0"),
            fixed("ABC", "7/3", "3", "2/3"),
        ]
    );
    let structures = every["structures"].as_array().unwrap();
    let order = |of: &[&str], first: u64, taker: u64| {
        json!({
            "order": of,
            "with_the_first_answer": first,
            "with_the_taker": { "lowest": taker, "highest": taker },
        })
    };
    // Each order by itself, and beside them what the structure passed
    // in the one order it was run in.
    assert_eq!(
        counted(&structures[3]),
        json!([order(&["A", "B"], 3, 4), order(&["B", "A"], 2, 3)])
    );
    assert_eq!(
        structures[3]["as_it_was_run"],
        json!({ "with_the_first_answer": 2, "with_the_taker": 4 })
    );
    assert_eq!(
        counted(&structures[4]),
        json!([order(&["A", "C"], 3, 3), order(&["C", "A"], 2, 2)])
    );
    assert_eq!(
        counted(&structures[6]),
        json!([
            order(&["A", "B", "C"], 3, 4),
            order(&["A", "C", "B"], 3, 4),
            order(&["B", "A", "C"], 2, 3),
            order(&["B", "C", "A"], 2, 2),
            order(&["C", "A", "B"], 2, 3),
            order(&["C", "B", "A"], 2, 2),
        ])
    );
    assert_eq!(structures[6]["tasks_the_records_do_not_fix"], 0);
    assert_eq!(every["tasks_the_records_do_not_fix"], json!([]));
    // The mean is said as a value too.
    assert_eq!(
        structures[6]["mean_of_the_orders"]["with_the_first_answer"],
        json!({ "value": 2.333_333, "exactly": "7/3" })
    );
    // The interval on what the taker adds is drawn from what each task
    // adds to the mean: with A and B, a half in tasks 2 and 3.
    let (lower, upper) = interval(
        &[0.0, 0.5, 0.5, 0.0, 0.0, 0.0],
        200,
        11,
        ("credit-test", "every order: the taker adds to A, B"),
    )
    .unwrap();
    for end in ["lowest", "highest"] {
        let said = &structures[3]["the_taker_adds"][end]["interval"];
        assert!(
            (said[0].as_f64().unwrap() - lower * 6.0).abs() < 1e-6
                && (said[1].as_f64().unwrap() - upper * 6.0).abs() < 1e-6,
            "{said}"
        );
    }
}

/// Under every order the shares are those of the means: the game of
/// the families is A 3, B 2, C 1, AB 7/2, AC 5/2, BC 2, ABC 3, and
/// with the first answer taken 3, 2, 1, 5/2, 5/2, 2, 7/3.
#[test]
fn under_every_order_the_shares_are_worked_out_from_the_means() {
    let dir = tempfile::tempdir().unwrap();
    let plan = made_with_every_check(dir.path());
    let credit = worked_out(&plan, &dir.path().join("out"));
    let shares = &credit["under_every_order"]["shares"];
    let families = &shares["of_the_families_with_the_taker_in_every_structure"];
    assert_eq!(ends(&families["all_together"]), ("3", "3"));
    let owed = |game: &Value, node: &str| {
        let said = by_node(game, node);
        let lost = &said["lost_when_left_out"];
        assert_eq!(said["shapley"]["fixed_by_the_records"], true);
        (
            ends(&lost["without_it"]).0.to_owned(),
            ends(&lost["lost"]).0.to_owned(),
            ends(&said["shapley"]).0.to_owned(),
        )
    };
    let line = |without: &str, lost: &str, shapley: &str| {
        (without.to_owned(), lost.to_owned(), shapley.to_owned())
    };
    // A: 1/3 of 3, 1/6 of 7/2 - 2, 1/6 of 5/2 - 1, 1/3 of 3 - 2.
    assert_eq!(owed(families, "A"), line("2", "1", "11/6"));
    assert_eq!(owed(families, "B"), line("5/2", "1/2", "13/12"));
    // C: 1/3 of 1, 1/6 of 5/2 - 3, 1/6 of 2 - 2, 1/3 of 3 - 7/2.
    assert_eq!(owed(families, "C"), line("7/2", "-1/2", "1/12"));
    let between = |game: &Value| -> Vec<(String, String, String)> {
        game["between_two_families"]
            .as_array()
            .unwrap()
            .iter()
            .map(|two| {
                (
                    two["one"].as_str().unwrap().to_owned(),
                    two["other"].as_str().unwrap().to_owned(),
                    ends(&two["shapley_of_one_less_that_of_the_other"])
                        .0
                        .to_owned(),
                )
            })
            .collect()
    };
    let two =
        |one: &str, other: &str, less: &str| (one.to_owned(), other.to_owned(), less.to_owned());
    assert_eq!(
        between(families),
        [
            two("A", "B", "3/4"),
            two("A", "C", "7/4"),
            two("B", "C", "1")
        ]
    );
    // With the taker a player too. It adds 1 to A and B, nothing to
    // the other two pairs, and 2/3 to all three: 1/12 of 1 and 1/4 of
    // 2/3.
    let every_node = &shares["of_every_node_with_the_first_answer_taken_where_the_taker_is_not"];
    assert_eq!(owed(every_node, TAKER), line("7/3", "2/3", "1/4"));
    assert_eq!(owed(every_node, "A"), line("2", "1", "61/36"));
    assert_eq!(owed(every_node, "B"), line("5/2", "1/2", "17/18"));
    assert_eq!(owed(every_node, "C"), line("7/2", "-1/2", "1/9"));
    assert_eq!(
        between(every_node),
        [
            two("A", "B", "3/4"),
            two("A", "C", "19/12"),
            two("B", "C", "5/6")
        ]
    );
    // The working of the taker's value: every set of the families it
    // can join.
    let working = by_node(every_node, TAKER)["shapley"]["working"]
        .as_array()
        .unwrap();
    assert_eq!(working.len(), 8);
    assert_eq!(working[0]["joins"], json!([]));
    assert_eq!(ends(&working[0]["passes_after"]), ("0", "0"));
    assert_eq!(working[4]["joins"], json!(["A", "B"]));
    assert_eq!(
        (
            ends(&working[4]["passes_before"]).0,
            ends(&working[4]["passes_after"]).0,
            ends(&working[4]["adds"]).0,
            &working[4]["weight"],
        ),
        ("5/2", "7/2", "1", &json!("1/12"))
    );
    assert_eq!(working[7]["weight"], "1/4");
}

/// The structures leave one check unsaid: no taker came to C's answer
/// to task 1. With no other record of it, it is tried both ways, and
/// each number is given at its lowest and its highest.
///
/// C's answer is wrong. If it passed the check, then with A and C, C
/// first, it would be taken and not A: a half less for the taker. With
/// all three, every answer would pass, and A would be taken only where
/// it stands first, two orders of six and not three: a sixth less.
#[test]
fn a_check_no_record_fixes_is_tried_both_ways_and_a_number_is_given_at_its_two_ends() {
    let dir = tempfile::tempdir().unwrap();
    let plan = made(dir.path());
    let credit = worked_out(&plan, &dir.path().join("out"));
    let every = &credit["under_every_order"];
    let checks = &every["checks"];
    assert_eq!(
        (
            &checks["texts"],
            &checks["checked_in_the_structures"],
            &checks["of_them_checked_elsewhere_too_and_alike"],
            &checks["checked_only_elsewhere"],
            &checks["checked_two_ways"],
            &checks["read_also_from"],
        ),
        (
            &json!(17),
            &json!(16),
            &json!(0),
            &json!(0),
            &json!([]),
            &json!([])
        )
    );
    assert_eq!(
        checks["never_checked"],
        json!([{ "task": "set/task-1", "the_answer_of": ["C"] }])
    );
    assert_eq!(
        checks["the_check"],
        json!({ "script_sha256": "script-1", "image": "image-1", "limits": { "time_ms": 10_000 } })
    );
    let open = |of: &str, first: &str, lowest: &str, highest: &str, least: &str, most: &str| {
        (
            of.to_owned(),
            first.to_owned(),
            lowest.to_owned(),
            highest.to_owned(),
            least.to_owned(),
            most.to_owned(),
            false,
        )
    };
    assert_eq!(
        under_every_order(&credit),
        [
            fixed("A", "3", "3", "0"),
            fixed("B", "2", "2", "0"),
            fixed("C", "1", "1", "0"),
            fixed("AB", "5/2", "7/2", "1"),
            open("AC", "5/2", "2", "5/2", "-1/2", "0"),
            // With B and C nothing passes task 1 whatever the check
            // makes of C's answer.
            fixed("BC", "2", "2", "0"),
            open("ABC", "7/3", "17/6", "3", "1/2", "2/3"),
        ]
    );
    let structures = every["structures"].as_array().unwrap();
    assert_eq!(
        counted(&structures[4])[1],
        json!({
            "order": ["C", "A"],
            "with_the_first_answer": 2,
            "with_the_taker": { "lowest": 1, "highest": 2 },
        })
    );
    let not_fixed: Vec<&Value> = structures
        .iter()
        .map(|made| &made["tasks_the_records_do_not_fix"])
        .collect();
    assert_eq!(not_fixed, [0, 0, 0, 0, 1, 0, 1]);
    assert_eq!(
        every["tasks_the_records_do_not_fix"],
        json!([{ "task": "set/task-1", "no_record_fixes_the_check_of": ["C"] }])
    );
    // The taker's value, with it a player: 1/12 of what it adds to
    // each pair and 1/4 of what it adds to all three. At the lowest,
    // 1/12 of 1 - 1/2 and 1/4 of 1/2.
    let shares = &every["shares"];
    let every_node = &shares["of_every_node_with_the_first_answer_taken_where_the_taker_is_not"];
    let taker = by_node(every_node, TAKER);
    assert_eq!(ends(&taker["shapley"]), ("1/6", "1/4"));
    assert_eq!(taker["shapley"]["fixed_by_the_records"], false);
    assert_eq!(ends(&taker["lost_when_left_out"]["lost"]), ("1/2", "2/3"));
    assert_eq!(
        ends(&taker["lost_when_left_out"]["all_together"]),
        ("17/6", "3")
    );
    // The two ends of one number are its own. A is owed least if C's
    // answer passes the check, and B is owed least if it fails.
    let families = &shares["of_the_families_with_the_taker_in_every_structure"];
    assert_eq!(ends(&by_node(families, "A")["shapley"]), ("61/36", "11/6"));
    assert_eq!(ends(&by_node(families, "B")["shapley"]), ("13/12", "43/36"));
    assert_eq!(ends(&by_node(families, "C")["shapley"]), ("-1/18", "1/12"));
    // What is not open is said to be fixed.
    let adds = &structures[3]["the_taker_adds"];
    assert_eq!(adds["fixed_by_the_records"], true);
    assert_eq!(adds["lowest"], adds["highest"]);
}

/// The two ends of a number are drawn alike, under one name of their
/// own: the plan's name, `every order`, and what the number is. With A
/// and C, what the taker adds to the mean is nothing in tasks 1 to 5
/// at the lowest, and a half in task 1 at the highest; in task 6 it
/// loses a half either way.
#[test]
fn under_every_order_each_end_has_its_interval_drawn_under_a_name_of_its_own() {
    let dir = tempfile::tempdir().unwrap();
    let mut plan = made(dir.path());
    plan.resamples = 1;
    let lowest = [0.0, 0.0, 0.0, 0.0, 0.0, -0.5];
    let highest = [0.5, 0.0, 0.0, 0.0, 0.0, -0.5];
    // What each task adds to A's Shapley value less B's in the game of
    // the families: a half of what A passes alone less what B does,
    // and a half of what A and C pass less what B and C do. At the
    // lowest, C's answer to task 1 passes the check.
    let a_less_b_lowest = [0.75, 0.75, -1.0, 0.0, 0.0, 0.0];
    // And to four more, each at its lowest: A's Shapley value and what
    // is lost without A in the game of the families, and the taker's
    // Shapley value and what is lost without it in the game of every
    // node. They were worked out apart from the lab, task by task.
    let value_of_a_lowest = [11.0 / 18.0, 0.75, 0.0, 0.0, 0.5, -1.0 / 6.0];
    let without_a_lowest = [1.0 / 3.0, 0.5, 0.0, 0.0, 0.0, 0.0];
    let value_of_the_taker_lowest = [0.0, 1.0 / 12.0, 0.25, 0.0, 0.0, -1.0 / 6.0];
    let without_the_taker_lowest = [0.0, 1.0 / 6.0, 2.0 / 3.0, 0.0, 0.0, -1.0 / 3.0];
    let mut drawn: Vec<[Value; 7]> = Vec::new();
    for seed in 1..=12 {
        plan.seed = seed;
        let credit = worked_out(&plan, &dir.path().join("out"));
        let of = |by_task: &[f64], label: &str| {
            let (lower, _) = interval(by_task, 1, seed, ("credit-test", label)).unwrap();
            lower * 6.0
        };
        let close = |said: &Value, wanted: f64| {
            assert!(
                (said[0].as_f64().unwrap() - wanted).abs() < 1e-6 && said[0] == said[1],
                "seed {seed}: {said} is not {wanted}"
            );
        };
        let every = &credit["under_every_order"];
        let adds = &every["structures"][4]["the_taker_adds"];
        let families = &every["shares"]["of_the_families_with_the_taker_in_every_structure"];
        let a_less_b =
            &families["between_two_families"][0]["shapley_of_one_less_that_of_the_other"];
        assert_eq!(ends(a_less_b).0, "1/2");
        let every_node =
            &every["shares"]["of_every_node_with_the_first_answer_taken_where_the_taker_is_not"];
        let (of_a, of_the_taker) = (by_node(families, "A"), by_node(every_node, TAKER));
        let said = [
            adds["lowest"]["interval"].clone(),
            adds["highest"]["interval"].clone(),
            a_less_b["lowest"]["interval"].clone(),
            of_a["shapley"]["lowest"]["interval"].clone(),
            of_a["lost_when_left_out"]["lost"]["lowest"]["interval"].clone(),
            of_the_taker["shapley"]["lowest"]["interval"].clone(),
            of_the_taker["lost_when_left_out"]["lost"]["lowest"]["interval"].clone(),
        ];
        close(&said[0], of(&lowest, "every order: the taker adds to A, C"));
        close(
            &said[1],
            of(&highest, "every order: the taker adds to A, C"),
        );
        close(
            &said[2],
            of(
                &a_less_b_lowest,
                "every order: the families: Shapley value of A less that of B",
            ),
        );
        close(
            &said[3],
            of(
                &value_of_a_lowest,
                "every order: the families: Shapley value of A",
            ),
        );
        close(
            &said[4],
            of(
                &without_a_lowest,
                "every order: the families: lost without A",
            ),
        );
        close(
            &said[5],
            of(
                &value_of_the_taker_lowest,
                &format!("every order: every node: Shapley value of {TAKER}"),
            ),
        );
        close(
            &said[6],
            of(
                &without_the_taker_lowest,
                &format!("every order: every node: lost without {TAKER}"),
            ),
        );
        drawn.push(said);
    }
    for which in 0..7 {
        assert!(
            drawn.iter().any(|said| said[which] != drawn[0][which]),
            "every seed gave the same draw"
        );
    }
}

/// What the check made of a text is read from other stores too, where
/// a plan names them: a store of a solver and a gate, whose gate made
/// the same check. A draft that was sent back failed it.
#[test]
fn checks_are_read_from_another_store_whose_gate_made_the_same_check() {
    let dir = tempfile::tempdir().unwrap();
    let mut plan = made(dir.path());
    // The gate elsewhere checked C's answer to task 1, which no taker
    // came to; C's to task 2 and A's to task 1, which takers did check
    // and passed; and a text that was handed in to nothing here.
    let also = gate_elsewhere(
        dir.path(),
        "gate-of-c",
        &[
            (1, "text-1-C", false),
            (2, "text-2-C", true),
            (1, "text-1-A", true),
            (3, "text-9-Z", true),
        ],
    );
    plan.checks_also_from = vec![also.clone()];
    let credit = worked_out(&plan, &dir.path().join("out"));
    let checks = &credit["under_every_order"]["checks"];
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
            &json!(17),
            &json!(16),
            &json!(2),
            &json!(1),
            &json!([]),
            &json!([])
        )
    );
    let read = &checks["read_also_from"][0];
    assert_eq!(
        (
            &read["experiment"],
            &read["store"],
            &read["checks_of_a_text_handed_in_here"]
        ),
        (&json!("gate-of-c"), &json!("model-C"), &json!(3))
    );
    assert_eq!(
        read["sha256"],
        graphreact_lab::needle::file_digest(&also.results).unwrap()
    );
    assert!(read["results"]
        .as_str()
        .unwrap()
        .ends_with("gate-of-c/results.json"));
    // It is the highest of the two ends, where C's answer fails.
    assert_eq!(
        under_every_order(&credit)[6],
        fixed("ABC", "7/3", "3", "2/3")
    );

    // A draft that failed the check and was handed on, as a last try
    // is, says so itself.
    let rewrite = |change: &dyn Fn(&mut Value)| {
        let mut results: Value =
            serde_json::from_slice(&std::fs::read(&also.results).unwrap()).unwrap();
        change(&mut results);
        write(&also.results, &results);
    };
    rewrite(&|results| {
        results["stores"][0]["tasks"][0]["trail"][1] = json!({
            "from": "gate", "to": "answers", "try": 2, "what": "answer", "text_sha256": "text-1-C",
            "gate": { "passed": false, "stage": "examples", "examples": 2 },
        });
    });
    let again = worked_out(&plan, &dir.path().join("out"));
    assert_eq!(under_every_order(&again), under_every_order(&credit));
    // A step that is not the gate's is no check, nor is one that says
    // nothing of its text.
    rewrite(&|results| {
        let trail = &mut results["stores"][0]["tasks"][0]["trail"];
        trail[1]["from"] = json!("solver");
        trail[0]["what"] = json!("returned");
    });
    let none = worked_out(&plan, &dir.path().join("out"));
    assert_eq!(
        none["under_every_order"]["checks"]["never_checked"],
        json!([{ "task": "set/task-1", "the_answer_of": ["C"] }])
    );
}

/// Two records that say otherwise of one text fix nothing: the text is
/// listed, and its check is tried both ways.
#[test]
fn a_text_two_records_check_otherwise_is_listed_and_left_open() {
    let dir = tempfile::tempdir().unwrap();
    let mut plan = made(dir.path());
    // The takers passed C's answer to task 2. The gate elsewhere is
    // said to have failed it. And it both passed and failed C's answer
    // to task 1.
    plan.checks_also_from = vec![gate_elsewhere(
        dir.path(),
        "gate-of-c",
        &[
            (2, "text-2-C", false),
            (1, "text-1-C", false),
            (1, "text-1-C", true),
        ],
    )];
    let credit = worked_out(&plan, &dir.path().join("out"));
    let every = &credit["under_every_order"];
    assert_eq!(
        every["checks"]["checked_two_ways"],
        json!([
            { "task": "set/task-1", "the_answer_of": ["C"] },
            { "task": "set/task-2", "the_answer_of": ["C"] },
        ])
    );
    assert_eq!(every["checks"]["checked_in_the_structures"], 15);
    assert_eq!(every["checks"]["never_checked"], json!([]));
    assert_eq!(
        every["tasks_the_records_do_not_fix"],
        json!([
            { "task": "set/task-1", "no_record_fixes_the_check_of": ["C"] },
            { "task": "set/task-2", "no_record_fixes_the_check_of": ["C"] },
        ])
    );
    // With A and C, C first: task 2 is passed if C's answer fails the
    // check, and task 1 if C's fails it there. From none to both.
    assert_eq!(
        every["structures"][4]["orders"][1]["with_the_taker"],
        json!({ "lowest": 1, "highest": 3 })
    );
    // Each structure still replays as it was run: it is replayed on
    // its own checks.
    assert_eq!(every["replayed_as_it_was_run"]["tasks_over_them_all"], 84);
}

/// Two records that say otherwise of one text leave its check open,
/// whichever two they are. Two other stores: one gate failed C's
/// answer to task 1 and another passed it. And two structures: with B
/// and C the taker is said to have failed C's answer to task 2, which
/// the takers of the other structures passed.
#[test]
fn a_text_two_stores_or_two_structures_check_otherwise_is_left_open() {
    let dir = tempfile::tempdir().unwrap();
    let mut plan = made(dir.path());
    plan.checks_also_from = vec![
        gate_elsewhere(dir.path(), "gate-of-c", &[(1, "text-1-C", false)]),
        gate_elsewhere(dir.path(), "another-gate-of-c", &[(1, "text-1-C", true)]),
    ];
    let credit = worked_out(&plan, &dir.path().join("out"));
    let checks = &credit["under_every_order"]["checks"];
    assert_eq!(
        (
            &checks["checked_two_ways"],
            &checks["never_checked"],
            &checks["checked_only_elsewhere"],
            &checks["checked_in_the_structures"],
        ),
        (
            &json!([{ "task": "set/task-1", "the_answer_of": ["C"] }]),
            &json!([]),
            &json!(0),
            &json!(16)
        )
    );

    // The structure of B and C, written from a world in which C's
    // answer to task 2 fails the check. Its line is what the rule
    // makes of that: neither passes, so the first is taken.
    let dir = tempfile::tempdir().unwrap();
    let plan = made(dir.path());
    let mut other = world();
    other[1].answers[2] = answer(false, false);
    let of_b_and_c = [false, true, true];
    write(
        &file_of(dir.path(), of_b_and_c, true),
        &results_of(&other, of_b_and_c, true),
    );
    let credit = worked_out(&plan, &dir.path().join("out"));
    let every = &credit["under_every_order"];
    assert_eq!(
        (
            &every["checks"]["checked_two_ways"],
            &every["checks"]["never_checked"],
            &every["checks"]["checked_in_the_structures"],
        ),
        (
            &json!([{ "task": "set/task-2", "the_answer_of": ["C"] }]),
            &json!([{ "task": "set/task-1", "the_answer_of": ["C"] }]),
            &json!(15)
        )
    );
    // Each structure is replayed on its own checks, so all of them
    // still come out as they were recorded.
    assert_eq!(every["replayed_as_it_was_run"]["tasks_over_them_all"], 84);
}

#[test]
fn a_store_of_checks_that_is_not_what_it_should_be_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("out");
    let fresh = || {
        let mut plan = made(dir.path());
        plan.checks_also_from = vec![gate_elsewhere(
            dir.path(),
            "gate-of-c",
            &[(1, "text-1-C", false)],
        )];
        plan
    };
    let plan = fresh();
    let results = plan.checks_also_from[0].results.clone();
    let manifest_at = results.with_file_name("manifest.json");
    let broken = |path: &Path, change_it: &dyn Fn(&mut Value)| {
        let plan = fresh();
        let mut value: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
        change_it(&mut value);
        write(path, &value);
        refused(&plan, &out)
    };
    let mut plan = fresh();
    plan.checks_also_from[0].store = "model-Z".to_owned();
    assert!(refused(&plan, &out).contains("has no store `model-Z`"));
    assert!(broken(&results, &|results| {
        results["stores"][0]["made"] = json!(false);
    })
    .contains("its store `model-C` was not made"));
    // A store of a selecting gate is read too, by its own rule. Any
    // other kind is not.
    assert!(broken(&results, &|results| {
        results["stores"][0]["structure"]["kind"] = json!("first_answer");
    })
    .contains("its store `model-C` is not of a solver and a gate, nor of a selecting gate"));
    assert!(broken(&results, &|results| {
        results["stores"][0]["tasks"][0]
            .as_object_mut()
            .unwrap()
            .remove("task");
    })
    .contains("a task's line has no `task`"));
    // The gate there did not make the taker's check: another script,
    // another image, other limits.
    for (what, other) in [
        ("script", json!("script-2")),
        ("image", json!("image-2")),
        ("limits", json!({ "time_ms": 20_000 })),
    ] {
        let why = broken(&manifest_at, &|manifest| {
            if what == "script" {
                manifest["gate"]["script_sha256"] = other.clone();
            } else {
                manifest["stores"][0]["nodes"]["gate"]["props"][what] = other.clone();
            }
        });
        assert!(
            why.contains("the gate of `model-C`")
                && why.contains("did not make the check that the taker made"),
            "{what}: {why}"
        );
    }
    // A manifest that does not say what the check was, or is of
    // another store, or is not there.
    assert!(broken(&manifest_at, &|manifest| {
        manifest["stores"][0]["nodes"] = json!({});
    })
    .contains(
        "does not say the script, the image and the limits of the check `gate` made in `model-C`"
    ));
    assert!(broken(&manifest_at, &|manifest| {
        manifest["gate"] = Value::Null;
    })
    .contains("does not say the script"));
    assert!(broken(&manifest_at, &|manifest| {
        manifest["stores"][0]["store"] = json!("model-B");
    })
    .contains("it has no store `model-C`"));
    let plan = fresh();
    std::fs::remove_file(&manifest_at).unwrap();
    assert!(refused(&plan, &out).contains("manifest.json"));
    let plan = fresh();
    std::fs::write(&results, "not JSON").unwrap();
    assert!(refused(&plan, &out).contains("cannot be read for its checks: it is not JSON"));
    assert!(!out.exists());
}

/// Before anything is worked out under every order, each structure is
/// replayed in the order it was run in. Results that do not come out
/// as the taker's rule makes them are refused.
#[test]
fn a_structure_that_does_not_replay_as_it_was_recorded_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("out");
    let broken = |with_the_taker: bool, change_it: &dyn Fn(&mut Value)| {
        let plan = made(dir.path());
        change(dir.path(), A_AND_C, with_the_taker, |results| {
            change_it(&mut results["stores"][0]["tasks"]);
        });
        refused(&plan, &out)
    };
    let of_task = |task: usize, why: &str| {
        format!("task `set/task-{task}` of the structure of A, C in `with_the_taker` {why}")
    };
    // With A and C the taker was shown A's answer and then C's in
    // tasks 1 and 4, and C's and then A's in tasks 2, 3 and 6. It
    // checked A's alone in task 1, and both in task 3, where neither
    // passed.
    assert_eq!(
        broken(true, &|tasks| {
            tasks[0]["trail"][0]["shown"] = json!(["solver-3", "solver-1"]);
        }),
        format!(
            "the plan cannot be carried out: {}",
            of_task(1, "was not shown its answers in the order the rule gives")
        )
    );
    // The order is the families turned as far as the results say.
    assert!(broken(true, &|tasks| {
        tasks[0]["trail"][0]["turn"] = json!(1);
    })
    .contains(&of_task(
        1,
        "was not shown its answers in the order the rule gives"
    )));
    assert!(broken(true, &|tasks| {
        tasks[0]["trail"][0].as_object_mut().unwrap().remove("turn");
    })
    .contains(&of_task(
        1,
        "does not say how far the order of its answers was turned"
    )));
    assert!(broken(true, &|tasks| {
        tasks[2]["trail"][0]["checked"]
            .as_array_mut()
            .unwrap()
            .pop();
    })
    .contains(&of_task(3, "does not hold the checks the rule makes")));
    assert!(broken(true, &|tasks| {
        tasks[2]["trail"][0]["checked"]
            .as_array_mut()
            .unwrap()
            .swap(0, 1);
    })
    .contains(&of_task(3, "does not hold the checks the rule makes")));
    assert!(broken(true, &|tasks| {
        tasks[0]["trail"][0]["checked"]
            .as_array_mut()
            .unwrap()
            .push(json!({ "answer": 2, "from": "solver-3", "passed": false }));
    })
    .contains(&of_task(1, "holds a check the rule does not make")));
    assert!(broken(true, &|tasks| {
        tasks[2]["trail"][0]["passed_the_gate"] = json!(true);
    })
    .contains(&of_task(
        3,
        "says otherwise than its checks whether the answer taken passed"
    )));
    // In task 6 the check failed C's answer and passed A's. C's is
    // said to have been taken.
    assert!(broken(true, &|tasks| {
        tasks[5]["trail"][0]["chosen_from"] = json!("solver-3");
        tasks[5]["answer_sha256"] = json!("text-6-C");
    })
    .contains(&of_task(6, "did not take the answer the rule takes")));
    // In task 5 one answer was shown, and no check is made of one.
    assert!(broken(true, &|tasks| {
        tasks[4]["trail"][0]["passed_the_gate"] = json!(false);
    })
    .contains(&of_task(5, "holds a check where the rule makes none")));
    // An answer that is not the one the structure of them all was
    // handed.
    assert!(broken(true, &|tasks| {
        tasks[0]["handed_in"]["by_node"]["solver-1"]["text_sha256"] = json!("text-1-Z");
        tasks[0]["answer_sha256"] = json!("text-1-Z");
    })
    .contains(&of_task(
        1,
        "was handed another answer than the structure of them all was"
    )));
    // What a line says of its order and its checks is read as nodes
    // that are families.
    assert!(broken(true, &|tasks| {
        tasks[0]["trail"][0]["shown"][1] = json!("solver-9");
    })
    .contains("task `set/task-1` was shown the answer of a node that is no family's"));
    assert!(broken(true, &|tasks| {
        tasks[2]["trail"][0]["checked"][0]["from"] = json!("solver-9");
    })
    .contains("task `set/task-3` had a check made of the answer of a node that is no family's"));
    assert!(broken(true, &|tasks| {
        tasks[2]["trail"][0]["checked"][0]["passed"] = Value::Null;
    })
    .contains("task `set/task-3` has a check that does not say whether it passed"));
    // The first answer taken is replayed too: it checks nothing, and
    // takes the first.
    assert!(broken(false, &|tasks| {
        tasks[0]["trail"][0]["checked"] = json!([{ "from": "solver-1", "passed": true }]);
    })
    .contains("task `set/task-1` of the structure of A, C in `with_the_first_answer` holds a check where the rule makes none"));
    assert!(broken(false, &|tasks| {
        tasks[1]["trail"][0]["chosen_from"] = json!("solver-1");
        tasks[1]["answer_sha256"] = json!("text-2-A");
    })
    .contains("in `with_the_first_answer` did not take the answer the rule takes"));

    // Every taker made one check: what the manifest beside a
    // structure's results says of it is what that of them all says.
    let manifest_at =
        file_of(dir.path(), [true, true, false], true).with_file_name("manifest.json");
    let plan = made(dir.path());
    let mut other = manifest("first", "selecting-gate");
    other["stores"][0]["nodes"]["selecting-gate"]["props"]["image"] = json!("image-2");
    write(&manifest_at, &other);
    assert!(refused(&plan, &out).contains(
        "the taker of the structure of A, B did not make the check that the taker of them all made"
    ));
    std::fs::write(&manifest_at, "not JSON").unwrap();
    assert!(
        refused(&plan, &out).contains("cannot be read for the check that was made: it is not JSON")
    );
    std::fs::remove_file(&manifest_at).unwrap();
    assert!(refused(&plan, &out).contains("manifest.json"));
    assert!(!out.exists());
}

/// Only a selecting gate's rule is replayed. Structures whose taker is
/// of another kind are given their credit as they were run, and are
/// said not to be worked out under every order. Nothing is asked of
/// their manifests.
#[test]
fn a_taker_that_is_no_selecting_gate_is_not_replayed_under_every_order() {
    let dir = tempfile::tempdir().unwrap();
    let plan = made(dir.path());
    for set in sets() {
        change(dir.path(), set, true, |results| {
            results["stores"][0]["structure"]["kind"] = json!("selector");
        });
        std::fs::remove_file(file_of(dir.path(), set, true).with_file_name("manifest.json"))
            .unwrap();
    }
    let credit = worked_out(&plan, &dir.path().join("out"));
    assert_eq!(
        credit["under_every_order"],
        json!({
            "not_worked_out":
                "the taker is that of a `selector`, and only a selecting gate's rule is replayed",
        })
    );
    assert_eq!(
        credit["replay_without_a_node"]["structures"][6]["with_the_taker"],
        3
    );
}

/// What is between two families' Shapley values, as the structures
/// were run, with an interval of its own. In the game of the families
/// A is owed 11/6, B 4/3 and C -1/6. With the taker a player, A is
/// owed 7/4 and B 13/12.
#[test]
fn what_is_between_two_families_shapley_values_has_an_interval_of_its_own() {
    let dir = tempfile::tempdir().unwrap();
    let plan = made(dir.path());
    let credit = worked_out(&plan, &dir.path().join("out"));
    let between = |game: &str| -> Vec<(String, String, String)> {
        credit["shares"][game]["between_two_families"]
            .as_array()
            .unwrap()
            .iter()
            .map(|two| {
                (
                    two["one"].as_str().unwrap().to_owned(),
                    two["other"].as_str().unwrap().to_owned(),
                    exactly(&two["shapley_of_one_less_that_of_the_other"]).to_owned(),
                )
            })
            .collect()
    };
    let two =
        |one: &str, other: &str, less: &str| (one.to_owned(), other.to_owned(), less.to_owned());
    assert_eq!(
        between("of_the_families_with_the_taker_in_every_structure"),
        [
            two("A", "B", "1/2"),
            two("A", "C", "2"),
            two("B", "C", "3/2")
        ]
    );
    // The taker is no family: three pairs, with it a player too.
    let every_node = between("of_every_node_with_the_first_answer_taken_where_the_taker_is_not");
    assert_eq!(every_node.len(), 3);
    assert_eq!(every_node[0], two("A", "B", "2/3"));
    // What each task adds to A's value less B's: a half of what A
    // passes alone less what B does, and a half of what A and C pass
    // less what B and C do. One in task 1, a half in task 2, and one
    // less in task 3.
    let by_task = [1.0, 0.5, -1.0, 0.0, 0.0, 0.0];
    let families = &credit["shares"]["of_the_families_with_the_taker_in_every_structure"];
    let said = &families["between_two_families"][0]["shapley_of_one_less_that_of_the_other"];
    assert_eq!(said["value"], 0.5);
    let drawn = |name: &str| {
        let (lower, upper) = interval(&by_task, 200, 11, ("credit-test", name)).unwrap();
        (lower * 6.0, upper * 6.0)
    };
    let own = drawn("the families: Shapley value of A less that of B");
    assert!(
        (said["interval"][0].as_f64().unwrap() - own.0).abs() < 1e-6
            && (said["interval"][1].as_f64().unwrap() - own.1).abs() < 1e-6,
        "{said}"
    );
    // Its draws are not those of either value.
    assert_ne!(own, drawn("the families: Shapley value of A"));
}

/// The sum of squares the second fit leaves, between the shares the
/// rows passed and what three weights say.
fn squares_left(rows: &[(&[usize], f64)], weights: [f64; 3]) -> f64 {
    rows.iter()
        .map(|(families, share)| {
            let fails: f64 = families
                .iter()
                .map(|family| 1.0 - weights[*family])
                .product();
            (share - (1.0 - fails)).powi(2)
        })
        .sum()
}

/// The second fit: a weight from nought to one for a family, and a
/// structure taken to pass 1 less the product of what is left of its
/// families' weights. It is fitted to the six structures the first fit
/// is fitted to, as shares of the six tasks. No three weights on a
/// grid of hundredths leave less than the weights it finds.
#[test]
fn a_second_fit_takes_a_structure_to_fail_where_each_of_its_families_fails_by_its_own_chance() {
    let dir = tempfile::tempdir().unwrap();
    let plan = made(dir.path());
    let credit = worked_out(&plan, &dir.path().join("out"));
    let fit = &credit["second_fit"];
    let rows: [(&[usize], f64); 6] = [
        (&[0], 3.0 / 6.0),
        (&[1], 2.0 / 6.0),
        (&[2], 1.0 / 6.0),
        (&[0, 1], 4.0 / 6.0),
        (&[0, 2], 2.0 / 6.0),
        (&[1, 2], 2.0 / 6.0),
    ];
    let said = fit["weights"].as_array().unwrap();
    assert_eq!(
        said.iter().map(|one| &one["family"]).collect::<Vec<_>>(),
        ["A", "B", "C"]
    );
    let weights: Vec<f64> = said
        .iter()
        .map(|one| one["weight"].as_f64().unwrap())
        .collect();
    let weights = [weights[0], weights[1], weights[2]];
    assert!(weights.iter().all(|weight| (0.0..=1.0).contains(weight)));
    // The best of the grid, and how little the fit leaves beside it.
    let mut best = (f64::INFINITY, [0.0; 3]);
    for a in 0..=100_u32 {
        for b in 0..=100_u32 {
            for c in 0..=100_u32 {
                let at = [
                    f64::from(a) / 100.0,
                    f64::from(b) / 100.0,
                    f64::from(c) / 100.0,
                ];
                let left = squares_left(&rows, at);
                if left < best.0 {
                    best = (left, at);
                }
            }
        }
    }
    let left = squares_left(&rows, weights);
    assert!(left <= best.0 + 1e-9, "{left} against {best:?}");
    assert!(
        weights
            .iter()
            .zip(best.1)
            .all(|(weight, on_the_grid)| (weight - on_the_grid).abs() <= 0.01),
        "{weights:?} against {best:?}"
    );
    assert!((fit["squares_left_over"].as_f64().unwrap() - left).abs() < 1e-6);
    assert!(fit["rounds"].as_u64().unwrap() > 1);
    // Each row beside what the weights say of it, in tasks.
    let fitted_to = fit["fitted_to"].as_array().unwrap();
    assert_eq!(fitted_to.len(), 6);
    assert_eq!(fitted_to[3]["families"], json!(["A", "B"]));
    assert_eq!(fitted_to[3]["passed"], 4);
    let of_a_and_b = 1.0 - (1.0 - weights[0]) * (1.0 - weights[1]);
    let close = |said: &Value, wanted: f64| {
        assert!(
            (said.as_f64().unwrap() - wanted).abs() < 1e-5,
            "{said} is not {wanted}"
        );
    };
    close(&fitted_to[3]["share"], 4.0 / 6.0);
    close(&fitted_to[3]["fitted_share"], of_a_and_b);
    close(&fitted_to[3]["fitted"], 6.0 * of_a_and_b);
    close(&fitted_to[3]["left_over"], 4.0 - 6.0 * of_a_and_b);
    // All three together: what the weights say, against the 3 passed.
    let of_all: f64 = 1.0 - weights.iter().map(|weight| 1.0 - weight).product::<f64>();
    let all = &fit["all_together"];
    close(&all["predicted_share"], of_all);
    close(&all["predicted"], 6.0 * of_all);
    assert_eq!(all["really_passed"], 3);
    close(&all["predicted_over_by"], 6.0 * of_all - 3.0);
    // It ranks the families A, B, C, as the Shapley values do, and not
    // as what is lost does.
    let ranks = &credit["ranks"];
    assert_eq!(
        ranks["families_by_weight_of_the_second_fit"],
        json!([["A"], ["B"], ["C"]])
    );
    assert_eq!(
        (
            &ranks["the_second_fit_ranks_the_families_as_what_is_lost_does"],
            &ranks["the_second_fit_ranks_the_families_as_shapley_values_do"],
        ),
        (&json!(false), &json!(true))
    );
}

/// Six tasks on which the two fits rank the families otherwise. Every
/// check says what the judge says, so a set passes a task where one of
/// its families does. A alone passes the first, B alone the next two,
/// and A and C the last three.
fn a_world_the_two_fits_rank_otherwise() -> [Task; 6] {
    let right = answer(true, true);
    let wrong = answer(false, false);
    let task = |turn: usize, answers: [Option<Answer>; 3]| Task {
        text_of: OWN,
        order: [turn, (turn + 1) % 3, (turn + 2) % 3],
        answers,
    };
    [
        task(0, [right, wrong, wrong]),
        task(1, [wrong, right, wrong]),
        task(2, [wrong, right, wrong]),
        task(0, [right, wrong, right]),
        task(1, [right, wrong, right]),
        task(2, [right, wrong, right]),
    ]
}

/// Each fit has a rank of its own, and is set against the two ranks of
/// the shares by itself. In this world the six structures pass 4, 2,
/// 3, 6, 4 and 5 of six. The first fit goes by what a family's three
/// structures pass: 14, 13 and 12, so A, B, C. It puts B over C since
/// B with A makes six and C with A makes four. The second puts C over
/// B: alone C passes three and B two. The Shapley values are 5/2, 2
/// and 3/2, and what is lost is 1, 2 and nought.
#[test]
fn where_the_two_fits_rank_the_families_otherwise_each_has_a_rank_of_its_own() {
    let dir = tempfile::tempdir().unwrap();
    let plan = made_of(dir.path(), &a_world_the_two_fits_rank_otherwise());
    let credit = worked_out(&plan, &dir.path().join("out"));
    let passed: Vec<i64> = credit["second_fit"]["fitted_to"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| row["passed"].as_i64().unwrap())
        .collect();
    assert_eq!(passed, [4, 2, 3, 6, 4, 5]);
    assert_eq!(
        credit["fitted_weights"]["weights"],
        json!([
            { "family": "A", "weight": 3.1, "exactly": "31/10" },
            { "family": "B", "weight": 2.6, "exactly": "13/5" },
            { "family": "C", "weight": 2.1, "exactly": "21/10" },
        ])
    );
    // The second fit's weights, to a hundredth: the best of a grid of
    // hundredths is 0.68, 0.44 and 0.51.
    let weights: Vec<f64> = credit["second_fit"]["weights"]
        .as_array()
        .unwrap()
        .iter()
        .map(|one| one["weight"].as_f64().unwrap())
        .collect();
    for (weight, near) in weights.iter().zip([0.68, 0.44, 0.51]) {
        assert!((weight - near).abs() < 0.01, "{weights:?}");
    }
    let ranks = &credit["ranks"];
    assert_eq!(
        (
            &ranks["families_by_fitted_weight"],
            &ranks["families_by_weight_of_the_second_fit"],
            &ranks["families_by_shapley_value"],
            &ranks["families_by_what_is_lost_when_left_out"],
        ),
        (
            &json!([["A"], ["B"], ["C"]]),
            &json!([["A"], ["C"], ["B"]]),
            &json!([["A"], ["B"], ["C"]]),
            &json!([["B"], ["A"], ["C"]]),
        )
    );
    assert_eq!(
        (
            &ranks["fitted_weights_rank_the_families_as_shapley_values_do"],
            &ranks["fitted_weights_rank_the_families_as_what_is_lost_does"],
            &ranks["the_second_fit_ranks_the_families_as_shapley_values_do"],
            &ranks["the_second_fit_ranks_the_families_as_what_is_lost_does"],
        ),
        (&json!(true), &json!(false), &json!(false), &json!(false))
    );
}

/// A store a plan names for its checks may be of a selecting gate that
/// was run on the same answers with its solvers named in another
/// order. Here C is named first and the order is not turned, so the
/// gate comes to C's answer to task 1 before any other, which no
/// structure of the world did.
#[test]
fn checks_are_read_from_a_selecting_gate_that_was_shown_the_answers_in_another_order() {
    let dir = tempfile::tempdir().unwrap();
    let mut plan = made(dir.path());
    // Task 1: C fails the check and A passes it. Task 2: C passes, and
    // the gate goes no further.
    let also = selecting_gate_elsewhere(dir.path(), "gate-cab", &world(), [2, 0, 1], 0, &[1, 2]);
    plan.checks_also_from = vec![also.clone()];
    let credit = worked_out(&plan, &dir.path().join("out"));
    let every = &credit["under_every_order"];
    let checks = &every["checks"];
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
            &json!(17),
            &json!(16),
            &json!(2),
            &json!(1),
            &json!([]),
            &json!([])
        )
    );
    let read = &checks["read_also_from"][0];
    assert!(read["results"]
        .as_str()
        .unwrap()
        .ends_with("gate-cab/results.json"));
    assert_eq!(
        (
            &read["experiment"],
            &read["store"],
            &read["sha256"],
            &read["checks_of_a_text_handed_in_here"],
            &read["of_a_selecting_gate"],
        ),
        (
            &json!("gate-cab"),
            &json!("first"),
            &json!(graphreact_lab::needle::file_digest(&also.results).unwrap()),
            &json!(3),
            &json!({ "tasks": 2, "every_one_came_out_as_it_was_recorded": true }),
        )
    );
    // Everything is what it is where a solver and a gate say the same
    // of C's answer: nothing is left open.
    let other = tempfile::tempdir().unwrap();
    let with_a_gate = worked_out(
        &made_with_every_check(other.path()),
        &other.path().join("out"),
    );
    let said_there = &with_a_gate["under_every_order"];
    assert_eq!(every["structures"], said_there["structures"]);
    assert_eq!(every["shares"], said_there["shares"]);
    assert_eq!(every["tasks_the_records_do_not_fix"], json!([]));
    // A store of a solver and a gate says nothing of a replay.
    assert!(said_there["checks"]["read_also_from"][0]
        .get("of_a_selecting_gate")
        .is_none());

    // A check there that the structures made otherwise fixes nothing.
    // Where A's answer to task 1 fails the gate elsewhere, it goes on
    // to B's; the takers here passed A's.
    let mut otherwise = world();
    otherwise[0].answers[0] = answer(true, false);
    plan.checks_also_from = vec![selecting_gate_elsewhere(
        dir.path(),
        "gate-cab-otherwise",
        &otherwise,
        [2, 0, 1],
        0,
        &[1],
    )];
    let credit = worked_out(&plan, &dir.path().join("out"));
    let checks = &credit["under_every_order"]["checks"];
    assert_eq!(
        checks["read_also_from"][0]["checks_of_a_text_handed_in_here"],
        3
    );
    assert_eq!(
        checks["checked_two_ways"],
        json!([{ "task": "set/task-1", "the_answer_of": ["A"] }])
    );
    assert_eq!(checks["checked_only_elsewhere"], 1);
}

/// A selecting gate's store is replayed by the rule before a check of
/// it is read, in its own order. One that does not come out as it was
/// recorded is refused, each for its reason. So is a check of a task
/// that is another task under the same name.
#[test]
fn a_selecting_gate_elsewhere_that_does_not_replay_or_is_of_another_task_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("out");
    let fresh = || {
        let mut plan = made(dir.path());
        plan.checks_also_from = vec![selecting_gate_elsewhere(
            dir.path(),
            "gate-cab",
            &world(),
            [2, 0, 1],
            0,
            &[1, 2],
        )];
        plan
    };
    let plan = fresh();
    let results = plan.checks_also_from[0].results.clone();
    let manifest_at = results.with_file_name("manifest.json");
    let broken = |path: &Path, change_it: &dyn Fn(&mut Value)| {
        let plan = fresh();
        let mut value: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
        change_it(&mut value);
        write(path, &value);
        refused(&plan, &out)
    };
    // As it is, it is read.
    worked_out(&plan, &dir.path().join("read"));
    // Task 1 there: C's answer failed the check, A's passed and was
    // taken. Each change is to its line, or to its one step.
    let of_task_1 = |change_it: &dyn Fn(&mut Value), why: &str| {
        let said = broken(&results, &|results| {
            change_it(&mut results["stores"][0]["tasks"][0]);
        });
        assert!(
            said.contains(&format!(
                "cannot be read for its checks: task `set/task-1` of its store `first` {why}"
            )),
            "{why}: {said}"
        );
    };
    of_task_1(
        &|line| {
            line["trail"][0]["checked"].as_array_mut().unwrap().pop();
        },
        "does not hold the checks the rule makes",
    );
    of_task_1(
        &|line| {
            line["trail"][0]["checked"]
                .as_array_mut()
                .unwrap()
                .push(json!({ "answer": 3, "from": "solver-3", "passed": true }));
        },
        "holds a check the rule does not make",
    );
    of_task_1(
        &|line| line["trail"][0]["passed_the_gate"] = json!(false),
        "says otherwise than its checks whether the answer taken passed",
    );
    of_task_1(
        &|line| {
            line["trail"][0]["chosen_from"] = json!("solver-1");
            line["answer_sha256"] = json!("text-1-C");
        },
        "did not take the answer the rule takes",
    );
    of_task_1(
        &|line| line["trail"][0]["turn"] = json!(1),
        "was not shown its answers in the order the rule gives",
    );
    of_task_1(
        &|line| {
            line["trail"][0].as_object_mut().unwrap().remove("turn");
        },
        "does not say how far the order of its answers was turned",
    );
    // What the store itself must say is asked of it as of a structure.
    assert!(broken(&results, &|results| {
        results["stores"][0]["tasks"][0]["finished"] = json!(false);
    })
    .contains("cannot be read for its checks: task `set/task-1` is not finished in it"));
    // Another task under the same name.
    let said = broken(&results, &|results| {
        results["stores"][0]["tasks"][1]["digest"] = json!("sha256:another");
    });
    assert!(
        said.contains("task `set/task-2` of `first` in")
            && said.contains("is not the task the structures were given: its digest is another"),
        "{said}"
    );
    // Its check is the one its selecting gate made: the manifest says
    // it of that node, and of no other.
    let why = broken(&manifest_at, &|manifest| {
        manifest["stores"][0]["nodes"]["selecting-gate"]["props"]["image"] = json!("image-2");
    });
    assert!(
        why.contains("the gate of `first`")
            && why.contains("did not make the check that the taker made"),
        "{why}"
    );
    assert!(broken(&manifest_at, &|manifest| {
        let nodes = manifest["stores"][0]["nodes"].as_object_mut().unwrap();
        let props = nodes.remove("selecting-gate").unwrap();
        nodes.insert("gate".to_owned(), props);
    })
    .contains(
        "does not say the script, the image and the limits of the check `selecting-gate` made in `first`"
    ));
    assert!(!out.exists());

    // A store of a solver and a gate whose line says a digest: the
    // task's own is read, and another is refused.
    let mut plan = made(dir.path());
    let also = gate_elsewhere(dir.path(), "gate-of-c", &[(1, "text-1-C", false)]);
    plan.checks_also_from = vec![also.clone()];
    let with_digest = |digest: &str| {
        let mut value: Value =
            serde_json::from_slice(&std::fs::read(&also.results).unwrap()).unwrap();
        value["stores"][0]["tasks"][0]["digest"] = json!(digest);
        write(&also.results, &value);
    };
    with_digest("sha256:task-1");
    let credit = worked_out(&plan, &dir.path().join("read"));
    assert_eq!(
        credit["under_every_order"]["checks"]["checked_only_elsewhere"],
        1
    );
    with_digest("sha256:another");
    assert!(refused(&plan, &out).contains("task `set/task-1` of `model-C` in"));
}

/// What one order of a structure is set against: the family it shows
/// first, alone. Without the intervals, which have a test of their
/// own.
fn against_the_first(order: &Value) -> Value {
    let mut said = order["against_its_first_family_alone"].clone();
    for end in ["lowest", "highest"] {
        said["the_structure_less_the_family_alone"][end]
            .as_object_mut()
            .unwrap()
            .remove("interval")
            .expect("an interval at each end");
    }
    json!({
        "order": order["order"],
        "its_first_family_passes_most_alone": order["its_first_family_passes_most_alone"],
        "every_family_stands_before_those_that_pass_fewer_alone":
            order["every_family_stands_before_those_that_pass_fewer_alone"],
        "against_its_first_family_alone": said,
    })
}

/// The tasks of the world by their numbers, as the file names them.
fn tasks_named(tasks: &[usize]) -> Vec<String> {
    tasks
        .iter()
        .map(|task| format!("set/task-{task}"))
        .collect()
}

/// One order that the records fix, against its first family alone:
/// how many tasks that family passes alone, the tasks only the
/// structure passes and the tasks only the family alone does, and the
/// two words said of where the order's families stand.
fn set_against(
    order: &[&str],
    alone: usize,
    only_the_structure: &[usize],
    only_alone: &[usize],
    most_first: bool,
    by_what_they_pass: bool,
) -> Value {
    let both = alone - only_alone.len();
    let neither = 6 - alone - only_the_structure.len();
    let same = |count: usize| json!({ "lowest": count, "highest": count });
    let count = |tasks: &[usize]| i64::try_from(tasks.len()).unwrap();
    let less = count(only_the_structure) - count(only_alone);
    json!({
        "order": order,
        "its_first_family_passes_most_alone": most_first,
        "every_family_stands_before_those_that_pass_fewer_alone": by_what_they_pass,
        "against_its_first_family_alone": {
            "family": order[0],
            "the_family_alone_passes": alone,
            "both_pass": same(both),
            "only_the_structure_passes": same(only_the_structure.len()),
            "only_the_family_alone_passes": same(only_alone.len()),
            "neither_passes": same(neither),
            "tasks_only_the_structure_passes": tasks_named(only_the_structure),
            "tasks_only_the_family_alone_passes": tasks_named(only_alone),
            "tasks_the_records_do_not_fix": [],
            "the_structure_less_the_family_alone": {
                "lowest": { "value": less },
                "highest": { "value": less },
                "fixed_by_the_records": true,
            },
        },
    })
}

/// Each order of a structure of two families or more is set against
/// the family it shows first, alone, task by task.
///
/// Worked out on paper. Alone A passes tasks 1, 2 and 5, B passes 3
/// and 5, and C passes 6. With the taker, A before B and C passes 1,
/// 2, 3 and 5: task 3 more than A alone, where the check turns A's
/// answer down and B's is right. C before A and B passes 1, 3 and 5
/// and loses 6: there C alone is right, fails the check, and a wrong
/// answer that passes it is taken.
#[test]
fn under_every_order_each_order_is_set_against_the_family_it_shows_first_alone() {
    let dir = tempfile::tempdir().unwrap();
    let plan = made_with_every_check(dir.path());
    let credit = worked_out(&plan, &dir.path().join("out"));
    let structures = credit["under_every_order"]["structures"]
        .as_array()
        .unwrap();
    let said = |at: usize| -> Vec<Value> {
        structures[at]["orders"]
            .as_array()
            .unwrap()
            .iter()
            .map(against_the_first)
            .collect()
    };
    // One family has one order, and nothing to be set against.
    for alone in &structures[..3] {
        let orders = alone["orders"].as_array().unwrap();
        assert_eq!(orders.len(), 1);
        for key in [
            "its_first_family_passes_most_alone",
            "every_family_stands_before_those_that_pass_fewer_alone",
            "against_its_first_family_alone",
        ] {
            assert!(orders[0].get(key).is_none(), "{key}");
        }
    }
    assert_eq!(
        said(3),
        [
            set_against(&["A", "B"], 3, &[3], &[], true, true),
            set_against(&["B", "A"], 2, &[2], &[], false, false),
        ]
    );
    assert_eq!(
        said(4),
        [
            set_against(&["A", "C"], 3, &[], &[], true, true),
            set_against(&["C", "A"], 1, &[1, 5], &[6], false, false),
        ]
    );
    assert_eq!(
        said(5),
        [
            set_against(&["B", "C"], 2, &[], &[], true, true),
            set_against(&["C", "B"], 1, &[3, 5], &[6], false, false),
        ]
    );
    // With all three, A stands first in two orders, and in one of them
    // C stands before B, which passes more alone.
    assert_eq!(
        said(6),
        [
            set_against(&["A", "B", "C"], 3, &[3], &[], true, true),
            set_against(&["A", "C", "B"], 3, &[3], &[], true, false),
            set_against(&["B", "A", "C"], 2, &[2], &[], false, false),
            set_against(&["B", "C", "A"], 2, &[], &[], false, false),
            set_against(&["C", "A", "B"], 1, &[1, 3, 5], &[6], false, false),
            set_against(&["C", "B", "A"], 1, &[3, 5], &[6], false, false),
        ]
    );
}

/// Where no record fixes a check, an order that hangs on it is set
/// against its first family at two ends. Whether C's answer to task 1
/// passes the check is on no record here: C before A takes C's answer
/// if it does, which is wrong, and A's if it does not, which is right.
#[test]
fn an_order_that_hangs_on_an_open_check_is_set_against_its_first_family_at_two_ends() {
    let dir = tempfile::tempdir().unwrap();
    let plan = made(dir.path());
    let credit = worked_out(&plan, &dir.path().join("out"));
    let structures = credit["under_every_order"]["structures"]
        .as_array()
        .unwrap();
    let open = |order: &[&str],
                only_the_structure: [usize; 2],
                neither: [usize; 2],
                fixed_tasks: &[usize],
                less: [i64; 2]| {
        json!({
            "order": order,
            "its_first_family_passes_most_alone": false,
            "every_family_stands_before_those_that_pass_fewer_alone": false,
            "against_its_first_family_alone": {
                "family": "C",
                "the_family_alone_passes": 1,
                "both_pass": { "lowest": 0, "highest": 0 },
                "only_the_structure_passes": {
                    "lowest": only_the_structure[0], "highest": only_the_structure[1],
                },
                "only_the_family_alone_passes": { "lowest": 1, "highest": 1 },
                "neither_passes": { "lowest": neither[0], "highest": neither[1] },
                "tasks_only_the_structure_passes": tasks_named(fixed_tasks),
                "tasks_only_the_family_alone_passes": tasks_named(&[6]),
                "tasks_the_records_do_not_fix": tasks_named(&[1]),
                "the_structure_less_the_family_alone": {
                    "lowest": { "value": less[0] },
                    "highest": { "value": less[1] },
                    "fixed_by_the_records": false,
                },
            },
        })
    };
    // C before A: task 5 either way, and task 1 where C's answer fails.
    assert_eq!(
        against_the_first(&structures[4]["orders"][1]),
        open(&["C", "A"], [1, 2], [3, 4], &[5], [0, 1])
    );
    // C, A, B: tasks 3 and 5 either way, and task 1 where it fails.
    assert_eq!(
        against_the_first(&structures[6]["orders"][4]),
        open(&["C", "A", "B"], [2, 3], [2, 3], &[3, 5], [1, 2])
    );
    // C, B, A passes nothing in task 1 whatever the check makes of C's
    // answer: B's passes the check and is wrong. So it is fixed.
    assert_eq!(
        against_the_first(&structures[6]["orders"][5]),
        set_against(&["C", "B", "A"], 1, &[3, 5], &[6], false, false)
    );
    // And so is every order in which C does not stand first.
    for order in structures[6]["orders"].as_array().unwrap().iter().take(4) {
        let said = &order["against_its_first_family_alone"];
        assert_eq!(
            said["the_structure_less_the_family_alone"]["fixed_by_the_records"],
            true
        );
        assert_eq!(said["tasks_the_records_do_not_fix"], json!([]));
    }
}

/// The interval on an order less its first family alone is drawn from
/// what each task adds, under a name of its own: the plan's name,
/// `every order`, the order and the family. Two orders that add the
/// same in every task are still drawn apart.
#[test]
fn an_order_less_its_first_family_alone_has_an_interval_under_a_name_of_its_own() {
    let dir = tempfile::tempdir().unwrap();
    let mut plan = made(dir.path());
    plan.resamples = 1;
    // A, B, C and A, C, B add task 3 to A alone. C, A, B adds 3 and 5,
    // loses 6, and adds 1 at the highest.
    let a_first = [0.0, 0.0, 1.0, 0.0, 0.0, 0.0];
    let c_first_lowest = [0.0, 0.0, 1.0, 0.0, 1.0, -1.0];
    let c_first_highest = [1.0, 0.0, 1.0, 0.0, 1.0, -1.0];
    let mut drawn: Vec<[Value; 4]> = Vec::new();
    for seed in 1..=12 {
        plan.seed = seed;
        let credit = worked_out(&plan, &dir.path().join("out"));
        let of = |by_task: &[f64], label: &str| {
            let (lower, _) = interval(by_task, 1, seed, ("credit-test", label)).unwrap();
            lower * 6.0
        };
        let close = |said: &Value, wanted: f64| {
            assert!(
                (said[0].as_f64().unwrap() - wanted).abs() < 1e-6 && said[0] == said[1],
                "seed {seed}: {said} is not {wanted}"
            );
        };
        let orders = &credit["under_every_order"]["structures"][6]["orders"];
        let less = |at: usize, end: &str| {
            orders[at]["against_its_first_family_alone"]["the_structure_less_the_family_alone"][end]
                ["interval"]
                .clone()
        };
        let said = [
            less(0, "lowest"),
            less(1, "lowest"),
            less(4, "lowest"),
            less(4, "highest"),
        ];
        assert_eq!(less(0, "lowest"), less(0, "highest"));
        close(
            &said[0],
            of(&a_first, "every order: A, B, C against A alone"),
        );
        close(
            &said[1],
            of(&a_first, "every order: A, C, B against A alone"),
        );
        close(
            &said[2],
            of(&c_first_lowest, "every order: C, A, B against C alone"),
        );
        close(
            &said[3],
            of(&c_first_highest, "every order: C, A, B against C alone"),
        );
        drawn.push(said);
    }
    for which in 0..4 {
        assert!(
            drawn.iter().any(|said| said[which] != drawn[0][which]),
            "every seed gave the same draw"
        );
    }
    // The two orders with A first add the same in every task, and are
    // drawn under two names.
    assert!(
        drawn.iter().any(|said| said[0] != said[1]),
        "two orders were drawn under one name"
    );
}

/// Where the open check is of the first family's own answer, and that
/// answer is right, the order passes the task only if the check passes
/// it. So the tasks both pass, and the tasks only the family alone
/// passes, are each given at two ends.
///
/// The world, with task 1 changed: A and B are wrong and pass the
/// check, and C is right. A and B stand before C as the task was run,
/// so no gate ever came to C's answer. Each family now passes two
/// tasks alone, so every order has a family that passes most alone
/// first, and none stands before one that passes more.
#[test]
fn where_the_first_familys_own_check_is_open_what_both_pass_is_given_at_two_ends() {
    let dir = tempfile::tempdir().unwrap();
    let mut changed = world();
    changed[0].answers = [
        answer(false, true),
        answer(false, true),
        answer(true, false),
    ];
    let plan = made_of(dir.path(), &changed);
    let credit = worked_out(&plan, &dir.path().join("out"));
    let every = &credit["under_every_order"];
    assert_eq!(
        every["tasks_the_records_do_not_fix"],
        json!([{ "task": "set/task-1", "no_record_fixes_the_check_of": ["C"] }])
    );
    let structures = every["structures"].as_array().unwrap();
    let open = |order: &[&str], only_the_structure: &[usize], neither: usize, less: [i64; 2]| {
        json!({
            "order": order,
            "its_first_family_passes_most_alone": true,
            "every_family_stands_before_those_that_pass_fewer_alone": true,
            "against_its_first_family_alone": {
                "family": "C",
                // Tasks 1 and 6.
                "the_family_alone_passes": 2,
                "both_pass": { "lowest": 0, "highest": 1 },
                "only_the_structure_passes": {
                    "lowest": only_the_structure.len(), "highest": only_the_structure.len(),
                },
                "only_the_family_alone_passes": { "lowest": 1, "highest": 2 },
                "neither_passes": { "lowest": neither, "highest": neither },
                "tasks_only_the_structure_passes": tasks_named(only_the_structure),
                "tasks_only_the_family_alone_passes": tasks_named(&[6]),
                "tasks_the_records_do_not_fix": tasks_named(&[1]),
                "the_structure_less_the_family_alone": {
                    "lowest": { "value": less[0] },
                    "highest": { "value": less[1] },
                    "fixed_by_the_records": false,
                },
            },
        })
    };
    // C before A: task 5 is A's alone, task 6 is lost to A's wrong
    // answer that passes the check, and task 1 hangs on C's own check.
    assert_eq!(
        against_the_first(&structures[4]["orders"][1]),
        open(&["C", "A"], &[5], 3, [-1, 0])
    );
    assert_eq!(
        against_the_first(&structures[6]["orders"][4]),
        open(&["C", "A", "B"], &[3, 5], 2, [0, 1])
    );
    // The families tie, so every order of two or more is marked both
    // ways.
    for made in &structures[3..] {
        for order in made["orders"].as_array().unwrap() {
            assert_eq!(
                (
                    &order["its_first_family_passes_most_alone"],
                    &order["every_family_stands_before_those_that_pass_fewer_alone"],
                ),
                (&json!(true), &json!(true)),
                "{}",
                order["order"]
            );
        }
    }
}
