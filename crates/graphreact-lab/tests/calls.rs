//! Experiments of calls, carried out against real containers and a
//! stand-in engine.
//!
//! These tests need Docker running and the judge's image on this
//! machine. They fail without, and do not skip. No test loads the
//! weights of a model, and none reads the Mobile Actions file: the rows
//! put to the stand-in are written here.

use std::path::{Path, PathBuf};

use graphreact_lab::calls::{CallsPlan, CallsRunner};
use graphreact_lab::level1::{self, SET_FILE, TASKS_FILE};
use graphreact_lab::{
    file_digest, judge_world, read_arm, read_reply, ArmSpec, Call, RunError, TaskSet, WorldSet,
    WorldTask, AGAIN, CALL_WHEN_NONE, FACTS, LEVEL1_SEED, MOBILE_RULE, NEEDLE_READING, REPLIES,
    STAND_IN_ENGINE, STAND_IN_WEIGHTS, WORLD_JUDGE_LABEL,
};
use serde_json::{json, Value};

fn image() -> String {
    TaskSet::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/tasks/sums"))
        .unwrap()
        .image
}

/// A directory with a stand-in engine and a file it loads, and the part
/// of a plan that names them.
fn stand_in(dir: &Path) -> Value {
    let engine = dir.join("stand_in.py");
    let weights = dir.join("stand-in.cact");
    std::fs::write(&engine, STAND_IN_ENGINE).unwrap();
    std::fs::write(&weights, STAND_IN_WEIGHTS).unwrap();
    json!({"needle": {
        "model": "stand-in",
        "weights": weights,
        "weights_digest": file_digest(&weights).unwrap(),
        "engine_version": "stand-in/1",
        "library": engine,
        "library_digest": file_digest(&engine).unwrap(),
        "image": image(),
        "max_tokens": 512,
        "depth": 20,
        "gate": "as_shipped",
        "threads": 2,
        "call_limit_ms": 60_000,
        "attempts": 2,
        "retry_wait_ms": 10
    }})
}

/// Some of the tasks of level 1, as a set of their own in `dir`.
fn some_tasks(dir: &Path, names: &[&str]) -> Vec<WorldTask> {
    let all = level1::tasks(LEVEL1_SEED);
    let chosen: Vec<WorldTask> = names
        .iter()
        .map(|name| {
            all.iter()
                .find(|task| task.name == format!("level-1/{name}"))
                .unwrap_or_else(|| panic!("no task `{name}`"))
                .clone()
        })
        .collect();
    write_tasks(dir, &chosen);
    chosen
}

/// Write `tasks` as the set in `dir`, in place of what is there.
fn write_tasks(dir: &Path, tasks: &[WorldTask]) {
    std::fs::create_dir_all(dir).unwrap();
    std::fs::write(dir.join(TASKS_FILE), level1::tasks_file(tasks)).unwrap();
    std::fs::write(
        dir.join(SET_FILE),
        serde_json::to_string(&level1::set_file(LEVEL1_SEED, tasks)).unwrap(),
    )
    .unwrap();
}

const EIGHT: [&str; 8] = [
    "turn_on_light/direct-1",
    "start_timer/direct-2",
    "get_battery_level/direct-2",
    "set_wifi/direct-1",
    "play_song/direct-2",
    "none-home/5",
    "none-outside/18",
    "none-outside/21",
];

struct Made {
    _dir: tempfile::TempDir,
    plan: CallsPlan,
    plan_dir: PathBuf,
    out: PathBuf,
    stores: PathBuf,
}

impl Made {
    fn runner(&self) -> CallsRunner {
        CallsRunner::new(self.plan.clone(), &self.plan_dir, &self.out, &self.stores)
    }

    fn results(&self) -> Value {
        serde_json::from_slice(&std::fs::read(self.out.join("results.json")).unwrap()).unwrap()
    }
}

fn world_plan(arms: &[&str], again: &[&str]) -> (Made, Vec<WorldTask>) {
    let dir = tempfile::tempdir().unwrap();
    let plan_dir = dir.path().join("plan");
    let tasks = some_tasks(&plan_dir.join("tasks"), &EIGHT);
    let plan: CallsPlan = serde_json::from_value(json!({
        "name": "calls-test",
        "caller": stand_in(dir.path()),
        "tasks": {"world": {"dir": "tasks"}},
        "arms": arms,
        "again": again,
        "replies_seed": 11
    }))
    .unwrap();
    let made = Made {
        plan,
        plan_dir,
        out: dir.path().join("out"),
        stores: dir.path().join("stores"),
        _dir: dir,
    };
    (made, tasks)
}

fn store<'a>(results: &'a Value, name: &str) -> &'a Value {
    results["stores"]
        .as_array()
        .unwrap()
        .iter()
        .find(|store| store["store"] == name)
        .unwrap_or_else(|| panic!("no store `{name}`"))
}

fn line<'a>(store: &'a Value, task: &str) -> &'a Value {
    store["tasks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|line| line["task"] == format!("level-1/{task}"))
        .unwrap_or_else(|| panic!("no task `{task}`"))
}

#[test]
fn each_task_is_asked_once_in_each_arm_and_judged_by_what_its_calls_do() {
    let (made, tasks) = world_plan(&["tools-5", "domain-10"], &["tools-5"]);
    let report = made.runner().run().unwrap();
    assert_eq!(report.stores, ["tools-5", "domain-10", "tools-5-again"]);
    assert_eq!((report.sent, report.judged), (24, 24));

    let results = made.results();
    assert_eq!(results["judge"], WORLD_JUDGE_LABEL);
    assert_eq!(results["reading"], NEEDLE_READING);
    for name in &report.stores {
        let store = store(&results, name);
        let lines = store["tasks"].as_array().unwrap();
        assert_eq!(lines.len(), 8);
        assert!(lines.iter().all(|line| line["finished"] == true));
        let passed = lines
            .iter()
            .filter(|line| line["measures"]["passed"] == true)
            .count();
        assert_eq!(store["sum"]["passed"], passed);
        assert_eq!(store["sum"]["finished"], 8);
        // Each task's line is what the judge makes of the calls it
        // recorded, put to the task's own world.
        let arm = store["arm"].as_str().unwrap();
        for (line, task) in lines.iter().zip(&tasks) {
            assert_eq!(line["task"], task.name.as_str());
            assert_eq!(line["digest"], task.digest().as_str());
            let read = read_reply(&json!({
                "function_calls": line["calls"],
                "suppressed_calls": line["withheld"],
            }))
            .unwrap();
            let verdict = judge_world(task, &task.lists[arm], &read.calls, read.withheld.len());
            assert_eq!(line["measures"]["passed"], verdict.passed, "{}", task.name);
            assert_eq!(line["failure"], json!(verdict.failure), "{}", task.name);
            // Each call was made once, and its times were counted.
            assert_eq!(line["calls_of_the_adapter"], 1);
            assert!(line["tools_ms"].is_u64() && line["wall_ms"].is_u64());
            assert!(line["prefix_tokens"].as_u64().unwrap() > 0);
        }
        // The sums by what a task is: five served and three not.
        assert_eq!(store["sum"]["by"]["served"]["served"]["finished"], 5);
        assert_eq!(store["sum"]["by"]["served"]["unserved"]["finished"], 3);
        assert_eq!(store["sum"]["time_ms"]["calls_made_once"], 8);
    }

    // What the stand-in's rule is sure to make of three of them.
    let five = store(&results, "tools-5");
    let light = line(five, "turn_on_light/direct-1");
    assert_eq!(light["measures"]["passed"], true);
    assert_eq!(light["confidence"], 1.0);
    assert_eq!(light["reply_class"], "call_made");
    assert_eq!(light["what_the_calls_did"], "changed_the_world");
    assert_eq!(
        line(five, "start_timer/direct-2")["measures"]["passed"],
        true
    );
    let pizza = line(five, "none-outside/18");
    assert_eq!(pizza["measures"]["passed"], true);
    assert_eq!(pizza["reply_class"], "no_call");
    // With the whole of the home's tools shown, a request to make a
    // light blue is answered with a call on a light: a call made when
    // none should be, whatever it did.
    let blue = line(store(&results, "domain-10"), "none-home/5");
    assert_eq!(blue["measures"]["passed"], false);
    assert_eq!(blue["failure"], CALL_WHEN_NONE);
    let did = blue["what_the_calls_did"].as_str().unwrap();
    assert_eq!(
        store(&results, "domain-10")["sum"]["counted"]["call_made_when_none_should_be"][did],
        1
    );

    // The arm made again: the same reply to every task.
    let again = &results["made_again"][0];
    assert_eq!(again["second"], format!("tools-5{AGAIN}"));
    assert_eq!(again["finished_in_both"], 8);
    assert_eq!(again["the_same_reply"], 8);
    assert_eq!(again["another_reply"], json!([]));

    // The raw replies drawn to be read by hand: all there are, under
    // thirty, each with the reply as recorded.
    let replies = std::fs::read_to_string(&report.replies).unwrap();
    assert!(report.replies.ends_with(REPLIES));
    assert_eq!(replies.matches("\n## ").count(), 24);
    assert_eq!(replies.matches("**The reply as recorded").count(), 24);
    assert!(replies.contains("\"function_calls\""));
    assert!(replies.contains("seed 11"));

    // What the experiment was, and what was found on the machine.
    let manifest: Value =
        serde_json::from_slice(&std::fs::read(&report.manifest).unwrap()).unwrap();
    assert_eq!(manifest["judge"], WORLD_JUDGE_LABEL);
    assert_eq!(manifest["caller"]["props"]["facts"], FACTS);
    assert_eq!(manifest["caller"]["engine"]["version"], "stand-in/1");
    assert!(manifest["setup"]["image"]["id"]
        .as_str()
        .unwrap()
        .starts_with("sha256:"));
    assert_eq!(manifest["stores"].as_array().unwrap().len(), 3);

    // Run again: nothing is sent, nothing is judged, and the results
    // are the same bytes.
    let before = std::fs::read(&report.results).unwrap();
    let again = made.runner().run().unwrap();
    assert_eq!((again.sent, again.judged), (0, 0));
    assert_eq!(std::fs::read(&again.results).unwrap(), before);

    // A comparison reads an arm from these results as from any other.
    let arm = read_arm(&ArmSpec::of("five", &report.results, &["tools-5"])).unwrap();
    assert_eq!(arm.stores[0].len(), 8);
}

#[test]
fn a_plan_that_cannot_be_carried_out_is_refused_before_anything_is_made() {
    let refused = |change: &dyn Fn(&mut CallsPlan), why: &str| {
        let (mut made, _) = world_plan(&["tools-5"], &[]);
        change(&mut made.plan);
        let error = made.runner().run().unwrap_err();
        assert!(matches!(error, RunError::Plan(_)), "{error}");
        assert!(error.to_string().contains(why), "{error}");
        assert!(!made.stores.exists() && !made.out.exists());
    };
    let needle = |plan: &mut CallsPlan| {
        let graphreact_lab::calls::AskedSpec::Needle(spec) = &mut plan.caller;
        spec.clone()
    };
    let set = |plan: &mut CallsPlan, spec: graphreact_lab::calls::NeedleSpec| {
        plan.caller = graphreact_lab::calls::AskedSpec::Needle(spec);
    };
    // Weights, or a library, that are not the ones the plan names.
    refused(
        &|plan| {
            let mut spec = needle(plan);
            spec.weights_digest = "sha256:00".to_owned();
            set(plan, spec);
        },
        "and the plan names `sha256:00`; a call is made only to the model its plan names",
    );
    refused(
        &|plan| {
            let mut spec = needle(plan);
            spec.library_digest = "sha256:00".to_owned();
            set(plan, spec);
        },
        "a call is made only under the engine its plan names",
    );
    // An arm the tasks have not, an arm twice, and one made again that
    // is no arm of the plan.
    refused(
        &|plan| plan.arms = vec!["tools-7".to_owned()],
        "the arm `tools-7`",
    );
    refused(
        &|plan| plan.arms = vec!["tools-5".to_owned(), "tools-5".to_owned()],
        "`tools-5` twice",
    );
    refused(
        &|plan| plan.again = vec!["tools-60".to_owned()],
        "makes `tools-60` again",
    );
    refused(&|plan| plan.arms = Vec::new(), "names no arm");

    // Stores in a folder iCloud syncs: refused. The plan here names
    // other weights too, so that nothing would be made there even were
    // this refusal gone: the test would fail, and leave nothing behind.
    let (mut made, _) = world_plan(&["tools-5"], &[]);
    let home = PathBuf::from(std::env::var_os("HOME").unwrap());
    made.stores = home.join("Desktop/grx-lab-calls-test/stores");
    let mut spec = needle(&mut made.plan);
    spec.weights_digest = "sha256:00".to_owned();
    set(&mut made.plan, spec);
    let error = made.runner().run().unwrap_err();
    assert!(matches!(error, RunError::Synced { .. }), "{error}");
    assert!(!made.stores.exists() && !made.out.exists());
}

#[test]
fn a_store_keeps_the_settings_it_was_made_under() {
    let (mut made, _) = world_plan(&["tools-5"], &[]);
    made.plan.first_tasks = Some(2);
    let report = made.runner().run().unwrap();
    assert_eq!((report.sent, report.judged), (2, 2));
    assert_eq!(
        made.results()["stores"][0]["tasks"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
    // The same store asked under another number of threads: refused.
    let graphreact_lab::calls::AskedSpec::Needle(spec) = &mut made.plan.caller;
    spec.threads = 3;
    let error = made.runner().run().unwrap_err().to_string();
    assert!(
        error.contains("store `tools-5` was made under other settings"),
        "{error}"
    );
}

#[test]
fn a_store_keeps_the_tasks_it_was_asked_and_the_scores_its_judge_gave() {
    let (mut made, tasks) = world_plan(&["tools-5"], &[]);
    made.plan.first_tasks = Some(2);
    let report = made.runner().run().unwrap();
    assert_eq!((report.sent, report.judged), (2, 2));
    let before = std::fs::read(&report.results).unwrap();
    let name = "level-1/turn_on_light/direct-1";
    assert_eq!(tasks[0].name, name);
    let dir = made.plan_dir.join("tasks");
    let with = |change: &dyn Fn(&mut WorldTask)| {
        let mut tasks = tasks.clone();
        change(&mut tasks[0]);
        write_tasks(&dir, &tasks);
    };

    // The first task in other words under the same name: the store
    // holds an answer to the words it was asked, and is not read as an
    // answer to these.
    with(&|task| task.words = "let there be light in the kitchen".to_owned());
    let error = made.runner().run().unwrap_err().to_string();
    assert!(
        error.contains(&format!(
            "store `tools-5` holds `{name}` as it was asked in other words"
        )),
        "{error}"
    );

    // The same request, with another end expected of it: the judge now
    // gives another score than the one the store holds under its label.
    with(&|task| task.expected.world = task.start.clone());
    let error = made.runner().run().unwrap_err().to_string();
    assert!(
        error.contains(&format!(
            "store `tools-5` holds a score for `{name}` under `{WORLD_JUDGE_LABEL}` that the judge does not give now"
        )),
        "{error}"
    );

    // The tasks as they were: the store is read as it was, and nothing
    // is asked again.
    with(&|_| {});
    let report = made.runner().run().unwrap();
    assert_eq!((report.sent, report.judged), (0, 0));
    assert_eq!(std::fs::read(&report.results).unwrap(), before);
}

#[test]
fn a_call_made_again_is_counted_and_its_times_are_left_out() {
    let (mut made, tasks) = world_plan(&["tools-5"], &[]);
    made.plan.first_tasks = Some(2);
    // The second task's request makes the program that asks fail, each
    // time it is made: the call is made twice, and there is no reply.
    let mut changed = tasks.clone();
    changed[1].words = "stand-in: crash".to_owned();
    write_tasks(&made.plan_dir.join("tasks"), &changed);
    let report = made.runner().run().unwrap();
    assert_eq!((report.sent, report.judged), (2, 2));

    let results = made.results();
    let five = store(&results, "tools-5");
    let failed = line(five, "start_timer/direct-2");
    assert_eq!(failed["finished"], true);
    assert_eq!(failed["calls_of_the_adapter"], 2);
    assert_eq!(failed["failure"], "no_answer");
    assert_eq!(failed["measures"]["passed"], false);
    assert_eq!(five["sum"]["finished"], 2);
    assert_eq!(five["sum"]["passed"], 1);
    assert_eq!(five["sum"]["counted"]["failure"]["no_answer"], 1);
    // It has no confidence, and is in no count of them.
    assert_eq!(
        five["sum"]["confidence"]["every_reply"]["with_a_confidence"],
        1
    );
    // Its times are those of two makings added up, and are in no sum
    // of times.
    let times = &five["sum"]["time_ms"];
    assert_eq!(times["calls_made_once"], 1);
    assert_eq!(times["calls_made_more_than_once"], 1);
    for part in [
        "loading_the_weights",
        "reading_the_tools",
        "answering",
        "the_engine_in_all",
        "the_call_with_its_container",
        "the_container_beside_the_engine",
    ] {
        assert_eq!(times[part]["count"], 1, "{part}");
    }
}

/// A reply the stand-in is told to give: these calls, and no more.
/// An adapter in Needle's place that answers no request.
#[derive(Debug)]
struct NeverAnswers;

impl graphreact_persistence::DurableEffectAdapter for NeverAnswers {
    fn replay_policy(&self) -> graphreact_persistence::ReplayPolicy {
        graphreact_persistence::ReplayPolicy::Idempotent
    }

    fn execute<'a>(
        &'a self,
        _effect_id: &'a graphreact_persistence::EffectId,
        _operation: &'a str,
        _input: &'a Value,
    ) -> graphreact_persistence::ReportFuture<'a> {
        Box::pin(std::future::pending())
    }
}

/// Bukola's ruling on point 391. A run that ended otherwise than well
/// is no finished run: a store of calls that holds one for a task gives
/// no scores and no results.
///
/// The second of two tasks has the stand-in do nothing for a while, and
/// the runner gives up waiting. That task's run is cancelled by hand.
/// The first task then ends well, and it is not judged: the store is
/// refused before anything is.
#[test]
fn a_store_of_calls_with_a_run_that_ended_otherwise_than_well_gives_no_scores_and_no_results() {
    use graphreact_kernel::{read_model, Components, Kernel, KernelConfig};
    use graphreact_lab::{collector, needle_caller, COLLECTOR, NEEDLE, NEEDLE_CALLER};
    use graphreact_persistence::{EffectAdapterRegistry, RunStatus, RuntimeRecordV1, StoreReader};

    let (mut made, tasks) = world_plan(&["tools-5"], &[]);
    made.plan.first_tasks = Some(2);
    let mut changed = tasks.clone();
    changed[1].words = "stand-in: sleep 15".to_owned();
    write_tasks(&made.plan_dir.join("tasks"), &changed);
    let waited = made
        .runner()
        .with_patience(std::time::Duration::from_secs(3))
        .run()
        .unwrap_err();
    assert!(matches!(waited, RunError::StillAtWork { .. }), "{waited}");

    // The run of each task, by the message that began it.
    let root = made.stores.join("tools-5");
    let run_of = |task: &WorldTask| {
        StoreReader::open(&root)
            .unwrap()
            .read_log()
            .unwrap()
            .records
            .iter()
            .find_map(|record| match record {
                RuntimeRecordV1::RunStarted { message, .. }
                    if message.payload["task"] == task.name.as_str() =>
                {
                    Some(message.run_id.clone())
                }
                _ => None,
            })
            .unwrap_or_else(|| panic!("no run of `{}`", task.name))
    };
    let (first, second) = (run_of(&tasks[0]), run_of(&tasks[1]));

    // Somebody cancels the second task's run, by hand, on the store.
    let mut adapters = EffectAdapterRegistry::default();
    adapters.register(NEEDLE, std::sync::Arc::new(NeverAnswers));
    let kernel = Kernel::recover(
        &KernelConfig::new(&root),
        Components::new()
            .register(NEEDLE_CALLER, needle_caller())
            .register(COLLECTOR, collector()),
        adapters,
    )
    .unwrap();
    kernel.cancel_run(&second).unwrap();
    assert_eq!(kernel.run_status(&second), Some(RunStatus::Cancelled));
    kernel.shutdown();

    // The runner carries on. The first task ends well, if it had not,
    // and the store is refused before anything is judged.
    let refused = made.runner().run().unwrap_err();
    assert!(matches!(refused, RunError::Plan(_)), "{refused}");
    let said = refused.to_string();
    for part in [
        format!("store `tools-5` holds `{}`", tasks[1].name),
        "ended as Cancelled".to_owned(),
        "not as one that finished".to_owned(),
        "gives no scores and no results".to_owned(),
    ] {
        assert!(said.contains(&part), "{part}: {said}");
    }
    let model = read_model(&root).unwrap();
    assert_eq!(model.run_status(&first), Some(RunStatus::Succeeded));
    assert_eq!(model.run_status(&second), Some(RunStatus::Cancelled));
    assert_eq!(model.scores(), []);
    assert!(!made.out.join("results.json").exists());
}

fn told(calls: &[Call]) -> String {
    let calls: Vec<Value> = calls
        .iter()
        .map(|call| json!({"name": call.name, "arguments": call.arguments}))
        .collect();
    let reply = json!({"function_calls": calls, "suppressed_calls": [], "confidence": 0.7});
    format!("stand-in: say {reply}")
}

#[test]
fn a_task_is_judged_both_ways_and_a_wrong_argument_is_split_by_its_kind() {
    let dir = tempfile::tempdir().unwrap();
    let plan_dir = dir.path().join("plan");
    let mut tasks = some_tasks(
        &plan_dir.join("tasks"),
        &[
            "turn_on_light/indirect",
            "mute_conversation/indirect",
            "start_timer/indirect",
            "create_event/direct-1",
            "set_event_reminder/direct-1",
            "next_track/indirect",
        ],
    );
    let right = |task: &WorldTask| task.right.clone().unwrap();
    let with = |task: &WorldTask, name: &str, value: Value| {
        let mut call = right(task);
        call.arguments.insert(name.to_owned(), value);
        call
    };
    let replies = [
        // The blinds opened, where the light was written for: the
        // second call the task accepts.
        told(&[tasks[0].also[0].call.clone()]),
        // The call the task was written for, where it accepts a second.
        told(&[right(&tasks[1])]),
        // The second call with another time than the one accepted.
        told(&[Call::new("set_alarm", json!({"time": "10:25"}))]),
        // The right tool with another date and another time.
        told(&[{
            let mut call = with(&tasks[3], "date", json!("2027-01-01"));
            call.arguments.insert("time".to_owned(), json!("1:00 PM"));
            call
        }]),
        // The right tool with another number.
        told(&[with(&tasks[4], "minutes", json!(119))]),
        // The music paused, which was ruled to be no second way.
        told(&[Call::new("pause_music", json!({}))]),
    ];
    for (task, reply) in tasks.iter_mut().zip(replies) {
        task.words = reply;
    }
    write_tasks(&plan_dir.join("tasks"), &tasks);
    let plan: CallsPlan = serde_json::from_value(json!({
        "name": "both-ways-test",
        "caller": stand_in(dir.path()),
        "tasks": {"world": {"dir": "tasks"}},
        "arms": ["tools-60"],
        "again": [],
        "replies_seed": 5
    }))
    .unwrap();
    let made = Made {
        plan,
        plan_dir,
        out: dir.path().join("out"),
        stores: dir.path().join("stores"),
        _dir: dir,
    };
    let report = made.runner().run().unwrap();
    assert_eq!((report.sent, report.judged), (6, 6));
    let results = made.results();
    let all = store(&results, "tools-60");
    let both_ways = |task: &str| {
        let line = line(all, task);
        (
            line["measures"]["passed"].as_bool().unwrap(),
            line["measures"]["passed_first_answer_only"]
                .as_bool()
                .unwrap(),
            line["measures"]["passed_by_an_alternative"]
                .as_bool()
                .unwrap(),
            line["failure"].clone(),
            line["wrong_arguments"].clone(),
        )
    };
    let none = Value::Null;
    assert_eq!(
        both_ways("turn_on_light/indirect"),
        (true, false, true, none.clone(), none.clone())
    );
    assert_eq!(
        line(all, "turn_on_light/indirect")["passed_by_the_second_call"],
        r#"open_blinds(room: "bathroom")"#
    );
    assert_eq!(
        both_ways("mute_conversation/indirect"),
        (true, true, false, none.clone(), none.clone())
    );
    assert_eq!(
        both_ways("start_timer/indirect"),
        (
            false,
            false,
            false,
            json!("wrong_argument"),
            json!(["time"])
        )
    );
    assert_eq!(
        both_ways("create_event/direct-1"),
        (
            false,
            false,
            false,
            json!("wrong_argument"),
            json!(["time", "date"])
        )
    );
    assert_eq!(
        both_ways("set_event_reminder/direct-1"),
        (
            false,
            false,
            false,
            json!("wrong_argument"),
            json!(["number"])
        )
    );
    assert_eq!(
        both_ways("next_track/indirect"),
        (false, false, false, json!("wrong_tool"), none)
    );
    // The sums: the main count, the count by the first answer only, and
    // the task that passed by a second call.
    let sum = &all["sum"];
    assert_eq!(sum["passed"], 2);
    assert_eq!(sum["passed_first_answer_only"], 1);
    assert_eq!(
        sum["tasks_passed_by_an_alternative"],
        json!(["level-1/turn_on_light/indirect"])
    );
    assert_eq!(
        sum["counted"]["passed_by_an_alternative"],
        json!({"open_blinds": 1})
    );
    assert_eq!(
        sum["by"]["kind"]["indirect"],
        json!({"finished": 4, "passed": 2, "passed_first_answer_only": 1})
    );
    assert_eq!(
        sum["by"]["kind"]["direct"],
        json!({"finished": 2, "passed": 0, "passed_first_answer_only": 0})
    );
    // A wrong argument by its kind: three tasks, and one of them wrong
    // in two.
    assert_eq!(sum["counted"]["failure"]["wrong_argument"], 3);
    assert_eq!(
        sum["counted"]["wrong_argument"],
        json!({"date": 1, "number": 1, "time": 2})
    );
    // What is written out for a hand to read says both.
    let replies = std::fs::read_to_string(&report.replies).unwrap();
    assert!(replies.contains(r#"**Also accepted:** `open_blinds(room: "bathroom")`"#));
    assert!(replies.contains("and not by the first answer only"));
    assert!(replies.contains(r#"failed, as `wrong_argument`, wrong in ["time","date"]"#));
}

#[test]
fn a_request_by_hand_keeps_off_the_plans_own_tasks() {
    let (made, tasks) = world_plan(&["tools-5"], &[]);
    let runner = made.runner();
    // The words of a task of the set, also in other letters and with
    // spaces about them, are refused, whatever tools are named.
    for words in [
        tasks[0].words.clone(),
        format!("  {}  ", tasks[5].words.to_uppercase()),
    ] {
        let error = runner
            .asked_with(FACTS, "[]".to_owned(), &words)
            .unwrap_err();
        assert!(matches!(error, RunError::Plan(_)));
        assert!(
            error
                .to_string()
                .contains("a request by hand keeps off a set's own rows"),
            "{error}"
        );
    }
    assert!(runner
        .asked_with(FACTS, "[]".to_owned(), &tasks[0].words)
        .unwrap_err()
        .to_string()
        .contains(&tasks[0].name));
    // Other words are asked with what was given.
    let request = runner
        .asked_with(FACTS, "[]".to_owned(), "open the garage, please")
        .unwrap();
    assert_eq!(request.words, "open the garage, please");
    assert_eq!(request.facts, FACTS);
}

/// A line as Mobile Actions writes one, made here.
fn mobile_line(marked: &str, words: &str, calls: &Value) -> String {
    [
        r#"{"metadata": "MARKED", "tools": ["#,
        r#"{"function": {"name": "turn_on_torch", "description": "Turns the torch on.", "parameters": {"type": "OBJECT", "properties": {}}}}, "#,
        r#"{"function": {"name": "note_down", "description": "Writes a note.", "parameters": {"type": "OBJECT", "properties": {"#,
        r#""title": {"type": "STRING", "description": "The title."}}, "required": ["title"]}}}], "#,
        r#""messages": [{"role": "developer", "content": "Current date and time given in YYYY-MM-DDTHH:MM:SS format: 2024-09-15T17:35:19\nDay of week is Sunday\nYou are a model that can do function calling with the following functions\n"}, "#,
        r#"{"role": "user", "content": WORDS}, "#,
        r#"{"role": "assistant", "tool_calls": CALLS}]}"#,
    ]
    .concat()
    .replace("MARKED", marked)
    .replace("WORDS", &json!(words).to_string())
    .replace("CALLS", &calls.to_string())
}

#[test]
fn the_rows_of_mobile_actions_are_asked_with_their_own_tools_and_date_and_compared_by_call() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("dataset.jsonl");
    let note = json!({"function": {"name": "note_down", "arguments": {"title": "Milk"}}});
    let torch = json!({"function": {"name": "turn_on_torch", "arguments": {}}});
    let made_note = json!({"name": "note_down", "arguments": {"title": "Milk"}});
    let made_torch = json!({"name": "turn_on_torch", "arguments": {}});
    let said = |calls: &[&Value]| {
        let reply = json!({"function_calls": calls, "suppressed_calls": [], "confidence": 0.8});
        format!("stand-in: say {reply}")
    };
    let lines = [
        mobile_line("train", "turn on the torch", &json!([torch])),
        mobile_line("eval", "turn on the torch", &json!([torch])),
        mobile_line("eval", "note down \"Milk\"", &json!([note])),
        mobile_line(
            "eval",
            "note down \"Milk\" and light the torch",
            &json!([note, torch]),
        ),
        mobile_line("eval", "note down \"milk\"", &json!([note])),
        // Two rows that expect two calls, to which the stand-in is told
        // to reply with both in one reply: in the row's order, and in
        // the other.
        mobile_line(
            "eval",
            &said(&[&made_note, &made_torch]),
            &json!([note, torch]),
        ),
        mobile_line(
            "eval",
            &said(&[&made_torch, &made_note]),
            &json!([note, torch]),
        ),
    ];
    std::fs::write(&file, lines.join("\n") + "\n").unwrap();
    let plan: CallsPlan = serde_json::from_value(json!({
        "name": "mobile-test",
        "caller": stand_in(dir.path()),
        "tasks": {"mobile_actions": {"file": file, "sha256": file_digest(&file).unwrap(), "rows": 6}},
        "arms": ["rows"],
        "replies_seed": 3
    }))
    .unwrap();
    let made = Made {
        plan,
        plan_dir: dir.path().to_owned(),
        out: dir.path().join("out"),
        stores: dir.path().join("stores"),
        _dir: dir,
    };
    let report = made.runner().run().unwrap();
    assert_eq!((report.sent, report.judged), (6, 6));
    let results = made.results();
    assert_eq!(results["judge"], MOBILE_RULE);
    let rows = &results["stores"][0];
    let lines = rows["tasks"].as_array().unwrap();
    let by_task: Vec<(&str, bool, &Value)> = lines
        .iter()
        .map(|line| {
            (
                line["task"].as_str().unwrap(),
                line["measures"]["passed"].as_bool().unwrap(),
                &line["failure"],
            )
        })
        .collect();
    assert_eq!(
        by_task,
        [
            ("mobile-actions/line-00002", true, &Value::Null),
            ("mobile-actions/line-00003", true, &Value::Null),
            // One reply, and it holds one of the two calls expected.
            ("mobile-actions/line-00004", false, &json!("fewer_calls")),
            // The title in another case than the row's: not the row's
            // call, though loosely it is.
            ("mobile-actions/line-00005", false, &json!("wrong_argument")),
            // One reply that holds both calls, in the row's order.
            ("mobile-actions/line-00006", true, &Value::Null),
            // And in the other order: not the row, though loosely it is.
            ("mobile-actions/line-00007", false, &json!("wrong_order")),
        ]
    );
    assert_eq!(lines[3]["measures"]["passed_loosely"], true);
    assert_eq!(lines[4]["measures"]["calls_made"], 2.0);
    assert_eq!(lines[4]["confidence"], 0.8);
    assert_eq!(lines[5]["measures"]["passed_loosely"], true);
    assert_eq!(rows["sum"]["passed"], 3);
    assert_eq!(
        rows["sum"]["by"]["expects"]["one_call"],
        json!({"finished": 3, "passed": 2})
    );
    assert_eq!(
        rows["sum"]["by"]["expects"]["several_calls"],
        json!({"finished": 3, "passed": 1})
    );
    assert_eq!(rows["sum"]["counted"]["passed_only_loosely"]["yes"], 2);
    assert_eq!(rows["sum"]["counted"]["failure"]["wrong_order"], 1);
    // The wrong argument is split by its kind: a title is text.
    assert_eq!(lines[3]["wrong_arguments"], json!(["text"]));
    assert_eq!(rows["sum"]["counted"]["wrong_argument"], json!({"text": 1}));
    // The rule judges one way: nothing is said of a first answer.
    assert!(rows["sum"].get("passed_first_answer_only").is_none());
    assert_eq!(
        lines[2]["expected"],
        json!([
            {"name": "note_down", "arguments": {"title": "Milk"}},
            {"name": "turn_on_torch", "arguments": {}}
        ])
    );
    assert_eq!(
        read_reply(&json!({"function_calls": lines[1]["calls"]}))
            .unwrap()
            .calls,
        [Call::new("note_down", json!({"title": "Milk"}))]
    );
    // The date of the row was given as a fact, and its own two tools.
    let replies = std::fs::read_to_string(&report.replies).unwrap();
    assert!(replies.contains("**Facts given:** `date: 2024-09-15 Sun 17:35`"));
    assert!(replies.contains("**Tools given, in their order:** turn_on_torch, note_down"));
    assert_eq!(replies.matches("\n## ").count(), 6);
    // A set of the world's tasks is still what a world plan loads.
    assert!(WorldSet::load(&made.plan_dir).is_err());
}

#[test]
fn the_rows_are_asked_a_second_way_with_each_tools_parameters_in_the_alphabets_order() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("dataset.jsonl");
    let note = json!({"function": {"name": "note_down", "arguments": {"title": "Milk"}}});
    // The stand-in is told what to reply: the row's call to one row,
    // and another tool's to the other.
    let said = |call: Value| {
        let reply = json!({"function_calls": [call], "suppressed_calls": [], "confidence": 0.8});
        format!("stand-in: say {reply}")
    };
    // The tool `note_down` of these lines has two parameters, `title`
    // before `body`: an order that is not the alphabet's.
    let lines: Vec<String> = [
        mobile_line(
            "eval",
            &said(json!({"name": "note_down", "arguments": {"title": "Milk"}})),
            &json!([note]),
        ),
        mobile_line(
            "eval",
            &said(json!({"name": "turn_on_torch", "arguments": {}})),
            &json!([note]),
        ),
    ]
    .into_iter()
    .map(|line| {
        line.replace(
            r#""title": {"type": "STRING", "description": "The title."}}"#,
            r#""title": {"type": "STRING", "description": "The title."}, "body": {"type": "STRING", "description": "What it says."}}"#,
        )
    })
    .collect();
    assert!(lines[0].contains("What it says."));
    std::fs::write(&file, lines.join("\n") + "\n").unwrap();
    let plan = |arms: Value| -> CallsPlan {
        serde_json::from_value(json!({
            "name": "mobile-alphabet-test",
            "caller": stand_in(dir.path()),
            "tasks": {"mobile_actions": {"file": file, "sha256": file_digest(&file).unwrap(), "rows": 2}},
            "arms": arms,
            "replies_seed": 3
        }))
        .unwrap()
    };
    // An arm the set has not is refused, and the two it has are named.
    let refused = Made {
        plan: plan(json!(["rows-backwards"])),
        plan_dir: dir.path().to_owned(),
        out: dir.path().join("refused"),
        stores: dir.path().join("refused-stores"),
        _dir: tempfile::tempdir().unwrap(),
    };
    let why = refused.runner().run().unwrap_err().to_string();
    assert!(why.contains("rows, rows-alphabet"), "{why}");
    let made = Made {
        plan: plan(json!(["rows", "rows-alphabet"])),
        plan_dir: dir.path().to_owned(),
        out: dir.path().join("out"),
        stores: dir.path().join("stores"),
        _dir: dir,
    };
    let report = made.runner().run().unwrap();
    assert_eq!(report.stores, ["rows", "rows-alphabet"]);
    assert_eq!((report.sent, report.judged), (4, 4));
    let results = made.results();
    // Both arms are judged by the one rule, row for row.
    assert_eq!(results["judge"], MOBILE_RULE);
    for arm in ["rows", "rows-alphabet"] {
        let rows = store(&results, arm);
        assert_eq!(rows["arm"], arm);
        assert_eq!(rows["sum"]["passed"], 1, "{arm}");
        assert_eq!(rows["sum"]["counted"]["failure"], json!({"wrong_tool": 1}));
    }
    // What the second arm changes is written out with each of its raw
    // replies, and with none of the first arm's.
    let replies = std::fs::read_to_string(&report.replies).unwrap();
    assert_eq!(replies.matches("\n## ").count(), 4);
    assert_eq!(
        replies
            .matches("**Each tool's parameters, in the order given:** turn_on_torch(); note_down(body, title)")
            .count(),
        2
    );
    assert_eq!(replies.matches("in the order given").count(), 2);
}
