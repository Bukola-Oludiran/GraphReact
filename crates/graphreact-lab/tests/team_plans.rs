//! The plans of the team of Needles, as they stand in
//! `experiments/needles`: what each states is held to the design Bukola
//! accepted on 7 December, and to the rulings of that day.
//!
//! No model is called, no container is run, no store is opened, and no
//! file that was fetched is read. A plan here is read as its runner
//! reads it, and no more is done with it.
//!
//! The three runs of 7 December and the three files of the credit are
//! held too: each run to its plan by its own manifest, and each file of
//! the credit to what the records give when it is worked out again.
//! The first two files were written by rule `team-credit/1` and stand
//! as they were written. The third is by `team-credit/2`: it says what
//! the second says, and the two teams that were not run and the cost
//! beside it.

use std::path::{Path, PathBuf};

use graphreact_lab::calls::{CallsPlan, TasksSpec};
use graphreact_lab::team::{at_arm, cell, team_arms, Cell, ROUTER_ARM};
use graphreact_lab::teamcredit::{team_credit, TeamCreditPlan, TEAM_CREDIT_RULE};
use graphreact_lab::teamrun::{RecordedSpec, TeamPlan};
use graphreact_lab::{domain_arm, tools_arm, WorldSet, DOMAINS};
use serde_json::{json, Value};

/// The seed the tasks to read by hand are drawn by, and the credit's
/// draws: the day of the ruling.
const SEED: u64 = 20_261_207;

fn needles() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../experiments/needles")
}

fn calls_plan(name: &str) -> CallsPlan {
    CallsPlan::load(&needles().join(name).join("plan.json")).unwrap()
}

fn team_plan() -> TeamPlan {
    TeamPlan::load(&needles().join("g-team/plan.json")).unwrap()
}

fn credit_plan(name: &str) -> TeamCreditPlan {
    TeamCreditPlan::load(&needles().join(name).join("plan.json")).unwrap()
}

fn level_1() -> WorldSet {
    WorldSet::load(&needles().join("level-1")).unwrap()
}

fn same_place(one: &Path, other: &Path) -> bool {
    std::fs::canonicalize(one).unwrap() == std::fs::canonicalize(other).unwrap()
}

/// Who run F asked: the one Needle, under the one engine, with the
/// settings every reply on record was made under.
fn asked_by_f() -> Value {
    serde_json::to_value(calls_plan("f-needle3").caller).unwrap()
}

fn stores_of(experiment: &str) -> PathBuf {
    PathBuf::from("~/graphreact-lab/stores").join(experiment)
}

/// Run 1: the router alone. Every task of level 1 is put to the same
/// Needle run F asked, under the same settings, with the seven router
/// tools and nothing else.
#[test]
fn the_router_is_asked_alone_every_task_of_level_1() {
    let plan = calls_plan("g-router");
    assert_eq!(plan.name, "needles-g-router");
    assert_eq!(serde_json::to_value(&plan.caller).unwrap(), asked_by_f());
    let TasksSpec::Team { dir } = &plan.tasks else {
        panic!("the tasks are a team's");
    };
    assert!(same_place(
        &needles().join("g-router").join(dir),
        &needles().join("level-1")
    ));
    assert_eq!(plan.arms, [ROUTER_ARM]);
    assert_eq!(plan.again, Vec::<String>::new());
    assert_eq!(
        (plan.in_flight, plan.first_tasks, plan.replies_seed),
        (1, None, SEED)
    );
    // 300 requests.
    assert_eq!(level_1().tasks.len(), 300);
}

/// Run 2: the specialists' table. Each request no tool serves is put
/// to the five domains that are not the one it was shown in run F, and
/// the one served task whose second call is another domain's is put to
/// that domain: 301 requests, by Bukola's ruling on point 337.
#[test]
fn the_table_asks_the_301_cells_that_no_other_record_holds() {
    let plan = calls_plan("g-specialists");
    assert_eq!(plan.name, "needles-g-specialists");
    assert_eq!(serde_json::to_value(&plan.caller).unwrap(), asked_by_f());
    let TasksSpec::Team { dir } = &plan.tasks else {
        panic!("the tasks are a team's");
    };
    assert!(same_place(
        &needles().join("g-specialists").join(dir),
        &needles().join("level-1")
    ));
    let arms: Vec<String> = DOMAINS.iter().map(|domain| at_arm(domain)).collect();
    assert_eq!(plan.arms, arms);
    assert_eq!(plan.again, Vec::<String>::new());
    assert_eq!(
        (plan.in_flight, plan.first_tasks, plan.replies_seed),
        (1, None, SEED)
    );
    // The arms a team's tasks have: the router's, and one at each
    // domain.
    assert_eq!(team_arms(), [vec![ROUTER_ARM.to_owned()], arms].concat());

    // What each arm asks, over the set as it stands.
    let set = level_1();
    let asked = |domain: &str| {
        set.tasks
            .iter()
            .filter(|task| cell(task, domain) == Cell::Asked)
            .count()
    };
    let by_arm: Vec<usize> = DOMAINS.iter().map(|domain| asked(domain)).collect();
    assert_eq!(by_arm.iter().sum::<usize>(), 301);
    // Sixty requests no tool serves, less those shown at the domain in
    // run F; and the one served task, at the phone.
    for (domain, asked) in DOMAINS.iter().zip(&by_arm) {
        let shown_here = set
            .tasks
            .iter()
            .filter(|task| !task.is_served() && task.shown_domain == *domain)
            .count();
        assert_eq!(
            *asked,
            60 - shown_here + usize::from(*domain == "phone"),
            "{domain}"
        );
    }
    let served_and_asked: Vec<&str> = set
        .tasks
        .iter()
        .filter(|task| task.is_served())
        .filter(|task| {
            DOMAINS
                .iter()
                .any(|domain| cell(task, domain) == Cell::Asked)
        })
        .map(|task| task.name.as_str())
        .collect();
    assert_eq!(served_and_asked, ["level-1/mute_conversation/indirect"]);
}

/// Run 3: the real team. The same Needle under the same settings in
/// all seven nodes. A reply is taken from the router's run, from the
/// table, and from run F's arm of each task with its own domain's ten.
/// What is on none of them is asked: at the most one request for each
/// of the 240 tasks a tool serves.
#[test]
fn the_team_takes_what_is_on_record_and_may_ask_240_requests_at_the_most() {
    let plan = team_plan();
    assert_eq!(plan.name, "needles-g-team");
    assert_eq!(serde_json::to_value(&plan.caller).unwrap(), asked_by_f());
    assert!(same_place(
        &needles().join("g-team").join(&plan.tasks),
        &needles().join("level-1")
    ));
    let from = |experiment: &str, store: String| RecordedSpec {
        stores: stores_of(experiment),
        store,
    };
    let mut recorded = vec![from(&calls_plan("g-router").name, ROUTER_ARM.to_owned())];
    recorded.extend(
        DOMAINS
            .iter()
            .map(|domain| from(&calls_plan("g-specialists").name, at_arm(domain))),
    );
    recorded.push(from(&calls_plan("f-needle3").name, domain_arm(10)));
    assert_eq!(plan.recorded, recorded);
    assert_eq!(
        (plan.in_flight, plan.first_tasks, plan.replies_seed),
        (1, None, SEED)
    );
    // The plan of run 3 was written before the ruling on point 392 and
    // is not changed: it states no queue for the nodes that ask a
    // model, and its store was made with the kernel's own. A new store
    // is not made under it.
    assert_eq!(plan.model_queue, None);
    assert_eq!(plan.most_open(), 100);
    // The most that may be asked: every cell of a request no tool
    // serves is on record, and a task a tool serves is on none at five
    // domains, or at four for the one the table asks at the phone.
    let set = level_1();
    let served = set.tasks.iter().filter(|task| task.is_served()).count();
    assert_eq!(plan.asks_at_most, Some(served));
    assert_eq!(served, 240);
    for task in &set.tasks {
        let on_no_record = DOMAINS
            .iter()
            .filter(|domain| cell(task, domain) == Cell::TakenAsFailed)
            .count();
        let wanted = match (task.is_served(), task.name.as_str()) {
            (false, _) => 0,
            (true, "level-1/mute_conversation/indirect") => 4,
            (true, _) => 5,
        };
        assert_eq!(on_no_record, wanted, "{}", task.name);
    }
}

/// The two plans of the credit. The first reads the router alone, and
/// is made after run 1: the router's score, and what two numbers alone
/// predict of the team. The second reads the table and the team too.
#[test]
fn the_credit_reads_run_f_the_router_and_then_the_table_and_the_team() {
    let scored = credit_plan("g-router-scored");
    let credit = credit_plan("g-credit");
    assert_eq!(scored.name, "needles-g-router-scored");
    assert_eq!(credit.name, "needles-g-credit");
    let f = needles().join("f-needle3/out/results.json");
    for plan in [&scored, &credit] {
        assert!(same_place(&plan.tasks, &needles().join("level-1")));
        // One Needle with every tool, and each task with its own
        // domain's ten: two arms of run F.
        assert!(same_place(&plan.one_needle.results, &f));
        assert_eq!(plan.one_needle.store, tools_arm(60));
        assert!(same_place(&plan.own_lists.results, &f));
        assert_eq!(plan.own_lists.store, domain_arm(10));
        assert!(
            plan.router
                .results
                .ends_with("g-router/../g-router/out/results.json")
                || plan.router.results.ends_with("g-router/out/results.json")
        );
        assert_eq!(plan.router.store, ROUTER_ARM);
        assert_eq!((plan.resamples, plan.seed), (10_000, SEED));
    }
    assert_eq!((&scored.table, &scored.team), (&None, &None));
    assert!(credit
        .table
        .as_ref()
        .unwrap()
        .ends_with("g-specialists/out/results.json"));
    assert!(credit
        .team
        .as_ref()
        .unwrap()
        .ends_with("g-team/out/results.json"));
    // As they are written, the two differ in the table and the team,
    // and in their names.
    let written = |name: &str| -> Value {
        serde_json::from_slice(&std::fs::read(needles().join(name).join("plan.json")).unwrap())
            .unwrap()
    };
    let mut as_scored = written("g-credit");
    let parts = as_scored.as_object_mut().unwrap();
    assert!(parts.remove("table").is_some() && parts.remove("team").is_some());
    parts.insert("name".to_owned(), json!(scored.name));
    assert_eq!(as_scored, written("g-router-scored"));
    // The plan of the two teams that were not run is the plan of the
    // credit to the byte, its name too: the draws of an interval are
    // made from the name, so what the two files both say they say to
    // the same figure.
    assert_eq!(
        std::fs::read(needles().join("g-what-if/plan.json")).unwrap(),
        std::fs::read(needles().join("g-credit/plan.json")).unwrap()
    );
}

/// The commit each run was made from. Run 3 is the run that was made
/// again: its first attempt, from run 2's commit, stood still and left
/// nothing here.
const COMMIT_OF_RUN_1: &str = "38f58014656ff120622fd0d9f5a1b53ec16bea65";
const COMMIT_OF_RUN_2: &str = "4ce3f492260376f885ce638e508bd8b3066f920a";
const COMMIT_OF_RUN_3: &str = "2aad307c0686026c84c3b4a16e7cb3d424de3dfb";

fn json_of(path: &Path) -> Value {
    serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap()
}

/// What a run left: its manifest and its results.
fn made(name: &str) -> (Value, Value) {
    let out = needles().join(name).join("out");
    (
        json_of(&out.join("manifest.json")),
        json_of(&out.join("results.json")),
    )
}

/// The thirty raw replies of a run, which were read by hand before any
/// count of it.
fn replies_drawn(name: &str) -> usize {
    let replies = std::fs::read_to_string(needles().join(name).join("out/replies.md")).unwrap();
    replies
        .lines()
        .filter(|line| line.starts_with("## "))
        .count()
}

/// What a manifest says of the code, the model, the engine and the
/// image a run was made with, held to the plan's caller and to run F's.
fn made_with(manifest: &Value, commit: &str, name: &str) {
    assert_eq!(
        manifest["setup"]["code"],
        json!([{ "commit": commit, "differs_from_it": [] }]),
        "{name}"
    );
    let (f, _) = made("f-needle3");
    for part in ["model", "engine", "node", "props"] {
        assert_eq!(
            manifest["caller"][part], f["caller"][part],
            "{name}: {part}"
        );
    }
    assert_eq!(manifest["setup"]["image"], f["setup"]["image"], "{name}");
    assert_eq!(manifest["tasks"]["world"], f["tasks"]["world"], "{name}");
    assert_eq!(manifest["tasks_in_the_set"], 300, "{name}");
    assert_eq!(manifest["reading"], "needle-reply/1", "{name}");
}

/// Runs 1 and 2 were made as their plans say, by their own manifests:
/// the router alone, right on 82 of 300 by either key, and the 301
/// cells of the table, of which 254 pass.
#[test]
fn runs_1_and_2_were_made_as_their_plans_say_by_their_own_manifests() {
    for (name, commit, judge, passed) in [
        ("g-router", COMMIT_OF_RUN_1, "right-route/1", vec![82]),
        (
            "g-specialists",
            COMMIT_OF_RUN_2,
            "world-judge/2",
            vec![49, 36, 46, 48, 37, 38],
        ),
    ] {
        let plan = calls_plan(name);
        let (manifest, results) = made(name);
        assert_eq!(manifest["name"], plan.name.as_str(), "{name}");
        assert_eq!(manifest["plan"], serde_json::to_value(&plan).unwrap());
        made_with(&manifest, commit, name);
        assert_eq!(
            (&manifest["judge"], &results["judge"]),
            (&json!(judge), &json!(judge))
        );
        assert_eq!(results["reading"], manifest["reading"], "{name}");
        assert_eq!(results["name"], plan.name.as_str(), "{name}");
        // A store for each arm in the plan's order, and none made again.
        let stores: Vec<Value> = plan
            .arms
            .iter()
            .map(|arm| json!({ "store": arm, "arm": arm }))
            .collect();
        assert_eq!(manifest["stores"], json!(stores), "{name}");
        assert_eq!(results["made_again"], json!([]), "{name}");
        let written = results["stores"].as_array().unwrap();
        assert_eq!((written.len(), passed.len()), (stores.len(), stores.len()));
        let mut asked = 0;
        for ((store, of), passed) in written.iter().zip(&stores).zip(&passed) {
            let at = format!("{name}: {}", of["store"]);
            assert_eq!((&store["store"], &store["arm"]), (&of["store"], &of["arm"]));
            let sum = &store["sum"];
            let tasks = store["tasks"].as_array().unwrap().len();
            assert_eq!(
                (&sum["tasks"], &sum["finished"]),
                (&json!(tasks), &json!(tasks)),
                "{at}"
            );
            // Every call was made once.
            assert_eq!(sum["time_ms"]["calls_made_once"], tasks, "{at}");
            assert_eq!(sum["time_ms"]["calls_made_more_than_once"], 0, "{at}");
            assert_eq!(sum["passed"], *passed, "{at}");
            asked += tasks;
        }
        assert_eq!(asked, if name == "g-router" { 300 } else { 301 }, "{name}");
        assert_eq!(
            passed.iter().sum::<u64>(),
            if name == "g-router" { 82 } else { 254 }
        );
        assert_eq!(replies_drawn(name), 30, "{name}");
    }
    // The router's 82 are right by either key: 75 by domain, 76 by
    // service.
    let (_, router) = made("g-router");
    let lines = router["stores"][0]["tasks"].as_array().unwrap();
    let right = |key: &str| {
        lines
            .iter()
            .filter(|line| line["measures"][key] == true)
            .count()
    };
    assert_eq!(
        (
            right("right_by_domain"),
            right("right_by_service"),
            right("passed")
        ),
        (75, 76, 82)
    );
}

/// Run 3 was made as its plan says, by its own manifest: every reply
/// that was on record was taken from it, 36 requests were asked of the
/// model, and the team passes 104 of 300.
#[test]
fn run_3_was_made_as_its_plan_says_by_its_own_manifest() {
    let plan = team_plan();
    let (manifest, results) = made("g-team");
    assert_eq!(manifest["name"], plan.name.as_str());
    assert_eq!(manifest["plan"], serde_json::to_value(&plan).unwrap());
    // One task open at a time.
    assert_eq!(manifest["plan"]["in_flight"], 1);
    made_with(&manifest, COMMIT_OF_RUN_3, "g-team");
    assert_eq!(
        (&manifest["judge"], &results["judge"]),
        (&json!("world-judge/2"), &json!("world-judge/2"))
    );
    assert_eq!(
        (&manifest["router_reading"], &results["router_reading"]),
        (&json!("router-reply/1"), &json!("router-reply/1"))
    );
    assert_eq!(results["name"], plan.name.as_str());
    // What it would ask was worked out before it was made, and is what
    // it asked.
    assert_eq!(
        manifest["foreseen"],
        json!({
            "asks_at_most": 240,
            "requests_on_record": 386,
            "requests_to_ask": 36,
            "tasks_whose_route_is_not_known": 0,
        })
    );
    let recorded: Vec<Value> = plan
        .recorded
        .iter()
        .map(|record| json!(record.stores.join(&record.store)))
        .collect();
    let said: Vec<Value> = manifest["recorded"]
        .as_array()
        .unwrap()
        .iter()
        .map(|record| record["record"].clone())
        .collect();
    assert_eq!(said, recorded);

    let sum = &results["sum"];
    assert_eq!(
        (&sum["tasks"], &sum["finished"], &sum["passed"]),
        (&json!(300), &json!(300), &json!(104))
    );
    assert_eq!(results["tasks"].as_array().unwrap().len(), 300);
    assert_eq!(
        (
            &sum["by"]["served"]["served"]["passed"],
            &sum["by"]["served"]["unserved"]["passed"]
        ),
        (&json!(51), &json!(53))
    );
    // The routes are run 1's: every reply of the router was taken from
    // its record.
    assert_eq!(
        sum["routes"],
        json!({
            "home": 27, "phone": 16, "calendar": 9, "messages": 14, "media": 43, "clock": 13,
            "none": 70, "no_route_nothing_made": 86, "no_route_withheld": 22,
        })
    );
    let (mut made_in_all, mut taken, mut asked) = (0, 0, 0);
    for (node, requests) in sum["requests"].as_object().unwrap() {
        let of = |part: &str| requests[part].as_u64().unwrap();
        assert_eq!(
            of("made"),
            of("taken_from_a_record") + of("asked_for"),
            "{node}"
        );
        if node == "router" {
            assert_eq!((of("made"), of("asked_for")), (300, 0));
        } else {
            // A specialist was asked each task that was routed to it.
            let domain = node.strip_prefix("specialist-").unwrap();
            assert_eq!(json!(of("made")), sum["routes"][domain], "{node}");
        }
        made_in_all += of("made");
        taken += of("taken_from_a_record");
        asked += of("asked_for");
    }
    assert_eq!((made_in_all, taken, asked), (422, 386, 36));
    let taken_from: u64 = sum["taken_from"]
        .as_object()
        .unwrap()
        .values()
        .map(|count| count.as_u64().unwrap())
        .sum();
    assert_eq!(taken_from, 386);
    assert_eq!(replies_drawn("g-team"), 30);
}

/// A file of the credit without the places it read its records from,
/// which are of the directory it was worked out in.
fn without_places(mut said: Value) -> Value {
    for read in said["read"].as_object_mut().unwrap().values_mut() {
        // The first file read no table and no team.
        if let Some(read) = read.as_object_mut() {
            read.remove("results");
        }
    }
    said
}

/// What rule `team-credit/2` says that `team-credit/1` did not.
const SAID_SINCE_RULE_1: [&str; 2] = ["teams_that_were_not_run", "cost"];

/// The three files of the credit that stand in the repository are what
/// the records give now, and the figures the record states are theirs.
#[test]
fn the_credits_that_were_written_are_what_the_records_give() {
    let files = [
        ("g-router-scored", false, "team-credit/1"),
        ("g-credit", true, "team-credit/1"),
        ("g-what-if", true, TEAM_CREDIT_RULE),
    ];
    let stands = files.map(|(name, with_the_team, rule)| {
        // A plan is read beside itself, so it is worked out again from
        // a copy beside the experiments, with only where it writes
        // changed.
        let plan = credit_plan(name);
        let dir = tempfile::tempdir().unwrap();
        let report = team_credit(&plan, dir.path()).unwrap();
        assert_eq!(report.tasks, 300, "{name}");
        assert_eq!(
            (report.with_the_table, report.with_the_team),
            (with_the_team, with_the_team),
            "{name}"
        );
        let stands = json_of(&needles().join(name).join("out/team-credit.json"));
        assert_eq!(stands["rule"], rule, "{name}");
        // A file by the first rule is held to what the rule of today
        // gives less what it says since: everything the first rule
        // said is said still, in the same words and to the same
        // figures.
        let mut now = without_places(json_of(&report.credit));
        assert_eq!(now["rule"], TEAM_CREDIT_RULE, "{name}");
        if rule != TEAM_CREDIT_RULE {
            let parts = now.as_object_mut().unwrap();
            parts.insert("rule".to_owned(), json!(rule));
            for since in SAID_SINCE_RULE_1 {
                assert_eq!(
                    parts.remove(since).is_some(),
                    with_the_team,
                    "{name}: {since}"
                );
            }
        }
        assert_eq!(now, without_places(stands.clone()), "{name}");
        // Each file it read is the file that stands in the repository.
        for (part, read) in stands["read"].as_object().unwrap() {
            if read.is_null() {
                continue;
            }
            let of = read["results"].as_str().unwrap();
            let run = ["f-needle3", "g-router", "g-specialists", "g-team"]
                .into_iter()
                .find(|run| of.ends_with(&format!("{run}/out/results.json")))
                .unwrap_or_else(|| panic!("{name}: {part} was read from {of}"));
            let file = needles().join(run).join("out/results.json");
            assert_eq!(
                read["sha256"],
                graphreact_lab::file_digest(&file).unwrap(),
                "{name}: {part}"
            );
        }
        stands
    });
    let [scored, credit, what_if] = stands;

    // The third file says everything the second says, and two things
    // more. The places the records were read from are of each file's
    // own folder.
    let said_again = without_places(what_if.clone());
    for (part, said) in without_places(credit.clone()).as_object().unwrap() {
        if part != "rule" {
            assert_eq!(&said_again[part], said, "{part}");
        }
    }
    assert_eq!(
        what_if.as_object().unwrap().len(),
        credit.as_object().unwrap().len() + SAID_SINCE_RULE_1.len()
    );
    for since in SAID_SINCE_RULE_1 {
        assert!(
            what_if[since].is_object() && credit.get(since).is_none(),
            "{since}"
        );
    }

    // The prediction was written from the router and run F alone, and
    // the second file says it again to the letter.
    assert_eq!(
        (&scored["read"]["table"], &scored["read"]["team"]),
        (&Value::Null, &Value::Null)
    );
    assert_eq!(scored["read"].as_object().unwrap().len(), 5);
    assert!(credit["read"]
        .as_object()
        .unwrap()
        .values()
        .all(Value::is_object));
    assert_eq!(
        credit["predicted_from_two_numbers"],
        scored["predicted_from_two_numbers"]
    );
    let predicted = &scored["predicted_from_two_numbers"][0];
    assert_eq!(
        (
            &predicted["the_router_is_right_on"],
            &predicted["the_specialists_pass_with_the_right_list"],
            &predicted["predicted_passes"]["exactly"],
        ),
        (&json!(82), &json!(207), &json!("2829/50"))
    );
    assert_eq!(scored.get("blame"), None);

    // The real figure beside it, and what stands round it.
    let passes = |structure: &str| credit["structures"][structure]["passes"]["exactly"].clone();
    assert_eq!(passes("the_real_team"), "104");
    assert_eq!(passes("no_call_ever"), "60");
    assert_eq!(passes("a_random_router"), "74");
    assert_eq!(passes("one_needle_with_all_60"), "169");
    assert_eq!(passes("a_perfect_router_by_domain"), "207");
    assert_eq!(passes("a_perfect_router_by_service"), "229");
    assert_eq!(
        credit["structures"]["the_real_team"]["interval"],
        json!([88.0, 120.0])
    );

    // The headline: the team against one Needle with all 60.
    let headline = &credit["the_team_against_one_needle_with_all_60"];
    assert_eq!(headline["difference"]["exactly"], "-65");
    assert_eq!(headline["interval"], json!([-89.0, -41.0]));
    assert_eq!(
        (
            &headline["both_pass"],
            &headline["only_the_first_passes"],
            &headline["only_the_second_passes"],
            &headline["neither_passes"],
        ),
        (&json!(58), &json!(46), &json!(111), &json!(85))
    );

    // The blame table by either key: five rows that are the 300 tasks,
    // of which the first and the fourth are the team's 104.
    let rows = &credit["blame"]["either"]["rows"];
    let row = |name: &str| rows[name]["tasks"].as_u64().unwrap();
    assert_eq!(
        [
            row("routed_right_and_passed"),
            row("routed_right_and_the_specialist_was_wrong_with_the_right_list"),
            row("routed_wrong_and_the_router_alone_lost_it"),
            row("routed_wrong_and_lost_either_way"),
            row("routed_wrong_and_passed_all_the_same"),
        ],
        [60, 22, 120, 54, 44]
    );
    assert_eq!(rows.as_object().unwrap().len(), 5);
    // The 36 cells the team asked were taken as failed by the reasoning
    // of point 337, and each did fail.
    assert_eq!(
        credit["the_specialists_table"]["by_where_a_cell_is_known_from"]["asked_by_the_team"],
        json!({ "cells": 36, "pass": 0 })
    );

    // The two teams that were not run. Each figure the record states
    // is the file's.
    let four = |less: &Value| {
        [
            "both_pass",
            "only_the_first_passes",
            "only_the_second_passes",
            "neither_passes",
        ]
        .map(|part| less[part].as_u64().unwrap())
    };
    let rows_of = |blame: &Value| {
        [
            "routed_right_and_passed",
            "routed_wrong_and_passed_all_the_same",
            "routed_right_and_the_specialist_was_wrong_with_the_right_list",
            "routed_wrong_and_the_router_alone_lost_it",
            "routed_wrong_and_lost_either_way",
        ]
        .map(|row| blame["rows"][row]["tasks"].as_u64().unwrap())
    };
    let by_kind = |passes: &Value| {
        [
            "direct",
            "other_words",
            "indirect",
            "unserved_in_domain",
            "unserved_outside",
        ]
        .map(|kind| passes["by_kind"][kind]["passes"]["exactly"].clone())
    };
    let not_run = &what_if["teams_that_were_not_run"];

    // One Needle with all 60 as the router: 190.
    let with_one = &not_run["a_team_whose_router_is_one_needle_with_all_60"];
    assert_eq!(with_one["passes"]["passes"]["exactly"], "190");
    assert_eq!(with_one["passes"]["interval"], json!([174.0, 206.0]));
    assert_eq!(by_kind(&with_one["passes"]), ["98", "37", "16", "16", "23"]);
    assert_eq!(
        with_one["routes_given"],
        json!({
            "home": 37, "phone": 34, "calendar": 23, "messages": 51, "media": 50, "clock": 48,
            "none": 57, "no_route_nothing_made": 0, "no_route_withheld": 0,
            "more_than_one": 0, "not_read": 0,
        })
    );
    let less_one = &with_one["less_one_needle_with_all_60"];
    assert_eq!(less_one["difference"]["exactly"], "21");
    assert_eq!(less_one["interval"], json!([7.0, 35.0]));
    assert_eq!(four(less_one), [155, 35, 14, 96]);
    let less_real = &with_one["less_the_real_team"];
    assert_eq!(less_real["difference"]["exactly"], "86");
    assert_eq!(less_real["interval"], json!([66.0, 106.0]));
    assert_eq!(four(less_real), [83, 107, 21, 89]);
    assert_eq!(rows_of(&with_one["blame"]["either"]), [175, 15, 55, 21, 34]);
    assert_eq!(
        rows_of(&with_one["blame"]["by_domain"]),
        [165, 25, 55, 20, 35]
    );
    assert_eq!(
        rows_of(&with_one["blame"]["by_service"]),
        [173, 17, 37, 39, 34]
    );
    // Seventeen of its 300 rest on a cell that nobody asked.
    assert_eq!(
        with_one["by_where_what_the_specialist_does_is_known_from"],
        json!({
            "on_record_with_its_own_list": { "tasks": 211, "pass": 155 },
            "asked_in_the_table": { "tasks": 15, "pass": 13 },
            "taken_as_failed_without_asking": { "tasks": 17, "pass": 0 },
            "no_specialist_asked": { "tasks": 57, "pass": 22 },
        })
    );
    let router = &with_one["blame"]["either"]["by_node"][0];
    assert_eq!(
        (
            &router["node"],
            &router["success"],
            &router["blamed_alone"],
            &router["blamed_with_another"]
        ),
        (&json!("router"), &json!(175), &json!(21), &json!(34))
    );

    // The real router with perfect specialists: 128, which is 24 more
    // than the real team and no task less.
    let perfect = &not_run["the_real_router_with_perfect_specialists"];
    assert_eq!(perfect["passes"]["passes"]["exactly"], "128");
    assert_eq!(perfect["passes"]["interval"], json!([111.0, 145.0]));
    assert_eq!(by_kind(&perfect["passes"]), ["36", "16", "16", "36", "24"]);
    assert_eq!(
        perfect["routes_given"],
        credit["the_router"]["routes_given"]
    );
    let less_one = &perfect["less_one_needle_with_all_60"];
    assert_eq!(less_one["difference"]["exactly"], "-41");
    assert_eq!(less_one["interval"], json!([-66.0, -16.0]));
    assert_eq!(four(less_one), [64, 64, 105, 67]);
    let less_real = &perfect["less_the_real_team"];
    assert_eq!(less_real["difference"]["exactly"], "24");
    assert_eq!(less_real["interval"], json!([15.0, 34.0]));
    assert_eq!(four(less_real), [104, 24, 0, 172]);
    for key in ["either", "by_domain", "by_service"] {
        let rows = rows_of(&perfect["blame"][key]);
        assert_eq!((rows[2], rows[3], rows[4]), (0, 172, 0), "{key}");
    }
    assert_eq!(rows_of(&perfect["blame"]["either"]), [82, 46, 0, 172, 0]);
    // The 24 are the 22 that the specialists alone lost, and two that
    // a wrong route would have gained.
    assert_eq!(
        perfect["by_where_what_the_specialist_does_is_known_from"],
        json!({
            "a_perfect_specialist": { "tasks": 24, "pass": 24 },
            "asked_by_the_team": { "tasks": 36, "pass": 0 },
            "asked_in_the_table": { "tasks": 8, "pass": 8 },
            "no_specialist_asked": { "tasks": 178, "pass": 42 },
            "on_record_with_its_own_list": { "tasks": 54, "pass": 54 },
        })
    );

    // The one less the other, and the one figure that was not asked
    // for.
    let less = &not_run["the_first_less_the_second"];
    assert_eq!(less["difference"]["exactly"], "62");
    assert_eq!(less["interval"], json!([39.0, 85.0]));
    assert_eq!(four(less), [86, 104, 42, 68]);
    let both = &not_run["not_asked_for"]["one_needle_as_the_router_with_perfect_specialists"];
    assert_eq!(both["passes"]["passes"]["exactly"], "248");
    let more = &both["less_a_team_whose_router_is_one_needle_with_all_60"];
    assert_eq!(more["difference"]["exactly"], "58");
    assert_eq!(more["interval"], json!([45.0, 72.0]));

    // What each structure costs.
    let cost = &what_if["cost"];
    let calls = |structure: &str| {
        (
            cost[structure]["calls"].as_u64().unwrap(),
            cost[structure]["calls_a_task"]["exactly"]
                .as_str()
                .unwrap()
                .to_owned(),
        )
    };
    let on_record = |structure: &str| {
        ["engine_ms", "ms_with_the_container", "prefix_tokens"]
            .map(|part| cost[structure][part]["on_record"].as_u64().unwrap())
    };
    assert_eq!(calls("one_needle_with_all_60"), (300, "1".to_owned()));
    assert_eq!(calls("the_real_team"), (422, "211/150".to_owned()));
    assert_eq!(
        calls("a_team_whose_router_is_one_needle_with_all_60"),
        (543, "181/100".to_owned())
    );
    assert_eq!(
        calls("the_real_router_with_perfect_specialists"),
        calls("the_real_team")
    );
    assert_eq!(
        on_record("one_needle_with_all_60"),
        [2_023_313, 2_168_823, 778_500]
    );
    assert_eq!(on_record("the_real_team"), [2_327_844, 2_674_943, 194_271]);
    assert_eq!(
        on_record("a_team_whose_router_is_one_needle_with_all_60"),
        [2_315_121, 2_559_552, 876_700]
    );
    let with_one = &cost["a_team_whose_router_is_one_needle_with_all_60"];
    assert_eq!(
        (
            &with_one["calls_with_no_cost_on_record"],
            &with_one["tasks_whose_every_call_has_a_cost_on_record"],
            &cost["the_real_team"]["calls_with_no_cost_on_record"],
            &cost["one_call_by_the_mean"]["of_a_specialist"]["calls_with_a_cost_on_record"],
        ),
        (&json!(17), &json!(283), &json!(0), &json!(637))
    );
}
