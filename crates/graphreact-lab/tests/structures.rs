//! The second slice: roles, the gate, structures, nodes added to a
//! recorded store, and more room. Its acceptance tests 1 to 4 are here,
//! each a test of that number, and test 5 is in `tests/compare.rs`.
//!
//! All against the stub. These tests need Docker running and the judge's
//! image on this machine, as the runner's do. They fail without, and do
//! not skip.
//!
//! The tasks are those of `tests/tasks/shown`: each shows examples the
//! gate reads, and each has tests its text does not show.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

use graphreact_lab::stub::{Stub, StubAnswer};
use graphreact_lab::{
    CallerSpec, ChatRequest, Experiment, ModelSpec, MoreRoom, Plan, PromptSpec, Prompts, Report,
    Runner, Sampling, Seeds, SelectorPromptSpec, SolverSpec, StructureSpec, TaskSet, GATE_ADAPTER,
    MODEL, STORES,
};
use graphreact_persistence::{RuntimeRecordV1, StoreReader};
use serde_json::{json, Value};

const PATIENCE: Duration = Duration::from_secs(180);

fn tasks() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/tasks")
}

/// The answers the stub's models give: the right one, one that does
/// what the task shows and not what its unseen tests ask, and the right
/// one under another name.
const HALVE: [&str; 3] = [
    "def halve(n: int) -> int:\n    return n // 2\n",
    "def halve(n: int) -> int:\n    return int(n / 2)\n",
    "def half(n: int) -> int:\n    return n // 2\n",
];
const TOTAL: [&str; 3] = [
    "def total(numbers):\n    return sum(numbers)\n",
    "def total(numbers):\n    return sum(numbers) if numbers else None\n",
    "def add_up(numbers):\n    return sum(numbers)\n",
];
const ADD: [&str; 3] = [
    "def add(a, b):\n    return a + b\n",
    "def add(a, b):\n    return a + b\n",
    "def plus(a, b):\n    return a + b\n",
];

fn block(code: &str) -> String {
    format!("```python\n{code}```\n")
}

/// Forty words, for a model that thinks or plans at length.
fn at_length() -> String {
    ["first", "this", "then", "that"].repeat(10).join(" ")
}

/// What the stub's models say, each by its name.
///
/// As a solver: `good`, `fixer` and `picker` write the right function;
/// `narrow` one that does what the task shows and no more; `misnames`
/// the right one under another name, and under the right name once it
/// is handed back; `stubborn` under another name every time; `mute` no
/// code at all; `thinker` thinks at length first unless told not to;
/// `planner` plans at length first when told to plan; `heedless` writes
/// at length whatever limit it is given; `seeded` is right under an
/// even seed and narrow under an odd one; `whole` thinks, and answers
/// whole where a stream was asked for; `sprawling` defines three
/// hundred functions and not the one asked for, until it is handed its
/// draft back.
///
/// As a reviewer: `fixer` approves the right function and gives it in
/// place of any other; `mumbler` says neither word; any other approves.
/// As a selector: `picker` names the right function among those shown.
fn models() -> Stub {
    Stub::start(|request| {
        let model = request["model"].as_str().unwrap_or_default();
        let asked = request["messages"]
            .as_array()
            .and_then(|messages| messages.last())
            .and_then(|message| message["content"].as_str())
            .unwrap_or_default();
        let [right, narrow, misnamed] = if asked.contains("halve") {
            HALVE
        } else if asked.contains("`add(") {
            ADD
        } else {
            TOTAL
        };
        if asked.starts_with("REVIEW") {
            return match model {
                "stub-fixer" if asked.contains(&block(right)) => StubAnswer::text("APPROVED"),
                "stub-fixer" => StubAnswer::text(format!("REVISED\n\n{}", block(right))),
                "stub-mumbler" => StubAnswer::text("It looks fine to me."),
                _ => StubAnswer::text("Approved."),
            };
        }
        if asked.starts_with("SELECT") {
            let chosen =
                (1..=3).find(|n| asked.contains(&format!("Answer {n}:\n{}", block(right))));
            return match chosen {
                Some(n) if model == "stub-picker" => StubAnswer::text(format!("Answer {n}.")),
                _ => StubAnswer::text("None of them is right."),
            };
        }
        let handed_back = asked.contains("It failed a check");
        let even = request["seed"].as_u64().unwrap_or(0) % 2 == 0;
        if model == "stub-sprawling" && !handed_back {
            let many = (0..300).fold(String::new(), |mut many, at| {
                use std::fmt::Write as _;
                let _ = write!(many, "def f{at:03}():\n    pass\n");
                many
            });
            return StubAnswer::text(block(&many));
        }
        let code = match model {
            "stub-narrow" => narrow,
            "stub-misnames" if !handed_back => misnamed,
            "stub-stubborn" => misnamed,
            "stub-seeded" if !even => narrow,
            "stub-mute" => return StubAnswer::text("I would rather not."),
            _ => right,
        };
        let answer = StubAnswer::text(format!("Here it is.\n\n{}", block(code)));
        match model {
            "stub-thinker" if request["reasoning_effort"] != "none" => answer.thinking(at_length()),
            "stub-planner" if asked.starts_with("Plan first") => {
                StubAnswer::text(format!("Plan: {}.\n\n{}", at_length(), block(code)))
            }
            "stub-heedless" => {
                StubAnswer::text(format!("{}\n\n{}", at_length(), block(code))).heedless()
            }
            "stub-whole" => answer.thinking(at_length()).whole(),
            _ => answer,
        }
    })
}

fn model(stub: &Stub, name: &str) -> ModelSpec {
    ModelSpec {
        name: name.to_owned(),
        digest: Some(format!("sha256:{name}")),
        base_url: stub.base_url(),
        runtime: "stub".to_owned(),
        runtime_version: Some("1".to_owned()),
        // One of the stub's models can think, and the plan says by
        // which word.
        thinking: (name == "stub-thinker").then(|| "medium".to_owned()),
    }
}

fn prompts() -> Prompts {
    let prompt = |label: &str, user: &str| PromptSpec {
        label: label.to_owned(),
        system: None,
        user: user.to_owned(),
    };
    Prompts {
        plan_first: Some(prompt(
            "plan",
            "Plan first, then write the code.\n{task}\nA short plan, then one block of Python.",
        )),
        second_try: Some(prompt(
            "again",
            "{task}\n\nYour draft:\n```python\n{draft}```\n\nIt failed a check:\n{error}\n\nGive the whole function again in one block of Python.",
        )),
        reviewer: Some(prompt(
            "review",
            "REVIEW\n{task}\n\nThe draft:\n```python\n{draft}```\n\nSay APPROVED, or REVISED and the whole answer in one block.",
        )),
        selector: Some(SelectorPromptSpec {
            label: "pick".to_owned(),
            system: None,
            user: "SELECT\n{task}\n\n{answers}Give the number of the answer that is right."
                .to_owned(),
            each: "Answer {n}:\n```python\n{answer}```\n\n".to_owned(),
        }),
    }
}

/// A plan that runs `structure` once, over the tasks of `shown`.
fn plan(stub: &Stub, name: &str, structure: StructureSpec, models: &[&str]) -> Plan {
    Plan {
        name: name.to_owned(),
        experiment: Experiment::Structure {
            offsets: 1,
            same_offset_again: false,
        },
        models: models.iter().map(|name| model(stub, name)).collect(),
        task_sets: vec![tasks().join("shown")],
        prompt: PromptSpec {
            label: "plain".to_owned(),
            system: Some("You write Python.".to_owned()),
            user: "{task}\nAnswer with one block of Python.".to_owned(),
        },
        settings: Sampling {
            temperature: 0.0,
            top_p: 1.0,
            max_tokens: 200,
            stop: vec![],
            frequency_penalty: 0.0,
            presence_penalty: 0.0,
            reasoning_effort: "none".into(),
            context_length: 4096,
        },
        attempts: 1,
        retry_wait_ms: 0,
        in_flight: 1,
        call_limit_ms: 20_000,
        offset: 4,
        first_tasks: None,
        structure: Some(structure),
        prompts: prompts(),
        more_room: Some(MoreRoom { max_tokens: 400 }),
        recorded_as: BTreeMap::new(),
    }
}

fn solo(model: &str) -> StructureSpec {
    StructureSpec::Solo {
        solver: SolverSpec::plain(model),
    }
}

fn with_more_room(model: &str) -> StructureSpec {
    StructureSpec::Solo {
        solver: SolverSpec {
            model: model.to_owned(),
            more_room: true,
        },
    }
}

fn reviewed(solver: &str, reviewer: Option<&str>) -> StructureSpec {
    StructureSpec::SolverReviewer {
        solver: SolverSpec::plain(solver),
        reviewer: CallerSpec {
            model: reviewer.map(str::to_owned),
        },
    }
}

fn gated(model: &str) -> StructureSpec {
    StructureSpec::SolverGate {
        solver: SolverSpec::plain(model),
    }
}

fn selected(solvers: [&str; 3], selector: &str) -> StructureSpec {
    StructureSpec::Selector {
        solvers: solvers
            .iter()
            .map(|name| SolverSpec::plain(*name))
            .collect(),
        selector: CallerSpec {
            model: Some(selector.to_owned()),
        },
    }
}

fn json_of(path: &Path) -> Value {
    serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap()
}

/// Carry a plan out under `dir`, with its stores in a directory of the
/// plan's name beside those of every other plan carried out there.
fn carry_out(plan: Plan, dir: &Path) -> (Report, Value) {
    let name = plan.name.clone();
    let report = Runner::new(plan, dir.join("out").join(&name))
        .with_stores(dir.join(STORES).join(&name))
        .with_patience(PATIENCE)
        .run()
        .unwrap();
    let results = json_of(&report.results);
    (report, results)
}

/// The two tasks' lines in a store of some results: `halve`, `total`.
fn lines(results: &Value, store: usize) -> [&Value; 2] {
    let tasks = results["stores"][store]["tasks"].as_array().unwrap();
    assert_eq!(tasks.len(), 2, "{tasks:?}");
    assert_eq!(tasks[0]["task"], "shown/halve");
    assert_eq!(tasks[1]["task"], "shown/total");
    [&tasks[0], &tasks[1]]
}

/// Who sent what to whom in a task's run, as its line says.
fn trail(line: &Value) -> Vec<String> {
    line["trail"]
        .as_array()
        .unwrap()
        .iter()
        .map(|step| {
            format!(
                "{}>{}:{}",
                step["from"].as_str().unwrap(),
                step["to"].as_str().unwrap(),
                step["what"].as_str().unwrap()
            )
        })
        .collect()
}

/// The records of a store.
fn log_of(root: &Path) -> Vec<RuntimeRecordV1> {
    StoreReader::open(root).unwrap().read_log().unwrap().records
}

/// Every call a store asked for through `adapter`: the node that asked,
/// and what it asked.
fn asked_of(root: &Path, adapter: &str) -> Vec<(String, Value)> {
    log_of(root)
        .iter()
        .filter_map(|record| match record {
            RuntimeRecordV1::ActivationCommitted(commit) => Some(commit),
            _ => None,
        })
        .flat_map(|commit| commit.effect_intents.clone())
        .filter(|intent| intent.adapter == adapter)
        .map(|intent| (intent.node_id, intent.input))
        .collect()
}

/// The answer the collector took for a task, as the store's log has it.
fn final_text(root: &Path, task: &str) -> Option<String> {
    log_of(root)
        .iter()
        .filter_map(|record| match record {
            RuntimeRecordV1::ActivationCommitted(commit) => Some(commit),
            _ => None,
        })
        .flat_map(|commit| commit.emitted_messages.clone())
        .filter(|message| message.to == "answers" && message.payload["task"]["task"] == task)
        .filter_map(|message| message.payload["text"].as_str().map(str::to_owned))
        .next_back()
}

/// The last message of every request the stub was sent.
fn sent_to(stub: &Stub) -> Vec<(String, String)> {
    stub.requests()
        .iter()
        .map(|request| {
            (
                request["model"].as_str().unwrap().to_owned(),
                request["messages"].as_array().unwrap().last().unwrap()["content"]
                    .as_str()
                    .unwrap()
                    .to_owned(),
            )
        })
        .collect()
}

/// Every file under a directory, with what it holds.
fn every_file(dir: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    let mut files = BTreeMap::new();
    let mut left = vec![dir.to_owned()];
    while let Some(dir) = left.pop() {
        for entry in std::fs::read_dir(&dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                left.push(path);
            } else {
                files.insert(path.clone(), std::fs::read(&path).unwrap());
            }
        }
    }
    files
}

/// What a structure should come to, on each of the two tasks: which
/// node the outcome came from, how many calls its run took, what passed
/// between its nodes, and what its roles did over the set.
struct Wanted {
    name: &'static str,
    structure: StructureSpec,
    models: &'static [&'static str],
    from: &'static str,
    calls: u64,
    trail: &'static [&'static str],
    by_role: Value,
}

#[test]
fn slice_2_test_1_each_structure_runs_a_task_end_to_end_and_is_judged() {
    let dir = tempfile::tempdir().unwrap();
    let stub = models();
    let wanted = [
        Wanted {
            name: "solo",
            structure: solo("stub-good"),
            models: &["stub-good"],
            from: "solver",
            calls: 1,
            trail: &["solver>answers:answer"],
            by_role: json!({}),
        },
        Wanted {
            name: "solo-with-more-room-thinking",
            structure: with_more_room("stub-thinker"),
            models: &["stub-thinker"],
            from: "solver",
            calls: 1,
            trail: &["solver>answers:answer"],
            by_role: json!({}),
        },
        Wanted {
            name: "solo-with-more-room-planning",
            structure: with_more_room("stub-planner"),
            models: &["stub-planner"],
            from: "solver",
            calls: 1,
            trail: &["solver>answers:answer"],
            by_role: json!({}),
        },
        Wanted {
            name: "solver-and-reviewer",
            structure: reviewed("stub-good", None),
            models: &["stub-good"],
            from: "reviewer",
            calls: 2,
            trail: &["solver>reviewer:answer", "reviewer>answers:answer"],
            by_role: json!({"reviewer.approved": 2}),
        },
        Wanted {
            name: "solver-and-gate",
            structure: gated("stub-good"),
            models: &["stub-good"],
            from: "gate",
            calls: 2,
            trail: &["solver>gate:answer", "gate>answers:answer"],
            by_role: json!({"gate.passed_at_the_first_try": 2}),
        },
        Wanted {
            // The solver alone would fail the tests it was not shown.
            // The reviewer, another model, gives the right function.
            name: "solver-and-a-reviewer-of-another-model",
            structure: reviewed("stub-narrow", Some("stub-fixer")),
            models: &["stub-narrow", "stub-fixer"],
            from: "reviewer",
            calls: 2,
            trail: &["solver>reviewer:answer", "reviewer>answers:answer"],
            by_role: json!({"reviewer.revised": 2}),
        },
        Wanted {
            // Three answers, one of them right, and it is the second.
            name: "three-models-and-a-selector",
            structure: selected(["stub-narrow", "stub-good", "stub-misnames"], "stub-picker"),
            models: &["stub-narrow", "stub-good", "stub-misnames", "stub-picker"],
            from: "selector",
            calls: 4,
            trail: &[
                "solver-1>selector:answer",
                "solver-2>selector:answer",
                "solver-3>selector:answer",
                "selector>answers:answer",
            ],
            by_role: json!({"selector.asked": 2, "selector.chose_2": 2}),
        },
    ];
    for wanted in wanted {
        let name = wanted.name;
        let (report, results) = carry_out(
            plan(&stub, name, wanted.structure.clone(), wanted.models),
            dir.path(),
        );
        // Both tasks were sent in, ran to their end and were judged.
        assert_eq!((report.sent, report.judged), (2, 2), "{name}");
        assert_eq!(report.stores, ["first"], "{name}");
        for line in lines(&results, 0) {
            assert_eq!(line["finished"], true, "{name}: {line}");
            assert_eq!(line["status"], "Succeeded", "{name}: {line}");
            assert_eq!(line["outcome"], "answer", "{name}: {line}");
            // Judged by the task's own checker, unseen tests and all.
            assert_eq!(line["measures"]["usable"], true, "{name}: {line}");
            assert_eq!(line["measures"]["passed"], true, "{name}: {line}");
            assert_eq!(line["from"], wanted.from, "{name}: {line}");
            assert_eq!(line["calls"], wanted.calls, "{name}: {line}");
            let mut steps = trail(line);
            // Three solvers answer in whatever order their calls end.
            let last = steps.len() - 1;
            steps[..last].sort();
            assert_eq!(steps, wanted.trail, "{name}");
            assert_eq!(line["calls_over_their_cap"], 0, "{name}");
            assert_eq!(line["thinking_exact"], true, "{name}");
        }
        let shown = &results["stores"][0]["by_set"]["shown"];
        assert_eq!(
            (&shown["tasks"], &shown["passed"]),
            (&json!(2), &json!(2)),
            "{name}"
        );
        assert_eq!(shown["by_role"], wanted.by_role, "{name}");
        // The results and the manifest say which structure it was, and
        // which model each node asked.
        assert_eq!(
            results["stores"][0]["structure"],
            serde_json::to_value(&wanted.structure).unwrap(),
            "{name}"
        );
        let manifest = json_of(&report.manifest);
        assert_eq!(manifest["structure"], results["stores"][0]["structure"]);
        for (node, model) in wanted.structure.models() {
            assert_eq!(
                results["stores"][0]["nodes"][&node]["model"]["name"], model,
                "{name}: {node}"
            );
            assert_eq!(
                manifest["stores"][0]["nodes"][&node]["props"]["model"]["name"], model,
                "{name}: {node}"
            );
        }
    }

    // Each node asked the model the plan gave it. In the structure with
    // a reviewer of another model, every draft was asked of the one and
    // every review of the other.
    let root = dir
        .path()
        .join(STORES)
        .join("solver-and-a-reviewer-of-another-model/first");
    let mut asked: Vec<(String, String)> = asked_of(&root, MODEL)
        .into_iter()
        .map(|(node, input)| (node, input["model"]["name"].as_str().unwrap().to_owned()))
        .collect();
    asked.sort();
    assert_eq!(
        asked,
        [
            ("reviewer".to_owned(), "stub-fixer".to_owned()),
            ("reviewer".to_owned(), "stub-fixer".to_owned()),
            ("solver".to_owned(), "stub-narrow".to_owned()),
            ("solver".to_owned(), "stub-narrow".to_owned()),
        ]
    );
    // A reviewer is shown the task and the draft.
    let reviews: Vec<String> = sent_to(&stub)
        .into_iter()
        .filter(|(model, asked)| model == "stub-fixer" && asked.starts_with("REVIEW"))
        .map(|(_, asked)| asked)
        .collect();
    assert_eq!(reviews.len(), 2);
    let of_halve = reviews
        .iter()
        .find(|asked| asked.contains("halve"))
        .unwrap();
    assert!(of_halve.contains("Give half of n, rounded down."));
    assert!(of_halve.contains(&block(HALVE[1])));

    // More room: the model that can think was allowed to, in the word
    // the plan gives for it, and the one that cannot was told to plan.
    // Both under the cap the plan states for more room, and not the
    // plan's own.
    let stores = dir.path().join(STORES);
    let thinking = &asked_of(&stores.join("solo-with-more-room-thinking/first"), MODEL)[0].1;
    assert_eq!(thinking["settings"]["reasoning_effort"], "medium");
    assert_eq!(thinking["settings"]["max_tokens"], 400);
    assert!(thinking["messages"][1]["content"]
        .as_str()
        .unwrap()
        .ends_with("Answer with one block of Python."));
    let planning = &asked_of(&stores.join("solo-with-more-room-planning/first"), MODEL)[0].1;
    assert_eq!(planning["settings"]["reasoning_effort"], "none");
    assert_eq!(planning["settings"]["max_tokens"], 400);
    assert!(planning["messages"][0]["content"]
        .as_str()
        .unwrap()
        .starts_with("Plan first"));
    // A solver without more room keeps the plan's own settings.
    let plain = &asked_of(&stores.join("solo/first"), MODEL)[0].1;
    assert_eq!(plain["settings"]["reasoning_effort"], "none");
    assert_eq!(plain["settings"]["max_tokens"], 200);

    // A selector's seed is made from the outcome of the first solver the
    // plan names, whichever of the three reached it last.
    let root = stores.join("three-models-and-a-selector/first");
    let mut from_the_first: Vec<u32> = log_of(&root)
        .iter()
        .filter_map(|record| match record {
            RuntimeRecordV1::ActivationCommitted(commit) => Some(commit),
            _ => None,
        })
        .flat_map(|commit| commit.emitted_messages.clone())
        .filter(|message| message.from == "solver-1" && message.to == "selector")
        .map(|message| Seeds::with_offset(4).seed_of(&message.id).value())
        .collect();
    let mut asked_under: Vec<u32> = asked_of(&root, MODEL)
        .into_iter()
        .filter(|(node, _)| node == "selector")
        .map(|(_, input)| u32::try_from(input["seed"].as_u64().unwrap()).unwrap())
        .collect();
    from_the_first.sort_unstable();
    asked_under.sort_unstable();
    assert_eq!(asked_under.len(), 2);
    assert_eq!(asked_under, from_the_first);

    // A selector is shown the answers in the order the plan names their
    // solvers, whatever order they came in.
    let selections: Vec<String> = sent_to(&stub)
        .into_iter()
        .filter(|(_, asked)| asked.starts_with("SELECT"))
        .map(|(_, asked)| asked)
        .collect();
    assert_eq!(selections.len(), 2);
    for (asked, [right, narrow, misnamed]) in selections.iter().zip([HALVE, TOTAL]) {
        let at = |answer: &str| asked.find(&block(answer)).unwrap();
        assert!(
            at(narrow) < at(right) && at(right) < at(misnamed),
            "{asked}"
        );
    }
}

#[test]
fn slice_2_test_2_the_gate_never_sees_a_hidden_test_and_a_misnamed_draft_comes_back_once() {
    let dir = tempfile::tempdir().unwrap();
    let stub = models();
    let shown = TaskSet::load(&tasks().join("shown")).unwrap();
    // The tasks keep tests their text does not show, and each of those
    // holds a number that is nowhere in the text.
    for task in &shown.tasks {
        let kept = std::fs::read_to_string(task.checker.join("test.py")).unwrap();
        assert!(kept.contains("4107") && !task.prompt.contains("4107"));
    }

    // A draft under the wrong name comes back to the solver, which is
    // told what was wrong, tries again, and is let through.
    let (_, results) = carry_out(
        plan(
            &stub,
            "misnames",
            gated("stub-misnames"),
            &["stub-misnames"],
        ),
        dir.path(),
    );
    for line in lines(&results, 0) {
        assert_eq!(
            trail(line),
            [
                "solver>gate:answer",
                "gate>solver:returned",
                "solver>gate:answer",
                "gate>answers:answer"
            ],
            "{line}"
        );
        let steps = line["trail"].as_array().unwrap();
        assert_eq!((&steps[0]["try"], &steps[2]["try"]), (&json!(1), &json!(2)));
        assert_eq!(steps[1]["stage"], "define");
        assert_eq!(steps[3]["gate"]["passed"], true);
        // Two calls to the model and two checks.
        assert_eq!(line["calls"], 4);
        assert_eq!(line["measures"]["passed"], true);
    }
    assert_eq!(
        results["stores"][0]["by_set"]["shown"]["by_role"],
        json!({"gate.handed_back.define": 2, "gate.passed_at_the_second_try": 2})
    );
    // What the solver was told the second time: its draft, and both
    // names.
    let second: Vec<String> = sent_to(&stub)
        .into_iter()
        .map(|(_, asked)| asked)
        .filter(|asked| asked.contains("It failed a check"))
        .collect();
    assert_eq!(second.len(), 2);
    let of_halve = second.iter().find(|asked| asked.contains("halve")).unwrap();
    assert!(of_halve.contains(&block(HALVE[2])), "{of_halve}");
    assert!(of_halve.contains("`halve`") && of_halve.contains("`half`"));
    assert!(of_halve.contains("Give half of n, rounded down."));

    // A solver that gets the name wrong again is not handed its draft a
    // second time: once, and no more. The draft goes on as it is, and
    // the judge fails it.
    let (_, results) = carry_out(
        plan(
            &stub,
            "stubborn",
            gated("stub-stubborn"),
            &["stub-stubborn"],
        ),
        dir.path(),
    );
    for line in lines(&results, 0) {
        assert_eq!(
            trail(line),
            [
                "solver>gate:answer",
                "gate>solver:returned",
                "solver>gate:answer",
                "gate>answers:answer"
            ],
            "{line}"
        );
        assert_eq!(line["trail"][3]["gate"]["passed"], false);
        assert_eq!(line["calls"], 4);
        assert_eq!(line["outcome"], "answer");
        assert_eq!(line["measures"]["usable"], true);
        assert_eq!(line["measures"]["passed"], false);
    }
    let nodes = &results["stores"][0]["nodes"];
    assert_eq!(
        (&nodes["solver"]["calls"], &nodes["gate"]["calls"]),
        (&json!(4), &json!(4))
    );
    assert_eq!(
        results["stores"][0]["by_set"]["shown"]["by_role"],
        json!({"gate.handed_back.define": 2, "gate.failed_at_the_second_try": 2})
    );

    // A draft that does what the task shows, and not what its unseen
    // tests ask, passes the gate and fails the judge: the gate has seen
    // none of them.
    let (_, results) = carry_out(
        plan(&stub, "narrow", gated("stub-narrow"), &["stub-narrow"]),
        dir.path(),
    );
    for line in lines(&results, 0) {
        assert_eq!(trail(line), ["solver>gate:answer", "gate>answers:answer"]);
        assert_eq!(line["trail"][1]["gate"]["passed"], true);
        assert_eq!(line["measures"]["passed"], false);
    }

    // Everything the gate was ever given, in all three stores: an
    // image, its own script's digest, its limits, the task's text as
    // the model had it, and the draft. No file of the task's, and
    // nothing of a test the text does not show.
    let texts: Vec<&str> = shown
        .tasks
        .iter()
        .map(|task| task.prompt.as_str())
        .collect();
    let mut checks = 0;
    for name in ["misnames", "stubborn", "narrow"] {
        for (node, input) in asked_of(
            &dir.path().join(STORES).join(name).join("first"),
            GATE_ADAPTER,
        ) {
            assert_eq!(node, "gate");
            let mut given: Vec<&str> = input
                .as_object()
                .unwrap()
                .keys()
                .map(String::as_str)
                .collect();
            given.sort_unstable();
            assert_eq!(given, ["draft", "image", "limits", "prompt", "script"]);
            assert!(texts.contains(&input["prompt"].as_str().unwrap()));
            assert_eq!(input["image"], shown.image.as_str());
            assert!(!input.to_string().contains("4107"), "{input}");
            assert!(!input.to_string().contains("candidate"), "{input}");
            checks += 1;
        }
    }
    assert_eq!(checks, 4 + 4 + 2);

    // What a solver is handed back is the end of what the gate found,
    // and no more than 2,000 characters of it. This draft defines three
    // hundred functions, and the gate names them all.
    let mut roomy = plan(
        &stub,
        "sprawling",
        gated("stub-sprawling"),
        &["stub-sprawling"],
    );
    roomy.settings.max_tokens = 2_000;
    let (_, results) = carry_out(roomy, dir.path());
    for line in lines(&results, 0) {
        assert_eq!(line["measures"]["passed"], true, "{line}");
    }
    let told: Vec<String> = sent_to(&stub)
        .into_iter()
        .filter(|(model, asked)| model == "stub-sprawling" && asked.contains("It failed a check"))
        .map(|(_, asked)| asked)
        .collect();
    assert_eq!(told.len(), 2);
    for asked in &told {
        let found = asked
            .split("It failed a check:\n")
            .nth(1)
            .unwrap()
            .split("\n\nGive the whole function again")
            .next()
            .unwrap();
        assert_eq!(found.chars().count(), 2_000, "{found}");
        // The end of it, where the last of the names are, and not the
        // start, where the task's own name is.
        assert!(found.ends_with("`f299`."), "{found}");
        assert!(!found.contains("The task names"), "{found}");
    }

    // A reply the solver's own reading could not use is no draft: it
    // goes to the collector as it is, and the gate is not asked.
    let (_, results) = carry_out(
        plan(&stub, "mute", gated("stub-mute"), &["stub-mute"]),
        dir.path(),
    );
    for line in lines(&results, 0) {
        assert_eq!(trail(line), ["solver>answers:unusable"]);
        assert_eq!(
            (&line["outcome"], &line["why"]),
            (&json!("unusable"), &json!("no_block"))
        );
        assert_eq!(line["calls"], 1);
    }
    assert!(asked_of(&dir.path().join(STORES).join("mute/first"), GATE_ADAPTER).is_empty());
}

#[test]
fn slice_2_test_3_a_reviewer_added_to_a_recorded_solo_store_calls_the_stub_only_for_the_reviewer() {
    let dir = tempfile::tempdir().unwrap();
    let stub = models();
    // A recorded solo store, made as stage 2's were: each model alone,
    // with the solver that emits its answer and nothing with it.
    let mut recorded = plan(&stub, "recorded", solo("stub-narrow"), &["stub-narrow"]);
    recorded.experiment = Experiment::EachModelAlone {
        same_offset_again: false,
    };
    recorded.structure = None;
    recorded.prompts = Prompts::default();
    recorded.more_room = None;
    let (_, first) = carry_out(recorded, dir.path());
    assert_eq!(stub.count(), 2);
    for line in lines(&first, 0) {
        assert_eq!(line["measures"]["passed"], false);
    }
    let recorded_store = dir.path().join(STORES).join("recorded");
    let before = every_file(&recorded_store);

    // The same structure with a reviewer after the solver, grown from
    // the recorded store.
    let grown = |stub: &Stub| {
        let mut grown = plan(
            stub,
            "grown",
            reviewed("stub-narrow", Some("stub-fixer")),
            &["stub-narrow", "stub-fixer"],
        );
        grown.experiment = Experiment::AddNodes {
            to: "recorded".to_owned(),
            stores: vec![],
        };
        grown
    };
    let (report, results) = carry_out(grown(&stub), dir.path());
    assert_eq!(report.stores, ["model-0-stub-narrow"]);
    // Nothing was sent in: the recorded tasks were replayed. Both runs
    // were judged.
    assert_eq!((report.sent, report.judged), (0, 2));

    // The stub was called for the reviewer and for nothing else.
    let sent = sent_to(&stub);
    assert_eq!(sent.len(), 4);
    for (model, asked) in &sent[2..] {
        assert_eq!(model, "stub-fixer");
        assert!(asked.starts_with("REVIEW"), "{asked}");
    }
    // The results say so, node by node: the solver's two calls were
    // settled from the recording, and the reviewer's two were made.
    let nodes = &results["stores"][0]["nodes"];
    assert_eq!(
        (
            &nodes["solver"]["calls"],
            &nodes["solver"]["calls_reused"],
            &nodes["solver"]["calls_made"]
        ),
        (&json!(2), &json!(2), &json!(0))
    );
    assert_eq!(
        (
            &nodes["reviewer"]["calls"],
            &nodes["reviewer"]["calls_reused"],
            &nodes["reviewer"]["calls_made"]
        ),
        (&json!(2), &json!(0), &json!(2))
    );
    assert_eq!(
        results["stores"][0]["nodes_added_to"],
        "model-0-stub-narrow"
    );
    assert_eq!(results["stores"][0]["calls_reused_where_identical"], true);
    // The reviewer was shown the task and the recorded draft, and what
    // was a failure alone is a pass with it.
    let of_halve = &sent[2..]
        .iter()
        .find(|(_, asked)| asked.contains("halve"))
        .unwrap()
        .1;
    assert!(of_halve.contains("Give half of n, rounded down."));
    assert!(of_halve.contains(&block(HALVE[1])));
    for line in lines(&results, 0) {
        assert_eq!(line["measures"]["passed"], true);
        assert_eq!(line["calls"], 2);
        assert_eq!(line["calls_reused"], 1);
        // What the solver wrote is counted in what the task cost,
        // though it was not written again.
        let (all, reused) = (
            line["completion_tokens"].as_u64().unwrap(),
            line["completion_tokens_reused"].as_u64().unwrap(),
        );
        assert!(reused > 0 && all > reused, "{line}");
    }
    // The recorded store is as it was, every file of it.
    assert_eq!(every_file(&recorded_store), before);

    // The same structure run from scratch: a solver and a reviewer in a
    // store of their own, with every call made.
    let (_, scratch) = carry_out(
        plan(
            &stub,
            "scratch",
            reviewed("stub-narrow", Some("stub-fixer")),
            &["stub-narrow", "stub-fixer"],
        ),
        dir.path(),
    );
    assert_eq!(stub.count(), 8);
    // The two match, task by task: the same outcome, the same answer,
    // the same verdict, and the same things said between the nodes.
    let stores = dir.path().join(STORES);
    for (here, there) in lines(&results, 0).into_iter().zip(lines(&scratch, 0)) {
        for name in [
            "task", "digest", "outcome", "why", "measures", "from", "trail",
        ] {
            assert_eq!(here[name], there[name], "{name}");
        }
        let task = here["task"].as_str().unwrap();
        let answer = final_text(&stores.join("grown/model-0-stub-narrow"), task);
        assert!(answer.is_some());
        assert_eq!(answer, final_text(&stores.join("scratch/first"), task));
    }
    assert_eq!(
        results["stores"][0]["by_set"]["shown"]["by_role"],
        scratch["stores"][0]["by_set"]["shown"]["by_role"]
    );

    // Carried out again, nothing is asked of anyone and the same files
    // are written.
    let files = every_file(&dir.path().join("out/grown"));
    let (again, _) = carry_out(grown(&stub), dir.path());
    assert_eq!((again.sent, again.judged), (0, 0));
    assert_eq!(stub.count(), 8);
    assert_eq!(every_file(&dir.path().join("out/grown")), files);
}

#[test]
fn nodes_are_added_under_the_names_a_recorded_store_knows_its_tasks_by_and_judged_by_the_plans() {
    let dir = tempfile::tempdir().unwrap();
    let stub = models();
    // Recorded under the first set's names: `sums/add`, `sums/double`.
    let mut recorded = plan(&stub, "recorded", solo("stub-good"), &["stub-good"]);
    recorded.experiment = Experiment::EachModelAlone {
        same_offset_again: false,
    };
    recorded.structure = None;
    recorded.prompts = Prompts::default();
    recorded.more_room = None;
    recorded.task_sets = vec![tasks().join("sums")];
    carry_out(recorded, dir.path());
    assert_eq!(stub.count(), 2);

    // Grown under two other sets. One has `add` in the same words under
    // stricter tests, and the other has it in other words.
    let mut grown = plan(&stub, "grown", reviewed("stub-good", None), &["stub-good"]);
    grown.experiment = Experiment::AddNodes {
        to: "recorded".to_owned(),
        stores: vec!["model-0-stub-good".to_owned()],
    };
    // And under a third, whose one task the store was never sent.
    grown.task_sets = vec![
        tasks().join("sums-strict"),
        tasks().join("sums-reworded"),
        tasks().join("words"),
    ];
    grown.recorded_as = [("sums-strict", "sums"), ("sums-reworded", "sums")]
        .into_iter()
        .map(|(set, known_as)| (set.to_owned(), known_as.to_owned()))
        .collect();
    let (report, results) = carry_out(grown, dir.path());
    // One task is taken up: the one the store was sent in these words.
    // It goes by the plan's name, is judged by the plan's checker, and
    // the line says what the store knows it as.
    assert_eq!((report.sent, report.judged), (0, 1));
    let store = &results["stores"][0];
    let strict = TaskSet::load(&tasks().join("sums-strict")).unwrap();
    let tasks_listed = store["tasks"].as_array().unwrap();
    assert_eq!(tasks_listed.len(), 1);
    assert_eq!(tasks_listed[0]["task"], "sums-strict/add");
    assert_eq!(tasks_listed[0]["known_in_the_store_as"], "sums/add");
    assert_eq!(tasks_listed[0]["digest"], strict.tasks[0].digest.as_str());
    assert_eq!(tasks_listed[0]["measures"]["passed"], true);
    // Five cases, which only the stricter checker has.
    assert_eq!(tasks_listed[0]["measures"]["cases"], 5.0);
    assert_eq!(
        store["tasks_left_out"],
        json!({
            "another_prompt": ["sums-reworded/add"],
            "not_in_the_recorded_store": ["words/reverse"],
        })
    );
    assert_eq!(store["by_set"]["sums-strict"]["tasks"], 1);
    assert_eq!(store["by_set"]["sums-reworded"]["tasks"], 0);
    assert_eq!(store["by_set"]["words"]["tasks"], 0);
    // The one call that was made is the review of the one task: the
    // store's other task, which no set of the plan has, was not
    // replayed.
    assert_eq!(stub.count(), 3);
    let manifest = json_of(&report.manifest);
    assert_eq!(
        manifest["stores"][0]["nodes_added_to"]["known_there_as"],
        json!({"sums-strict/add": "sums/add"})
    );
    assert_eq!(manifest["stores"][0]["nodes_added_to"]["tasks_taken_up"], 1);
    assert_eq!(
        manifest["recorded_as"],
        json!({"sums-strict": "sums", "sums-reworded": "sums"})
    );

    // Two tasks of a plan that are one task of the recorded store: a
    // recorded run would be judged twice, as two tasks. It is refused,
    // and nothing is asked.
    let mut twice = plan(&stub, "twice", reviewed("stub-good", None), &["stub-good"]);
    twice.experiment = Experiment::AddNodes {
        to: "recorded".to_owned(),
        stores: vec![],
    };
    twice.task_sets = vec![tasks().join("sums"), tasks().join("sums-strict")];
    twice.recorded_as = [("sums-strict".to_owned(), "sums".to_owned())].into();
    let refused = Runner::new(twice, dir.path().join("out/twice"))
        .with_stores(dir.path().join(STORES).join("twice"))
        .with_patience(PATIENCE)
        .run()
        .unwrap_err()
        .to_string();
    assert!(
        refused.contains("are both the recorded store's `sums/add`"),
        "{refused}"
    );
    assert_eq!(stub.count(), 3);
}

#[test]
fn nodes_are_not_added_where_the_recorded_answers_could_not_be_reused() {
    let dir = tempfile::tempdir().unwrap();
    let stub = models();
    let mut recorded = plan(&stub, "recorded", solo("stub-good"), &["stub-good"]);
    recorded.experiment = Experiment::EachModelAlone {
        same_offset_again: false,
    };
    recorded.structure = None;
    recorded.prompts = Prompts::default();
    recorded.more_room = None;
    carry_out(recorded, dir.path());
    let calls = stub.count();

    let grown = |name: &str, structure: StructureSpec, models: &[&str], to: &str| {
        let mut grown = plan(&stub, name, structure, models);
        grown.experiment = Experiment::AddNodes {
            to: to.to_owned(),
            stores: vec![],
        };
        grown
    };
    let refused = |plan: Plan| {
        let name = plan.name.clone();
        let error = Runner::new(plan, dir.path().join("out").join(&name))
            .with_stores(dir.path().join(STORES).join(&name))
            .with_patience(PATIENCE)
            .run()
            .unwrap_err()
            .to_string();
        // Nothing was made for it, and nothing asked.
        assert!(
            !dir.path()
                .join(STORES)
                .join(&name)
                .join("model-0-stub-good/bundles")
                .exists(),
            "{name}"
        );
        error
    };
    // Under another prompt for the solver, the recorded call would be
    // made again, at the cost of the first run.
    let mut reworded = grown(
        "reworded",
        reviewed("stub-good", None),
        &["stub-good"],
        "recorded",
    );
    reworded.prompt.user = "{task}\nOne block of Python, please.".to_owned();
    assert!(refused(reworded).contains("of another prompt"));
    // An experiment with no recorded store.
    let nowhere = refused(grown(
        "nowhere",
        reviewed("stub-good", None),
        &["stub-good"],
        "absent",
    ));
    assert!(nowhere.contains("none is there"), "{nowhere}");
    // A recorded solver whose model the plan has no word of.
    let unknown = refused(grown(
        "unknown",
        reviewed("stub-narrow", None),
        &["stub-narrow"],
        "recorded",
    ));
    assert!(unknown.contains("none of this plan's models"), "{unknown}");
    // A structure with three solvers is not grown from one.
    let three = refused(grown(
        "three",
        selected(["stub-good", "stub-good", "stub-good"], "stub-good"),
        &["stub-good"],
        "recorded",
    ));
    assert!(three.contains("has several"), "{three}");
    // A store the recorded experiment has not.
    let mut named = grown(
        "named",
        reviewed("stub-good", None),
        &["stub-good"],
        "recorded",
    );
    named.experiment = Experiment::AddNodes {
        to: "recorded".to_owned(),
        stores: vec!["model-9-nobody".to_owned()],
    };
    assert!(refused(named).contains("no recorded store `model-9-nobody`"));
    assert_eq!(stub.count(), calls);
}

/// Every model call a store recorded: the cap its request stated, and
/// what the endpoint counted as written.
fn written_under(root: &Path) -> Vec<(u64, u64)> {
    let log = log_of(root);
    let caps: BTreeMap<String, u64> = log
        .iter()
        .filter_map(|record| match record {
            RuntimeRecordV1::ActivationCommitted(commit) => Some(commit),
            _ => None,
        })
        .flat_map(|commit| &commit.effect_intents)
        .filter(|intent| intent.adapter == MODEL)
        .map(|intent| {
            let request = ChatRequest::from_input(&intent.input).unwrap();
            (
                intent.id.as_str().to_owned(),
                u64::from(request.settings().max_tokens),
            )
        })
        .collect();
    log.iter()
        .filter_map(|record| match record {
            RuntimeRecordV1::EffectCompleted {
                effect_id,
                result_message: Some(message),
                ..
            } => Some((
                *caps.get(effect_id.as_str())?,
                message.payload["usage"]["completion_tokens"].as_u64()?,
            )),
            _ => None,
        })
        .collect()
}

#[test]
fn slice_2_test_4_more_room_never_writes_more_tokens_than_its_cap() {
    let dir = tempfile::tempdir().unwrap();
    let stub = models();
    // Two models that write at length: one thinks forty words before it
    // answers, and one plans forty words when it is told to plan.
    for (model, cap, whole) in [
        ("stub-thinker", 12, false),
        ("stub-planner", 12, false),
        ("stub-thinker", 30, false),
        ("stub-planner", 30, false),
        ("stub-thinker", 400, true),
        ("stub-planner", 400, true),
    ] {
        let name = format!("{model}-under-{cap}");
        let mut plan = plan(&stub, &name, with_more_room(model), &[model]);
        plan.more_room = Some(MoreRoom { max_tokens: cap });
        let cap = u64::from(cap);
        let (_, results) = carry_out(plan, dir.path());
        let written = written_under(&dir.path().join(STORES).join(&name).join("first"));
        assert_eq!(written.len(), 2, "{name}");
        for (stated, wrote) in &written {
            // The request stated the cap, and no more was written.
            assert_eq!(*stated, cap, "{name}");
            assert!(wrote <= stated, "{name}: {wrote} of {stated}");
            // Short of room, all of it was used.
            assert_eq!(*wrote == cap, !whole, "{name}: {wrote}");
        }
        for line in lines(&results, 0) {
            assert_eq!(line["calls_over_their_cap"], 0, "{name}");
            assert!(line["completion_tokens"].as_u64().unwrap() <= cap, "{name}");
            if whole {
                assert_eq!(line["measures"]["passed"], true, "{name}");
            } else {
                // An answer cut short at the cap is no answer.
                assert_eq!(
                    (&line["outcome"], &line["why"]),
                    (&json!("unusable"), &json!("cut_off"))
                );
            }
        }
        assert_eq!(
            results["stores"][0]["by_set"]["shown"]["calls_over_their_cap"], 0,
            "{name}"
        );
    }
    // The thinker's forty words of thought are counted as thinking,
    // exactly: a piece of the stream for each.
    let (_, results) = carry_out(
        plan(
            &stub,
            "thinks",
            with_more_room("stub-thinker"),
            &["stub-thinker"],
        ),
        dir.path(),
    );
    for line in lines(&results, 0) {
        assert_eq!(line["thinking_tokens"], 40);
        assert_eq!(line["thinking_counted"], "by_pieces");
        assert_eq!(line["thinking_exact"], true);
        assert_eq!(line["tokens_in_no_piece"], 0);
    }

    // The cap is the solver's with more room and no other node's: the
    // reviewer after it keeps the plan's own.
    let mut both = plan(
        &stub,
        "roomy-then-reviewed",
        StructureSpec::SolverReviewer {
            solver: SolverSpec {
                model: "stub-planner".into(),
                more_room: true,
            },
            reviewer: CallerSpec::default(),
        },
        &["stub-planner"],
    );
    both.more_room = Some(MoreRoom { max_tokens: 300 });
    carry_out(both, dir.path());
    let mut stated: Vec<(String, u64)> = asked_of(
        &dir.path().join(STORES).join("roomy-then-reviewed/first"),
        MODEL,
    )
    .into_iter()
    .map(|(node, input)| (node, input["settings"]["max_tokens"].as_u64().unwrap()))
    .collect();
    stated.sort();
    assert_eq!(
        stated,
        [
            ("reviewer".to_owned(), 200),
            ("reviewer".to_owned(), 200),
            ("solver".to_owned(), 300),
            ("solver".to_owned(), 300)
        ]
    );

    // An endpoint that paid the cap no heed would be seen: the results
    // count every call that wrote past what its request stated.
    let mut heedless = plan(
        &stub,
        "heedless",
        with_more_room("stub-heedless"),
        &["stub-heedless"],
    );
    heedless.more_room = Some(MoreRoom { max_tokens: 12 });
    heedless.prompts.plan_first.as_mut().unwrap().user =
        "Write at length.\n{task}\nOne block of Python.".to_owned();
    let (_, results) = carry_out(heedless, dir.path());
    assert_eq!(
        results["stores"][0]["by_set"]["shown"]["calls_over_their_cap"],
        2
    );
    for line in lines(&results, 0) {
        assert_eq!(line["calls_over_their_cap"], 1);
    }

    // An endpoint that sends no stream, for a model that thinks: there
    // are no pieces to count the thinking by, and the results say that
    // the count is an estimate, on every task it is.
    let mut whole = plan(
        &stub,
        "whole",
        with_more_room("stub-whole"),
        &["stub-whole"],
    );
    whole.models[0].thinking = Some("medium".to_owned());
    let (report, results) = carry_out(whole, dir.path());
    for line in lines(&results, 0) {
        assert_eq!(line["thinking_counted"], "by_share_of_characters");
        assert_eq!(line["thinking_exact"], false);
        assert_eq!(line["tokens_in_no_piece"], Value::Null);
        assert_eq!(line["measures"]["passed"], true);
    }
    assert_eq!(
        results["stores"][0]["by_set"]["shown"]["tasks_with_thinking_estimated"],
        2
    );
    // And a comparison that has such an arm says so of it.
    let plan_file = dir.path().join("estimated.json");
    std::fs::write(
        &plan_file,
        json!({
            "name": "an estimate against a count",
            "seed": 1,
            "resamples": 100,
            "arms": [
                {"name": "whole", "results": report.results, "stores": ["first"]},
                {"name": "streamed", "results": dir.path().join("out/thinks/results.json"),
                 "stores": ["first"]},
            ],
        })
        .to_string(),
    )
    .unwrap();
    let compared = graphreact_lab::compare(
        &graphreact_lab::ComparePlan::load(&plan_file).unwrap(),
        &dir.path().join("compared"),
    )
    .unwrap();
    let tokens = &json_of(&compared.comparison)["pairs"][0]["tokens_written_for_a_task"];
    assert_eq!(tokens["a"]["thinking_counted_exactly"], false);
    assert_eq!(tokens["a"]["tasks_with_thinking_estimated"], 2);
    assert_eq!(tokens["b"]["thinking_counted_exactly"], true);
    assert_eq!(tokens["b"]["thinking"], 40.0);
}

#[test]
fn a_structure_under_several_offsets_is_a_store_and_branches_of_it_set_against_each_other() {
    let dir = tempfile::tempdir().unwrap();
    let stub = models();
    // A solver whose answer turns on its seed, at a temperature above
    // nought, with a reviewer that approves whatever it is shown.
    let mut several = plan(
        &stub,
        "offsets",
        reviewed("stub-seeded", Some("stub-good")),
        &["stub-seeded", "stub-good"],
    );
    several.experiment = Experiment::Structure {
        offsets: 4,
        same_offset_again: true,
    };
    several.settings.temperature = 0.8;
    let (report, results) = carry_out(several, dir.path());
    assert_eq!(
        report.stores,
        ["first", "repeat-1", "repeat-2", "repeat-3", "same-offset"]
    );
    // Two tasks sent once, and judged in every store.
    assert_eq!((report.sent, report.judged), (2, 10));
    // Every call was made in every store: another offset is another
    // seed and so another request, and the last store makes every call
    // again on purpose.
    assert_eq!(stub.count(), 20);
    let stores = results["stores"].as_array().unwrap();
    for (at, store) in stores.iter().enumerate().skip(1).take(3) {
        assert_eq!(store["offset"], 4 + at as u64);
        assert_eq!(store["branch_of"], "first");
        assert_eq!(store["against_the_first"]["every_seed_differs"], true);
    }
    // Made again under the same offset, the same requests got the same
    // answers.
    assert_eq!(stores[4]["offset"], 4);
    assert_eq!(
        stores[4]["against_the_first"]["identical_but_for_time"],
        true
    );

    // The offsets are set against each other, and the store that was
    // made again is not one of them.
    let across = &results["across_offsets"]["by_set"]["shown"];
    assert_eq!(
        across["stores"],
        json!(["first", "repeat-1", "repeat-2", "repeat-3"])
    );
    assert_eq!(across["tasks_compared"], 2);
    // What each store passed is what its solver's seeds were: a task
    // passed where the seed was even.
    let mut passed_somewhere = 0_u32;
    for store in stores.iter().take(4) {
        for line in store["tasks"].as_array().unwrap() {
            let even = line["seeds"][0].as_u64().unwrap() % 2 == 0;
            assert_eq!(line["measures"]["passed"], even, "{line}");
            passed_somewhere += u32::from(even);
        }
        let name = store["store"].as_str().unwrap();
        assert_eq!(across["passed"][name], store["by_set"]["shown"]["passed"]);
    }
    // Eight seeds: not all of one kind, so the offsets do differ.
    assert!((1..8).contains(&passed_somewhere), "{passed_somewhere}");

    // The several stores are one arm of a comparison, read from the
    // results as they were written.
    let plan_file = dir.path().join("compare.json");
    std::fs::write(
        &plan_file,
        json!({
            "name": "offsets against the first",
            "seed": 1,
            "resamples": 200,
            "arms": [
                {"name": "all four", "results": report.results,
                 "stores": ["first", "repeat-1", "repeat-2", "repeat-3"]},
                {"name": "the first", "results": report.results, "stores": ["first"]},
            ],
        })
        .to_string(),
    )
    .unwrap();
    let compared = graphreact_lab::compare(
        &graphreact_lab::ComparePlan::load(&plan_file).unwrap(),
        &dir.path().join("compared"),
    )
    .unwrap();
    let pair = &json_of(&compared.comparison)["pairs"][0];
    assert_eq!(pair["tasks_compared"], 2);
    assert!(
        (pair["pass_rate"]["a"].as_f64().unwrap() - f64::from(passed_somewhere) / 8.0).abs()
            < 1e-12
    );
    assert!(pair["interval"].is_array());
    assert!(pair.get("exact_test_two_sided").is_none());
    assert!(
        pair["tokens_written_for_a_task"]["a"]["all"]
            .as_f64()
            .unwrap()
            > 0.0
    );
}

#[test]
fn a_selector_asks_only_where_there_is_a_choice_and_a_reviewer_that_cannot_be_read_gives_no_answer()
{
    let dir = tempfile::tempdir().unwrap();
    let stub = models();
    // Two solvers give the same right answer and the third gives none:
    // there is one text to choose from, and the selector does not ask.
    let (_, results) = carry_out(
        plan(
            &stub,
            "one-text",
            selected(["stub-good", "stub-fixer", "stub-mute"], "stub-picker"),
            &["stub-good", "stub-fixer", "stub-mute", "stub-picker"],
        ),
        dir.path(),
    );
    for line in lines(&results, 0) {
        assert_eq!(line["measures"]["passed"], true);
        assert_eq!(line["from"], "selector");
        // Three calls: the solvers', and none of the selector's.
        assert_eq!(line["calls"], 3);
        let last = line["trail"].as_array().unwrap().last().unwrap();
        assert_eq!((&last["asked"], &last["of"]), (&json!(false), &json!(1)));
    }
    assert_eq!(results["stores"][0]["nodes"]["selector"]["calls"], 0);
    assert_eq!(
        results["stores"][0]["by_set"]["shown"]["by_role"],
        json!({"selector.not_asked": 2})
    );
    assert!(sent_to(&stub)
        .iter()
        .all(|(_, asked)| !asked.starts_with("SELECT")));

    // Two of the three give the same text and one another: two are
    // shown, each once.
    let (_, results) = carry_out(
        plan(
            &stub,
            "two-texts",
            selected(["stub-narrow", "stub-good", "stub-narrow"], "stub-picker"),
            &["stub-narrow", "stub-good", "stub-picker"],
        ),
        dir.path(),
    );
    for line in lines(&results, 0) {
        let last = line["trail"].as_array().unwrap().last().unwrap();
        assert_eq!(
            (&last["asked"], &last["chosen"], &last["of"]),
            (&json!(true), &json!(2), &json!(2))
        );
        assert_eq!(line["measures"]["passed"], true);
    }
    let shown: Vec<String> = sent_to(&stub)
        .into_iter()
        .map(|(_, asked)| asked)
        .filter(|asked| asked.starts_with("SELECT"))
        .collect();
    assert_eq!(shown.len(), 2);
    assert!(shown[0].contains("Answer 2:") && !shown[0].contains("Answer 3:"));

    // No solver gives an answer that can be used: the outcome is
    // unusable, and says that is why.
    let (_, results) = carry_out(
        plan(
            &stub,
            "no-text",
            selected(["stub-mute", "stub-mute", "stub-mute"], "stub-picker"),
            &["stub-mute", "stub-picker"],
        ),
        dir.path(),
    );
    for line in lines(&results, 0) {
        assert_eq!(
            (&line["outcome"], &line["why"]),
            (&json!("unusable"), &json!("none_usable"))
        );
        assert_eq!(line["measures"]["usable"], false);
    }
    // A selector that names none of the answers has made no choice.
    let (_, results) = carry_out(
        plan(
            &stub,
            "no-choice",
            selected(["stub-narrow", "stub-good", "stub-misnames"], "stub-good"),
            &["stub-narrow", "stub-good", "stub-misnames"],
        ),
        dir.path(),
    );
    for line in lines(&results, 0) {
        assert_eq!(
            (&line["outcome"], &line["why"]),
            (&json!("unusable"), &json!("no_choice"))
        );
    }

    // A review that begins with neither word is no answer, and the
    // draft is not passed on in its place, right as it was.
    let (_, results) = carry_out(
        plan(
            &stub,
            "mumbled",
            reviewed("stub-good", Some("stub-mumbler")),
            &["stub-good", "stub-mumbler"],
        ),
        dir.path(),
    );
    for line in lines(&results, 0) {
        assert_eq!(
            (&line["outcome"], &line["why"]),
            (&json!("unusable"), &json!("no_verdict"))
        );
        assert_eq!(line["measures"]["passed"], false);
        assert_eq!(line["from"], "reviewer");
    }
    assert_eq!(
        results["stores"][0]["by_set"]["shown"]["by_role"],
        json!({"reviewer.unusable.no_verdict": 2})
    );
    // And a solver's reply that could not be read is not reviewed.
    let (_, results) = carry_out(
        plan(
            &stub,
            "nothing-to-review",
            reviewed("stub-mute", Some("stub-fixer")),
            &["stub-mute", "stub-fixer"],
        ),
        dir.path(),
    );
    for line in lines(&results, 0) {
        assert_eq!(trail(line), ["solver>answers:unusable"]);
        assert_eq!(line["calls"], 1);
    }
}

#[test]
fn a_plan_whose_structure_cannot_be_built_is_refused_before_anything_is_made() {
    let dir = tempfile::tempdir().unwrap();
    let stub = models();
    let refused = |plan: Plan| {
        let error = Runner::new(plan, dir.path().join("out"))
            .with_patience(PATIENCE)
            .run()
            .unwrap_err()
            .to_string();
        assert!(!dir.path().join("out").exists(), "{error}");
        error
    };
    // A role with no prompt.
    let mut promptless = plan(&stub, "p", reviewed("stub-good", None), &["stub-good"]);
    promptless.prompts.reviewer = None;
    assert!(refused(promptless).contains("prompts.reviewer"));
    let mut tryless = plan(&stub, "p", gated("stub-good"), &["stub-good"]);
    tryless.prompts.second_try = None;
    assert!(refused(tryless).contains("prompts.second_try"));
    // A prompt that does not put to the model what its role is shown.
    let mut draftless = plan(&stub, "p", reviewed("stub-good", None), &["stub-good"]);
    draftless.prompts.reviewer.as_mut().unwrap().user = "REVIEW {task}".to_owned();
    assert!(refused(draftless).contains("{draft}"));
    // More room with no cap, and with no prompt that asks for a plan.
    let mut capless = plan(
        &stub,
        "p",
        with_more_room("stub-planner"),
        &["stub-planner"],
    );
    capless.more_room = None;
    assert!(refused(capless).contains("more_room"));
    let mut planless = plan(
        &stub,
        "p",
        with_more_room("stub-planner"),
        &["stub-planner"],
    );
    planless.prompts.plan_first = None;
    assert!(refused(planless).contains("prompts.plan_first"));
    // A model the plan has not.
    let unknown = plan(
        &stub,
        "p",
        reviewed("stub-good", Some("stub-fixer")),
        &["stub-good"],
    );
    assert!(refused(unknown).contains("`stub-fixer`"));
    // Two solvers and a selector.
    let two = plan(
        &stub,
        "p",
        StructureSpec::Selector {
            solvers: vec![
                SolverSpec::plain("stub-good"),
                SolverSpec::plain("stub-good"),
            ],
            selector: CallerSpec::default(),
        },
        &["stub-good"],
    );
    assert!(refused(two).contains("names 2"));
    // A structure where the experiment is of a solver alone, and none
    // where it takes one.
    let mut alone = plan(&stub, "p", solo("stub-good"), &["stub-good"]);
    alone.experiment = Experiment::EachModelAlone {
        same_offset_again: false,
    };
    assert!(refused(alone).contains("of a solver alone"));
    let mut none = plan(&stub, "p", solo("stub-good"), &["stub-good"]);
    none.structure = None;
    assert!(refused(none).contains("states none"));
    let mut no_offsets = plan(&stub, "p", solo("stub-good"), &["stub-good"]);
    no_offsets.experiment = Experiment::Structure {
        offsets: 0,
        same_offset_again: false,
    };
    assert!(refused(no_offsets).contains("no offset"));
    // Names for a recorded store's tasks, where no nodes are added to
    // one.
    let mut named = plan(&stub, "p", solo("stub-good"), &["stub-good"]);
    named.recorded_as = [("shown".to_owned(), "other".to_owned())].into();
    assert!(refused(named).contains("adds nodes to none"));
    assert_eq!(stub.count(), 0);
}

#[test]
fn a_plan_is_read_with_its_structure_its_prompts_and_its_room_and_an_older_plan_as_it_was() {
    let dir = tempfile::tempdir().unwrap();
    let written = json!({
        "name": "from a file",
        "experiment": {"kind": "add_nodes", "to": "stage-2-screening", "stores": ["model-1-x"]},
        "models": [
            {"name": "x", "digest": "sha256:1", "base_url": "http://127.0.0.1:1/v1",
             "runtime": "stub", "thinking": "medium"},
            {"name": "y", "base_url": "http://127.0.0.1:1/v1", "runtime": "stub"},
        ],
        "task_sets": ["sets/strict"],
        "prompt": {"label": "plain", "user": "{task}"},
        "prompts": {
            "reviewer": {"label": "review", "user": "{task} {draft}"},
            "selector": {"label": "pick", "user": "{task} {answers}", "each": "{n} {answer}"},
        },
        "settings": {
            "temperature": 0.0, "top_p": 1.0, "max_tokens": 1024, "stop": [],
            "frequency_penalty": 0.0, "presence_penalty": 0.0,
            "reasoning_effort": "none", "context_length": 4096,
        },
        "more_room": {"max_tokens": 3000},
        "structure": {"kind": "solver_reviewer", "solver": {"model": "x"}, "reviewer": {"model": "y"}},
        "recorded_as": {"strict": "first"},
    });
    let file = dir.path().join("plan.json");
    std::fs::write(&file, written.to_string()).unwrap();
    let plan = Plan::load(&file).unwrap();
    assert_eq!(
        plan.experiment,
        Experiment::AddNodes {
            to: "stage-2-screening".into(),
            stores: vec!["model-1-x".into()]
        }
    );
    assert_eq!(plan.structure, Some(reviewed("x", Some("y"))));
    assert_eq!(plan.models[0].thinking.as_deref(), Some("medium"));
    assert_eq!(plan.models[1].thinking, None);
    assert_eq!(plan.more_room, Some(MoreRoom { max_tokens: 3000 }));
    assert_eq!(plan.recorded_as["strict"], "first");
    assert_eq!(plan.prompts.selector.as_ref().unwrap().each, "{n} {answer}");
    assert!(plan.prompts.plan_first.is_none());
    assert_eq!(plan.task_sets, [dir.path().join("sets/strict")]);
    // The several offsets, with what is left out taken as one and no.
    let offsets: Experiment =
        serde_json::from_value(json!({"kind": "structure", "offsets": 5})).unwrap();
    assert_eq!(
        offsets,
        Experiment::Structure {
            offsets: 5,
            same_offset_again: false
        }
    );
    assert_eq!(
        serde_json::from_value::<Experiment>(json!({"kind": "structure"})).unwrap(),
        Experiment::Structure {
            offsets: 1,
            same_offset_again: false
        }
    );
    // A word a plan has no use for is still refused.
    let mut misspelt = written.clone();
    misspelt["prompts"]["reviwer"] = json!({"label": "r", "user": "{task}"});
    std::fs::write(&file, misspelt.to_string()).unwrap();
    assert!(Plan::load(&file).is_err());

    // The plans of the two stages that were run read as they did, and
    // say nothing of a structure when they are written out.
    let experiments = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../experiments");
    for stage in ["stage-1-again", "stage-2-screening"] {
        let plan = Plan::load(&experiments.join(stage).join("plan.json")).unwrap();
        assert!(plan.structure.is_none() && plan.more_room.is_none());
        let again = serde_json::to_value(&plan).unwrap();
        for word in ["structure", "prompts", "more_room", "recorded_as"] {
            assert!(again.get(word).is_none(), "{stage}: {word}");
        }
        assert!(again["models"][0].get("thinking").is_none());
    }
}

#[test]
fn where_the_runtime_is_ollama_a_models_word_to_think_by_is_set_against_what_the_server_says() {
    let dir = tempfile::tempdir().unwrap();
    let stub = models();
    // A server with two models. It lists one as able to think and says
    // nothing of the kind of the other.
    stub.as_ollama(
        "0.40.16",
        &[("stub-thinker", "aaaa"), ("stub-planner", "bbbb")],
    );
    stub.loads_with_context(4096);
    stub.defines(
        "stub-thinker",
        json!({"capabilities": ["completion", "thinking"], "parameters": ""}),
    );
    let on_ollama = |name: &str, structure: StructureSpec, model: &str, word: Option<&str>| {
        let mut plan = plan(&stub, name, structure, &[model]);
        plan.models[0].runtime = "ollama".to_owned();
        plan.models[0].runtime_version = None;
        plan.models[0].digest = Some(
            if model == "stub-thinker" {
                "sha256:aaaa"
            } else {
                "sha256:bbbb"
            }
            .to_owned(),
        );
        plan.models[0].thinking = word.map(str::to_owned);
        plan
    };
    let refused = |plan: Plan| {
        let name = plan.name.clone();
        Runner::new(plan, dir.path().join("out").join(&name))
            .with_stores(dir.path().join(STORES).join(&name))
            .with_patience(PATIENCE)
            .run()
            .unwrap_err()
            .to_string()
    };
    // A word for a model the server does not list as able to think.
    let cannot = refused(on_ollama(
        "cannot",
        with_more_room("stub-planner"),
        "stub-planner",
        Some("medium"),
    ));
    assert!(
        cannot.contains("does not list the model as able to think"),
        "{cannot}"
    );
    // No word for one it does: more room is thinking where the model
    // can think, and the plan has to say by what word.
    let can = refused(on_ollama(
        "can",
        with_more_room("stub-thinker"),
        "stub-thinker",
        None,
    ));
    assert!(can.contains("lists the model as able to think"), "{can}");
    assert_eq!(stub.count(), 0);

    // Where the plan and the server agree, the experiment runs, each
    // model in its own way.
    for (name, model, word, effort) in [
        ("thinks", "stub-thinker", Some("medium"), "medium"),
        ("plans", "stub-planner", None, "none"),
    ] {
        let (_, results) = carry_out(
            on_ollama(name, with_more_room(model), model, word),
            dir.path(),
        );
        for line in lines(&results, 0) {
            assert_eq!(line["measures"]["passed"], true, "{name}: {line}");
        }
        let asked = &asked_of(&dir.path().join(STORES).join(name).join("first"), MODEL)[0].1;
        assert_eq!(asked["settings"]["reasoning_effort"], effort, "{name}");
    }
    // A solver without more room is not asked to think, and what its
    // model can do is not the plan's to say: stage 2's own plans give
    // no model a word.
    let (_, results) = carry_out(
        on_ollama("plain", solo("stub-thinker"), "stub-thinker", None),
        dir.path(),
    );
    for line in lines(&results, 0) {
        assert_eq!(line["measures"]["passed"], true);
        assert_eq!(line["thinking_tokens"], 0);
    }
}

/// Every role's prompt as it is proposed for a real run, read from
/// `experiments/slice-2/prompts.json`: the versions each would give its
/// component.
fn proposed_versions() -> Vec<(&'static str, String)> {
    #[derive(serde::Deserialize)]
    struct Proposed {
        prompt: PromptSpec,
        prompts: Prompts,
    }
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../experiments/slice-2/prompts.json");
    let proposed: Proposed = serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
    let with = |spec: &PromptSpec, slots: &[&str]| {
        let prompt =
            graphreact_lab::Prompt::with_slots(spec.label.clone(), spec.user.clone(), slots)
                .unwrap();
        match &spec.system {
            Some(system) => prompt.with_system(system.clone()),
            None => prompt,
        }
    };
    let solver = proposed.prompt.prompt().unwrap();
    let plan_first = with(proposed.prompts.plan_first.as_ref().unwrap(), &["{task}"]);
    let second_try = with(
        proposed.prompts.second_try.as_ref().unwrap(),
        &["{task}", "{draft}", "{error}"],
    );
    let reviewer = proposed.prompts.reviewer.as_ref().unwrap();
    let reviewer = graphreact_lab::review_prompt(
        reviewer.label.clone(),
        reviewer.system.as_deref(),
        reviewer.user.clone(),
    )
    .unwrap();
    let selector = proposed.prompts.selector.as_ref().unwrap();
    let selector = graphreact_lab::SelectorPrompt::new(
        selector.label.clone(),
        selector.system.as_deref(),
        selector.user.clone(),
        selector.each.clone(),
    )
    .unwrap();
    vec![
        ("the solver, as stages 1 and 2 ran it", solver.version()),
        (
            "the solver that carries its task",
            graphreact_lab::carrying_version(&solver, None),
        ),
        (
            "the solver that can be handed a draft back",
            graphreact_lab::carrying_version(&solver, Some(&second_try)),
        ),
        (
            "the solver told to plan",
            graphreact_lab::carrying_version(&plan_first, None),
        ),
        ("the reviewer", graphreact_lab::reviewer_version(&reviewer)),
        ("the selector", selector.version()),
    ]
}

#[test]
fn every_roles_prompt_as_proposed_has_its_slots_and_the_solvers_is_the_one_stage_2_ran_under() {
    let versions = proposed_versions();
    // The solver's prompt is stage 2's, word for word: its version is
    // the one in stage 2's manifest. So a node added after a solver of
    // stage 2's is added under the prompt that solver was asked under,
    // and what it was answered is reused.
    let manifest = json_of(
        &Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../experiments/stage-2-screening/out/manifest.json"),
    );
    assert_eq!(manifest["prompt"]["version"], versions[0].1.as_str());
    // Each prompt held every slot its role fills, or it would not have
    // been built. And each is pinned: a prompt that is edited has
    // another version, and that has to be meant.
    let said: Vec<(&str, &str)> = versions
        .iter()
        .map(|(role, version)| (*role, version.as_str()))
        .collect();
    assert_eq!(
        said,
        [
            (
                "the solver, as stages 1 and 2 ran it",
                "one-block-e7958dd40064"
            ),
            ("the solver that carries its task", "one-block-ff84caf3f49c"),
            (
                "the solver that can be handed a draft back",
                "one-block-f6cacbee5958"
            ),
            ("the solver told to plan", "plan-then-block-830bdad413c4"),
            ("the reviewer", "review-35a3d722e027"),
            ("the selector", "select-3afe5cd93f15"),
        ]
    );
}
