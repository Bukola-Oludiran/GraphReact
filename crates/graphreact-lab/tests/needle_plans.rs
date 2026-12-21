//! The plans of the Needle line, as they stand in `experiments/needles`:
//! what each states is held to what was ruled on 4 December.
//!
//! No model is called, no container is run, no store is opened, and no
//! file that was fetched is read. A plan here is read as the runner
//! reads it, and no more is done with it.
//!
//! B and F were run on 6 December, on Bukola's word, and B again later
//! that day on a second word. What each left in its `out` is held here
//! to its plan, by its own manifest.

use std::path::{Path, PathBuf};

use graphreact_lab::calls::{AskedSpec, CallsPlan, NeedleSpec, TasksSpec};
use graphreact_lab::{
    arms, ComparePlan, TaskSet, WorldSet, AS_SHIPPED, DEFAULT_MAX_TOKENS, DEFAULT_THREADS, DEPTH,
    LEVEL1_SEED, MOBILE_ARM, MOBILE_ARM_ALPHABET, NEEDLE3,
};
use serde_json::{json, Value};

/// The commit B and F were run from.
const COMMIT_OF_THE_RUNS: &str = "8ef55ce888ecec7f47b327c32e0cdcb957ea109e";
/// The commit B was run from again, with each tool's properties in the
/// alphabet's order.
const COMMIT_OF_B_AGAIN: &str = "efcaf5a665b0810911aa369b670cd2b34bb1d72d";
/// What passed of B's 961 rows, and of the same rows asked again.
const PASSED_BY_B: u64 = 731;
const PASSED_BY_B_AGAIN: u64 = 793;

fn needles() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../experiments/needles")
}

fn plan(name: &str) -> CallsPlan {
    CallsPlan::load(&needles().join(name).join("plan.json")).unwrap()
}

fn needle(plan: &CallsPlan) -> &NeedleSpec {
    let AskedSpec::Needle(spec) = &plan.caller;
    spec
}

fn json_of(path: &Path) -> Value {
    serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap()
}

/// What a run of calls left in its `out`: its manifest and its results.
fn made(name: &str) -> (Value, Value) {
    let out = needles().join(name).join("out");
    (
        json_of(&out.join("manifest.json")),
        json_of(&out.join("results.json")),
    )
}

/// Whether a path of a plan is of the lab's own folder under the home
/// directory, which is outside the repository and outside iCloud.
fn fetched(path: &Path) -> bool {
    path.starts_with("~/graphreact-lab/needle/fetched")
}

#[test]
fn f_asks_needle_3_alone_every_task_in_seven_arms_and_the_five_tool_arm_again() {
    let plan = plan("f-needle3");
    // The five sizes, and the two arms that take the right tool's own
    // domain first: every list the tasks hold, in their order.
    assert_eq!(plan.arms, arms());
    assert_eq!(
        plan.arms,
        [
            "tools-5",
            "tools-10",
            "tools-20",
            "tools-40",
            "tools-60",
            "domain-5",
            "domain-10"
        ]
    );
    assert_eq!(plan.again, ["tools-5"]);
    assert_eq!(plan.in_flight, 1);
    // Every task: none is left out.
    assert_eq!(plan.first_tasks, None);

    let spec = needle(&plan);
    assert_eq!(spec.model, NEEDLE3);
    assert_eq!(spec.engine_version, "4.2.2");
    // Needle as it is: all of its depth, the engine's gate as shipped,
    // the engine's own room for an answer, and four threads.
    assert_eq!(spec.depth, DEPTH);
    assert_eq!(spec.gate, AS_SHIPPED);
    assert_eq!(spec.max_tokens, DEFAULT_MAX_TOKENS);
    assert_eq!(spec.threads, DEFAULT_THREADS);
    assert_eq!(spec.call_limit_ms, 120_000);
    // The image is the judge's, by its digest. No new image.
    let judges = TaskSet::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/tasks/sums"))
        .unwrap()
        .image;
    assert_eq!(spec.image, judges);
    // What was fetched stays where it was fetched to.
    assert!(fetched(&spec.weights) && fetched(&spec.library));
    assert_eq!(spec.weights.file_name().unwrap(), "needle3.cact");
    assert!(spec.weights_digest.starts_with("sha256:c9d915ec"));
    assert!(spec.library_digest.starts_with("sha256:692d7ebd"));

    // The tasks are the 300 of level 1 in the repository, from the
    // recorded seed.
    let TasksSpec::World { dir } = &plan.tasks else {
        panic!("F is of the world's tasks");
    };
    let set = WorldSet::load(&needles().join("f-needle3").join(dir)).unwrap();
    assert_eq!(set.tasks.len(), 300);
    assert_eq!(set.said["seed"], LEVEL1_SEED);
    assert!(set
        .tasks
        .iter()
        .all(|task| plan.arms.iter().all(|arm| task.lists.contains_key(arm))));
}

#[test]
fn b_asks_the_same_needle_all_961_rows_of_mobile_actions() {
    let (b, f) = (plan("b-mobile-actions"), plan("f-needle3"));
    // The same model, engine, image and settings as F: one Needle.
    assert_eq!(b.caller, f.caller);
    assert_eq!(b.arms, [MOBILE_ARM]);
    assert!(b.again.is_empty());
    assert_eq!(b.first_tasks, None);
    let TasksSpec::MobileActions { file, sha256, rows } = &b.tasks else {
        panic!("B is of Mobile Actions");
    };
    // All 961, and not a sample.
    assert_eq!(*rows, 961);
    assert!(fetched(file));
    assert!(sha256.starts_with("sha256:91d251ee"));
}

#[test]
fn the_comparison_sets_fs_seven_arms_against_each_other() {
    let f = plan("f-needle3");
    let compared = ComparePlan::load(&needles().join("f-needle3-compared/plan.json")).unwrap();
    let stores: Vec<&str> = compared
        .arms
        .iter()
        .map(|arm| {
            assert!(arm.results.ends_with("f-needle3/out/results.json"));
            assert!(arm.and.is_empty() && !arm.passed_by_any);
            let [store] = arm.stores.as_slice() else {
                panic!("an arm is one store");
            };
            store.as_str()
        })
        .collect();
    assert_eq!(stores, f.arms);
    // Named before the run, on 6 December, as the two comparisons that
    // matter: five tools against all sixty, and ten drawn from all
    // against the ten of the right tool's own domain. The other 19 of
    // the 21 pairs are shown and decide nothing.
    let store_of = |name: &String| {
        compared
            .arms
            .iter()
            .find(|arm| arm.name == *name)
            .unwrap()
            .stores[0]
            .as_str()
    };
    let named: Vec<[&str; 2]> = compared
        .named
        .iter()
        .map(|[one, other]| [store_of(one), store_of(other)])
        .collect();
    assert_eq!(named, [["tools-5", "tools-60"], ["tools-10", "domain-10"]]);
    assert_eq!(f.arms.len() * (f.arms.len() - 1) / 2 - named.len(), 19);
}

/// B again, on Bukola's word of 6 December for point 269: the same
/// Needle, the same 961 rows and the same seed for the raw replies, with
/// each tool's properties in the alphabet's order. Nothing else of B's
/// plan is changed. It is set against B row for row, and that pair is
/// the one named.
#[test]
fn b_again_differs_from_b_in_the_order_of_each_tools_properties_and_in_nothing_else() {
    let (b, again) = (plan("b-mobile-actions"), plan("b-mobile-actions-alphabet"));
    assert_eq!(again.name, "needles-b-mobile-actions-alphabet");
    assert_eq!(again.arms, [MOBILE_ARM_ALPHABET]);
    let mut as_b = again.clone();
    as_b.name.clone_from(&b.name);
    as_b.arms.clone_from(&b.arms);
    assert_eq!(as_b, b);
    let compared = ComparePlan::load(&needles().join("b-compared/plan.json")).unwrap();
    let of: Vec<(&str, &str)> = compared
        .arms
        .iter()
        .map(|arm| {
            assert!(arm.and.is_empty() && !arm.passed_by_any);
            let [store] = arm.stores.as_slice() else {
                panic!("an arm is one store");
            };
            (
                arm.results
                    .parent()
                    .and_then(Path::parent)
                    .and_then(Path::file_name)
                    .and_then(|name| name.to_str())
                    .unwrap(),
                store.as_str(),
            )
        })
        .collect();
    assert_eq!(
        of,
        [
            ("b-mobile-actions", MOBILE_ARM),
            ("b-mobile-actions-alphabet", MOBILE_ARM_ALPHABET)
        ]
    );
    assert_eq!(
        compared.named,
        [[compared.arms[0].name.clone(), compared.arms[1].name.clone()]]
    );
}

/// B and F as they were run: each of its own plan word for word, from
/// one commit with nothing differing from it, with the plan's model,
/// engine and image by their digests, every task of the set finished in
/// every store, and no call made more than once. What passed in each
/// store is what the record reports.
#[test]
fn b_and_f_were_run_as_their_plans_say_by_their_own_manifests() {
    for (name, commit, tasks, judge, passed) in [
        (
            "b-mobile-actions",
            COMMIT_OF_THE_RUNS,
            961,
            "mobile-actions/1",
            vec![PASSED_BY_B],
        ),
        (
            "f-needle3",
            COMMIT_OF_THE_RUNS,
            300,
            "world-judge/2",
            vec![261, 246, 230, 185, 169, 217, 204, 261],
        ),
        // B again, run from a later commit: the same rows, each tool's
        // properties in the alphabet's order.
        (
            "b-mobile-actions-alphabet",
            COMMIT_OF_B_AGAIN,
            961,
            "mobile-actions/1",
            vec![PASSED_BY_B_AGAIN],
        ),
    ] {
        let plan = plan(name);
        let spec = needle(&plan);
        let (manifest, results) = made(name);
        assert_eq!(manifest["name"], plan.name.as_str(), "{name}");
        assert_eq!(manifest["plan"], serde_json::to_value(&plan).unwrap());
        assert_eq!(
            manifest["setup"]["code"],
            json!([{ "commit": commit, "differs_from_it": [] }]),
            "{name}"
        );
        assert_eq!(
            manifest["caller"]["model"],
            json!({ "name": spec.model, "digest": spec.weights_digest }),
            "{name}"
        );
        let engine = &manifest["caller"]["engine"];
        assert_eq!(engine["version"], spec.engine_version.as_str(), "{name}");
        assert_eq!(engine["library"], spec.library_digest.as_str(), "{name}");
        let image = &manifest["setup"]["image"];
        assert_eq!(image["named"], spec.image.as_str(), "{name}");
        assert!(
            spec.image.ends_with(image["id"].as_str().unwrap()),
            "{name}"
        );
        // Every task of the set, read and judged as the results say.
        assert_eq!(manifest["tasks_in_the_set"], tasks, "{name}");
        assert_eq!(
            (&manifest["judge"], &results["judge"]),
            (&json!(judge), &json!(judge))
        );
        assert_eq!(results["reading"], manifest["reading"], "{name}");
        assert_eq!(results["name"], plan.name.as_str(), "{name}");
        // A store for each arm in the plan's order, then one for each arm
        // made again.
        let first = plan
            .arms
            .iter()
            .map(|arm| json!({ "store": arm, "arm": arm }));
        let again = plan.again.iter();
        let again = again.map(|arm| json!({ "store": format!("{arm}-again"), "arm": arm }));
        let stores: Vec<Value> = first.chain(again).collect();
        assert_eq!(manifest["stores"], json!(stores), "{name}");
        let written = results["stores"].as_array().unwrap();
        assert_eq!((written.len(), passed.len()), (stores.len(), stores.len()));
        for ((store, of), passed) in written.iter().zip(&stores).zip(&passed) {
            let at = format!("{name}: {}", of["store"]);
            assert_eq!((&store["store"], &store["arm"]), (&of["store"], &of["arm"]));
            let sum = &store["sum"];
            assert_eq!(store["tasks"].as_array().unwrap().len(), tasks, "{at}");
            assert_eq!(
                (&sum["tasks"], &sum["finished"]),
                (&json!(tasks), &json!(tasks))
            );
            assert_eq!(sum["time_ms"]["calls_made_once"], tasks, "{at}");
            assert_eq!(sum["time_ms"]["calls_made_more_than_once"], 0, "{at}");
            assert_eq!(sum["passed"], *passed, "{at}");
        }
        // The thirty raw replies that were read by hand before any count.
        let replies = needles().join(name).join("out/replies.md");
        let replies = std::fs::read_to_string(replies).unwrap();
        let drawn = replies.lines().filter(|line| line.starts_with("## "));
        assert_eq!(drawn.count(), 30, "{name}");
    }
}

/// F was judged both ways. No reply of any store made a second call
/// that a task also accepts, so the two counts are one in every store.
/// The arm of five tools, made again, gave the same 300 replies.
#[test]
fn f_was_judged_both_ways_and_its_five_tool_arm_came_back_the_same() {
    let (manifest, results) = made("f-needle3");
    assert_eq!(
        manifest["tasks"]["world"]["also_accepted"],
        json!({
            "level-1/turn_on_light/indirect": ["open_blinds"],
            "level-1/mute_conversation/indirect": ["set_do_not_disturb"],
            "level-1/start_timer/indirect": ["set_alarm"],
        })
    );
    for store in results["stores"].as_array().unwrap() {
        let sum = &store["sum"];
        assert_eq!(sum["passed_first_answer_only"], sum["passed"]);
        assert_eq!(sum["tasks_passed_by_an_alternative"], json!([]));
    }
    assert_eq!(
        results["made_again"],
        json!([{
            "arm": "tools-5",
            "first": "tools-5",
            "second": "tools-5-again",
            "finished_in_both": 300,
            "the_same_reply": 300,
            "another_reply": [],
        }])
    );
    // B made no arm again.
    assert_eq!(made("b-mobile-actions").1["made_again"], json!([]));
}

/// The comparison was made from F's results: each arm's count is its
/// store's, all 21 pairs are of the 300 tasks, and the two pairs named
/// before the run are the only two marked so.
#[test]
fn the_comparison_was_made_from_fs_results_and_marks_the_two_named_pairs() {
    let plan = ComparePlan::load(&needles().join("f-needle3-compared/plan.json")).unwrap();
    let said = json_of(&needles().join("f-needle3-compared/out/comparison.json"));
    let (_, results) = made("f-needle3");
    assert_eq!(said["comparison"], plan.name.as_str());
    assert_eq!(said["named_before_the_run"], json!(plan.named));
    assert_eq!(said["pairs_compared"], 21);
    assert_eq!(said["pairs_that_decide_nothing"], 19);
    let passed_in = |arm: &Value| {
        let arm = plan.arms.iter().find(|of| arm == of.name.as_str()).unwrap();
        let stores = results["stores"].as_array().unwrap();
        let store = stores
            .iter()
            .find(|store| store["store"] == arm.stores[0].as_str());
        store.unwrap()["sum"]["passed"].clone()
    };
    let pairs = said["pairs"].as_array().unwrap();
    assert_eq!(pairs.len(), 21);
    let mut marked = 0;
    for pair in pairs {
        assert_eq!(pair["tasks_compared"], 300);
        assert_eq!(pair["passed"]["a"], passed_in(&pair["a"]));
        assert_eq!(pair["passed"]["b"], passed_in(&pair["b"]));
        let named = plan.named.iter();
        let named = named.filter(|[a, b]| pair["a"] == a.as_str() && pair["b"] == b.as_str());
        assert_eq!(pair["named_before_the_run"], named.count() == 1);
        marked += usize::from(pair["named_before_the_run"] == true);
    }
    assert_eq!(marked, 2);
}

/// B and B again were set against each other row for row, by the plan
/// committed before B again was run: one pair, of all 961 rows, each
/// arm's count its store's, and that pair marked as the one named.
#[test]
fn the_comparison_of_b_and_b_again_is_of_all_961_rows_and_marks_its_one_pair() {
    let plan = ComparePlan::load(&needles().join("b-compared/plan.json")).unwrap();
    let said = json_of(&needles().join("b-compared/out/comparison.json"));
    assert_eq!(said["comparison"], plan.name.as_str());
    assert_eq!(said["named_before_the_run"], json!(plan.named));
    assert_eq!(said["tasks_drawn_again"]["times"], plan.resamples);
    assert_eq!(said["tasks_drawn_again"]["seed"], plan.seed);
    assert_eq!(said["pairs_compared"], 1);
    let [pair] = said["pairs"].as_array().unwrap().as_slice() else {
        panic!("one pair");
    };
    assert_eq!(pair["tasks_compared"], 961);
    assert_eq!(pair["named_before_the_run"], true);
    assert_eq!(
        (&pair["a"], &pair["b"]),
        (
            &json!(plan.arms[0].name.as_str()),
            &json!(plan.arms[1].name.as_str())
        )
    );
    // Each arm's count is what its run's own results give for its store.
    for (side, name, passed) in [
        ("a", "b-mobile-actions", PASSED_BY_B),
        ("b", "b-mobile-actions-alphabet", PASSED_BY_B_AGAIN),
    ] {
        let (_, results) = made(name);
        assert_eq!(results["stores"][0]["sum"]["passed"], passed, "{name}");
        assert_eq!(pair["passed"][side], passed, "{name}");
    }
    // The two runs are of the same rows, by their names and in one order.
    let rows = |name: &str| -> Vec<String> {
        made(name).1["stores"][0]["tasks"]
            .as_array()
            .unwrap()
            .iter()
            .map(|task| task["task"].as_str().unwrap().to_owned())
            .collect()
    };
    let first = rows("b-mobile-actions");
    assert_eq!(first.len(), 961);
    assert_eq!(first, rows("b-mobile-actions-alphabet"));
}
