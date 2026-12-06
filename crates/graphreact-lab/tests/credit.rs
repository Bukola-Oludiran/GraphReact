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

use std::path::{Path, PathBuf};

use graphreact_lab::compare::interval;
use graphreact_lab::credit::{credit, CreditPlan, MadeSpec, CREDIT_RULE};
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
/// family's answer.
struct Task {
    order: [usize; 3],
    answers: [Option<Answer>; 3],
}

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
            order: [0, 1, 2],
            answers: [
                answer(true, true),
                answer(false, true),
                answer(false, false),
            ],
        },
        Task {
            order: [1, 2, 0],
            answers: [
                answer(true, true),
                answer(false, false),
                answer(false, true),
            ],
        },
        Task {
            order: [2, 0, 1],
            answers: [
                answer(false, false),
                answer(true, true),
                answer(false, false),
            ],
        },
        Task {
            order: [0, 1, 2],
            answers: [
                answer(false, false),
                answer(false, false),
                answer(false, false),
            ],
        },
        Task {
            order: [1, 2, 0],
            answers: [answer(true, false), answer(true, false), None],
        },
        Task {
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

/// The results of one structure of the world: the families of `set`
/// handed in and the others left out, with the taker or with the first
/// answer taken.
fn results(set: [bool; 3], with_the_taker: bool) -> Value {
    let (kind, taker) = if with_the_taker {
        ("selecting_gate", "selecting-gate")
    } else {
        ("first_answer", "first-answer")
    };
    let tasks: Vec<Value> = world()
        .iter()
        .enumerate()
        .map(|(at, task)| {
            let shown: Vec<usize> = task
                .order
                .iter()
                .copied()
                .filter(|family| set[*family] && task.answers[*family].is_some())
                .collect();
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
                        "text_sha256": text(at, family),
                    });
                    if with_the_taker {
                        step["passed_the_gate"] = json!(passed_the_check);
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

/// Write the results of all fourteen structures under `dir`, and give
/// the plan that names them.
fn made(dir: &Path) -> CreditPlan {
    let spec = |set: [bool; 3], with_the_taker: bool| {
        write(
            &file_of(dir, set, with_the_taker),
            &results(set, with_the_taker),
        );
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
    assert_eq!(credit["rule"], CREDIT_RULE);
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
    let plan = made(dir.path());
    // In task 1, let B have given A's own text: A's is still the one
    // taken, as the first to give it.
    change(dir.path(), ALL, true, |results| {
        let by_node = &mut results["stores"][0]["tasks"][0]["handed_in"]["by_node"];
        by_node["solver-2"]["text_sha256"] = by_node["solver-1"]["text_sha256"].clone();
    });
    let credit = worked_out(&plan, &dir.path().join("out"));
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
            "the_taker": "passed_the_answer_taken", "pass_alone": ["A"],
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
    let plan = made(dir.path());
    // In task 4, where nobody is right, let nobody have answered.
    change(dir.path(), ALL, true, |results| {
        let task = &mut results["stores"][0]["tasks"][3];
        for family in 0..3 {
            task["handed_in"]["by_node"][node(family)] =
                json!({ "outcome": "unusable", "text_sha256": null });
        }
        task["answer_sha256"] = Value::Null;
        task["measures"] = json!({ "passed": false, "usable": false });
        task["trail"] = json!([{
            "from": "selecting-gate", "to": "answers", "what": "unusable", "why": "none_usable",
        }]);
    });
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
