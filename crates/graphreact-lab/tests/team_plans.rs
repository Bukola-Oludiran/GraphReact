//! The plans of the team of Needles, as they stand in
//! `experiments/needles`: what each states is held to the design Bukola
//! accepted on 7 December, and to the rulings of that day.
//!
//! No model is called, no container is run, no store is opened, and no
//! file that was fetched is read. A plan here is read as its runner
//! reads it, and no more is done with it.

use std::path::{Path, PathBuf};

use graphreact_lab::calls::{CallsPlan, TasksSpec};
use graphreact_lab::team::{at_arm, cell, team_arms, Cell, ROUTER_ARM};
use graphreact_lab::teamcredit::TeamCreditPlan;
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
}
