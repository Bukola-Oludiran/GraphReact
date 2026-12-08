//! A team of Needles, carried out against real containers and a
//! stand-in engine.
//!
//! These tests need Docker running and the judge's image on this
//! machine. They fail without, and do not skip. No test loads the
//! weights of a model. The stand-in's answer is a fixed function of
//! the words and the tools it is given, so the words of a task are
//! changed here to send it where a test wants it: a request that
//! begins `route to phone:` is routed to the phone by the stand-in,
//! whatever comes after.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use graphreact_kernel::{Kernel, KernelConfig};
use graphreact_lab::calls::{AskedSpec, CallsPlan, CallsRunner, NeedleSpec};
use graphreact_lab::level1::{self, SET_FILE, TASKS_FILE};
use graphreact_lab::team::{
    at_arm, cell, router_order, specialist_list, specialist_node, team_structure, Cell, TeamTask,
    DISPATCH_NODE, ROUTER_ARM, ROUTER_NODE, ROUTER_READING, ROUTE_JUDGE_LABEL,
};
use graphreact_lab::teamrun::{
    RecordedReplies, RecordedSpec, TeamPlan, TeamRunner, ToAsk, MOST_OPEN, TAKEN_FROM_A_RECORD,
    TEAM_STORE,
};
use graphreact_lab::{
    file_digest, judge_world, read_reply, EngineIdentity, ModelIdentity, NeedleProps, RunError,
    TaskSet, WorldTask, AS_SHIPPED, CALL_WHEN_NONE, DOMAINS, FACTS, LEVEL1_SEED, NEEDLE,
    NEEDLE_READING, NONE_WHEN_ONE, REPLIES, STAND_IN_ENGINE, STAND_IN_WEIGHTS, TASK,
    WORLD_JUDGE_LABEL,
};
use graphreact_persistence::{
    DurableEffectAdapter, EffectAdapterRegistry, EffectId, EffectReport, ReplayPolicy,
    ReportFuture, RunStatus,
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

/// Tasks of level 1, each with the words given here in place of its
/// own, written as the set in `dir`.
fn tasks_with(dir: &Path, wanted: &[(&str, &str)]) -> Vec<WorldTask> {
    let all = level1::tasks(LEVEL1_SEED);
    let tasks: Vec<WorldTask> = wanted
        .iter()
        .map(|(name, words)| {
            let mut task = all
                .iter()
                .find(|task| task.name == format!("level-1/{name}"))
                .unwrap_or_else(|| panic!("no task `{name}`"))
                .clone();
            (*words).clone_into(&mut task.words);
            task
        })
        .collect();
    write_tasks(dir, &tasks);
    tasks
}

fn write_tasks(dir: &Path, tasks: &[WorldTask]) {
    std::fs::create_dir_all(dir).unwrap();
    std::fs::write(dir.join(TASKS_FILE), level1::tasks_file(tasks)).unwrap();
    std::fs::write(
        dir.join(SET_FILE),
        serde_json::to_string(&level1::set_file(LEVEL1_SEED, tasks)).unwrap(),
    )
    .unwrap();
}

const TWO_ROUTES: &str = r#"stand-in: say {"function_calls":[{"name":"route_to_phone","arguments":{}},{"name":"route_to_home","arguments":{}}]}"#;
const A_ROUTE_WITHHELD: &str = r#"stand-in: say {"function_calls":[],"suppressed_calls":[{"name":"route_to_clock","arguments":{}}]}"#;
const NO_ROUTER_TOOL: &str =
    r#"stand-in: say {"function_calls":[{"name":"turn_on_light","arguments":{"room":"kitchen"}}]}"#;

/// Thirteen tasks, and where the stand-in sends each.
const THIRTEEN: [(&str, &str); 13] = [
    // To its own specialist, which makes the right call.
    (
        "turn_on_light/direct-1",
        "route to home: turn on the living room light",
    ),
    // To another domain's specialist, which has no tool for it.
    (
        "start_timer/direct-2",
        "route to phone: start a timer for 12 minutes",
    ),
    // A request no tool serves, to its own domain: a call on a light.
    ("none-home/5", "route to home: make the bedroom light blue"),
    // Declined by the router.
    ("none-outside/18", "no domain serves this: order me a pizza"),
    // A request no tool serves, to a specialist that makes no call.
    ("none-outside/21", "route to clock: tell me a joke"),
    // Two routes in one reply.
    ("get_battery_level/direct-2", TWO_ROUTES),
    // To its own specialist, which calls another tool.
    ("set_wifi/direct-1", "route to phone: switch the Wi-Fi off"),
    ("play_song/direct-2", r#"route to media: play "Low Tide""#),
    // To another domain, whose tool the task accepts too.
    (
        "mute_conversation/indirect",
        "route to phone: set do not disturb on",
    ),
    (
        "none-phone/1",
        "no domain serves this: take a photo with the front camera",
    ),
    // The router's call fails for good.
    ("get_alarms/direct-1", "stand-in: refuse"),
    // A route the engine withheld, and a call of no router tool.
    ("set_alarm/direct-1", A_ROUTE_WITHHELD),
    ("send_message/direct-1", NO_ROUTER_TOOL),
];

struct Made {
    _dir: tempfile::TempDir,
    plan: TeamPlan,
    plan_dir: PathBuf,
    out: PathBuf,
    stores: PathBuf,
}

impl Made {
    fn runner(&self) -> TeamRunner {
        TeamRunner::new(self.plan.clone(), &self.plan_dir, &self.out, &self.stores)
    }

    fn results(&self) -> Value {
        serde_json::from_slice(&std::fs::read(self.out.join("results.json")).unwrap()).unwrap()
    }

    fn dir(&self) -> &Path {
        self._dir.path()
    }

    fn needle(&self) -> NeedleSpec {
        let AskedSpec::Needle(spec) = &self.plan.caller;
        spec.clone()
    }
}

fn team_plan(wanted: &[(&str, &str)]) -> (Made, Vec<WorldTask>) {
    let dir = tempfile::tempdir().unwrap();
    let plan_dir = dir.path().join("plan");
    let tasks = tasks_with(&plan_dir.join("tasks"), wanted);
    // The queue stated is the kernel's own, so the team is the one a
    // plan made before the ruling on point 392: the tests of that
    // ruling state others.
    let plan: TeamPlan = serde_json::from_value(json!({
        "name": "team-test",
        "caller": stand_in(dir.path()),
        "tasks": "tasks",
        "model_queue": 100,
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

/// A plan of calls over the same tasks under the same caller, with its
/// own directories under `named`.
fn calls_of(made: &Made, named: &str, tasks: Value, arms: &[String]) -> CallsRunner {
    let plan: CallsPlan = serde_json::from_value(json!({
        "name": named,
        "caller": serde_json::to_value(&made.plan.caller).unwrap(),
        "tasks": tasks,
        "arms": arms,
        "replies_seed": 11
    }))
    .unwrap();
    CallsRunner::new(
        plan,
        &made.plan_dir,
        made.dir().join(named).join("out"),
        made.dir().join(named).join("stores"),
    )
}

fn line<'a>(lines: &'a Value, task: &str) -> &'a Value {
    lines
        .as_array()
        .unwrap()
        .iter()
        .find(|line| line["task"] == format!("level-1/{task}"))
        .unwrap_or_else(|| panic!("no task `{task}`"))
}

#[test]
fn a_task_goes_to_the_router_and_then_to_the_specialist_it_names() {
    let (made, tasks) = team_plan(&THIRTEEN);
    // With no record, every router's request is to ask, and no route
    // is known.
    let foreseen = made.runner().foresee().unwrap();
    assert_eq!(
        (
            foreseen.tasks,
            foreseen.requests_on_record,
            foreseen.to_ask.len(),
            foreseen.tasks_whose_route_is_not_known,
            foreseen.at_most(),
        ),
        (13, 0, 13, 13, 26)
    );
    assert!(foreseen.to_ask.iter().all(|ask| ask.node == ROUTER_NODE));
    assert!(!made.stores.exists() && !made.out.exists());
    let report = made.runner().run().unwrap();
    assert_eq!(report.foreseen, foreseen);
    assert_eq!((report.sent, report.judged), (13, 13));
    // Thirteen requests of the router, and seven of a specialist.
    assert_eq!((report.requests, report.taken_from_a_record), (20, 0));

    let results = made.results();
    assert_eq!(results["judge"], WORLD_JUDGE_LABEL);
    assert_eq!(results["reading"], NEEDLE_READING);
    assert_eq!(results["router_reading"], ROUTER_READING);
    assert_eq!(results["store"], TEAM_STORE);
    let lines = &results["tasks"];
    assert_eq!(lines.as_array().unwrap().len(), 13);
    let mut passed = 0;
    for (line, task) in lines.as_array().unwrap().iter().zip(&tasks) {
        let name = task.name.as_str();
        assert_eq!(line["task"], name);
        assert_eq!(line["digest"], task.digest().as_str());
        assert_eq!(line["finished"], true, "{name}");
        // The router was given the seven, in the task's own order.
        assert_eq!(line["router"]["node"], ROUTER_NODE, "{name}");
        assert_eq!(
            line["router"]["tools"],
            json!(router_order(LEVEL1_SEED, name)),
            "{name}"
        );
        assert_eq!(line["router"]["taken_from_a_record"], false, "{name}");
        let specialist = &line["specialist"];
        if line.get("no_answer_of").is_some() {
            assert_eq!(specialist, &Value::Null, "{name}");
            continue;
        }
        // The dispatcher says the route the rule reads in the router's
        // reply, and where it sent the task.
        let route = line["dispatch"]["route"].as_str().unwrap();
        assert_eq!(line["router"]["route"], route, "{name}");
        assert_eq!(line["dispatch"]["reading"], ROUTER_READING, "{name}");
        let (list, calls, withheld) = if DOMAINS.contains(&route) {
            // The specialist of the domain named was given that
            // domain's ten, and the task's line is what the judge
            // makes of its calls with those ten.
            assert_eq!(
                line["dispatch"]["sent_to"],
                specialist_node(route),
                "{name}"
            );
            assert_eq!(specialist["node"], specialist_node(route), "{name}");
            assert_eq!(specialist["domain"], route, "{name}");
            assert_eq!(line["answered_by"], specialist_node(route), "{name}");
            let list = specialist_list(LEVEL1_SEED, task, route);
            assert_eq!(list.len(), 10, "{name}");
            assert_eq!(specialist["tools"], json!(list), "{name}");
            assert_eq!(specialist["cell"], cell(task, route).as_str(), "{name}");
            (
                list,
                specialist["calls"].clone(),
                specialist["withheld"].clone(),
            )
        } else {
            // No domain was named: no specialist was asked, and the
            // team made no call.
            assert_eq!(line["dispatch"]["sent_to"], Value::Null, "{name}");
            assert_eq!(specialist, &Value::Null, "{name}");
            assert_eq!(line["answered_by"], Value::Null, "{name}");
            (Vec::new(), json!([]), json!([]))
        };
        let read = read_reply(&json!({
            "function_calls": calls,
            "suppressed_calls": withheld,
        }))
        .unwrap();
        let verdict = judge_world(task, &list, &read.calls, read.withheld.len());
        assert_eq!(line["measures"]["passed"], verdict.passed, "{name}");
        assert_eq!(line["failure"], json!(verdict.failure), "{name}");
        passed += u64::from(verdict.passed);
    }

    // Each of the thirteen: the route, the specialist asked, and
    // whether the task passed.
    let came_to = |task: &str| {
        let line = line(lines, task);
        (
            line["dispatch"]["route"]
                .as_str()
                .unwrap_or("no reply")
                .to_owned(),
            line["specialist"]["cell"].as_str().map(str::to_owned),
            line["measures"]["passed"].as_bool().unwrap(),
        )
    };
    let own = Some(Cell::OwnList.as_str().to_owned());
    let asked = Some(Cell::Asked.as_str().to_owned());
    let taken_as_failed = Some(Cell::TakenAsFailed.as_str().to_owned());
    assert_eq!(
        came_to("turn_on_light/direct-1"),
        ("home".to_owned(), own.clone(), true)
    );
    assert_eq!(
        came_to("start_timer/direct-2"),
        ("phone".to_owned(), taken_as_failed, false)
    );
    assert_eq!(
        line(lines, "start_timer/direct-2")["failure"],
        NONE_WHEN_ONE
    );
    assert_eq!(
        came_to("none-home/5"),
        ("home".to_owned(), own.clone(), false)
    );
    assert_eq!(line(lines, "none-home/5")["failure"], CALL_WHEN_NONE);
    assert_eq!(came_to("none-outside/18"), ("none".to_owned(), None, true));
    // A wrong route that passes: the clock's specialist has no tool
    // for a joke, and makes no call.
    assert_eq!(
        came_to("none-outside/21"),
        ("clock".to_owned(), asked.clone(), true)
    );
    assert_eq!(
        came_to("get_battery_level/direct-2"),
        ("more_than_one".to_owned(), None, false)
    );
    assert_eq!(
        came_to("set_wifi/direct-1"),
        ("phone".to_owned(), own.clone(), false)
    );
    assert_eq!(
        came_to("play_song/direct-2"),
        ("media".to_owned(), own, false)
    );
    // A wrong route that passes by a call the task accepts too.
    assert_eq!(
        came_to("mute_conversation/indirect"),
        ("phone".to_owned(), asked, true)
    );
    assert_eq!(
        line(lines, "mute_conversation/indirect")["passed_by_the_second_call"],
        r#"set_do_not_disturb(state: "on")"#
    );
    assert_eq!(came_to("none-phone/1"), ("none".to_owned(), None, true));
    assert_eq!(
        came_to("set_alarm/direct-1"),
        ("no_route_withheld".to_owned(), None, false)
    );
    assert_eq!(
        came_to("send_message/direct-1"),
        ("not_read".to_owned(), None, false)
    );
    // The router's call that failed for good: no route, no specialist,
    // and the task has no reply.
    let refused = line(lines, "get_alarms/direct-1");
    assert_eq!(refused["dispatch"], Value::Null);
    assert_eq!(refused["no_answer_of"], ROUTER_NODE);
    assert_eq!(refused["failure"], "no_answer");
    assert_eq!(refused["measures"]["passed"], false);
    assert!(refused["no_answer"]["error"]
        .as_str()
        .unwrap()
        .contains("the stand-in was told to refuse"));

    // The sums.
    let sum = &results["sum"];
    assert_eq!(
        (&sum["tasks"], &sum["finished"], &sum["passed"]),
        (&json!(13), &json!(13), &json!(passed))
    );
    assert_eq!(passed, 5);
    assert_eq!(
        sum["routes"],
        json!({
            "home": 2, "phone": 3, "media": 1, "clock": 1, "none": 2,
            "more_than_one": 1, "no_route_withheld": 1, "not_read": 1,
        })
    );
    assert_eq!(
        sum["requests"][ROUTER_NODE],
        json!({"made": 13, "taken_from_a_record": 0, "asked_for": 13})
    );
    assert_eq!(sum["requests"][specialist_node("phone")]["made"], 3);
    assert_eq!(sum["requests"][specialist_node("calendar")]["made"], 0);
    assert_eq!(
        sum["by"]["served"]["unserved"],
        json!({"finished": 4, "passed": 3})
    );
    assert_eq!(sum["failures"]["no_answer"], 1);

    // What was written to be read by hand, and what the run was.
    let replies = std::fs::read_to_string(&report.replies).unwrap();
    assert!(report.replies.ends_with(REPLIES));
    assert_eq!(replies.matches("\n## ").count(), 13);
    assert_eq!(
        replies
            .matches("**The router's reply, asked for:**")
            .count(),
        13
    );
    assert_eq!(replies.matches("**Its reply, asked for:**").count(), 7);
    assert!(replies.contains("seed 11"));
    let manifest: Value =
        serde_json::from_slice(&std::fs::read(&report.manifest).unwrap()).unwrap();
    assert_eq!(manifest["caller"]["props"]["facts"], FACTS);
    assert_eq!(manifest["nodes_that_ask"].as_array().unwrap().len(), 7);
    assert_eq!(manifest["recorded"], json!([]));
    assert_eq!(manifest["router_reading"], ROUTER_READING);

    // Run again: nothing is sent, nothing is judged, and the results
    // are the same bytes.
    let before = std::fs::read(&report.results).unwrap();
    let again = made.runner().run().unwrap();
    assert_eq!((again.sent, again.judged), (0, 0));
    assert_eq!(std::fs::read(&again.results).unwrap(), before);
}

const SIX: [(&str, &str); 6] = [
    THIRTEEN[0],
    THIRTEEN[1],
    THIRTEEN[2],
    THIRTEEN[3],
    THIRTEEN[4],
    THIRTEEN[8],
];

fn recorded(made: &Made, named: &str, stores: &[String]) -> Vec<RecordedSpec> {
    stores
        .iter()
        .map(|store| RecordedSpec {
            stores: made.dir().join(named).join("stores"),
            store: store.clone(),
        })
        .collect()
}

#[test]
fn a_recorded_reply_is_taken_only_where_the_request_is_the_same_to_the_byte() {
    let (mut made, _) = team_plan(&SIX);
    // Three records under the same caller: the router asked alone, the
    // specialists' table, and each task with its own domain's ten.
    let team = json!({"team": {"dir": "tasks"}});
    let router = [ROUTER_ARM.to_owned()];
    let report = calls_of(&made, "router", team.clone(), &router)
        .run()
        .unwrap();
    assert_eq!(report.sent, 6);
    let table: Vec<String> = DOMAINS.iter().map(|domain| at_arm(domain)).collect();
    let report = calls_of(&made, "table", team, &table).run().unwrap();
    // Four requests no tool serves at five domains, less the one that
    // is a request a tool serves... the cells that are asked: the three
    // unserved tasks at the five domains that are not their own, and
    // the one served task at the phone.
    assert_eq!(report.sent, 16);
    let own = ["domain-10".to_owned()];
    let report = calls_of(&made, "own", json!({"world": {"dir": "tasks"}}), &own)
        .run()
        .unwrap();
    assert_eq!(report.sent, 6);

    made.plan.recorded = [
        recorded(&made, "router", &router),
        recorded(&made, "table", &table),
        recorded(&made, "own", &own),
    ]
    .concat();
    // What the run will ask is known before it: every route is on
    // record, and one request is on none.
    let foreseen = made.runner().foresee().unwrap();
    assert_eq!(
        (
            foreseen.requests_on_record,
            foreseen.tasks_whose_route_is_not_known
        ),
        (10, 0)
    );
    assert_eq!(
        foreseen.to_ask,
        [ToAsk {
            task: "level-1/start_timer/direct-2".to_owned(),
            node: specialist_node("phone"),
        }]
    );
    // A plan that lets nothing be asked is refused before anything is
    // made, and one that lets one request be asked is carried out.
    made.plan.asks_at_most = Some(0);
    let error = made.runner().run().unwrap_err();
    assert!(
        error.to_string().contains(
            "the plan lets the model be asked 0 requests at the most, and 1 are on no record, with 0 more that may be"
        ),
        "{error}"
    );
    assert!(!made.stores.exists() && !made.out.exists());
    made.plan.asks_at_most = Some(1);
    let report = made.runner().run().unwrap();
    assert_eq!(report.foreseen, foreseen);
    assert_eq!((report.sent, report.judged), (6, 6));
    // Six requests of the router, all on record. Five of a specialist:
    // two with their own list and two of the table on record, and one
    // that no record holds, a served task at another domain.
    assert_eq!((report.requests, report.taken_from_a_record), (11, 10));
    let results = made.results();
    let lines = &results["tasks"];
    let router_store = format!(
        "{}/{ROUTER_ARM}",
        made.dir().join("router").join("stores").display()
    );
    for line in lines.as_array().unwrap() {
        assert_eq!(line["router"]["taken_from_a_record"], true);
        assert_eq!(line["router"]["taken_from"], router_store.as_str());
    }
    let from = |task: &str| {
        let specialist = &line(lines, task)["specialist"];
        (
            specialist["cell"].as_str().unwrap().to_owned(),
            specialist["taken_from_a_record"].as_bool().unwrap(),
            specialist["taken_from"]
                .as_str()
                .map(|from| from.rsplit('/').next().unwrap().to_owned()),
        )
    };
    assert_eq!(
        from("turn_on_light/direct-1"),
        ("own_list".to_owned(), true, Some("domain-10".to_owned()))
    );
    assert_eq!(
        from("none-home/5"),
        ("own_list".to_owned(), true, Some("domain-10".to_owned()))
    );
    assert_eq!(
        from("none-outside/21"),
        ("asked".to_owned(), true, Some("at-clock".to_owned()))
    );
    assert_eq!(
        from("mute_conversation/indirect"),
        ("asked".to_owned(), true, Some("at-phone".to_owned()))
    );
    // The cell taken as failed without asking: the team asks it.
    assert_eq!(
        from("start_timer/direct-2"),
        ("taken_as_failed".to_owned(), false, None)
    );
    assert_eq!(line(lines, "none-outside/18")["specialist"], Value::Null);
    let sum = &results["sum"];
    assert_eq!(
        sum["requests"][ROUTER_NODE],
        json!({"made": 6, "taken_from_a_record": 6, "asked_for": 0})
    );
    assert_eq!(
        sum["requests"][specialist_node("phone")],
        json!({"made": 2, "taken_from_a_record": 1, "asked_for": 1})
    );
    assert_eq!(sum["taken_from"][router_store.as_str()], 6);
    // A reply taken from a record is the reply the record holds: each
    // task comes out as it does with every reply asked for.
    let (asked_for, _) = team_plan(&SIX);
    asked_for.runner().run().unwrap();
    let passes = |results: &Value| -> Vec<(Value, Value, Value)> {
        results["tasks"]
            .as_array()
            .unwrap()
            .iter()
            .map(|line| {
                (
                    line["dispatch"]["route"].clone(),
                    line["specialist"]["calls"].clone(),
                    line["measures"]["passed"].clone(),
                )
            })
            .collect()
    };
    assert_eq!(passes(&results), passes(&asked_for.results()));
    // The manifest names the records and how many requests each holds.
    let manifest: Value =
        serde_json::from_slice(&std::fs::read(&report.manifest).unwrap()).unwrap();
    let read = manifest["recorded"].as_array().unwrap();
    assert_eq!(read.len(), 8);
    assert_eq!(read[0], json!({"record": router_store, "requests": 6}));
    assert_eq!(
        read.iter()
            .map(|record| record["requests"].as_u64().unwrap())
            .sum::<u64>(),
        28
    );
    let replies = std::fs::read_to_string(&report.replies).unwrap();
    assert_eq!(
        replies
            .matches("**The router's reply, taken from the record")
            .count(),
        6
    );
    assert_eq!(replies.matches("**Its reply, asked for:**").count(), 1);

    // Under another setting no request is the same: nothing is taken.
    let (mut other, _) = team_plan(&SIX);
    other.plan.recorded = made.plan.recorded.clone();
    let mut spec = other.needle();
    spec.max_tokens = 256;
    // The stand-in's two files are those of the first plan, so that
    // only the setting differs.
    let first = made.needle();
    spec.weights = first.weights;
    spec.library = first.library;
    other.plan.caller = AskedSpec::Needle(spec);
    let report = other.runner().run().unwrap();
    assert_eq!((report.requests, report.taken_from_a_record), (11, 0));
}

#[test]
fn a_plan_that_cannot_be_carried_out_is_refused_before_anything_is_made() {
    let refused = |change: &dyn Fn(&mut Made), why: &str| {
        let (mut made, _) = team_plan(&SIX[..2]);
        change(&mut made);
        let error = made.runner().run().unwrap_err();
        assert!(matches!(error, RunError::Plan(_)), "{error}");
        assert!(error.to_string().contains(why), "{error}");
        assert!(!made.stores.exists() && !made.out.exists());
    };
    refused(
        &|made| {
            let mut spec = made.needle();
            spec.weights_digest = "sha256:00".to_owned();
            made.plan.caller = AskedSpec::Needle(spec);
        },
        "a call is made only to the model its plan names",
    );
    // A record that is not there.
    refused(
        &|made| {
            made.plan.recorded = vec![RecordedSpec {
                stores: PathBuf::from("nowhere"),
                store: "router-7".to_owned(),
            }];
        },
        "the plan takes recorded replies from `nowhere/router-7`, and no store is there",
    );
    // A set that does not say the seed its lists were drawn by.
    refused(
        &|made| {
            let path = made.plan_dir.join("tasks").join(SET_FILE);
            let mut set: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
            set.as_object_mut().unwrap().remove("seed");
            std::fs::write(&path, set.to_string()).unwrap();
        },
        "seed",
    );
    // With no record, two tasks may ask four requests: a plan that
    // lets three be asked is refused.
    refused(
        &|made| made.plan.asks_at_most = Some(3),
        "and 2 are on no record, with 2 more that may be, the route of their task not being known; nothing was made",
    );
    // Stores in a folder iCloud syncs: refused. The plan names other
    // weights too, so that nothing would be made there even were this
    // refusal gone.
    let (mut made, _) = team_plan(&SIX[..2]);
    let home = PathBuf::from(std::env::var_os("HOME").unwrap());
    made.stores = home.join("Desktop/grx-lab-team-test/stores");
    let mut spec = made.needle();
    spec.weights_digest = "sha256:00".to_owned();
    made.plan.caller = AskedSpec::Needle(spec);
    let error = made.runner().run().unwrap_err();
    assert!(matches!(error, RunError::Synced { .. }), "{error}");
    assert!(!made.stores.exists() && !made.out.exists());
}

#[test]
fn the_router_alone_and_the_table_are_arms_of_calls_and_the_two_are_not_mixed() {
    let (made, tasks) = team_plan(&THIRTEEN);
    let team = json!({"team": {"dir": "tasks"}});
    let runner = calls_of(&made, "router", team.clone(), &[ROUTER_ARM.to_owned()]);
    let report = runner.run().unwrap();
    assert_eq!((report.sent, report.judged), (13, 13));
    let results: Value = serde_json::from_slice(&std::fs::read(&report.results).unwrap()).unwrap();
    // The router's reply is scored as a route, and put to no world.
    assert_eq!(results["judge"], ROUTE_JUDGE_LABEL);
    let store = &results["stores"][0];
    assert_eq!(store["arm"], ROUTER_ARM);
    let lines = &store["tasks"];
    for (line, task) in lines.as_array().unwrap().iter().zip(&tasks) {
        assert_eq!(line["task"], task.name.as_str());
        if line["failure"] == "no_answer" {
            continue;
        }
        assert_eq!(
            line["tools_in_order"],
            json!(router_order(LEVEL1_SEED, &task.name)),
            "{}",
            task.name
        );
        assert!(line.get("what_the_calls_did").is_none());
        assert_eq!(line["measures"]["passed"], line["right"], "{}", task.name);
        assert_eq!(line["measures"]["right_by_domain"], line["right_by_domain"]);
        assert_eq!(
            line["measures"]["right_by_service"],
            line["right_by_service"]
        );
    }
    let said = |task: &str| {
        let line = line(lines, task);
        (
            line["route"].as_str().unwrap().to_owned(),
            line["right_by_domain"].as_bool().unwrap(),
            line["right_by_service"].as_bool().unwrap(),
            line["right"].as_bool().unwrap(),
        )
    };
    assert_eq!(
        said("turn_on_light/direct-1"),
        ("home".to_owned(), true, true, true)
    );
    assert_eq!(
        said("start_timer/direct-2"),
        ("phone".to_owned(), false, false, false)
    );
    // A request no tool of its domain serves: the domain is right by
    // domain, none is right by service, and either is right.
    assert_eq!(said("none-home/5"), ("home".to_owned(), true, false, true));
    assert_eq!(said("none-phone/1"), ("none".to_owned(), false, true, true));
    assert_eq!(
        said("none-outside/18"),
        ("none".to_owned(), true, true, true)
    );
    assert_eq!(
        said("none-outside/21"),
        ("clock".to_owned(), false, false, false)
    );
    assert_eq!(
        said("get_battery_level/direct-2"),
        ("more_than_one".to_owned(), false, false, false)
    );
    assert_eq!(
        said("set_alarm/direct-1"),
        ("no_route_withheld".to_owned(), false, false, false)
    );
    assert_eq!(
        said("send_message/direct-1"),
        ("not_read".to_owned(), false, false, false)
    );
    let light = line(lines, "turn_on_light/direct-1");
    assert_eq!(light["right_route_by_domain"], "home");
    assert_eq!(light["confidence"], 1.0);
    let place = light["place_of_the_right_tool_by_domain"].as_u64().unwrap();
    assert_eq!(
        light["tools_in_order"][usize::try_from(place).unwrap() - 1],
        "route_to_home"
    );
    assert_eq!(
        line(lines, "get_alarms/direct-1")["measures"]["passed"],
        false
    );
    // What is counted over the tasks.
    let counted = &store["sum"]["counted"];
    assert_eq!(
        counted["route"],
        json!({
            "home": 2, "phone": 3, "media": 1, "clock": 1, "none": 2,
            "more_than_one": 1, "no_route_withheld": 1, "not_read": 1,
        })
    );
    // Of the twelve with a reply: five right by domain, five by
    // service, and six with either right.
    assert_eq!(counted["right_by_domain"], json!({"right": 5, "wrong": 7}));
    assert_eq!(counted["right_by_service"], json!({"right": 5, "wrong": 7}));
    assert_eq!(store["sum"]["passed"], 6);
    let replies = std::fs::read_to_string(&report.replies).unwrap();
    assert!(replies.contains("**The right route:** by domain `home`, by service `none`"));
    assert!(replies.contains("**The route read by `router-reply/1`:** `more_than_one`"));

    // The table: at each domain, the tasks that are asked there, with
    // that domain's ten, judged by the world.
    let table: Vec<String> = DOMAINS.iter().map(|domain| at_arm(domain)).collect();
    let report = calls_of(&made, "table", team.clone(), &table)
        .run()
        .unwrap();
    let results: Value = serde_json::from_slice(&std::fs::read(&report.results).unwrap()).unwrap();
    assert_eq!(results["judge"], WORLD_JUDGE_LABEL);
    for (store, domain) in results["stores"].as_array().unwrap().iter().zip(DOMAINS) {
        assert_eq!(store["arm"], at_arm(domain));
        let wanted: Vec<&WorldTask> = tasks
            .iter()
            .filter(|task| cell(task, domain) == Cell::Asked)
            .collect();
        let lines = store["tasks"].as_array().unwrap();
        assert_eq!(lines.len(), wanted.len(), "{domain}");
        for (line, task) in lines.iter().zip(wanted) {
            assert_eq!(line["task"], task.name.as_str());
            let list = specialist_list(LEVEL1_SEED, task, domain);
            let read = read_reply(&json!({
                "function_calls": line["calls"],
                "suppressed_calls": line["withheld"],
            }))
            .unwrap();
            let verdict = judge_world(task, &list, &read.calls, read.withheld.len());
            assert_eq!(line["measures"]["passed"], verdict.passed, "{}", task.name);
        }
    }
    // Four requests no tool serves at five domains each, and the one
    // served task at the phone.
    assert_eq!(report.sent, 21);

    // The router with a specialist in one plan: two judges, refused.
    let refused = |arms: &[String], why: &str| {
        let error = calls_of(&made, "mixed", team.clone(), arms)
            .run()
            .unwrap_err();
        assert!(matches!(error, RunError::Plan(_)), "{error}");
        assert!(error.to_string().contains(why), "{error}");
        assert!(!made.dir().join("mixed").exists());
    };
    refused(
        &[ROUTER_ARM.to_owned(), at_arm("home")],
        "the router is asked alone",
    );
    // An arm of the lists of a world's set is no arm of a team.
    refused(&["tools-5".to_owned()], "the arm `tools-5`");
    refused(&["at-garden".to_owned()], "the arm `at-garden`");
}

/// A reply that is a JSON object and has no `function_calls`: the rule
/// for a reply does not read it.
const NOT_A_REPLY: &str = r#"stand-in: say {"calls":[]}"#;

#[test]
fn a_reply_of_the_router_that_the_rule_does_not_read_is_no_route() {
    let (made, tasks) = team_plan(&[
        ("turn_on_light/direct-1", NOT_A_REPLY),
        ("none-outside/18", NOT_A_REPLY),
    ]);
    // Asked alone, the router gave no route: it is wrong by both keys,
    // and it is counted with the routes and with the wrong.
    let report = calls_of(
        &made,
        "router",
        json!({"team": {"dir": "tasks"}}),
        &[ROUTER_ARM.to_owned()],
    )
    .run()
    .unwrap();
    assert_eq!((report.sent, report.judged), (2, 2));
    let results: Value = serde_json::from_slice(&std::fs::read(&report.results).unwrap()).unwrap();
    let store = &results["stores"][0];
    for (line, task) in store["tasks"].as_array().unwrap().iter().zip(&tasks) {
        assert_eq!(line["task"], task.name.as_str());
        assert_eq!(line["failure"], "unreadable");
        assert_eq!(line["unreadable"], "it has no `function_calls`");
        assert_eq!(line["reply"], json!({"calls": []}));
        assert_eq!(line["route"], "not_read");
        assert_eq!(
            (
                &line["right_by_domain"],
                &line["right_by_service"],
                &line["right"]
            ),
            (&json!(false), &json!(false), &json!(false))
        );
        assert_eq!(line["measures"]["passed"], false);
    }
    let counted = &store["sum"]["counted"];
    assert_eq!(counted["route"], json!({"not_read": 2}));
    assert_eq!(counted["right_by_domain"], json!({"wrong": 2}));
    assert_eq!(counted["right_by_service"], json!({"wrong": 2}));
    assert_eq!(
        counted["route_given_by_right_route_by_domain"],
        json!({"home: not_read": 1, "none: not_read": 1})
    );
    assert_eq!(counted["failure"], json!({"unreadable": 2}));
    assert_eq!(store["sum"]["passed"], 0);

    // In an arm of the table such a reply is a specialist's: it is not
    // scored as a route, and is counted with no route. The request no
    // tool serves is asked at the five domains it was not shown in.
    let table: Vec<String> = DOMAINS.iter().map(|domain| at_arm(domain)).collect();
    let report = calls_of(&made, "table", json!({"team": {"dir": "tasks"}}), &table)
        .run()
        .unwrap();
    assert_eq!((report.sent, report.judged), (5, 5));
    let results: Value = serde_json::from_slice(&std::fs::read(&report.results).unwrap()).unwrap();
    for store in results["stores"].as_array().unwrap() {
        for line in store["tasks"].as_array().unwrap() {
            assert_eq!(line["failure"], "unreadable");
            assert!(line.get("route").is_none() && line.get("right").is_none());
        }
        assert!(store["sum"]["counted"].get("route").is_none());
        assert!(store["sum"]["counted"].get("right_by_domain").is_none());
    }

    // In the team the dispatcher reads no route in it: no specialist is
    // asked, and the team makes no call. That fails the request a tool
    // serves, and passes the one that no tool serves.
    let report = made.runner().run().unwrap();
    assert_eq!((report.sent, report.judged), (2, 2));
    assert_eq!((report.requests, report.taken_from_a_record), (2, 0));
    let results = made.results();
    let lines = &results["tasks"];
    for line in lines.as_array().unwrap() {
        assert_eq!(line["router"]["route"], "not_read");
        assert_eq!(line["router"]["right"], false);
        let unread: Value =
            serde_json::from_str(line["router"]["unreadable"].as_str().unwrap()).unwrap();
        assert_eq!(unread, json!({"calls": []}));
        assert_eq!(line["dispatch"]["route"], "not_read");
        assert_eq!(line["dispatch"]["sent_to"], Value::Null);
        assert_eq!(line["specialist"], Value::Null);
        assert_eq!(line["answered_by"], Value::Null);
    }
    let light = line(lines, "turn_on_light/direct-1");
    assert_eq!(
        (&light["measures"]["passed"], &light["failure"]),
        (&json!(false), &json!(NONE_WHEN_ONE))
    );
    assert_eq!(line(lines, "none-outside/18")["measures"]["passed"], true);
    assert_eq!(results["sum"]["routes"], json!({"not_read": 2}));
    assert_eq!(results["sum"]["passed"], 1);
}

/// An adapter in Needle's place that gives one reply to every request.
#[derive(Debug)]
struct Says(Value);

impl DurableEffectAdapter for Says {
    fn replay_policy(&self) -> ReplayPolicy {
        ReplayPolicy::Idempotent
    }

    fn execute<'a>(
        &'a self,
        _effect_id: &'a EffectId,
        _operation: &'a str,
        _input: &'a Value,
    ) -> ReportFuture<'a> {
        let reply = self.0.clone();
        Box::pin(async move { EffectReport::ok(json!({ "reply": reply })) })
    }
}

/// A store of a team in which every request is answered with `reply`,
/// asked one task.
fn store_that_says(root: &Path, reply: Value, words: &str) {
    let props = NeedleProps {
        model: ModelIdentity::named("stand-in").with_digest("sha256:00"),
        engine: EngineIdentity {
            version: "stand-in/1".to_owned(),
            library: "sha256:01".to_owned(),
            program: "sha256:02".to_owned(),
        },
        facts: FACTS.to_owned(),
        max_tokens: 512,
        depth: 20,
        gate: AS_SHIPPED.to_owned(),
        threads: 2,
        call_limit_ms: 60_000,
        attempts: 1,
        retry_wait_ms: 10,
    };
    let (components, structure) = team_structure(&props, None);
    let mut adapters = EffectAdapterRegistry::default();
    adapters.register(NEEDLE, Arc::new(Says(reply)));
    let kernel = Kernel::create(&KernelConfig::new(root), components, adapters, structure).unwrap();
    let task = TeamTask {
        task: "t/one".to_owned(),
        words: words.to_owned(),
        router: "[]".to_owned(),
        specialists: DOMAINS
            .iter()
            .map(|domain| ((*domain).to_owned(), "[]".to_owned()))
            .collect(),
    };
    let run = kernel
        .send(DISPATCH_NODE, TASK, serde_json::to_value(task).unwrap())
        .unwrap();
    assert!(kernel.wait_until(Duration::from_secs(30), |model| {
        model.run_status(&run).is_some_and(RunStatus::is_terminal)
    }));
    kernel.shutdown();
}

#[test]
fn records_that_hold_different_replies_to_one_request_are_refused() {
    let dir = tempfile::tempdir().unwrap();
    let no_call = json!({"function_calls": []});
    let home = json!({"function_calls": [{"name": "route_to_home", "arguments": {}}]});
    store_that_says(
        &dir.path().join("one"),
        no_call.clone(),
        "turn on the light",
    );
    store_that_says(&dir.path().join("same"), no_call, "turn on the light");
    store_that_says(&dir.path().join("other"), home.clone(), "turn on the light");
    store_that_says(&dir.path().join("words"), home, "turn the light on");
    let spec = |store: &str| RecordedSpec {
        stores: dir.path().to_owned(),
        store: store.to_owned(),
    };
    // Two records with one reply to one request agree: it is held once.
    let agreed = RecordedReplies::read(&[spec("one"), spec("same")], dir.path()).unwrap();
    assert_eq!(agreed.len(), 1);
    // Another request is another reply's: nothing disagrees.
    let two = RecordedReplies::read(&[spec("one"), spec("words")], dir.path()).unwrap();
    assert_eq!(two.len(), 2);
    // Another reply to the same request: refused, whichever is first.
    for specs in [[spec("one"), spec("other")], [spec("other"), spec("one")]] {
        let error = RecordedReplies::read(&specs, dir.path()).unwrap_err();
        assert!(matches!(error, RunError::Plan(_)), "{error}");
        assert!(
            error.to_string().contains(
                "hold different replies to one request, whose words are `turn on the light`; a recorded reply is taken only where the records agree"
            ),
            "{error}"
        );
    }
    assert_eq!(TAKEN_FROM_A_RECORD, "taken_from_a_record");
}

#[test]
fn a_plan_that_lets_more_tasks_be_open_than_a_queue_holds_is_refused() {
    let (mut made, _) = team_plan(&SIX);
    // A plan that does not say has one in flight.
    assert_eq!(made.plan.in_flight, 1);
    assert_eq!(MOST_OPEN, 100);

    made.plan.in_flight = MOST_OPEN + 1;
    let error = made.runner().run().unwrap_err();
    assert!(matches!(error, RunError::Plan(_)), "{error}");
    assert_eq!(
        error.to_string(),
        "the plan cannot be carried out: the plan lets 101 tasks of the team be open at once, and a team is sent no more than 100: with more, the dispatcher and the router can each wait for room at the other; nothing was made"
    );
    // Nothing was made.
    assert!(!made.out.exists() && !made.stores.exists());

    // As many as a queue holds may be open.
    made.plan.in_flight = MOST_OPEN;
    made.plan.first_tasks = Some(2);
    let report = made.runner().run().unwrap();
    assert_eq!((report.sent, report.judged), (2, 2));
}

#[test]
fn a_store_keeps_the_settings_and_the_tasks_it_was_made_under() {
    let (mut made, tasks) = team_plan(&SIX);
    made.plan.first_tasks = Some(2);
    let report = made.runner().run().unwrap();
    assert_eq!((report.sent, report.judged), (2, 2));
    assert_eq!(made.results()["tasks"].as_array().unwrap().len(), 2);

    // Another setting of the nodes that ask: refused.
    let mut other = made.needle();
    other.max_tokens = 256;
    let kept = made.plan.caller.clone();
    made.plan.caller = AskedSpec::Needle(other);
    let error = made.runner().run().unwrap_err();
    assert!(
        error
            .to_string()
            .contains("was made under other settings than this plan's"),
        "{error}"
    );
    made.plan.caller = kept;

    // A task in other words than the store was asked it in: refused.
    let mut changed = tasks.clone();
    changed[1].words = "route to clock: start a timer for 12 minutes".to_owned();
    write_tasks(&made.plan_dir.join("tasks"), &changed);
    let error = made.runner().run().unwrap_err();
    assert!(
        error
            .to_string()
            .contains("as it was asked in other words or tools than the tasks have now"),
        "{error}"
    );

    // The same request, with another end expected of it: the judge now
    // gives another score than the one the store holds under its label.
    let mut changed = tasks.clone();
    changed[0].expected.world = changed[0].start.clone();
    write_tasks(&made.plan_dir.join("tasks"), &changed);
    let error = made.runner().run().unwrap_err();
    assert!(
        error.to_string().contains(&format!(
            "store `{TEAM_STORE}` holds a score for `{}` under `{WORLD_JUDGE_LABEL}` that the judge does not give now",
            tasks[0].name
        )),
        "{error}"
    );

    // The tasks as they were, and the rest of them: only what was not
    // sent is sent.
    write_tasks(&made.plan_dir.join("tasks"), &tasks);
    made.plan.first_tasks = None;
    let report = made.runner().run().unwrap();
    assert_eq!((report.sent, report.judged), (4, 4));
    assert_eq!(made.results()["sum"]["finished"], 6);
}

/// Bukola's ruling on point 392. A team's nodes that ask a model have
/// the queue its plan states, and no store of a team is made under a
/// plan that states none.
#[test]
fn a_teams_nodes_that_ask_a_model_have_the_queue_its_plan_states() {
    let (mut made, _) = team_plan(&SIX);
    made.plan.first_tasks = Some(2);
    let refusal = |made: &Made| {
        let error = made.runner().run().unwrap_err();
        assert!(matches!(error, RunError::Plan(_)), "{error}");
        error.to_string()
    };

    // A plan that states none makes nothing.
    made.plan.model_queue = None;
    assert_eq!(
        refusal(&made),
        "the plan cannot be carried out: the plan states no queue for the nodes of the team that ask a model, and a store of a team is made only under a plan that states one; nothing was made"
    );
    assert!(!made.out.exists() && !made.stores.exists());

    // Nor does one whose queue holds nothing.
    made.plan.model_queue = Some(0);
    assert_eq!(
        refusal(&made),
        "the plan cannot be carried out: the plan gives each node of the team that asks a model a queue that holds nothing; nothing was made"
    );
    assert!(!made.out.exists() && !made.stores.exists());

    // No more tasks may be open than the smaller queue on the team's
    // way round holds: the dispatcher's, which is the kernel's own, or
    // the one the plan states.
    for (stated, most) in [
        (None, 100),
        (Some(4), 4),
        (Some(100), 100),
        (Some(250), 100),
    ] {
        made.plan.model_queue = stated;
        assert_eq!(made.plan.most_open(), most, "{stated:?}");
    }
    made.plan.model_queue = Some(4);
    made.plan.in_flight = 5;
    assert_eq!(
        refusal(&made),
        "the plan cannot be carried out: the plan lets 5 tasks of the team be open at once, and a team is sent no more than 4, which is the queue the plan gives each node that asks a model: with more, the dispatcher and the router can each wait for room at the other; nothing was made"
    );
    assert!(!made.out.exists() && !made.stores.exists());

    // As many as it holds may be open. The seven nodes that ask have
    // the queue stated, and the two that do not have the kernel's own.
    made.plan.in_flight = 4;
    let report = made.runner().run().unwrap();
    assert_eq!((report.sent, report.judged), (2, 2));
    let root = made.stores.join(TEAM_STORE);
    let queues: Vec<(String, u32)> = graphreact_kernel::read_model(&root)
        .unwrap()
        .structure()
        .nodes
        .values()
        .map(|node| (node.id.clone(), node.queue_limit))
        .collect();
    assert_eq!(queues.len(), 9);
    for (node, queue) in &queues {
        let asks = node == ROUTER_NODE
            || DOMAINS
                .iter()
                .any(|domain| *node == specialist_node(domain));
        assert_eq!(*queue, if asks { 4 } else { 100 }, "{node}");
    }
    assert_eq!(queues.iter().filter(|(_, queue)| *queue == 4).count(), 7);
    // The manifest states the plan, and the queue with it.
    let manifest: Value =
        serde_json::from_slice(&std::fs::read(&report.manifest).unwrap()).unwrap();
    assert_eq!(manifest["plan"]["model_queue"], 4);

    // A store keeps the queues it was made with: a plan that states
    // another, or none, is refused.
    made.plan.in_flight = 1;
    for other in [Some(5), Some(100), None] {
        made.plan.model_queue = other;
        assert_eq!(
            refusal(&made),
            "the plan cannot be carried out: store `team` was made with another queue for its nodes that ask a model than this plan's; a store keeps the queues it was made with",
            "{other:?}"
        );
    }
    // Under the queue it was made with there is nothing left to do.
    made.plan.model_queue = Some(4);
    let report = made.runner().run().unwrap();
    assert_eq!((report.sent, report.judged), (0, 0));
    assert_eq!(made.results()["sum"]["finished"], 2);
}

/// A store made before the ruling on point 392 has the kernel's own
/// queue, and its plan states none. It is carried on with under that
/// plan: run 3's store gives its results again under run 3's plan.
#[test]
fn a_store_with_the_kernels_own_queue_is_carried_on_with_under_a_plan_that_states_none() {
    let (mut made, _) = team_plan(&SIX);
    made.plan.first_tasks = Some(2);
    // The queue this plan states is the kernel's own, so the store is
    // as one made before the ruling.
    assert_eq!(made.plan.model_queue, Some(100));
    let report = made.runner().run().unwrap();
    assert_eq!((report.sent, report.judged), (2, 2));
    let before = made.results();

    made.plan.model_queue = None;
    let report = made.runner().run().unwrap();
    assert_eq!((report.sent, report.judged), (0, 0));
    assert_eq!(made.results()["tasks"], before["tasks"]);
    // And what it was not sent, it is sent.
    made.plan.first_tasks = Some(3);
    let report = made.runner().run().unwrap();
    assert_eq!((report.sent, report.judged), (1, 1));
    assert_eq!(made.results()["sum"]["finished"], 3);
}
