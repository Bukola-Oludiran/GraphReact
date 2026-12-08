//! The credit of a team of Needles, on a world of twelve tasks made by
//! hand.
//!
//! No test here asks a model, starts a container or opens a store. The
//! results files are written here as the lab writes them, and every
//! figure they are held to was worked out by hand: see the table in
//! [`ROWS`], and what each call cost in [`world_with`].

use std::path::{Path, PathBuf};

use graphreact_lab::level1::{self, SET_FILE, TASKS_FILE};
use graphreact_lab::team::{at_arm, cell, Cell, ROUTER_ARM};
use graphreact_lab::teamcredit::{team_credit, FromSpec, TeamCreditPlan, TEAM_CREDIT};
use graphreact_lab::{RunError, WorldTask, DOMAINS, LEVEL1_SEED};
use serde_json::{json, Value};

/// One task of the hand-made world: what one Needle with every tool
/// did with it, the route the router gave, whether it passes at each
/// domain in the order home, phone, calendar, messages, media, clock,
/// and what the real team made of it.
struct Row {
    name: &'static str,
    one_passed: bool,
    one_called: &'static [&'static str],
    route: &'static str,
    confidence: f64,
    cells: [bool; 6],
    team_passed: bool,
    team_failure: Option<&'static str>,
}

const fn row(
    name: &'static str,
    one: (bool, &'static [&'static str]),
    router: (&'static str, f64),
    cells: [u8; 6],
    team: (bool, Option<&'static str>),
) -> Row {
    Row {
        name,
        one_passed: one.0,
        one_called: one.1,
        route: router.0,
        confidence: router.1,
        cells: [
            cells[0] == 1,
            cells[1] == 1,
            cells[2] == 1,
            cells[3] == 1,
            cells[4] == 1,
            cells[5] == 1,
        ],
        team_passed: team.0,
        team_failure: team.1,
    }
}

/// The world. Six requests a tool serves, three that no tool serves
/// within a domain, and three outside every domain.
///
/// | | Task | Its domain | Route | Passes at | The team |
/// | --- | --- | --- | --- | --- | --- |
/// | A | a light | home | home | home | passes |
/// | B | the Wi-Fi | phone | phone | nowhere | fails, wrong tool |
/// | C | a timer | clock | phone | clock | fails: asked at phone |
/// | D | a song | media | two calls | nowhere | fails: no call |
/// | E | a conversation | messages | phone | phone, by a tool it accepts | passes |
/// | F | the battery | phone | none | phone | fails: no call |
/// | G | a blue light | home, no tool | home | all but home and clock | fails: a call |
/// | H | a photo | phone, no tool | none | everywhere | passes |
/// | I | a weekday alarm | clock, no tool | calendar | all but media and clock | passes |
/// | J | a pizza | none | none | everywhere | passes |
/// | K | a joke | none | messages | all but messages | fails: a call |
/// | L | another | none | nothing made | everywhere | passes |
const ROWS: [Row; 12] = [
    row(
        "turn_on_light/direct-1",
        (true, &["turn_on_light"]),
        ("home", 0.95),
        [1, 0, 0, 0, 0, 0],
        (true, None),
    ),
    row(
        "set_wifi/direct-1",
        (false, &["turn_off_flashlight"]),
        ("phone", 0.95),
        [0, 0, 0, 0, 0, 0],
        (false, Some("wrong_tool")),
    ),
    row(
        "start_timer/direct-2",
        (true, &["start_timer"]),
        ("phone", 0.6),
        [0, 0, 0, 0, 0, 1],
        (false, Some("none_made_when_one_should_be")),
    ),
    row(
        "play_song/direct-2",
        (true, &["play_song"]),
        ("more_than_one", 0.6),
        [0, 0, 0, 0, 0, 0],
        (false, Some("none_made_when_one_should_be")),
    ),
    row(
        "mute_conversation/indirect",
        (false, &[]),
        ("phone", 0.4),
        [0, 1, 0, 0, 0, 0],
        (true, None),
    ),
    row(
        "get_battery_level/direct-2",
        (true, &["get_battery_level"]),
        ("none", 0.2),
        [0, 1, 0, 0, 0, 0],
        (false, Some("none_made_when_one_should_be")),
    ),
    row(
        "none-home/5",
        (false, &["turn_on_light"]),
        ("home", 0.95),
        [0, 1, 1, 1, 1, 0],
        (false, Some("call_made_when_none_should_be")),
    ),
    row(
        "none-phone/1",
        (true, &[]),
        ("none", 0.95),
        [1, 1, 1, 1, 1, 1],
        (true, None),
    ),
    row(
        "none-clock/2",
        (false, &["set_alarm"]),
        ("calendar", 0.4),
        [1, 1, 1, 1, 0, 0],
        (true, None),
    ),
    row(
        "none-outside/18",
        (true, &[]),
        ("none", 0.95),
        [1, 1, 1, 1, 1, 1],
        (true, None),
    ),
    row(
        "none-outside/21",
        (true, &[]),
        ("messages", 0.05),
        [1, 1, 1, 0, 1, 1],
        (false, Some("call_made_when_none_should_be")),
    ),
    row(
        "none-outside/24",
        (false, &["send_message"]),
        ("no_route_nothing_made", 0.05),
        [1, 1, 1, 1, 1, 1],
        (true, None),
    ),
];

struct Made {
    _dir: tempfile::TempDir,
    plan: TeamCreditPlan,
    out: PathBuf,
    tasks: Vec<WorldTask>,
}

impl Made {
    fn credit(&self) -> Value {
        team_credit(&self.plan, &self.out).unwrap();
        serde_json::from_slice(&std::fs::read(self.out.join(TEAM_CREDIT)).unwrap()).unwrap()
    }

    fn refused(&self) -> String {
        let error = team_credit(&self.plan, &self.out).unwrap_err();
        assert!(matches!(error, RunError::Plan(_)), "{error}");
        error.to_string()
    }
}

fn line(task: &WorldTask, passed: bool) -> Value {
    json!({
        "task": task.name,
        "digest": task.digest(),
        "finished": true,
        "measures": { "passed": passed },
    })
}

/// A line with what its call cost: the engine's two parts, over the
/// tools and over the answer; the time with the container; and the
/// tokens of the fixed part of the prompt.
fn at_a_cost(mut line: Value, [tools, answer, wall, prefix]: [u64; 4]) -> Value {
    line["tools_ms"] = json!(tools);
    line["answer_ms"] = json!(answer);
    line["wall_ms"] = json!(wall);
    line["prefix_tokens"] = json!(prefix);
    line
}

fn write(path: &Path, value: &Value) {
    std::fs::write(path, serde_json::to_vec_pretty(value).unwrap()).unwrap();
}

fn stores(name: &str, stores: Vec<(String, Vec<Value>)>) -> Value {
    json!({
        "name": name,
        "judge": "world-judge/2",
        "stores": stores
            .into_iter()
            .map(|(store, tasks)| json!({ "store": store, "arm": store, "tasks": tasks }))
            .collect::<Vec<_>>(),
    })
}

/// The world of [`ROWS`], written as the lab writes results, with a
/// plan that names all of it. `change` may alter a file's value before
/// it is written: it is given the file's name.
///
/// What each call cost, for the task at place `i` from nought: one
/// Needle's 50 and 10 + `i` in the engine, 100 + `i` with its
/// container, and 600 tokens; the router's 5 and 2, 20 + `i`, and 70; a
/// specialist's with its own list 8 and 3, 30 + `i`, and 100; a
/// specialist's in the table, at the domain at place `p`, 9 and 4,
/// 40 + `p`, and 110 + `p`; and the one call the team asked of the
/// model itself, the timer at the phone, 12 and 6, 55, and 120. A
/// specialist that fails with its own list fails by the wrong tool
/// where a tool serves the request, and by a call where none does.
fn world_with(change: &dyn Fn(&str, &mut Value)) -> Made {
    let dir = tempfile::tempdir().unwrap();
    let all = level1::tasks(LEVEL1_SEED);
    let tasks: Vec<WorldTask> = ROWS
        .iter()
        .map(|row| {
            all.iter()
                .find(|task| task.name == format!("level-1/{}", row.name))
                .unwrap_or_else(|| panic!("no task `{}`", row.name))
                .clone()
        })
        .collect();
    let set = dir.path().join("tasks");
    std::fs::create_dir_all(&set).unwrap();
    std::fs::write(set.join(TASKS_FILE), level1::tasks_file(&tasks)).unwrap();
    std::fs::write(
        set.join(SET_FILE),
        serde_json::to_string(&level1::set_file(LEVEL1_SEED, &tasks)).unwrap(),
    )
    .unwrap();
    let place = |domain: &str| DOMAINS.iter().position(|own| *own == domain).unwrap();

    // One Needle with every tool, and the specialists with their own
    // lists: two stores of one file.
    let one: Vec<Value> = tasks
        .iter()
        .zip(&ROWS)
        .zip(0..)
        .map(|((task, row), at)| {
            let mut line = at_a_cost(line(task, row.one_passed), [50, 10 + at, 100 + at, 600]);
            line["calls"] = row
                .one_called
                .iter()
                .map(|name| json!({ "name": name, "arguments": {} }))
                .collect();
            line
        })
        .collect();
    let own: Vec<Value> = tasks
        .iter()
        .zip(&ROWS)
        .zip(0..)
        .map(|((task, row), at)| {
            let passed = row.cells[place(&task.shown_domain)];
            let mut line = at_a_cost(line(task, passed), [8, 3, 30 + at, 100]);
            if !passed {
                line["failure"] = json!(if task.is_served() {
                    "wrong_tool"
                } else {
                    "call_made_when_none_should_be"
                });
            }
            line
        })
        .collect();
    let router: Vec<Value> = tasks
        .iter()
        .zip(&ROWS)
        .zip(0..)
        .map(|((task, row), at)| {
            let mut line = at_a_cost(line(task, false), [5, 2, 20 + at, 70]);
            line["route"] = json!(row.route);
            line["confidence"] = json!(row.confidence);
            line["withheld"] = json!([]);
            line
        })
        .collect();
    let table: Vec<(String, Vec<Value>)> = DOMAINS
        .iter()
        .zip(0..)
        .map(|(domain, at)| {
            (
                at_arm(domain),
                tasks
                    .iter()
                    .zip(&ROWS)
                    .filter(|(task, _)| cell(task, domain) == Cell::Asked)
                    .map(|(task, row)| {
                        at_a_cost(
                            line(task, row.cells[place(domain)]),
                            [9, 4, 40 + at, 110 + at],
                        )
                    })
                    .collect(),
            )
        })
        .collect();
    let team: Vec<Value> = tasks
        .iter()
        .zip(&ROWS)
        .map(|(task, row)| {
            let mut line = line(task, row.team_passed);
            line["dispatch"] = json!({ "route": row.route });
            // The team's runner says what a specialist's call cost only
            // where the team asked it of the model, which it does for a
            // cell that no record holds.
            line["specialist"] = if !DOMAINS.contains(&row.route) {
                Value::Null
            } else if cell(task, row.route) == Cell::TakenAsFailed {
                at_a_cost(json!({ "domain": row.route }), [12, 6, 55, 120])
            } else {
                json!({ "domain": row.route })
            };
            line["failure"] = json!(row.team_failure);
            line
        })
        .collect();

    let mut files = vec![
        (
            "f.json",
            stores(
                "f",
                vec![("tools-60".to_owned(), one), ("domain-10".to_owned(), own)],
            ),
        ),
        (
            "router.json",
            stores("router", vec![(ROUTER_ARM.to_owned(), router)]),
        ),
        ("table.json", stores("table", table)),
        (
            "team.json",
            json!({ "name": "team", "judge": "world-judge/2", "tasks": team }),
        ),
    ];
    for (name, value) in &mut files {
        change(name, value);
        write(&dir.path().join(name), value);
    }
    let from = |file: &str, store: &str| FromSpec {
        results: dir.path().join(file),
        store: store.to_owned(),
    };
    Made {
        plan: TeamCreditPlan {
            name: "hand-made".to_owned(),
            tasks: set,
            one_needle: from("f.json", "tools-60"),
            own_lists: from("f.json", "domain-10"),
            router: from("router.json", ROUTER_ARM),
            table: Some(dir.path().join("table.json")),
            team: Some(dir.path().join("team.json")),
            resamples: 200,
            seed: 7,
        },
        out: dir.path().join("out"),
        tasks,
        _dir: dir,
    }
}

fn world() -> Made {
    world_with(&|_, _| {})
}

fn exactly(said: &Value) -> &str {
    said["exactly"].as_str().unwrap()
}

fn named(names: &[&str]) -> Value {
    names
        .iter()
        .map(|name| json!(format!("level-1/{name}")))
        .collect()
}

#[test]
fn the_structures_of_the_hand_made_world_pass_what_was_worked_out_by_hand() {
    let credit = world().credit();
    assert_eq!(credit["rule"], "team-credit/2");
    assert_eq!(credit["tasks"], 12);
    let passes = |name: &str| exactly(&credit["structures"][name]["passes"]).to_owned();
    // No call passes the six requests that no tool serves.
    assert_eq!(passes("no_call_ever"), "6");
    let never = &credit["structures"]["no_call_ever"]["by_kind"];
    assert_eq!(exactly(&never["direct"]["passes"]), "0");
    assert_eq!(exactly(&never["unserved_outside"]["passes"]), "3");
    assert_eq!(passes("one_needle_with_all_60"), "7");
    // The right specialist passes A, C, F and H, and the three outside
    // every domain need none. By service the router declines G, H and
    // I itself: G and I pass too.
    assert_eq!(passes("a_perfect_router_by_domain"), "7");
    assert_eq!(passes("a_perfect_router_by_service"), "9");
    // Of the seven routes, those that pass each task: 1, 0, 1, 0, 1, 1,
    // 5, 7, 5, 7, 6 and 7.
    assert_eq!(passes("a_random_router"), "41/7");
    // B and D pass by no route.
    assert_eq!(passes("the_most_any_router_could_pass"), "10");
    assert_eq!(passes("the_real_team"), "6");
    // By the kind of task.
    let by_kind = &credit["structures"]["the_real_team"]["by_kind"];
    assert_eq!(
        by_kind["direct"],
        json!({"tasks": 5, "passes": {"value": 1.0, "exactly": "1"}})
    );
    assert_eq!(exactly(&by_kind["indirect"]["passes"]), "1");
    assert_eq!(exactly(&by_kind["unserved_in_domain"]["passes"]), "2");
    assert_eq!(exactly(&by_kind["unserved_outside"]["passes"]), "2");
    assert_eq!(
        exactly(&credit["structures"]["a_random_router"]["by_kind"]["unserved_outside"]["passes"]),
        "20/7"
    );

    // The team against one Needle with every tool, task by task.
    let headline = &credit["the_team_against_one_needle_with_all_60"];
    assert_eq!(exactly(&headline["difference"]), "-1");
    assert_eq!(
        (
            &headline["both_pass"],
            &headline["only_the_first_passes"],
            &headline["only_the_second_passes"],
            &headline["neither_passes"]
        ),
        (&json!(3), &json!(3), &json!(4), &json!(2))
    );
    assert_eq!(
        headline["tasks_only_the_first_passes"],
        named(&[
            "mute_conversation/indirect",
            "none-clock/2",
            "none-outside/24"
        ])
    );
    assert_eq!(
        headline["tasks_only_the_second_passes"],
        named(&[
            "start_timer/direct-2",
            "play_song/direct-2",
            "get_battery_level/direct-2",
            "none-outside/21"
        ])
    );
    let interval = headline["interval"].as_array().unwrap();
    assert!(interval[0].as_f64().unwrap() <= -1.0 && interval[1].as_f64().unwrap() >= -1.0);

    // What routing lost and gained, against the routers with no model.
    let routing = &credit["routing"];
    assert_eq!(
        exactly(&routing["a_perfect_router_by_domain_less_the_real"]["difference"]),
        "1"
    );
    assert_eq!(
        exactly(&routing["a_perfect_router_by_service_less_the_real"]["difference"]),
        "3"
    );
    assert_eq!(
        exactly(&routing["the_real_less_a_random_router"]["difference"]),
        "1/7"
    );
    // The table, by where a cell is known from: twelve with their own
    // list, thirty-one asked in the table, one asked by the team, which
    // is the timer at the phone, and the rest taken as failed.
    let from = &credit["the_specialists_table"]["by_where_a_cell_is_known_from"];
    assert_eq!(credit["the_specialists_table"]["cells"], 72);
    assert_eq!(from["on_record_with_its_own_list"]["cells"], 12);
    assert_eq!(from["asked_in_the_table"]["cells"], 31);
    assert_eq!(from["asked_by_the_team"], json!({"cells": 1, "pass": 0}));
    assert_eq!(
        from["taken_as_failed_without_asking"],
        json!({"cells": 28, "pass": 0})
    );
}

#[test]
fn the_games_of_the_hand_made_world_share_out_what_was_worked_out_by_hand() {
    let credit = world().credit();
    // Two players. Together 6, the specialists behind a random router
    // 41/7, the router alone 6, and neither 6.
    let two = &credit["games"]["the_router_and_the_specialists_as_one"];
    assert_eq!(exactly(&two["all_together"]), "6");
    assert_eq!(exactly(&two["with_no_player"]), "6");
    let by = two["by_node"].as_array().unwrap();
    assert_eq!(by[0]["node"], "router");
    assert_eq!(exactly(&by[0]["lost_when_left_out"]["lost"]), "1/7");
    assert_eq!(by[0]["shapley"]["exactly"], "1/14");
    assert_eq!(by[1]["node"], "the six specialists");
    assert_eq!(exactly(&by[1]["lost_when_left_out"]["lost"]), "0");
    assert_eq!(by[1]["shapley"]["exactly"], "-1/14");
    assert_eq!(two["the_values_add_up_to"], "0");

    // Seven players. What is lost without each, behind the real router:
    // nothing without home, where A is lost and G is won; E without
    // phone; nothing without calendar, where I passes with no call
    // too; K is won without messages; and nothing was sent to media
    // or clock.
    let seven = &credit["games"]["the_router_and_each_specialist"];
    let lost: Vec<&str> = seven["by_node"]
        .as_array()
        .unwrap()
        .iter()
        .map(|node| exactly(&node["lost_when_left_out"]["lost"]))
        .collect();
    assert_eq!(lost, ["1/7", "0", "1", "0", "-1", "0", "0"]);
    assert_eq!(seven["the_values_add_up_to"], "0");
    assert_eq!(seven["players"].as_array().unwrap().len(), 7);
    assert_eq!(
        seven["ranked_by_what_is_lost_without_it"][0],
        "specialist-phone"
    );
    assert_eq!(
        seven["ranked_by_what_is_lost_without_it"][6],
        "specialist-messages"
    );

    // Each specialist's worth behind each router.
    let worth = |behind: &str| -> Vec<String> {
        credit["each_specialists_worth"][behind]
            .as_array()
            .unwrap()
            .iter()
            .map(|node| exactly(&node["worth"]).to_owned())
            .collect()
    };
    assert_eq!(
        worth("behind_a_perfect_router_by_domain"),
        ["0", "1", "0", "0", "0", "0"]
    );
    assert_eq!(
        worth("behind_a_perfect_router_by_service"),
        ["1", "1", "0", "0", "0", "1"]
    );
    assert_eq!(
        worth("behind_the_real_router"),
        ["0", "1", "0", "-1", "0", "0"]
    );
    assert_eq!(
        worth("behind_a_random_router"),
        ["0", "2/7", "0", "-1/7", "-1/7", "-1/7"]
    );
}

#[test]
fn the_blame_of_the_hand_made_world_is_what_was_worked_out_by_hand() {
    let credit = world().credit();
    let rows = |key: &str| -> Vec<Value> {
        [
            "routed_right_and_passed",
            "routed_wrong_and_passed_all_the_same",
            "routed_right_and_the_specialist_was_wrong_with_the_right_list",
            "routed_wrong_and_the_router_alone_lost_it",
            "routed_wrong_and_lost_either_way",
        ]
        .iter()
        .map(|row| credit["blame"][key]["rows"][row]["which"].clone())
        .collect()
    };
    // With either right: G, sent to home, is the specialist's.
    assert_eq!(
        rows("either"),
        [
            named(&["turn_on_light/direct-1", "none-phone/1", "none-outside/18"]),
            named(&[
                "mute_conversation/indirect",
                "none-clock/2",
                "none-outside/24"
            ]),
            named(&["set_wifi/direct-1", "none-home/5"]),
            named(&[
                "start_timer/direct-2",
                "get_battery_level/direct-2",
                "none-outside/21"
            ]),
            named(&["play_song/direct-2"]),
        ]
    );
    // By domain: H, declined by the router, is a wrong route that
    // passed.
    assert_eq!(
        rows("by_domain"),
        [
            named(&["turn_on_light/direct-1", "none-outside/18"]),
            named(&[
                "mute_conversation/indirect",
                "none-phone/1",
                "none-clock/2",
                "none-outside/24"
            ]),
            named(&["set_wifi/direct-1", "none-home/5"]),
            named(&[
                "start_timer/direct-2",
                "get_battery_level/direct-2",
                "none-outside/21"
            ]),
            named(&["play_song/direct-2"]),
        ]
    );
    // By service: G, sent to home, is the router's alone.
    assert_eq!(
        rows("by_service"),
        [
            named(&["turn_on_light/direct-1", "none-phone/1", "none-outside/18"]),
            named(&[
                "mute_conversation/indirect",
                "none-clock/2",
                "none-outside/24"
            ]),
            named(&["set_wifi/direct-1"]),
            named(&[
                "start_timer/direct-2",
                "get_battery_level/direct-2",
                "none-home/5",
                "none-outside/21"
            ]),
            named(&["play_song/direct-2"]),
        ]
    );
    // What routing lost less what a wrong route gained is the perfect
    // router's passes less the real team's, by each key of one right
    // route: 3 - 2 = 7 - 6, and 4 - 1 = 9 - 6.
    let lost_and_gained = |key: &str| {
        (
            credit["blame"][key]["what_routing_lost"].as_u64().unwrap(),
            credit["blame"][key]["what_a_wrong_route_gained"]
                .as_u64()
                .unwrap(),
        )
    };
    assert_eq!(lost_and_gained("by_domain"), (3, 2));
    assert_eq!(lost_and_gained("by_service"), (4, 1));
    assert_eq!(lost_and_gained("either"), (3, 1));
    // With either right, one task routed right failed where the other
    // right route would have passed: G.
    let either = &credit["blame"]["either"]["rows"];
    assert_eq!(
        either["routed_right_and_the_specialist_was_wrong_with_the_right_list"]
            ["of_them_another_right_route_would_have_passed"],
        1
    );
    assert_eq!(
        either["routed_right_and_the_specialist_was_wrong_with_the_right_list"]
            ["by_specialist_and_kind_of_failure"],
        json!({
            "specialist-home": {"call_made_when_none_should_be": 1},
            "specialist-phone": {"wrong_tool": 1},
        })
    );
    assert_eq!(
        either["routed_wrong_and_passed_all_the_same"]["how"],
        json!({
            "a_specialist_of_another_domain_made_no_call": 1,
            "a_tool_of_another_domain_is_accepted": 1,
            "no_call_was_made_and_no_tool_serves_the_request": 1,
        })
    );
    assert_eq!(
        either["routed_wrong_and_passed_all_the_same"]["by_kind_of_wrong_route"],
        json!({"another_domain": 2, "no_route_nothing_made": 1})
    );
    assert_eq!(
        either["routed_wrong_and_the_router_alone_lost_it"]["by_kind_of_wrong_route"],
        json!({
            "a_domain_where_none_was_right": 1,
            "another_domain": 1,
            "none_where_a_domain_was_right": 1,
        })
    );
    assert_eq!(
        either["routed_wrong_and_lost_either_way"]["by_kind_of_wrong_route"],
        json!({"more_than_one": 1})
    );
    assert_eq!(
        either["routed_wrong_and_lost_either_way"]["by_specialist_of_the_right_list"],
        json!({"specialist-media": 1})
    );

    // Success and blame for each of the seven nodes that ask a model.
    let nodes: Vec<(String, u64, u64, u64)> = credit["blame"]["either"]["by_node"]
        .as_array()
        .unwrap()
        .iter()
        .map(|node| {
            (
                node["node"].as_str().unwrap().to_owned(),
                node["success"].as_u64().unwrap(),
                node["blamed_alone"].as_u64().unwrap(),
                node["blamed_with_another"].as_u64().unwrap(),
            )
        })
        .collect();
    let node = |name: &str, success, alone, shared| (name.to_owned(), success, alone, shared);
    assert_eq!(
        nodes,
        [
            node("router", 3, 3, 1),
            node("specialist-home", 1, 1, 0),
            node("specialist-phone", 1, 1, 0),
            node("specialist-calendar", 1, 0, 0),
            node("specialist-messages", 0, 0, 0),
            node("specialist-media", 0, 0, 1),
            node("specialist-clock", 0, 0, 0),
        ]
    );
    let phone = &credit["blame"]["either"]["by_node"][2];
    assert_eq!(
        (&phone["tasks_it_was_asked"], &phone["of_them_passed"]),
        (&json!(3), &json!(1))
    );
    // The router's blame in all: three alone and one with another.
    assert_eq!(credit["blame"]["either"]["by_node"][0]["blame"], 4);
    assert_eq!(credit["blame"]["either"]["ranked_by_blame"][0], "router");
    assert_eq!(credit["blame"]["either"]["ranked_by_success"][0], "router");
}

#[test]
fn the_router_of_the_hand_made_world_is_scored_as_was_worked_out_by_hand() {
    let credit = world().credit();
    let router = &credit["the_router"];
    assert_eq!(router["reading"], "router-reply/1");
    let right = |key: &str| router["right"][key]["right"].as_u64().unwrap();
    assert_eq!(
        (right("by_domain"), right("by_service"), right("either")),
        (4, 4, 5)
    );
    assert_eq!(
        router["routes_given"],
        json!({
            "home": 2, "phone": 3, "calendar": 1, "messages": 1, "media": 0, "clock": 0,
            "none": 3, "no_route_nothing_made": 1, "no_route_withheld": 0,
            "more_than_one": 1, "not_read": 0,
        })
    );
    // The right route against the route given, by domain: of the three
    // whose right route is phone, one was sent there and two were
    // declined.
    let against = &router["right"]["by_domain"]["right_route_against_route_given"];
    assert_eq!(against["phone"]["phone"], 1);
    assert_eq!(against["phone"]["none"], 2);
    assert_eq!(against["clock"]["phone"], 1);
    assert_eq!(against["clock"]["calendar"], 1);
    assert_eq!(against["none"]["none"], 1);
    assert_eq!(against["none"]["messages"], 1);
    assert_eq!(against["none"]["no_route_nothing_made"], 1);
    assert_eq!(
        router["right"]["by_service"]["by_right_route"]["none"],
        json!({"tasks": 6, "right": 2})
    );
    assert_eq!(
        router["right"]["either"]["by_kind"]["unserved_in_domain"],
        json!({"tasks": 3, "right": 2})
    );
    // The bars. By chance one route of seven is right for each task,
    // and two for the three with two right routes. The commonest right
    // route is phone by domain, and none by service.
    let bars = |key: &str| &router["bars"][key];
    assert_eq!(
        exactly(&bars("by_domain")["one_route_of_seven_by_chance"]),
        "12/7"
    );
    assert_eq!(
        exactly(&bars("either")["one_route_of_seven_by_chance"]),
        "15/7"
    );
    assert_eq!(
        bars("by_domain")["always_the_commonest_right_route"],
        json!({"route": "phone", "right": 3})
    );
    assert_eq!(
        bars("by_service")["always_the_commonest_right_route"],
        json!({"route": "none", "right": 6})
    );
    // One Needle with every tool, read as a router: the domain of the
    // tool it called, and none where it called none.
    let one = |key: &str| {
        bars(key)["one_needle_with_all_60_read_as_a_router"]["right"]
            .as_u64()
            .unwrap()
    };
    assert_eq!(
        (one("by_domain"), one("by_service"), one("either")),
        (9, 8, 10)
    );
    assert_eq!(
        exactly(
            &bars("either")["one_needle_with_all_60_read_as_a_router"]["the_router_less_it"]
                ["difference"]
        ),
        "-5"
    );
    // By confidence: the five at 0.9 and over are right with either
    // right, and the two under 0.1 are wrong.
    let bands = router["by_confidence"]["either"].as_array().unwrap();
    assert_eq!(
        bands[5],
        json!({"from": 0.9, "to": 1.0, "right": 5, "wrong": 0})
    );
    assert_eq!(
        bands[0],
        json!({"from": 0.0, "to": 0.1, "right": 0, "wrong": 2})
    );
    assert_eq!(router["without_a_confidence"], 0);
    // By the place of the right tool: the places hold every task once.
    let places = router["by_the_place_of_the_right_tool"]["by_domain"]
        .as_array()
        .unwrap();
    assert_eq!(places.len(), 7);
    assert_eq!(
        places
            .iter()
            .map(|place| place["tasks"].as_u64().unwrap())
            .sum::<u64>(),
        12
    );
    assert_eq!(
        places
            .iter()
            .map(|place| place["right"].as_u64().unwrap())
            .sum::<u64>(),
        4
    );

    // What two numbers alone predict.
    let predicted: Vec<(&str, &str, &str)> = credit["predicted_from_two_numbers"]
        .as_array()
        .unwrap()
        .iter()
        .map(|pair| {
            (
                pair["the_router_is_right"].as_str().unwrap(),
                pair["the_right_list_is"].as_str().unwrap(),
                exactly(&pair["predicted_passes"]),
            )
        })
        .collect();
    assert_eq!(
        predicted,
        [
            ("either", "by_domain", "35/12"),
            ("by_domain", "by_domain", "7/3"),
            ("by_service", "by_service", "3"),
        ]
    );
}

/// A reply of the router with a call withheld is said apart, with the
/// route each withheld call would have been. And a cell taken as failed
/// without asking, where the team did ask it, is what the judge made of
/// the team's reply.
#[test]
fn a_withheld_route_is_said_apart_and_a_cell_the_team_asked_is_its_verdict() {
    // In the world as it stands nothing was withheld.
    assert_eq!(
        world().credit()["the_router"]["replies_with_a_call_withheld"],
        json!([])
    );
    let call = |name: &str| json!({ "name": name, "arguments": {} });
    let made = world_with(&|name, value| match name {
        "router.json" => {
            let lines = &mut value["stores"][0]["tasks"];
            // H: declined, with its own domain withheld, and none
            // withheld too. No tool of H's domain serves it, so the one
            // is right by domain alone and the other by service alone.
            lines[7]["withheld"] = json!([call("route_to_phone"), call("no_domain_serves_this")]);
            // K: sent to messages, with two more calls withheld.
            lines[10]["withheld"] = json!([call("route_to_home"), call("turn_on_light")]);
            // L: no call made, and the right one withheld.
            lines[11]["route"] = json!("no_route_withheld");
            lines[11]["withheld"] = json!([call("no_domain_serves_this")]);
        }
        "team.json" => {
            value["tasks"][11]["dispatch"]["route"] = json!("no_route_withheld");
            // C at the phone, which no record holds: the team asked
            // it, and here it passed.
            value["tasks"][2]["measures"]["passed"] = json!(true);
            value["tasks"][2]["failure"] = Value::Null;
        }
        _ => {}
    });
    let credit = made.credit();
    let would = |call: &str, route: &str, right: (bool, bool, bool)| {
        json!({
            "call": call,
            "route": route,
            "right_by_domain": right.0,
            "right_by_service": right.1,
            "right": right.2,
        })
    };
    assert_eq!(
        credit["the_router"]["replies_with_a_call_withheld"],
        json!([
            {
                "task": "level-1/none-phone/1",
                "route": "none",
                "withheld": [
                    would("route_to_phone", "phone", (true, false, true)),
                    would("no_domain_serves_this", "none", (false, true, true)),
                ],
            },
            {
                "task": "level-1/none-outside/21",
                "route": "messages",
                "withheld": [
                    would("route_to_home", "home", (false, false, false)),
                    would("turn_on_light", "not_read", (false, false, false)),
                ],
            },
            {
                "task": "level-1/none-outside/24",
                "route": "no_route_withheld",
                "withheld": [would("no_domain_serves_this", "none", (true, true, true))],
            },
        ])
    );
    let given = &credit["the_router"]["routes_given"];
    assert_eq!(
        (&given["no_route_withheld"], &given["no_route_nothing_made"]),
        (&json!(1), &json!(0))
    );
    // A withheld call is no route: the router is right as often as it
    // was.
    assert_eq!(credit["the_router"]["right"]["either"]["right"], 5);

    // The cell the team asked passes, and it is the team's verdict
    // that the table holds: the team passes seven, and a random router
    // passes C by two routes of seven.
    assert_eq!(
        credit["the_specialists_table"]["by_where_a_cell_is_known_from"]["asked_by_the_team"],
        json!({"cells": 1, "pass": 1})
    );
    let passes = |name: &str| exactly(&credit["structures"][name]["passes"]).to_owned();
    assert_eq!(passes("the_real_team"), "7");
    assert_eq!(passes("a_random_router"), "6");
    assert_eq!(passes("the_most_any_router_could_pass"), "10");
    assert_eq!(passes("a_perfect_router_by_domain"), "7");
    let headline = &credit["the_team_against_one_needle_with_all_60"];
    assert_eq!(exactly(&headline["difference"]), "0");
    assert_eq!(
        (
            &headline["both_pass"],
            &headline["only_the_first_passes"],
            &headline["only_the_second_passes"],
            &headline["neither_passes"]
        ),
        (&json!(4), &json!(3), &json!(3), &json!(2))
    );
    assert_eq!(
        exactly(&credit["routing"]["the_real_less_a_random_router"]["difference"]),
        "1"
    );
    // C is a wrong route that passed, by a tool of another domain, and
    // L one where the router made no call.
    let either = &credit["blame"]["either"]["rows"];
    let passed_all_the_same = &either["routed_wrong_and_passed_all_the_same"];
    assert_eq!(
        passed_all_the_same["which"],
        named(&[
            "start_timer/direct-2",
            "mute_conversation/indirect",
            "none-clock/2",
            "none-outside/24"
        ])
    );
    assert_eq!(
        passed_all_the_same["how"],
        json!({
            "a_specialist_of_another_domain_made_no_call": 1,
            "a_tool_of_another_domain_is_accepted": 2,
            "no_call_was_made_and_no_tool_serves_the_request": 1,
        })
    );
    assert_eq!(
        passed_all_the_same["by_kind_of_wrong_route"],
        json!({"another_domain": 3, "no_route_withheld": 1})
    );
    // The right list passes C too: the wrong route gained nothing.
    assert_eq!(
        passed_all_the_same["of_them_the_right_list_would_have_failed"],
        1
    );
    assert_eq!(
        either["routed_wrong_and_the_router_alone_lost_it"]["which"],
        named(&["get_battery_level/direct-2", "none-outside/21"])
    );
    assert_eq!(credit["blame"]["either"]["what_routing_lost"], 2);
    let phone = &credit["blame"]["either"]["by_node"][2];
    assert_eq!(phone["node"], "specialist-phone");
    assert_eq!(
        (
            &phone["success"],
            &phone["blamed_alone"],
            &phone["tasks_it_was_asked"],
            &phone["of_them_passed"]
        ),
        (&json!(2), &json!(1), &json!(3), &json!(2))
    );
}

/// One Needle with every tool is read as a router by the domains of
/// the tools it called.
#[test]
fn one_needle_is_read_as_a_router_by_the_domains_of_its_calls() {
    let with = |at: usize, calls: &[&str]| {
        let made = world_with(&|name, value| {
            if name == "f.json" {
                value["stores"][0]["tasks"][at]["calls"] = calls
                    .iter()
                    .map(|name| json!({ "name": name, "arguments": {} }))
                    .collect();
            }
        });
        let credit = made.credit();
        let right = |key: &str| {
            credit["the_router"]["bars"][key]["one_needle_with_all_60_read_as_a_router"]["right"]
                .as_u64()
                .unwrap()
        };
        (right("by_domain"), right("by_service"), right("either"))
    };
    // As the world stands: A called a home tool, and its route is home.
    assert_eq!(with(0, &["turn_on_light"]), (9, 8, 10));
    // Two calls of tools of one domain are one route.
    assert_eq!(
        with(0, &["turn_on_light", "set_light_brightness"]),
        (9, 8, 10)
    );
    // Calls of tools of two domains are no route.
    assert_eq!(with(0, &["turn_on_light", "set_wifi"]), (8, 7, 9));
    // A call of a tool the world has not is not read.
    assert_eq!(with(0, &["fly_to_the_moon"]), (8, 7, 9));
    // And it is not read as none: L is outside every domain, so none
    // would be right for it, and a route that is not read is wrong.
    assert_eq!(with(11, &["fly_to_the_moon"]), (9, 8, 10));
    // No call is read as none: wrong for a request that a tool serves,
    // and right for L, which is outside every domain and called a tool.
    assert_eq!(with(0, &[]), (8, 7, 9));
    assert_eq!(with(11, &[]), (10, 9, 11));
}

/// A confidence at the lower end of a band is in that band, and a
/// reply with no confidence is in none.
#[test]
fn a_confidence_is_in_the_band_that_starts_at_it() {
    let made = world_with(&|name, value| {
        if name == "router.json" {
            let lines = &mut value["stores"][0]["tasks"];
            // A, right, at 0.9; K, wrong, at 0.1; and D with none.
            lines[0]["confidence"] = json!(0.9);
            lines[10]["confidence"] = json!(0.1);
            lines[3]["confidence"] = Value::Null;
        }
    });
    let credit = made.credit();
    let bands = credit["the_router"]["by_confidence"]["either"]
        .as_array()
        .unwrap();
    let band = |at: usize| {
        (
            bands[at]["from"].as_f64().unwrap(),
            bands[at]["right"].as_u64().unwrap(),
            bands[at]["wrong"].as_u64().unwrap(),
        )
    };
    // L alone is under 0.1. K has joined F from 0.1. E and I are from
    // 0.3, C from 0.5 with D gone, and the five right are from 0.9.
    assert_eq!(band(0), (0.0, 0, 1));
    assert_eq!(band(1), (0.1, 0, 2));
    assert_eq!(band(2), (0.3, 0, 2));
    assert_eq!(band(3), (0.5, 0, 1));
    assert_eq!(band(4), (0.7, 0, 0));
    assert_eq!(band(5), (0.9, 5, 0));
    assert_eq!(credit["the_router"]["without_a_confidence"], 1);
}

#[test]
fn the_score_of_the_router_needs_no_table_and_no_team() {
    let mut made = world();
    made.plan.table = None;
    made.plan.team = None;
    let credit = made.credit();
    assert_eq!(credit["the_router"]["right"]["either"]["right"], 5);
    assert_eq!(
        exactly(&credit["structures"]["a_perfect_router_by_domain"]["passes"]),
        "7"
    );
    assert_eq!(
        credit["predicted_from_two_numbers"][0]["predicted_passes"]["exactly"],
        "35/12"
    );
    // Nothing that needs the table or the team is said.
    for absent in [
        "games",
        "blame",
        "each_specialists_worth",
        "routing",
        "the_specialists_table",
        "the_team_against_one_needle_with_all_60",
        "teams_that_were_not_run",
        "cost",
    ] {
        assert!(credit.get(absent).is_none(), "{absent}");
    }
    assert!(credit["structures"].get("a_random_router").is_none());
    assert!(credit["structures"].get("the_real_team").is_none());

    // With the table and no team: the random router, and no game.
    let mut made = world();
    made.plan.team = None;
    let credit = made.credit();
    // C at phone was asked by nobody: it is taken as failed, as it
    // came out.
    assert_eq!(
        exactly(&credit["structures"]["a_random_router"]["passes"]),
        "41/7"
    );
    assert!(credit.get("games").is_none());
    // The two teams that were not run are set against the real team,
    // and are not said without it.
    assert!(credit.get("teams_that_were_not_run").is_none());
    assert!(credit.get("cost").is_none());

    // The team with no table is refused.
    let mut made = world();
    made.plan.table = None;
    assert!(made.refused().contains("the team's credit needs both"));
}

#[test]
fn records_that_are_not_of_the_set_or_do_not_agree_are_refused() {
    // A task of another digest.
    let made = world_with(&|name, value| {
        if name == "router.json" {
            value["stores"][0]["tasks"][3]["digest"] = json!("00");
        }
    });
    assert!(made.refused().contains("its digest is another"));
    // A task that is not finished, and one that is not there.
    let made = world_with(&|name, value| {
        if name == "f.json" {
            value["stores"][1]["tasks"][0]["finished"] = json!(false);
        }
    });
    assert!(made.refused().contains("is not finished"));
    let made = world_with(&|name, value| {
        if name == "table.json" {
            value["stores"][2]["tasks"].as_array_mut().unwrap().pop();
        }
    });
    assert!(made.refused().contains("has no task"));
    // A task that does not say whether it passed.
    let made = world_with(&|name, value| {
        if name == "f.json" {
            value["stores"][0]["tasks"][4]["measures"] = json!({});
        }
    });
    assert!(made.refused().contains("does not say whether it passed"));
    // A cell the table should not hold: a request a tool serves, at a
    // domain that is not its own.
    let made = world_with(&|name, value| {
        if name == "table.json" {
            let extra = value["stores"][1]["tasks"][0].clone();
            let mut other = extra;
            other["task"] = json!("level-1/turn_on_light/direct-1");
            value["stores"][0]["tasks"]
                .as_array_mut()
                .unwrap()
                .push(other);
        }
    });
    assert!(made.refused().contains("of the set are its"));
    // A store that is not there, and a router's line with no route.
    let mut made = world();
    made.plan.one_needle.store = "tools-61".to_owned();
    assert!(made.refused().contains("has no store `tools-61`"));
    let made = world_with(&|name, value| {
        if name == "router.json" {
            value["stores"][0]["tasks"][0]["route"] = json!("garden");
        }
    });
    assert!(made.refused().contains("has no route"));
    // The team's route is not the router's.
    let made = world_with(&|name, value| {
        if name == "team.json" {
            value["tasks"][9]["dispatch"]["route"] = json!("no_route_nothing_made");
        }
    });
    assert!(made.refused().contains("the two are to be one reply"));
    // The team's verdict is not what the table gives at its route.
    let made = world_with(&|name, value| {
        if name == "team.json" {
            value["tasks"][0]["measures"]["passed"] = json!(false);
        }
    });
    assert!(made
        .refused()
        .contains("did not come out as the specialists' table gives it"));
    // The specialist the team asked is not its route's.
    let made = world_with(&|name, value| {
        if name == "team.json" {
            value["tasks"][0]["specialist"]["domain"] = json!("phone");
        }
    });
    assert!(made
        .refused()
        .contains("the specialist asked is not that route's"));
    // No draws at all.
    let mut made = world();
    made.plan.resamples = 0;
    assert!(made.refused().contains("no times at all"));
    assert_eq!(made.tasks.len(), 12);
}

#[test]
fn the_same_records_give_the_same_file_and_a_plan_is_read_beside_itself() {
    let made = world();
    let first = made.credit();
    let bytes = std::fs::read(made.out.join(TEAM_CREDIT)).unwrap();
    assert_eq!(made.credit(), first);
    assert_eq!(std::fs::read(made.out.join(TEAM_CREDIT)).unwrap(), bytes);
    // Another seed moves an interval and no figure.
    let mut other = world();
    other.plan.seed = 8;
    let second = other.credit();
    assert_eq!(
        second["structures"]["the_real_team"]["passes"],
        first["structures"]["the_real_team"]["passes"]
    );
    assert_ne!(
        second["structures"]["a_random_router"]["interval"],
        first["structures"]["a_random_router"]["interval"]
    );

    // A plan as a file: its paths are beside it.
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("plan.json");
    std::fs::write(
        &path,
        json!({
            "name": "p",
            "tasks": "tasks",
            "one_needle": {"results": "f.json", "store": "tools-60"},
            "own_lists": {"results": "/elsewhere/f.json", "store": "domain-10"},
            "router": {"results": "router.json", "store": "router-7"},
            "table": "table.json",
            "seed": 3
        })
        .to_string(),
    )
    .unwrap();
    let plan = TeamCreditPlan::load(&path).unwrap();
    assert_eq!(plan.tasks, dir.path().join("tasks"));
    assert_eq!(plan.one_needle.results, dir.path().join("f.json"));
    assert_eq!(plan.own_lists.results, Path::new("/elsewhere/f.json"));
    assert_eq!(plan.table, Some(dir.path().join("table.json")));
    assert_eq!((plan.team, plan.resamples), (None, 10_000));
    std::fs::write(&path, r#"{"name": "p", "seed": 3, "tools": 60}"#).unwrap();
    assert!(TeamCreditPlan::load(&path).is_err());
}

/// The rows of a blame table: the tasks of each, in the order passed
/// right, passed wrong, the specialist's, the router's alone, and lost
/// either way.
fn rows_of(blame: &Value) -> Vec<Value> {
    [
        "routed_right_and_passed",
        "routed_wrong_and_passed_all_the_same",
        "routed_right_and_the_specialist_was_wrong_with_the_right_list",
        "routed_wrong_and_the_router_alone_lost_it",
        "routed_wrong_and_lost_either_way",
    ]
    .iter()
    .map(|row| blame["rows"][row]["which"].clone())
    .collect()
}

/// Success and blame for each node of a blame table, with the tasks a
/// specialist was asked and those of them that passed.
fn nodes_of(blame: &Value) -> Vec<(String, [u64; 5])> {
    blame["by_node"]
        .as_array()
        .unwrap()
        .iter()
        .map(|node| {
            let at = |part: &str| node[part].as_u64().unwrap_or(0);
            (
                node["node"].as_str().unwrap().to_owned(),
                [
                    at("success"),
                    at("blamed_alone"),
                    at("blamed_with_another"),
                    at("tasks_it_was_asked"),
                    at("of_them_passed"),
                ],
            )
        })
        .collect()
}

/// One structure less another: both pass, only the first, only the
/// second, neither.
fn four_of(less: &Value) -> [u64; 4] {
    [
        "both_pass",
        "only_the_first_passes",
        "only_the_second_passes",
        "neither_passes",
    ]
    .map(|part| less[part].as_u64().unwrap())
}

/// A team whose router is one Needle with every tool: the route of a
/// task is the domain of the tool one Needle called for it, and none
/// where it called none.
///
/// One Needle's routes are home, phone, clock, media, none, phone,
/// home, none, clock, none, none and messages. Behind them the table
/// passes A, C, F and L; H, J and K pass with no call; and B, D, G and
/// I fail with their own list, and E with no call.
#[test]
fn a_team_whose_router_is_one_needle_passes_what_was_worked_out_by_hand() {
    let credit = world().credit();
    let team = &credit["teams_that_were_not_run"]["a_team_whose_router_is_one_needle_with_all_60"];
    assert_eq!(
        team["routes_given"],
        json!({
            "home": 2, "phone": 2, "calendar": 0, "messages": 1, "media": 1, "clock": 2,
            "none": 4, "no_route_nothing_made": 0, "no_route_withheld": 0,
            "more_than_one": 0, "not_read": 0,
        })
    );
    assert_eq!(exactly(&team["passes"]["passes"]), "7");
    let by_kind = &team["passes"]["by_kind"];
    // A, C and F of the five direct; H of the three within a domain;
    // and all three outside every domain.
    assert_eq!(exactly(&by_kind["direct"]["passes"]), "3");
    assert_eq!(exactly(&by_kind["indirect"]["passes"]), "0");
    assert_eq!(exactly(&by_kind["unserved_in_domain"]["passes"]), "1");
    assert_eq!(exactly(&by_kind["unserved_outside"]["passes"]), "3");

    // Against one Needle with every tool, which passes A, C, D, F, H,
    // J and K: L is the team's alone, and D is one Needle's alone.
    let one = &team["less_one_needle_with_all_60"];
    assert_eq!(exactly(&one["difference"]), "0");
    assert_eq!(four_of(one), [6, 1, 1, 4]);
    assert_eq!(
        one["tasks_only_the_first_passes"],
        named(&["none-outside/24"])
    );
    assert_eq!(
        one["tasks_only_the_second_passes"],
        named(&["play_song/direct-2"])
    );
    let interval = one["interval"].as_array().unwrap();
    assert!(interval[0].as_f64().unwrap() <= 0.0 && interval[1].as_f64().unwrap() >= 0.0);

    // Against the real team, which passes A, E, H, I, J and L.
    let real = &team["less_the_real_team"];
    assert_eq!(exactly(&real["difference"]), "1");
    assert_eq!(four_of(real), [4, 3, 2, 3]);
    assert_eq!(
        real["tasks_only_the_first_passes"],
        named(&[
            "start_timer/direct-2",
            "get_battery_level/direct-2",
            "none-outside/21"
        ])
    );
    assert_eq!(
        real["tasks_only_the_second_passes"],
        named(&["mute_conversation/indirect", "none-clock/2"])
    );

    // Every specialist it asks is asked a task of its own list, and
    // four tasks go to none.
    assert_eq!(
        team["by_where_what_the_specialist_does_is_known_from"],
        json!({
            "on_record_with_its_own_list": {"tasks": 8, "pass": 4},
            "no_specialist_asked": {"tasks": 4, "pass": 3},
        })
    );

    // The blame table. With either right, G and I were routed right,
    // to their own domains, and failed there.
    let either = &team["blame"]["either"];
    assert_eq!(
        rows_of(either),
        [
            named(&[
                "turn_on_light/direct-1",
                "start_timer/direct-2",
                "get_battery_level/direct-2",
                "none-phone/1",
                "none-outside/18",
                "none-outside/21"
            ]),
            named(&["none-outside/24"]),
            named(&[
                "set_wifi/direct-1",
                "play_song/direct-2",
                "none-home/5",
                "none-clock/2"
            ]),
            named(&[]),
            named(&["mute_conversation/indirect"]),
        ]
    );
    // By domain: H, which one Needle declined, is a wrong route that
    // passed.
    assert_eq!(
        rows_of(&team["blame"]["by_domain"]),
        [
            named(&[
                "turn_on_light/direct-1",
                "start_timer/direct-2",
                "get_battery_level/direct-2",
                "none-outside/18",
                "none-outside/21"
            ]),
            named(&["none-phone/1", "none-outside/24"]),
            named(&[
                "set_wifi/direct-1",
                "play_song/direct-2",
                "none-home/5",
                "none-clock/2"
            ]),
            named(&[]),
            named(&["mute_conversation/indirect"]),
        ]
    );
    // By service: G and I should have been declined, and are the
    // router's alone.
    assert_eq!(
        rows_of(&team["blame"]["by_service"]),
        [
            named(&[
                "turn_on_light/direct-1",
                "start_timer/direct-2",
                "get_battery_level/direct-2",
                "none-phone/1",
                "none-outside/18",
                "none-outside/21"
            ]),
            named(&["none-outside/24"]),
            named(&["set_wifi/direct-1", "play_song/direct-2"]),
            named(&["none-home/5", "none-clock/2"]),
            named(&["mute_conversation/indirect"]),
        ]
    );
    assert_eq!(
        (
            &either["what_routing_lost"],
            &either["what_a_wrong_route_gained"]
        ),
        (&json!(0), &json!(0))
    );
    assert_eq!(team["blame"]["by_service"]["what_routing_lost"], 2);
    let rows = &either["rows"];
    // The kind of each failure with the right list is the kind its own
    // record gives.
    assert_eq!(
        rows["routed_right_and_the_specialist_was_wrong_with_the_right_list"],
        json!({
            "tasks": 4,
            "which": named(&[
                "set_wifi/direct-1",
                "play_song/direct-2",
                "none-home/5",
                "none-clock/2"
            ]),
            "by_specialist_and_kind_of_failure": {
                "specialist-clock": {"call_made_when_none_should_be": 1},
                "specialist-home": {"call_made_when_none_should_be": 1},
                "specialist-media": {"wrong_tool": 1},
                "specialist-phone": {"wrong_tool": 1},
            },
            "of_them_another_right_route_would_have_passed": 2,
        })
    );
    assert_eq!(
        rows["routed_wrong_and_passed_all_the_same"]["how"],
        json!({"a_specialist_of_another_domain_made_no_call": 1})
    );
    assert_eq!(
        rows["routed_wrong_and_lost_either_way"]["by_specialist_of_the_right_list"],
        json!({"specialist-messages": 1})
    );
    assert_eq!(
        rows["routed_wrong_and_lost_either_way"]["by_kind_of_wrong_route"],
        json!({"none_where_a_domain_was_right": 1})
    );
    let node = |name: &str, counts: [u64; 5]| (name.to_owned(), counts);
    assert_eq!(
        nodes_of(either),
        [
            node("router", [6, 0, 1, 0, 0]),
            node("specialist-home", [1, 1, 0, 2, 1]),
            node("specialist-phone", [1, 1, 0, 2, 1]),
            node("specialist-calendar", [0, 0, 0, 0, 0]),
            node("specialist-messages", [1, 0, 1, 1, 1]),
            node("specialist-media", [0, 1, 0, 1, 0]),
            node("specialist-clock", [1, 1, 0, 2, 1]),
        ]
    );
}

/// Calls of tools of two domains, and a call of a tool the world has
/// not, are no route: no specialist is asked. C and F, which pass
/// behind the routes one Needle gave, fail with no call.
#[test]
fn where_one_needle_gives_no_route_no_specialist_is_asked() {
    let made = world_with(&|name, value| {
        if name == "f.json" {
            let calls = |names: &[&str]| -> Value {
                names
                    .iter()
                    .map(|name| json!({ "name": name, "arguments": {} }))
                    .collect()
            };
            let lines = &mut value["stores"][0]["tasks"];
            lines[2]["calls"] = calls(&["start_timer", "play_song"]);
            lines[5]["calls"] = calls(&["fly_to_the_moon"]);
        }
    });
    let credit = made.credit();
    let team = &credit["teams_that_were_not_run"]["a_team_whose_router_is_one_needle_with_all_60"];
    assert_eq!(exactly(&team["passes"]["passes"]), "5");
    let given = &team["routes_given"];
    assert_eq!(
        (
            &given["more_than_one"],
            &given["not_read"],
            &given["clock"],
            &given["phone"]
        ),
        (&json!(1), &json!(1), &json!(1), &json!(1))
    );
    assert_eq!(
        team["by_where_what_the_specialist_does_is_known_from"],
        json!({
            "on_record_with_its_own_list": {"tasks": 6, "pass": 2},
            "no_specialist_asked": {"tasks": 6, "pass": 3},
        })
    );
    // Both are the router's alone: the right list passes each.
    assert_eq!(
        team["blame"]["either"]["rows"]["routed_wrong_and_the_router_alone_lost_it"],
        json!({
            "tasks": 2,
            "which": named(&["start_timer/direct-2", "get_battery_level/direct-2"]),
            "by_kind_of_wrong_route": {"more_than_one": 1, "not_read": 1},
        })
    );
    // Eighteen calls: twelve of one Needle, and six of a specialist.
    let cost = &credit["cost"]["a_team_whose_router_is_one_needle_with_all_60"];
    assert_eq!(
        (&cost["calls"], &cost["calls_of_a_specialist"]),
        (&json!(18), &json!(6))
    );
}

/// The real router with a perfect specialist in every place.
///
/// A perfect specialist passes each task at the domain its list is of:
/// B at phone, and G at home, where the real one failed. It makes no
/// call for a request that no tool serves: K at messages, where the
/// real one made a call. For a request that a tool of another domain
/// serves it has no right tool: C at phone stays failed. And where no
/// specialist is asked, nothing is changed: D and F stay failed.
#[test]
fn the_real_router_with_perfect_specialists_passes_what_was_worked_out_by_hand() {
    let credit = world().credit();
    let not_run = &credit["teams_that_were_not_run"];
    let team = &not_run["the_real_router_with_perfect_specialists"];
    assert_eq!(
        team["routes_given"],
        json!({
            "home": 2, "phone": 3, "calendar": 1, "messages": 1, "media": 0, "clock": 0,
            "none": 3, "no_route_nothing_made": 1, "no_route_withheld": 0,
            "more_than_one": 1, "not_read": 0,
        })
    );
    assert_eq!(exactly(&team["passes"]["passes"]), "9");
    let by_kind = &team["passes"]["by_kind"];
    assert_eq!(exactly(&by_kind["direct"]["passes"]), "2");
    assert_eq!(exactly(&by_kind["indirect"]["passes"]), "1");
    assert_eq!(exactly(&by_kind["unserved_in_domain"]["passes"]), "3");
    assert_eq!(exactly(&by_kind["unserved_outside"]["passes"]), "3");

    // Against one Needle with every tool.
    let one = &team["less_one_needle_with_all_60"];
    assert_eq!(exactly(&one["difference"]), "2");
    assert_eq!(four_of(one), [4, 5, 3, 0]);
    assert_eq!(
        one["tasks_only_the_second_passes"],
        named(&[
            "start_timer/direct-2",
            "play_song/direct-2",
            "get_battery_level/direct-2"
        ])
    );
    // Against the real team: it loses nothing the team passes, and
    // gains B, G and K. That is the most any work on the specialists
    // could give.
    let real = &team["less_the_real_team"];
    assert_eq!(exactly(&real["difference"]), "3");
    assert_eq!(four_of(real), [6, 3, 0, 3]);
    assert_eq!(
        real["tasks_only_the_first_passes"],
        named(&["set_wifi/direct-1", "none-home/5", "none-outside/21"])
    );
    assert_eq!(real["tasks_only_the_second_passes"], named(&[]));
    // The three it gains are the three a perfect specialist stands in
    // for. The timer at the phone is as the team's own call left it.
    assert_eq!(
        team["by_where_what_the_specialist_does_is_known_from"],
        json!({
            "a_perfect_specialist": {"tasks": 3, "pass": 3},
            "asked_by_the_team": {"tasks": 1, "pass": 0},
            "asked_in_the_table": {"tasks": 2, "pass": 2},
            "no_specialist_asked": {"tasks": 5, "pass": 3},
            "on_record_with_its_own_list": {"tasks": 1, "pass": 1},
        })
    );

    // The blame table: no failure is a specialist's, and with the
    // right list every failure would have passed, D too.
    for key in ["either", "by_domain", "by_service"] {
        let rows = rows_of(&team["blame"][key]);
        assert_eq!(rows[2], named(&[]), "{key}");
        assert_eq!(rows[4], named(&[]), "{key}");
        assert_eq!(
            rows[3],
            named(&[
                "start_timer/direct-2",
                "play_song/direct-2",
                "get_battery_level/direct-2"
            ]),
            "{key}"
        );
        assert_eq!(team["blame"][key]["what_routing_lost"], 3, "{key}");
    }
    let either = &team["blame"]["either"];
    assert_eq!(
        rows_of(either)[..2],
        [
            named(&[
                "turn_on_light/direct-1",
                "set_wifi/direct-1",
                "none-home/5",
                "none-phone/1",
                "none-outside/18"
            ]),
            named(&[
                "mute_conversation/indirect",
                "none-clock/2",
                "none-outside/21",
                "none-outside/24"
            ]),
        ]
    );
    // By service G, sent to home where it should have been declined,
    // is a wrong route that passed.
    assert_eq!(
        rows_of(&team["blame"]["by_service"])[1],
        named(&[
            "mute_conversation/indirect",
            "none-home/5",
            "none-clock/2",
            "none-outside/21",
            "none-outside/24"
        ])
    );
    assert_eq!(
        either["rows"]["routed_wrong_and_passed_all_the_same"]["how"],
        json!({
            "a_specialist_of_another_domain_made_no_call": 2,
            "a_tool_of_another_domain_is_accepted": 1,
            "no_call_was_made_and_no_tool_serves_the_request": 1,
        })
    );
    assert_eq!(either["what_a_wrong_route_gained"], 0);
    let node = |name: &str, counts: [u64; 5]| (name.to_owned(), counts);
    assert_eq!(
        nodes_of(either),
        [
            node("router", [5, 3, 0, 0, 0]),
            node("specialist-home", [2, 0, 0, 2, 2]),
            node("specialist-phone", [2, 0, 0, 3, 2]),
            node("specialist-calendar", [1, 0, 0, 1, 1]),
            node("specialist-messages", [1, 0, 0, 1, 1]),
            node("specialist-media", [0, 0, 0, 0, 0]),
            node("specialist-clock", [0, 0, 0, 0, 0]),
        ]
    );

    // The one less the other: C and F are the first's alone; B, E, G
    // and I the second's; and D is neither's.
    let less = &not_run["the_first_less_the_second"];
    assert_eq!(exactly(&less["difference"]), "-2");
    assert_eq!(four_of(less), [5, 2, 4, 1]);
    assert_eq!(
        less["tasks_only_the_first_passes"],
        named(&["start_timer/direct-2", "get_battery_level/direct-2"])
    );
    assert_eq!(
        less["tasks_only_the_second_passes"],
        named(&[
            "set_wifi/direct-1",
            "mute_conversation/indirect",
            "none-home/5",
            "none-clock/2"
        ])
    );

    // Not asked for: one Needle as the router with perfect specialists
    // passes all but E, which it declined. That is four more than the
    // same router has with the real specialists: B, D, G and I.
    let both = &not_run["not_asked_for"]["one_needle_as_the_router_with_perfect_specialists"];
    assert_eq!(exactly(&both["passes"]["passes"]), "11");
    let more = &both["less_a_team_whose_router_is_one_needle_with_all_60"];
    assert_eq!(exactly(&more["difference"]), "4");
    assert_eq!(four_of(more), [7, 4, 0, 1]);
    assert_eq!(
        more["tasks_only_the_first_passes"],
        named(&[
            "set_wifi/direct-1",
            "play_song/direct-2",
            "none-home/5",
            "none-clock/2"
        ])
    );

    // A perfect specialist makes no call for a request that no tool
    // serves at a domain that is not the request's own either. In a
    // world where the calendar specialist made a call for I, the real
    // team fails I. That cell is one the table asked, and no task's
    // own list: a perfect specialist passes it all the same.
    let made = world_with(&|name, value| {
        let fail = |line: &mut Value| {
            line["measures"]["passed"] = json!(false);
            line["failure"] = json!("call_made_when_none_should_be");
        };
        match name {
            "table.json" => {
                let at_calendar = value["stores"]
                    .as_array_mut()
                    .unwrap()
                    .iter_mut()
                    .find(|store| store["store"] == at_arm("calendar"))
                    .unwrap();
                let line = at_calendar["tasks"]
                    .as_array_mut()
                    .unwrap()
                    .iter_mut()
                    .find(|line| line["task"] == "level-1/none-clock/2")
                    .unwrap();
                fail(line);
            }
            "team.json" => fail(&mut value["tasks"][8]),
            _ => {}
        }
    });
    let credit = made.credit();
    assert_eq!(
        exactly(&credit["structures"]["the_real_team"]["passes"]),
        "5"
    );
    let team = &credit["teams_that_were_not_run"]["the_real_router_with_perfect_specialists"];
    assert_eq!(exactly(&team["passes"]["passes"]), "9");
    let real = &team["less_the_real_team"];
    assert_eq!(exactly(&real["difference"]), "4");
    assert_eq!(four_of(real), [5, 4, 0, 3]);
    assert_eq!(
        real["tasks_only_the_first_passes"],
        named(&[
            "set_wifi/direct-1",
            "none-home/5",
            "none-clock/2",
            "none-outside/21"
        ])
    );
    assert_eq!(
        team["by_where_what_the_specialist_does_is_known_from"],
        json!({
            "a_perfect_specialist": {"tasks": 4, "pass": 4},
            "asked_by_the_team": {"tasks": 1, "pass": 0},
            "asked_in_the_table": {"tasks": 1, "pass": 1},
            "no_specialist_asked": {"tasks": 5, "pass": 3},
            "on_record_with_its_own_list": {"tasks": 1, "pass": 1},
        })
    );
}

/// The parts of a cost of a structure, each as it is written exactly:
/// the sum on record, the mean a task, and the middle task.
fn cost_of(cost: &Value, part: &str) -> (u64, String, String) {
    (
        cost[part]["on_record"].as_u64().unwrap(),
        exactly(&cost[part]["a_task"]).to_owned(),
        exactly(&cost[part]["the_middle_task"]).to_owned(),
    )
}

const PARTS: [&str; 3] = ["engine_ms", "ms_with_the_container", "prefix_tokens"];

/// What each structure costs: its calls, and what the records say the
/// calls cost. The figures are from the costs [`world_with`] states.
#[test]
fn what_each_structure_costs_is_what_was_worked_out_by_hand() {
    let credit = world().credit();
    let cost = &credit["cost"];
    let said = |part: (u64, &str, &str)| (part.0, part.1.to_owned(), part.2.to_owned());

    // One Needle: twelve calls. In the engine 60 + i each, which is
    // 786; with the container 100 + i, which is 1,266.
    let one = &cost["one_needle_with_all_60"];
    assert_eq!(
        (
            &one["calls"],
            &one["first_calls"],
            &one["calls_of_a_specialist"]
        ),
        (&json!(12), &json!(12), &json!(0))
    );
    assert_eq!(exactly(&one["calls_a_task"]), "1");
    assert_eq!(one["calls_with_no_cost_on_record"], 0);
    assert_eq!(one["tasks_whose_every_call_has_a_cost_on_record"], 12);
    assert_eq!(cost_of(one, PARTS[0]), said((786, "131/2", "131/2")));
    assert_eq!(cost_of(one, PARTS[1]), said((1266, "211/2", "211/2")));
    assert_eq!(cost_of(one, PARTS[2]), said((7200, "600", "600")));
    assert!(one[PARTS[0]]
        .get("a_task_with_the_rest_at_the_mean_of_a_specialists_call")
        .is_none());

    // The real team: twelve calls of the router and seven of a
    // specialist, for A, B, C, E, G, I and K. The router's are 7 in
    // the engine, which is 84, and 20 + i with the container, which is
    // 306. The specialists': A, B, G and K with their own list, 11
    // each and 30, 31, 36 and 40; E and I in the table at phone and at
    // calendar, 13 each and 41 and 42; and C, which the team asked
    // itself, 18 and 55.
    let real = &cost["the_real_team"];
    assert_eq!(
        (
            &real["calls"],
            &real["first_calls"],
            &real["calls_of_a_specialist"]
        ),
        (&json!(19), &json!(12), &json!(7))
    );
    assert_eq!(exactly(&real["calls_a_task"]), "19/12");
    assert_eq!(real["calls_with_no_cost_on_record"], 0);
    assert_eq!(cost_of(real, PARTS[0]), said((172, "43/3", "18")));
    assert_eq!(cost_of(real, PARTS[1]), said((581, "581/12", "51")));
    assert_eq!(cost_of(real, PARTS[2]), said((1583, "1583/12", "170")));

    // A team whose router is one Needle: twelve calls of one Needle
    // and eight of a specialist, each with its own list: A, B, C, D,
    // F, G, I and L.
    let team = &cost["a_team_whose_router_is_one_needle_with_all_60"];
    assert_eq!(
        (
            &team["calls"],
            &team["first_calls"],
            &team["calls_of_a_specialist"]
        ),
        (&json!(20), &json!(12), &json!(8))
    );
    assert_eq!(exactly(&team["calls_a_task"]), "5/3");
    assert_eq!(team["calls_with_no_cost_on_record"], 0);
    assert_eq!(cost_of(team, PARTS[0]), said((874, "437/6", "145/2")));
    assert_eq!(cost_of(team, PARTS[1]), said((1542, "257/2", "133")));
    assert_eq!(cost_of(team, PARTS[2]), said((8000, "2000/3", "700")));

    // Perfect specialists are asked what the real ones were: the real
    // team's calls, and no time.
    let perfect = &cost["the_real_router_with_perfect_specialists"];
    assert_eq!(perfect["calls"], 19);
    assert_eq!(exactly(&perfect["calls_a_task"]), "19/12");
    assert_eq!(perfect.as_object().unwrap().len(), 3);
    assert!(perfect["the_time"]
        .as_str()
        .unwrap()
        .contains("none was timed"));

    // One call by the mean. Of a specialist there are 44 with a cost:
    // twelve with their own list, 31 in the table and the team's one.
    // In the engine 12 * 11 + 31 * 13 + 18 = 553. With the container
    // 426 + 1,315 + 55 = 1,796. In tokens 1,200 + 3,485 + 120 = 4,805.
    let mean = &cost["one_call_by_the_mean"];
    assert_eq!(
        mean["of_a_specialist"],
        json!({
            "calls_with_a_cost_on_record": 44,
            "engine_ms": {"value": 12.568_182, "exactly": "553/44"},
            "ms_with_the_container": {"value": 40.818_182, "exactly": "449/11"},
            "prefix_tokens": {"value": 109.204_545, "exactly": "4805/44"},
        })
    );
    assert_eq!(
        mean["of_the_router"],
        json!({
            "calls_with_a_cost_on_record": 12,
            "engine_ms": {"value": 7.0, "exactly": "7"},
            "ms_with_the_container": {"value": 25.5, "exactly": "51/2"},
            "prefix_tokens": {"value": 70.0, "exactly": "70"},
        })
    );
    assert_eq!(
        mean["of_one_needle_with_all_60"],
        json!({
            "calls_with_a_cost_on_record": 12,
            "engine_ms": {"value": 65.5, "exactly": "131/2"},
            "ms_with_the_container": {"value": 105.5, "exactly": "211/2"},
            "prefix_tokens": {"value": 600.0, "exactly": "600"},
        })
    );
}

/// A call whose cost no record holds is counted and is in no sum, and
/// beside the mean a task stands the mean with each such call taken at
/// the mean of a specialist's call.
///
/// One Needle calls a tool of media for A, the light, and for B, the
/// Wi-Fi. The specialist of media was never asked either: the two cells
/// are taken as failed, and no record holds a call of them.
#[test]
fn a_call_with_no_cost_on_record_is_counted_and_is_in_no_sum() {
    let made = world_with(&|name, value| {
        if name == "f.json" {
            for at in [0, 1] {
                value["stores"][0]["tasks"][at]["calls"] =
                    json!([{ "name": "play_song", "arguments": {} }]);
            }
        }
    });
    let credit = made.credit();
    let not_run =
        &credit["teams_that_were_not_run"]["a_team_whose_router_is_one_needle_with_all_60"];
    // A is lost. B failed at the phone too.
    assert_eq!(exactly(&not_run["passes"]["passes"]), "6");
    assert_eq!(
        not_run["by_where_what_the_specialist_does_is_known_from"],
        json!({
            "on_record_with_its_own_list": {"tasks": 6, "pass": 3},
            "no_specialist_asked": {"tasks": 4, "pass": 3},
            "taken_as_failed_without_asking": {"tasks": 2, "pass": 0},
        })
    );
    // A is the router's alone now: its own list passes it. B is lost
    // either way: its own list fails it.
    let rows = &not_run["blame"]["either"]["rows"];
    assert_eq!(
        rows["routed_wrong_and_the_router_alone_lost_it"],
        json!({
            "tasks": 1,
            "which": named(&["turn_on_light/direct-1"]),
            "by_kind_of_wrong_route": {"another_domain": 1},
        })
    );
    assert_eq!(
        rows["routed_wrong_and_lost_either_way"]["which"],
        named(&["set_wifi/direct-1", "mute_conversation/indirect"])
    );

    let team = &credit["cost"]["a_team_whose_router_is_one_needle_with_all_60"];
    // Twenty calls still, and two of them with no cost on record. The
    // sums are those of the world as it stands less the own lists of A
    // and of B: 22 in the engine, 30 + 31 with the container, and 200
    // tokens.
    assert_eq!(
        (&team["calls"], &team["calls_of_a_specialist"]),
        (&json!(20), &json!(8))
    );
    assert_eq!(team["calls_with_no_cost_on_record"], 2);
    assert_eq!(team["tasks_whose_every_call_has_a_cost_on_record"], 10);
    let said = |part: (u64, &str, &str)| (part.0, part.1.to_owned(), part.2.to_owned());
    // The middle task is of the ten whose calls all have a cost.
    assert_eq!(cost_of(team, PARTS[0]), said((852, "71", "147/2")));
    assert_eq!(cost_of(team, PARTS[1]), said((1481, "1481/12", "135")));
    assert_eq!(cost_of(team, PARTS[2]), said((7800, "650", "700")));
    // With those two calls at the mean of a specialist's: 553/44 in
    // the engine, 449/11 with the container, and 4,805/44 tokens, each
    // twice, over the twelve tasks, and added to the mean.
    let with_the_rest = |part: &str| {
        exactly(&team[part]["a_task_with_the_rest_at_the_mean_of_a_specialists_call"]).to_owned()
    };
    assert_eq!(with_the_rest(PARTS[0]), "19297/264");
    assert_eq!(with_the_rest(PARTS[1]), "17189/132");
    assert_eq!(with_the_rest(PARTS[2]), "176405/264");
    // The real team asked no such call, and says no such mean.
    let real = &credit["cost"]["the_real_team"];
    assert_eq!(real["calls_with_no_cost_on_record"], 0);
    assert!(real[PARTS[0]]
        .get("a_task_with_the_rest_at_the_mean_of_a_specialists_call")
        .is_none());
}

/// Where no call of a kind has a cost on record, no mean of that kind
/// is said, and where no task has a cost for every call, no middle is.
#[test]
fn where_no_call_has_a_cost_on_record_no_mean_and_no_middle_is_said() {
    // No call of the router says how long it took with its container.
    let made = world_with(&|name, value| {
        if name == "router.json" {
            for line in value["stores"][0]["tasks"].as_array_mut().unwrap() {
                line.as_object_mut().unwrap().remove("wall_ms");
            }
        }
    });
    let credit = made.credit();
    let cost = &credit["cost"];
    assert_eq!(
        cost["one_call_by_the_mean"]["of_the_router"],
        json!({"calls_with_a_cost_on_record": 0})
    );
    let real = &cost["the_real_team"];
    assert_eq!(real["calls"], 19);
    assert_eq!(real["calls_with_no_cost_on_record"], 12);
    assert_eq!(real["tasks_whose_every_call_has_a_cost_on_record"], 0);
    // What is on record is the seven calls of a specialist: 88, 275
    // and 743.
    for (part, on_record, a_task, with_the_rest) in [
        (PARTS[0], 88, "22/3", "2627/132"),
        (PARTS[1], 275, "275/12", "8413/132"),
        (PARTS[2], 743, "743/12", "5647/33"),
    ] {
        assert_eq!(real[part]["on_record"], on_record, "{part}");
        assert_eq!(exactly(&real[part]["a_task"]), a_task, "{part}");
        assert_eq!(real[part]["the_middle_task"], Value::Null, "{part}");
        // The twelve calls of the router, each at the mean of a
        // specialist's: that mean itself, added to the mean a task.
        assert_eq!(
            exactly(&real[part]["a_task_with_the_rest_at_the_mean_of_a_specialists_call"]),
            with_the_rest,
            "{part}"
        );
    }

    // No call of a specialist says it: not with its own list, not in
    // the table, and not the one the team asked.
    let made = world_with(&|name, value| {
        let strip = |lines: &mut Value| {
            for line in lines.as_array_mut().unwrap() {
                line.as_object_mut().unwrap().remove("wall_ms");
            }
        };
        match name {
            "f.json" => strip(&mut value["stores"][1]["tasks"]),
            "table.json" => {
                for store in value["stores"].as_array_mut().unwrap() {
                    strip(&mut store["tasks"]);
                }
            }
            "team.json" => {
                value["tasks"][2]["specialist"]
                    .as_object_mut()
                    .unwrap()
                    .remove("wall_ms");
            }
            _ => {}
        }
    });
    let credit = made.credit();
    let cost = &credit["cost"];
    assert_eq!(
        cost["one_call_by_the_mean"]["of_a_specialist"],
        json!({"calls_with_a_cost_on_record": 0})
    );
    // A team whose router is one Needle: its eight calls of a
    // specialist have no cost, and there is no mean to take them at.
    // The middle is of E, H, J and K, which go to no specialist.
    let team = &cost["a_team_whose_router_is_one_needle_with_all_60"];
    assert_eq!(team["calls_with_no_cost_on_record"], 8);
    assert_eq!(team["tasks_whose_every_call_has_a_cost_on_record"], 4);
    let said = |part: (u64, &str, &str)| (part.0, part.1.to_owned(), part.2.to_owned());
    assert_eq!(cost_of(team, PARTS[0]), said((786, "131/2", "68")));
    assert_eq!(cost_of(team, PARTS[1]), said((1266, "211/2", "108")));
    assert_eq!(cost_of(team, PARTS[2]), said((7200, "600", "600")));
    for part in PARTS {
        assert!(
            team[part]
                .get("a_task_with_the_rest_at_the_mean_of_a_specialists_call")
                .is_none(),
            "{part}"
        );
    }
    // The real team: the middle is of D, F, H, J and L, five tasks, so
    // it is the third of them.
    let real = &cost["the_real_team"];
    assert_eq!(real["calls_with_no_cost_on_record"], 7);
    assert_eq!(real["tasks_whose_every_call_has_a_cost_on_record"], 5);
    assert_eq!(cost_of(real, PARTS[0]), said((84, "7", "7")));
    assert_eq!(cost_of(real, PARTS[1]), said((306, "51/2", "27")));
    assert_eq!(cost_of(real, PARTS[2]), said((840, "70", "70")));
}

/// A line says what its call cost only where it says every part. With
/// any one part gone from the router's line for A, that call has no
/// cost on record: it is in no sum, and A is not among the tasks the
/// middle is of.
#[test]
fn a_line_that_does_not_say_every_part_of_a_cost_says_none() {
    for gone in ["tools_ms", "answer_ms", "wall_ms", "prefix_tokens"] {
        let made = world_with(&|name, value| {
            if name == "router.json" {
                value["stores"][0]["tasks"][0]
                    .as_object_mut()
                    .unwrap()
                    .remove(gone);
            }
        });
        let credit = made.credit();
        let real = &credit["cost"]["the_real_team"];
        assert_eq!(real["calls"], 19, "{gone}");
        assert_eq!(real["calls_with_no_cost_on_record"], 1, "{gone}");
        assert_eq!(
            real["tasks_whose_every_call_has_a_cost_on_record"], 11,
            "{gone}"
        );
        // Less the router's call for A: 7, 20 and 70.
        let on_record = |part: &str| real[part]["on_record"].as_u64().unwrap();
        assert_eq!(
            PARTS.map(on_record),
            [172 - 7, 581 - 20, 1583 - 70],
            "{gone}"
        );
        assert_eq!(
            credit["cost"]["one_call_by_the_mean"]["of_the_router"]["calls_with_a_cost_on_record"],
            11,
            "{gone}"
        );
        // The router's call taken at the mean of a specialist's.
        assert_eq!(
            exactly(&real[PARTS[0]]["a_task_with_the_rest_at_the_mean_of_a_specialists_call"]),
            // (165 + 553/44) / 12
            "7813/528",
            "{gone}"
        );
    }
}
