//! Setting two arms against each other, on made-up results whose answer
//! is known. Acceptance test 5 of the second slice is here.
//!
//! Nothing here needs a model, a store or a container: an arm is read
//! from a results file, and the files are written by the tests.

use std::path::{Path, PathBuf};

use graphreact_lab::{compare, ArmSpec, ComparePlan, COMPARISON};
use serde_json::{json, Value};

fn json_of(path: &Path) -> Value {
    serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap()
}

/// A run's results with one store, `first`, whose tasks passed as
/// `passed` says, each having written `written` tokens of which
/// `thinking` were thinking.
fn a_run(dir: &Path, name: &str, passed: &[bool], written: u64, thinking: u64) -> PathBuf {
    let tasks: Vec<Value> = passed
        .iter()
        .enumerate()
        .map(|(at, passed)| {
            json!({
                "task": format!("made/{at:02}"),
                "digest": format!("digest-{at:02}"),
                "finished": true,
                "measures": {"passed": passed, "usable": true},
                "completion_tokens": written,
                "thinking_tokens": thinking,
                "answer_tokens": written - thinking,
                "calls": 1,
                "thinking_exact": true,
            })
        })
        .collect();
    let path = dir.join(format!("{name}.json"));
    std::fs::write(
        &path,
        json!({"experiment": name, "stores": [{"store": "first", "tasks": tasks}]}).to_string(),
    )
    .unwrap();
    path
}

/// The same verdicts as a judging again writes them: each task under
/// the name and the digest of the task it was judged as.
fn a_judging_again(dir: &Path, name: &str, passed: &[bool], written: u64) -> PathBuf {
    let tasks: Vec<Value> = passed
        .iter()
        .enumerate()
        .map(|(at, passed)| {
            json!({
                "task": format!("first-set/{at:02}"),
                "under": format!("made/{at:02}"),
                "under_digest": format!("digest-{at:02}"),
                "passed_recorded": true,
                "passed_under": passed,
                "completion_tokens": written,
                "thinking_tokens": 0,
                "answer_tokens": written,
                "calls": 1,
                "thinking_exact": true,
            })
        })
        .collect();
    let path = dir.join(format!("{name}.json"));
    std::fs::write(
        &path,
        json!({"judging_again": name, "stores": [{"store": "first", "tasks": tasks}]}).to_string(),
    )
    .unwrap();
    path
}

fn arm(name: &str, results: &Path) -> ArmSpec {
    ArmSpec {
        name: name.to_owned(),
        results: results.to_owned(),
        stores: vec!["first".to_owned()],
    }
}

fn plan(arms: Vec<ArmSpec>) -> ComparePlan {
    ComparePlan {
        name: "made up".to_owned(),
        arms,
        resamples: 10_000,
        seed: 20_261_202,
    }
}

/// How the sum of `draws` draws falls, where each draw is one more with
/// chance `up`, one less with chance `down`, and nothing otherwise:
/// the chance of each sum from `-draws` to `draws`, worked out whole.
fn sums(draws: usize, up: f64, down: f64) -> Vec<f64> {
    let mut chances = vec![0.0; 2 * draws + 1];
    chances[draws] = 1.0;
    for _ in 0..draws {
        let mut next = vec![0.0; 2 * draws + 1];
        for (at, chance) in chances
            .iter()
            .enumerate()
            .filter(|(_, chance)| **chance > 0.0)
        {
            next[at] += chance * (1.0 - up - down);
            if at + 1 < next.len() {
                next[at + 1] += chance * up;
            }
            if at > 0 {
                next[at - 1] += chance * down;
            }
        }
        chances = next;
    }
    chances
}

/// The sum at `share` of the way along that fall, and how far the
/// chance of a sum at or below the one before it, and of one at or
/// below it, stand from `share`: the room a count of ten thousand draws
/// has to land on the same sum.
#[allow(clippy::cast_possible_wrap, clippy::cast_possible_truncation)]
fn along(chances: &[f64], share: f64) -> (i64, f64) {
    let draws = (chances.len() - 1) / 2;
    let mut below = 0.0;
    for (at, chance) in chances.iter().enumerate() {
        if below + chance >= share {
            let room = (share - below).min(below + chance - share);
            return (at as i64 - draws as i64, room);
        }
        below += chance;
    }
    unreachable!("the chances come to one")
}

#[test]
fn slice_2_test_5_the_analysis_gives_the_right_counts_test_and_interval_on_a_made_up_case() {
    let dir = tempfile::tempdir().unwrap();
    // Ten tasks. Both arms passed three; the first alone passed four;
    // the second alone passed one; neither passed two.
    let first = [
        true, true, true, true, true, true, true, false, false, false,
    ];
    let second = [
        true, true, true, false, false, false, false, true, false, false,
    ];
    let a = a_run(dir.path(), "a", &first, 300, 120);
    let b = a_run(dir.path(), "b", &second, 100, 0);
    let out = dir.path().join("out");
    let report = compare(&plan(vec![arm("a", &a), arm("b", &b)]), &out).unwrap();
    assert_eq!(report.pairs, 1);
    let said = json_of(&report.comparison);
    assert_eq!(report.comparison, out.join(COMPARISON));
    let pair = &said["pairs"][0];

    // The counts.
    assert_eq!(pair["tasks_compared"], 10);
    assert_eq!(pair["passed"], json!({"a": 7, "b": 4}));
    assert_eq!(pair["a_passed_and_b_failed"], 4);
    assert_eq!(pair["b_passed_and_a_failed"], 1);
    assert_eq!(pair["passed_by_both"], 3);
    assert_eq!(pair["passed_by_neither"], 2);
    assert_eq!(
        pair["tasks_a_passed_and_b_failed"],
        json!(["made/03", "made/04", "made/05", "made/06"])
    );
    assert_eq!(pair["tasks_b_passed_and_a_failed"], json!(["made/07"]));
    assert_eq!(pair["pass_rate"], json!({"a": 0.7, "b": 0.4}));
    assert!((pair["difference"].as_f64().unwrap() - 0.3).abs() < 1e-12);

    // The test. Five tasks fell to one arm alone, four to one. Of the
    // 32 ways five can fall, one is five to nought and five are four to
    // one, and as many again the other way: 12 of 32.
    assert!((pair["exact_test_two_sided"].as_f64().unwrap() - 0.375).abs() < 1e-12);

    // The interval. Drawing ten tasks again, each draw is one of the
    // four with chance 0.4, the one with chance 0.1, and otherwise one
    // of the five that tell the arms apart not at all. How the sum of
    // ten such draws falls is worked out whole, and the interval is the
    // sum 2.5 hundredths of the way along and the one 97.5 hundredths
    // along, each over ten.
    let chances = sums(10, 0.4, 0.1);
    let ((low, low_room), (high, high_room)) = (along(&chances, 0.025), along(&chances, 0.975));
    assert_eq!((low, high), (-1, 7));
    // Ten thousand draws settle on those two sums with room to spare:
    // the chances to either side of each are a hundredth away, where a
    // count of ten thousand strays by a sixth of that.
    assert!(
        low_room > 0.01 && high_room > 0.01,
        "{low_room} {high_room}"
    );
    let interval: Vec<f64> = pair["interval"]
        .as_array()
        .unwrap()
        .iter()
        .map(|end| end.as_f64().unwrap())
        .collect();
    assert!((interval[0] + 0.1).abs() < 1e-12, "{interval:?}");
    assert!((interval[1] - 0.7).abs() < 1e-12, "{interval:?}");

    // The tokens written for a task, thinking apart.
    let tokens = &pair["tokens_written_for_a_task"];
    assert_eq!(tokens["a"]["all"], 300.0);
    assert_eq!(tokens["a"]["thinking"], 120.0);
    assert_eq!(tokens["a"]["answer"], 180.0);
    assert_eq!(tokens["a"]["thinking_counted_exactly"], true);
    assert_eq!(tokens["b"]["all"], 100.0);
    assert_eq!(tokens["b"]["thinking"], 0.0);

    // The same results and the same plan give the same bytes, and
    // another seed is other draws from the same fall: the same ends
    // here, where the fall has room.
    let bytes = std::fs::read(&report.comparison).unwrap();
    compare(&plan(vec![arm("a", &a), arm("b", &b)]), &out).unwrap();
    assert_eq!(std::fs::read(&report.comparison).unwrap(), bytes);
    let mut reseeded = plan(vec![arm("a", &a), arm("b", &b)]);
    reseeded.seed = 7;
    let again = json_of(
        &compare(&reseeded, &dir.path().join("other"))
            .unwrap()
            .comparison,
    );
    assert_eq!(again["pairs"][0]["interval"], pair["interval"]);
    assert_eq!(again["tasks_drawn_again"]["seed"], 7);
}

#[test]
fn an_interval_is_where_the_fall_of_the_draws_says_for_a_second_case() {
    // Ten tasks: the first arm alone passed five, and both passed the
    // other five. Each draw is then a difference of one with chance a
    // half, so the sum of ten is the count of heads in ten throws: two
    // at 2.5 hundredths of the way along, and eight at 97.5.
    let dir = tempfile::tempdir().unwrap();
    let first = [true; 10];
    let second = [
        true, true, true, true, true, false, false, false, false, false,
    ];
    let a = a_run(dir.path(), "a", &first, 10, 0);
    let b = a_run(dir.path(), "b", &second, 10, 0);
    let chances = sums(10, 0.5, 0.0);
    assert_eq!((along(&chances, 0.025).0, along(&chances, 0.975).0), (2, 8));
    let said = json_of(
        &compare(&plan(vec![arm("a", &a), arm("b", &b)]), dir.path())
            .unwrap()
            .comparison,
    );
    let pair = &said["pairs"][0];
    assert_eq!(pair["interval"], json!([0.2, 0.8]));
    assert_eq!(pair["difference"], 0.5);
    // Five to nought: one way in 32, each side.
    assert_eq!(pair["exact_test_two_sided"], 0.0625);
    // Set the other way round, everything is turned about.
    let turned = json_of(
        &compare(
            &plan(vec![arm("b", &b), arm("a", &a)]),
            &dir.path().join("turned"),
        )
        .unwrap()
        .comparison,
    );
    let pair = &turned["pairs"][0];
    assert_eq!(pair["interval"], json!([-0.8, -0.2]));
    assert_eq!(pair["b_passed_and_a_failed"], 5);
    assert_eq!(pair["exact_test_two_sided"], 0.0625);
}

#[test]
fn an_arm_read_from_a_judging_again_is_set_against_one_read_from_a_run() {
    let dir = tempfile::tempdir().unwrap();
    let solo = [true, false, true, false];
    let reviewed = [true, true, true, false];
    // The first arm's verdicts are lines of a judging again, where a
    // task goes by the name of the task it was judged as.
    let a = a_judging_again(dir.path(), "solo", &solo, 50);
    let b = a_run(dir.path(), "reviewed", &reviewed, 90, 0);
    let said = json_of(
        &compare(
            &plan(vec![arm("solo", &a), arm("reviewed", &b)]),
            dir.path(),
        )
        .unwrap()
        .comparison,
    );
    assert_eq!(said["arms"][0]["read_from"], "a judging again");
    assert_eq!(said["arms"][1]["read_from"], "a run");
    let pair = &said["pairs"][0];
    assert_eq!(pair["tasks_compared"], 4);
    assert_eq!(pair["passed"], json!({"a": 2, "b": 3}));
    assert_eq!(pair["tasks_b_passed_and_a_failed"], json!(["made/01"]));
    assert_eq!(pair["tokens_written_for_a_task"]["a"]["all"], 50.0);
    assert_eq!(pair["tokens_written_for_a_task"]["b"]["all"], 90.0);
}

#[test]
fn three_arms_are_three_pairs_and_a_plan_is_read_with_its_results_beside_it() {
    let dir = tempfile::tempdir().unwrap();
    for (name, passed) in [
        ("a", [true, true]),
        ("b", [true, false]),
        ("c", [false, false]),
    ] {
        a_run(dir.path(), name, &passed, 10, 0);
    }
    let plan_file = dir.path().join("plan.json");
    std::fs::write(
        &plan_file,
        json!({
            "name": "three",
            "seed": 1,
            "arms": [
                {"name": "a", "results": "a.json", "stores": ["first"]},
                {"name": "b", "results": "b.json", "stores": ["first"]},
                {"name": "c", "results": "c.json", "stores": ["first"]},
            ],
        })
        .to_string(),
    )
    .unwrap();
    let plan = ComparePlan::load(&plan_file).unwrap();
    assert_eq!(plan.resamples, 10_000);
    assert_eq!(plan.arms[0].results, dir.path().join("a.json"));
    let report = compare(&plan, &dir.path().join("out")).unwrap();
    assert_eq!(report.pairs, 3);
    let said = json_of(&report.comparison);
    let pairs: Vec<(&str, &str)> = said["pairs"]
        .as_array()
        .unwrap()
        .iter()
        .map(|pair| (pair["a"].as_str().unwrap(), pair["b"].as_str().unwrap()))
        .collect();
    assert_eq!(pairs, [("a", "b"), ("a", "c"), ("b", "c")]);
    assert_eq!(said["pairs_compared"], 3);
}

#[test]
fn a_comparison_that_cannot_be_made_is_refused_and_says_why() {
    let dir = tempfile::tempdir().unwrap();
    let a = a_run(dir.path(), "a", &[true], 10, 0);
    let refused = |plan: ComparePlan| {
        compare(&plan, &dir.path().join("out"))
            .unwrap_err()
            .to_string()
    };
    assert!(refused(plan(vec![arm("a", &a)])).contains("two arms"));
    assert!(refused(plan(vec![arm("a", &a), arm("a", &a)])).contains("twice"));
    let mut none = plan(vec![arm("a", &a), arm("b", &a)]);
    none.resamples = 0;
    assert!(refused(none).contains("no times"));
    let mut elsewhere = arm("b", &a);
    elsewhere.stores = vec!["second".into()];
    assert!(refused(plan(vec![arm("a", &a), elsewhere])).contains("no store `second`"));
    let mut storeless = arm("b", &a);
    storeless.stores.clear();
    assert!(refused(plan(vec![arm("a", &a), storeless])).contains("names no store"));
    // Results written before the lab kept how thinking was counted
    // cannot say whether a count is exact, and are not guessed at.
    let old = dir.path().join("old.json");
    std::fs::write(
        &old,
        json!({"stores": [{"store": "first", "tasks": [{
            "task": "made/00", "digest": "d", "finished": true,
            "measures": {"passed": true}, "completion_tokens": 5,
        }]}]})
        .to_string(),
    )
    .unwrap();
    assert!(refused(plan(vec![arm("a", &a), arm("old", &old)])).contains("written again"));
    // And nothing was written for any of them.
    assert!(!dir.path().join("out").join(COMPARISON).exists());
}

#[test]
fn a_task_that_is_not_finished_in_an_arm_is_no_task_of_the_comparison() {
    let dir = tempfile::tempdir().unwrap();
    let a = a_run(dir.path(), "a", &[true, true, false], 10, 0);
    let b = dir.path().join("b.json");
    std::fs::write(
        &b,
        json!({"stores": [{"store": "first", "tasks": [
            {"task": "made/00", "digest": "digest-00", "finished": true,
             "measures": {"passed": false}, "thinking_exact": true},
            {"task": "made/01", "digest": "digest-01", "finished": false, "sent": true},
            {"task": "made/02", "digest": "another", "finished": true,
             "measures": {"passed": true}, "thinking_exact": true},
        ]}]})
        .to_string(),
    )
    .unwrap();
    let said = json_of(
        &compare(&plan(vec![arm("a", &a), arm("b", &b)]), dir.path())
            .unwrap()
            .comparison,
    );
    let pair = &said["pairs"][0];
    assert_eq!(pair["tasks_compared"], 1);
    assert_eq!(
        pair["tasks_left_out"],
        json!({
            "finished_in_a_alone": 1,
            "finished_in_b_alone": 0,
            "judged_by_another_checker": 1,
        })
    );
    assert_eq!(pair["tasks_a_passed_and_b_failed"], json!(["made/00"]));
}
