//! The plans of the Needle line, as they stand in `experiments/needles`:
//! what each states is held to what was ruled on 4 December.
//!
//! No model is called, no container is run, no store is opened, and no
//! file that was fetched is read. A plan here is read as the runner
//! reads it, and no more is done with it.

use std::path::{Path, PathBuf};

use graphreact_lab::calls::{AskedSpec, CallsPlan, NeedleSpec, TasksSpec};
use graphreact_lab::{
    arms, ComparePlan, TaskSet, WorldSet, AS_SHIPPED, DEFAULT_MAX_TOKENS, DEFAULT_THREADS, DEPTH,
    LEVEL1_SEED, MOBILE_ARM, NEEDLE3,
};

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

#[test]
fn nothing_of_the_line_has_been_run() {
    // The plans stand, and no results: B and F wait for a word.
    for name in ["f-needle3", "b-mobile-actions", "f-needle3-compared"] {
        assert!(
            !needles().join(name).join("out").exists(),
            "`{name}` has results: once B or F has been run on Bukola's word, this test is to give way to one that holds the results to their manifest"
        );
    }
}
