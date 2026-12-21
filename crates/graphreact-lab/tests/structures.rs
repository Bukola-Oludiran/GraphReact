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

use graphreact_lab::stub::{Fault, Stub, StubAnswer};
use graphreact_lab::{
    read_arm, selecting_gate_version, turn_of, ArmSpec, CallerSpec, ChatRequest, CodeJudge,
    Experiment, HandedInAs, ModelSpec, MoreRoom, Plan, PromptSpec, Prompts, ReadsChoice,
    ReadsVerdict, RecordedOf, Report, ReviewerPromptSpec, Room, RunError, Runner, Sampling, Seeds,
    SelectorPromptSpec, SolverSpec, StructureSpec, TaskSet, GATE_ADAPTER, MODEL, STORES,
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
/// A reviewer asked to say what it checked first does, and then gives
/// its verdict on a line of its own.
/// As a selector: `picker` says why and then names the right function
/// among those shown, by its number on a line of its own; any other
/// names none. `fencer` and `namer` choose as `picker` does and say it
/// otherwise: the one puts the number alone inside a fence, as if it
/// were code, and the other names the answer by the word it was shown
/// under.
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
            // What it checked comes first where it was asked for, and
            // speaks of both verdicts: neither is the one it gives.
            let first = if asked.starts_with("REVIEW AND SAY WHY") {
                "I ran the examples. Whether it is approved or revised turns on them.\n\n"
            } else {
                ""
            };
            return match model {
                "stub-fixer" if asked.contains(&block(right)) => {
                    StubAnswer::text(format!("{first}APPROVED"))
                }
                "stub-fixer" => StubAnswer::text(format!("{first}REVISED\n\n{}", block(right))),
                "stub-mumbler" => StubAnswer::text("It looks fine to me."),
                _ => StubAnswer::text(format!("{first}Approved.")),
            };
        }
        if asked.starts_with("SELECT") {
            let chosen =
                (1..=3).find(|n| asked.contains(&format!("Answer {n}:\n{}", block(right))));
            return match chosen {
                Some(n) if model == "stub-picker" => StubAnswer::text(format!(
                    "Of the 3 answers, answer {n} does what the task asks.\n\n{n}"
                )),
                Some(n) if model == "stub-fencer" => StubAnswer::text(format!(
                    "Answer {n} does what the task asks.\n\n```\n{n}\n```"
                )),
                Some(n) if model == "stub-namer" => StubAnswer::text(format!(
                    "The others fail an example the task shows.\n\nAnswer {n}"
                )),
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
        reviewer: Some(ReviewerPromptSpec {
            label: "review".to_owned(),
            system: None,
            user: "REVIEW\n{task}\n\nThe draft:\n```python\n{draft}```\n\nSay APPROVED, or REVISED and the whole answer in one block.".to_owned(),
            verdict: ReadsVerdict::FirstWord,
        }),
        selector: Some(SelectorPromptSpec {
            label: "pick".to_owned(),
            system: None,
            user: "SELECT\n{task}\n\n{answers}Say why in a few sentences, then give the number of the answer that is right on a line of its own."
                .to_owned(),
            each: "Answer {n}:\n```python\n{answer}```\n\n".to_owned(),
            choice: ReadsChoice::default(),
        }),
    }
}

/// The prompt of a reviewer that says what it checked before it gives
/// its verdict, which is read from the last line that is one.
fn says_what_it_checked() -> ReviewerPromptSpec {
    ReviewerPromptSpec {
        label: "review-and-say".to_owned(),
        system: None,
        user: "REVIEW AND SAY WHY\n{task}\n\nThe draft:\n```python\n{draft}```\n\nSay what you checked. Then APPROVED or REVISED on a line of its own, and the whole answer in one block if revised.".to_owned(),
        verdict: ReadsVerdict::LastLine,
    }
}

/// The cap the plans here state for a solver told to plan, and for one
/// allowed to think.
const PLAN_CAP: u32 = 400;
const THINK_CAP: u32 = 600;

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
        only_tasks: None,
        structure: Some(structure),
        prompts: prompts(),
        more_room: Some(MoreRoom {
            plan: Some(PLAN_CAP),
            think: Some(THINK_CAP),
        }),
        recorded_as: BTreeMap::new(),
    }
}

fn solo(model: &str) -> StructureSpec {
    StructureSpec::Solo {
        solver: SolverSpec::plain(model),
    }
}

fn told_to_plan(model: &str) -> StructureSpec {
    StructureSpec::Solo {
        solver: SolverSpec::with_room(model, Room::Plan),
    }
}

fn allowed_to_think(model: &str) -> StructureSpec {
    StructureSpec::Solo {
        solver: SolverSpec::with_room(model, Room::Think),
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

/// Copy a directory and all under it.
fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap() {
        let path = entry.unwrap().path();
        let to = to.join(path.file_name().unwrap());
        if path.is_dir() {
            copy_dir(&path, &to);
        } else {
            std::fs::copy(&path, &to).unwrap();
        }
    }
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
    /// Whether its reviewer is the one that says what it checked first.
    says_first: bool,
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
            says_first: false,
        },
        Wanted {
            name: "solo-with-more-room-thinking",
            structure: allowed_to_think("stub-thinker"),
            models: &["stub-thinker"],
            from: "solver",
            calls: 1,
            trail: &["solver>answers:answer"],
            by_role: json!({}),
            says_first: false,
        },
        Wanted {
            name: "solo-with-more-room-planning",
            structure: told_to_plan("stub-planner"),
            models: &["stub-planner"],
            from: "solver",
            calls: 1,
            trail: &["solver>answers:answer"],
            by_role: json!({}),
            says_first: false,
        },
        Wanted {
            name: "solver-and-reviewer",
            structure: reviewed("stub-good", None),
            models: &["stub-good"],
            from: "reviewer",
            calls: 2,
            trail: &["solver>reviewer:answer", "reviewer>answers:answer"],
            by_role: json!({"reviewer.approved": 2}),
            says_first: false,
        },
        Wanted {
            name: "solver-and-gate",
            structure: gated("stub-good"),
            models: &["stub-good"],
            from: "gate",
            calls: 2,
            trail: &["solver>gate:answer", "gate>answers:answer"],
            by_role: json!({"gate.passed_at_the_first_try": 2}),
            says_first: false,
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
            says_first: false,
        },
        Wanted {
            // The same, with a reviewer that says what it checked and
            // then gives its verdict on a line of its own. What it says
            // first speaks of both verdicts and decides nothing.
            name: "solver-and-a-reviewer-that-says-what-it-checked",
            structure: reviewed("stub-narrow", Some("stub-fixer")),
            models: &["stub-narrow", "stub-fixer"],
            from: "reviewer",
            calls: 2,
            trail: &["solver>reviewer:answer", "reviewer>answers:answer"],
            by_role: json!({"reviewer.revised": 2}),
            says_first: true,
        },
        Wanted {
            // Three answers, one of them right: the second solver's.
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
            // It is shown first for one task and second for the other.
            by_role: json!({
                "selector.asked": 2,
                "selector.chose_1": 1,
                "selector.chose_2": 1,
                "selector.took_the_answer_of.solver-2": 2,
            }),
            says_first: false,
        },
    ];
    for wanted in wanted {
        let name = wanted.name;
        let mut plan = plan(&stub, name, wanted.structure.clone(), wanted.models);
        if wanted.says_first {
            plan.prompts.reviewer = Some(says_what_it_checked());
        }
        let (report, results) = carry_out(plan, dir.path());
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
        .filter(|(model, asked)| model == "stub-fixer" && asked.starts_with("REVIEW\n"))
        .map(|(_, asked)| asked)
        .collect();
    assert_eq!(reviews.len(), 2);
    let of_halve = reviews
        .iter()
        .find(|asked| asked.contains("halve"))
        .unwrap();
    assert!(of_halve.contains("Give half of n, rounded down."));
    assert!(of_halve.contains(&block(HALVE[1])));

    // The reviewer that says what it checked was asked in its own
    // words, and its verdict was read from the line it stands on: the
    // outcome is the reviewer's function and not the draft.
    let said_first: Vec<String> = sent_to(&stub)
        .into_iter()
        .filter(|(_, asked)| asked.starts_with("REVIEW AND SAY WHY"))
        .map(|(_, asked)| asked)
        .collect();
    assert_eq!(said_first.len(), 2);
    let stores = dir.path().join(STORES);
    let said = stores.join("solver-and-a-reviewer-that-says-what-it-checked/first");
    assert_eq!(final_text(&said, "shown/halve").as_deref(), Some(HALVE[0]),);
    // The two reviewers are two versions of one component: the way a
    // reply is read is part of what a reviewer is.
    let reviewer_of = |name: &str| {
        let manifest = json_of(&dir.path().join("out").join(name).join("manifest.json"));
        let version = manifest["stores"][0]["nodes"]["reviewer"]["version"]
            .as_str()
            .unwrap()
            .to_owned();
        // The manifest states the prompt, its version and how it reads.
        assert_eq!(manifest["prompts"]["reviewer"]["version"], version.as_str());
        (
            version,
            manifest["prompts"]["reviewer"]["verdict"]
                .as_str()
                .unwrap()
                .to_owned(),
        )
    };
    let (first_word, reads_first) = reviewer_of("solver-and-a-reviewer-of-another-model");
    let (last_line, reads_last) = reviewer_of("solver-and-a-reviewer-that-says-what-it-checked");
    assert_eq!(
        (reads_first.as_str(), reads_last.as_str()),
        ("first_word", "last_line")
    );
    assert!(first_word.starts_with("review-") && last_line.starts_with("review-and-say-"));
    assert_ne!(first_word, last_line);

    // More room, of two kinds, each under the cap the plan states for
    // it and not the plan's own. The solver allowed to think asks under
    // the solver's own prompt, with the word the plan gives its model.
    // The solver told to plan asks under the prompt that says so, and
    // is not let think.
    let thinking = &asked_of(&stores.join("solo-with-more-room-thinking/first"), MODEL)[0].1;
    assert_eq!(thinking["settings"]["reasoning_effort"], "medium");
    assert_eq!(thinking["settings"]["max_tokens"], THINK_CAP);
    assert!(thinking["messages"][1]["content"]
        .as_str()
        .unwrap()
        .ends_with("Answer with one block of Python."));
    let planning = &asked_of(&stores.join("solo-with-more-room-planning/first"), MODEL)[0].1;
    assert_eq!(planning["settings"]["reasoning_effort"], "none");
    assert_eq!(planning["settings"]["max_tokens"], PLAN_CAP);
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
    // solvers, turned by the task, whatever order they came in. How far
    // it is turned is worked out from the task's name: one place for
    // one of these tasks and none for the other.
    assert_eq!(
        (turn_of("shown/halve", 3), turn_of("shown/total", 3)),
        (1, 0)
    );
    let selections: Vec<String> = sent_to(&stub)
        .into_iter()
        .filter(|(_, asked)| asked.starts_with("SELECT"))
        .map(|(_, asked)| asked)
        .collect();
    assert_eq!(selections.len(), 2);
    for [right, narrow, misnamed] in [HALVE, TOTAL] {
        let asked = selections
            .iter()
            .find(|asked| asked.contains(&block(right)))
            .unwrap();
        let at = |answer: &str| asked.find(&block(answer)).unwrap();
        if right == HALVE[0] {
            // Turned one place: the second solver's, the third's, and
            // then the first's.
            assert!(
                at(right) < at(misnamed) && at(misnamed) < at(narrow),
                "{asked}"
            );
        } else {
            assert!(
                at(narrow) < at(right) && at(right) < at(misnamed),
                "{asked}"
            );
        }
    }
    // And the outcome says so: how far the order was turned, whose
    // answers were shown in which order, which number was named and
    // whose answer that was.
    let results = json_of(
        &dir.path()
            .join("out/three-models-and-a-selector/results.json"),
    );
    let said: Vec<Value> = lines(&results, 0)
        .iter()
        .map(|line| {
            let last = line["trail"].as_array().unwrap().last().unwrap();
            json!([
                last["turn"],
                last["shown"],
                last["chosen"],
                last["chosen_from"]
            ])
        })
        .collect();
    assert_eq!(
        said,
        [
            json!([1, ["solver-2", "solver-3", "solver-1"], 1, "solver-2"]),
            json!([0, ["solver-1", "solver-2", "solver-3"], 2, "solver-2"]),
        ]
    );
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
            "task",
            "digest",
            "outcome",
            "why",
            "measures",
            "from",
            "trail",
            "review",
            "answer_sha256",
        ] {
            assert_eq!(here[name], there[name], "{name}");
        }
        // The line says what the review was, and holds a digest of the
        // answer that was judged. The trail holds one of every text
        // that passed between the nodes: the draft's and the answer's.
        assert_eq!(here["review"], "revised");
        let task = here["task"].as_str().unwrap();
        let answer = final_text(&stores.join("grown/model-0-stub-narrow"), task);
        assert!(answer.is_some());
        assert_eq!(answer, final_text(&stores.join("scratch/first"), task));
        let digest = graphreact_lab::answer_digest(answer.as_deref().unwrap());
        assert_eq!(here["answer_sha256"], digest.as_str());
        let steps = here["trail"].as_array().unwrap();
        assert_eq!(steps[1]["text_sha256"], digest.as_str());
        assert_ne!(steps[0]["text_sha256"], steps[1]["text_sha256"]);
    }
    assert_eq!(
        results["stores"][0]["by_set"]["shown"]["by_role"],
        scratch["stores"][0]["by_set"]["shown"]["by_role"]
    );
    // And a comparison of the two says it of every task: the draft, the
    // answer, the review, the verdict, the trail, and what the task
    // cost in calls and tokens, where one of the two reused the
    // solver's call and the other made it.
    let plan_file = dir.path().join("agreement.json");
    std::fs::write(
        &plan_file,
        json!({
            "name": "by replay against from scratch",
            "seed": 1,
            "resamples": 100,
            "arms": [
                {"name": "by replay", "results": report.results,
                 "stores": ["model-0-stub-narrow"]},
                {"name": "from scratch", "results": dir.path().join("out/scratch/results.json"),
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
    assert_eq!(
        json_of(&compared.comparison)["pairs"][0]["agreement"],
        json!({
            "tasks_that_agree": 2,
            "tasks_that_differ": 0,
            "differ_in": {},
            "tasks": [],
        })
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
        // The one is allowed to think and the other is told to plan.
        // Each kind of room has a cap of its own, and the other kind's
        // is not it.
        let thinks = model == "stub-thinker";
        let (structure, room) = if thinks {
            (
                allowed_to_think(model),
                MoreRoom {
                    plan: Some(7),
                    think: Some(cap),
                },
            )
        } else {
            (
                told_to_plan(model),
                MoreRoom {
                    plan: Some(cap),
                    think: Some(7),
                },
            )
        };
        let mut plan = plan(&stub, &name, structure, &[model]);
        plan.more_room = Some(room);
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
            allowed_to_think("stub-thinker"),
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

    // A model that can think may be told to plan instead, as any model
    // may: it then asks under the prompt that says so and the cap for
    // planning, is not let think, and thinks nothing.
    let (_, results) = carry_out(
        plan(
            &stub,
            "a-thinker-told-to-plan",
            told_to_plan("stub-thinker"),
            &["stub-thinker"],
        ),
        dir.path(),
    );
    for line in lines(&results, 0) {
        assert_eq!(line["thinking_tokens"], 0);
        assert_eq!(line["measures"]["passed"], true);
    }
    let asked = &asked_of(
        &dir.path().join(STORES).join("a-thinker-told-to-plan/first"),
        MODEL,
    )[0]
    .1;
    assert_eq!(asked["settings"]["reasoning_effort"], "none");
    assert_eq!(asked["settings"]["max_tokens"], PLAN_CAP);
    assert!(asked["messages"][0]["content"]
        .as_str()
        .unwrap()
        .starts_with("Plan first"));

    // The cap is the solver's with more room and no other node's: the
    // reviewer after it keeps the plan's own.
    let mut both = plan(
        &stub,
        "roomy-then-reviewed",
        StructureSpec::SolverReviewer {
            solver: SolverSpec::with_room("stub-planner", Room::Plan),
            reviewer: CallerSpec::default(),
        },
        &["stub-planner"],
    );
    both.more_room = Some(MoreRoom {
        plan: Some(300),
        think: None,
    });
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
        told_to_plan("stub-heedless"),
        &["stub-heedless"],
    );
    heedless.more_room = Some(MoreRoom {
        plan: Some(12),
        think: None,
    });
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
        allowed_to_think("stub-whole"),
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
fn a_selector_asks_only_where_there_is_a_choice_and_a_review_that_cannot_be_read_leaves_the_draft()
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
    // Whose answer it took is counted though it did not ask: the first
    // to give the text, in the order the task turns the solvers to.
    assert_eq!(
        results["stores"][0]["by_set"]["shown"]["by_role"],
        json!({
            "selector.not_asked": 2,
            "selector.took_the_answer_of.solver-1": 1,
            "selector.took_the_answer_of.solver-2": 1,
        })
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
    // For the task whose order is turned one place the second solver's
    // answer is shown first, and the third's stands for the first's,
    // which is the same text. For the other the first two are shown.
    let [halve, total] = lines(&results, 0);
    for (line, chosen, shown) in [
        (halve, 1, ["solver-2", "solver-3"]),
        (total, 2, ["solver-1", "solver-2"]),
    ] {
        let last = line["trail"].as_array().unwrap().last().unwrap();
        assert_eq!(
            (&last["asked"], &last["chosen"], &last["of"]),
            (&json!(true), &json!(chosen), &json!(2))
        );
        assert_eq!(last["shown"], json!(shown));
        assert_eq!(last["chosen_from"], "solver-2");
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

    // A review that cannot be read leaves the draft as the answer, and
    // is counted. Here the draft is right, and passes.
    let (_, results) = carry_out(
        plan(
            &stub,
            "mumbled",
            reviewed("stub-good", Some("stub-mumbler")),
            &["stub-good", "stub-mumbler"],
        ),
        dir.path(),
    );
    for (line, [right, _, _]) in lines(&results, 0).into_iter().zip([HALVE, TOTAL]) {
        assert_eq!(line["outcome"], "answer", "{line}");
        assert_eq!(line["measures"]["passed"], true);
        assert_eq!(line["from"], "reviewer");
        // The line says what the review was, and its last step why.
        assert_eq!(line["review"], "unreadable");
        let last = line["trail"].as_array().unwrap().last().unwrap();
        assert_eq!(
            (&last["review"], &last["why"]),
            (&json!("unreadable"), &json!("no_verdict"))
        );
        // The answer is the draft, to the letter.
        assert_eq!(
            line["answer_sha256"],
            graphreact_lab::answer_digest(right).as_str()
        );
        assert_eq!(
            final_text(
                &dir.path().join(STORES).join("mumbled/first"),
                line["task"].as_str().unwrap()
            )
            .as_deref(),
            Some(right)
        );
    }
    assert_eq!(
        results["stores"][0]["by_set"]["shown"]["by_role"],
        json!({"reviewer.unreadable.no_verdict": 2})
    );
    // And a draft that is wrong stands as it is too: nothing is put in
    // its place, and the judge fails it.
    let (_, results) = carry_out(
        plan(
            &stub,
            "mumbled-over-a-wrong-draft",
            reviewed("stub-narrow", Some("stub-mumbler")),
            &["stub-narrow", "stub-mumbler"],
        ),
        dir.path(),
    );
    for (line, [_, narrow, _]) in lines(&results, 0).into_iter().zip([HALVE, TOTAL]) {
        assert_eq!(line["review"], "unreadable");
        assert_eq!(line["measures"]["passed"], false);
        assert_eq!(
            line["answer_sha256"],
            graphreact_lab::answer_digest(narrow).as_str()
        );
    }
    // A reviewer that says what it checked first, read by its first
    // word, cannot be read: the same reply, read as its prompt means it
    // to be, is a verdict.
    let mut misread = plan(
        &stub,
        "read-the-wrong-way",
        reviewed("stub-narrow", Some("stub-fixer")),
        &["stub-narrow", "stub-fixer"],
    );
    misread.prompts.reviewer = Some(ReviewerPromptSpec {
        verdict: ReadsVerdict::FirstWord,
        ..says_what_it_checked()
    });
    let (_, results) = carry_out(misread, dir.path());
    assert_eq!(
        results["stores"][0]["by_set"]["shown"]["by_role"],
        json!({"reviewer.unreadable.no_verdict": 2})
    );
    // A reviewer whose call fails is another thing: there was no review
    // to read, and the outcome is that no answer came.
    let mut unreachable = plan(
        &stub,
        "reviewer-out-of-reach",
        reviewed("stub-good", Some("stub-fixer")),
        &["stub-good", "stub-fixer"],
    );
    unreachable.models[1].base_url = "http://127.0.0.1:1/v1".to_owned();
    let (_, results) = carry_out(unreachable, dir.path());
    for line in lines(&results, 0) {
        assert_eq!(line["outcome"], "no_answer", "{line}");
        assert_eq!(line["from"], "reviewer");
        assert_eq!(line["review"], Value::Null);
        assert_eq!(line["measures"]["passed"], false);
    }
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
    // More room with no cap of its kind, though the other kind has
    // one, and with no prompt that asks for a plan.
    let mut capless = plan(&stub, "p", told_to_plan("stub-planner"), &["stub-planner"]);
    capless.more_room = Some(MoreRoom {
        plan: None,
        think: Some(THINK_CAP),
    });
    assert!(refused(capless).contains("more_room.plan"));
    let mut capless = plan(
        &stub,
        "p",
        allowed_to_think("stub-thinker"),
        &["stub-thinker"],
    );
    capless.more_room = Some(MoreRoom {
        plan: Some(PLAN_CAP),
        think: None,
    });
    assert!(refused(capless).contains("more_room.think"));
    let mut planless = plan(&stub, "p", told_to_plan("stub-planner"), &["stub-planner"]);
    planless.prompts.plan_first = None;
    assert!(refused(planless).contains("prompts.plan_first"));
    // A solver allowed to think, whose model the plan gives no word to
    // think by.
    let wordless = plan(
        &stub,
        "p",
        allowed_to_think("stub-planner"),
        &["stub-planner"],
    );
    assert!(refused(wordless).contains("no word to think by"));
    // Tasks named one by one, where one is no task of the plan's sets,
    // and where none is named.
    let mut misnamed = plan(&stub, "p", solo("stub-good"), &["stub-good"]);
    misnamed.only_tasks = Some(vec!["shown/halve".to_owned(), "shown/third".to_owned()]);
    assert!(refused(misnamed).contains("`shown/third`"));
    let mut nameless = plan(&stub, "p", solo("stub-good"), &["stub-good"]);
    nameless.only_tasks = Some(vec![]);
    assert!(refused(nameless).contains("no task at all"));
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
        "only_tasks": ["strict/one", "strict/two"],
        "prompts": {
            "reviewer": {"label": "review", "user": "{task} {draft}", "verdict": "last_line"},
            "selector": {"label": "pick", "user": "{task} {answers}", "each": "{n} {answer}"},
        },
        "settings": {
            "temperature": 0.0, "top_p": 1.0, "max_tokens": 1024, "stop": [],
            "frequency_penalty": 0.0, "presence_penalty": 0.0,
            "reasoning_effort": "none", "context_length": 4096,
        },
        "more_room": {"plan": 1536, "think": 3072},
        "structure": {"kind": "solver_reviewer", "solver": {"model": "x", "room": "plan"},
                      "reviewer": {"model": "y"}},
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
    assert_eq!(
        plan.structure,
        Some(StructureSpec::SolverReviewer {
            solver: SolverSpec::with_room("x", Room::Plan),
            reviewer: CallerSpec {
                model: Some("y".to_owned())
            },
        })
    );
    assert_eq!(plan.models[0].thinking.as_deref(), Some("medium"));
    assert_eq!(plan.models[1].thinking, None);
    assert_eq!(
        plan.more_room,
        Some(MoreRoom {
            plan: Some(1536),
            think: Some(3072)
        })
    );
    assert_eq!(
        plan.prompts.reviewer.as_ref().unwrap().verdict,
        ReadsVerdict::LastLine
    );
    assert_eq!(
        plan.only_tasks,
        Some(vec!["strict/one".to_owned(), "strict/two".to_owned()])
    );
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
    // A reviewer whose plan does not say how its verdict is read is
    // read by its first word, and a solver with no word of room has
    // none. One kind of room may be stated without the other.
    let mut plainer = written.clone();
    plainer["prompts"]["reviewer"] = json!({"label": "review", "user": "{task} {draft}"});
    plainer["structure"]["solver"] = json!({"model": "x"});
    plainer["more_room"] = json!({"think": 3072});
    std::fs::write(&file, plainer.to_string()).unwrap();
    let plainer = Plan::load(&file).unwrap();
    assert_eq!(
        plainer.prompts.reviewer.as_ref().unwrap().verdict,
        ReadsVerdict::FirstWord
    );
    assert_eq!(plainer.structure, Some(reviewed("x", Some("y"))));
    assert_eq!(
        plainer.more_room,
        Some(MoreRoom {
            plan: None,
            think: Some(3072)
        })
    );
    // A word a plan has no use for is still refused, and so are the
    // words more room was stated in before it was of two kinds.
    for (at, word, value) in [
        (
            "/prompts",
            "reviwer",
            json!({"label": "r", "user": "{task}"}),
        ),
        ("/more_room", "max_tokens", json!(3000)),
        ("/structure/solver", "more_room", json!(true)),
        ("/structure/solver", "room", json!("ponder")),
        ("/prompts/reviewer", "verdict", json!("any_word")),
    ] {
        let mut misspelt = written.clone();
        misspelt.pointer_mut(at).unwrap()[word] = value;
        std::fs::write(&file, misspelt.to_string()).unwrap();
        assert!(Plan::load(&file).is_err(), "{at}: {word}");
    }

    // The plans of the two stages that were run read as they did, and
    // say nothing of a structure when they are written out.
    let experiments = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../experiments");
    for stage in ["stage-1-again", "stage-2-screening"] {
        let plan = Plan::load(&experiments.join(stage).join("plan.json")).unwrap();
        assert!(plan.structure.is_none() && plan.more_room.is_none());
        let again = serde_json::to_value(&plan).unwrap();
        for word in [
            "structure",
            "prompts",
            "more_room",
            "recorded_as",
            "only_tasks",
        ] {
            assert!(again.get(word).is_none(), "{stage}: {word}");
        }
        assert!(again["models"][0].get("thinking").is_none());
    }
}

#[test]
fn where_the_runtime_is_ollama_a_solver_allowed_to_think_is_set_against_what_the_server_says() {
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
        plan.models[0].runtime_version = Some("0.40.16".to_owned());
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
    // A solver allowed to think, whose model the server does not list
    // as able to: the plan gives it a word, and the server knows better.
    let cannot = refused(on_ollama(
        "cannot",
        allowed_to_think("stub-planner"),
        "stub-planner",
        Some("medium"),
    ));
    assert!(
        cannot.contains("does not list the model as able to think"),
        "{cannot}"
    );
    // A solver allowed to think, whose model the plan gives no word:
    // refused, whatever the server lists.
    let wordless = refused(on_ollama(
        "wordless",
        allowed_to_think("stub-thinker"),
        "stub-thinker",
        None,
    ));
    assert!(wordless.contains("no word to think by"), "{wordless}");
    assert_eq!(stub.count(), 0);

    // Where the plan and the server agree, the experiment runs. And a
    // model is told to plan whether or not it can think, with or
    // without a word to think by: that is the plan's to choose, and
    // what the server lists is not asked about.
    for (name, structure, model, word, effort) in [
        (
            "thinks",
            allowed_to_think("stub-thinker"),
            "stub-thinker",
            Some("medium"),
            "medium",
        ),
        (
            "plans",
            told_to_plan("stub-planner"),
            "stub-planner",
            None,
            "none",
        ),
        (
            "a-thinker-plans",
            told_to_plan("stub-thinker"),
            "stub-thinker",
            Some("medium"),
            "none",
        ),
        (
            "a-thinker-with-no-word-plans",
            told_to_plan("stub-thinker"),
            "stub-thinker",
            None,
            "none",
        ),
    ] {
        let (_, results) = carry_out(on_ollama(name, structure, model, word), dir.path());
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

#[test]
fn a_plan_that_names_its_tasks_runs_those_and_no_others() {
    let dir = tempfile::tempdir().unwrap();
    let stub = models();
    let mut part = plan(&stub, "part", solo("stub-good"), &["stub-good"]);
    part.only_tasks = Some(vec!["shown/total".to_owned()]);
    let (report, results) = carry_out(part, dir.path());
    // One task was sent, asked and judged, and it is the one named.
    assert_eq!((report.sent, report.judged), (1, 1));
    assert_eq!(stub.count(), 1);
    let tasks = results["stores"][0]["tasks"].as_array().unwrap();
    assert_eq!(tasks.len(), 1);
    assert_eq!(tasks[0]["task"], "shown/total");
    assert_eq!(results["stores"][0]["by_set"]["shown"]["tasks"], 1);
    // The manifest says which tasks the plan named.
    assert_eq!(
        json_of(&report.manifest)["only_tasks"],
        json!(["shown/total"])
    );
    // And a plan that names none says nothing of it.
    let (report, _) = carry_out(
        plan(&stub, "all", solo("stub-good"), &["stub-good"]),
        dir.path(),
    );
    assert_eq!(report.sent, 2);
    assert_eq!(json_of(&report.manifest)["only_tasks"], Value::Null);
}

/// Every role's prompt as it is proposed for a real run, read from
/// `experiments/slice-2/prompts.json`: the versions each would give its
/// component.
fn proposed_versions() -> Vec<(&'static str, String)> {
    #[derive(serde::Deserialize)]
    struct Proposed {
        prompt: PromptSpec,
        prompts: Prompts,
        /// The reviewer's other version, which says what it checked.
        reviewer_b: ReviewerPromptSpec,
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
    let reviewer = |spec: &ReviewerPromptSpec| {
        let prompt = graphreact_lab::review_prompt(
            spec.label.clone(),
            spec.system.as_deref(),
            spec.user.clone(),
        )
        .unwrap();
        graphreact_lab::reviewer_version(&prompt, spec.verdict)
    };
    let reviewer_a = proposed.prompts.reviewer.as_ref().unwrap();
    // Each reads its verdict as its words ask for it to be given.
    assert_eq!(reviewer_a.verdict, ReadsVerdict::FirstWord);
    assert_eq!(proposed.reviewer_b.verdict, ReadsVerdict::LastLine);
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
        ("reviewer A, verdict first", reviewer(reviewer_a)),
        (
            "reviewer B, what it checked first",
            reviewer(&proposed.reviewer_b),
        ),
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
            ("reviewer A, verdict first", "review-e4f0d3d6d7dc"),
            (
                "reviewer B, what it checked first",
                "review-and-say-eba00d23ead9"
            ),
            ("the selector", "select-8c406aadc43e"),
        ]
    );
}

fn selecting(solvers: [&str; 3]) -> StructureSpec {
    StructureSpec::SelectingGate {
        solvers: solvers
            .iter()
            .map(|name| SolverSpec::plain(*name))
            .collect(),
    }
}

/// The drafts a store's selecting gate asked the gate's adapter to
/// check for one task, in the order it asked.
fn checked_for(root: &Path, task: &str) -> Vec<String> {
    asked_of(root, GATE_ADAPTER)
        .into_iter()
        .inspect(|(node, _)| assert_eq!(node, "selecting-gate"))
        .filter(|(_, input)| input["prompt"].as_str().unwrap().contains(task))
        .map(|(_, input)| input["draft"].as_str().unwrap().to_owned())
        .collect()
}

#[test]
fn a_selecting_gate_takes_the_first_answer_that_passes_the_gate_in_the_order_the_task_turns_them_to(
) {
    let dir = tempfile::tempdir().unwrap();
    let stub = models();
    // The order of a task's answers is turned by its name: one place
    // for `halve`, and none for `total`.
    assert_eq!(
        (turn_of("shown/halve", 3), turn_of("shown/total", 3)),
        (1, 0)
    );
    // The first solver's function is under another name, the second's
    // is right, and the third's does what the task shows and no more.
    let (report, results) = carry_out(
        plan(
            &stub,
            "first-that-passes",
            selecting(["stub-stubborn", "stub-good", "stub-narrow"]),
            &["stub-stubborn", "stub-good", "stub-narrow"],
        ),
        dir.path(),
    );
    assert_eq!((report.sent, report.judged), (2, 2));
    let root = dir.path().join(STORES).join("first-that-passes/first");
    let [halve, total] = lines(&results, 0);
    // `halve`: the second solver's answer is tried first, and passes.
    // `total`: the first solver's is tried first and fails, and the
    // second's passes. The third's is never checked in either.
    for (line, [right, _, misnamed], chosen, tried, shown) in [
        (halve, HALVE, 1, 1, ["solver-2", "solver-3", "solver-1"]),
        (total, TOTAL, 2, 2, ["solver-1", "solver-2", "solver-3"]),
    ] {
        assert_eq!(line["measures"]["passed"], true, "{line}");
        assert_eq!(line["from"], "selecting-gate");
        assert_eq!(
            line["answer_sha256"],
            graphreact_lab::answer_digest(right).as_str()
        );
        let mut steps = trail(line);
        let last = steps.len() - 1;
        steps[..last].sort();
        assert_eq!(
            steps,
            [
                "solver-1>selecting-gate:answer",
                "solver-2>selecting-gate:answer",
                "solver-3>selecting-gate:answer",
                "selecting-gate>answers:answer",
            ]
        );
        let last = line["trail"].as_array().unwrap().last().unwrap();
        assert_eq!(
            (&last["chosen"], &last["chosen_from"], &last["of"]),
            (&json!(chosen), &json!("solver-2"), &json!(3))
        );
        assert_eq!(last["shown"], json!(shown));
        assert_eq!(last["passed_the_gate"], true);
        let checked = last["checked"].as_array().unwrap();
        assert_eq!(checked.len(), tried);
        assert_eq!(checked[tried - 1]["passed"], true);
        // Three calls to models and a check for each answer tried.
        assert_eq!(line["calls"], 3 + tried);
        let task = line["task"].as_str().unwrap().trim_start_matches("shown/");
        let drafts = checked_for(&root, task);
        assert_eq!(drafts.len(), tried);
        assert_eq!(drafts.last().unwrap(), right);
        if tried == 2 {
            assert_eq!(checked[0]["from"], "solver-1");
            assert_eq!(
                (&checked[0]["passed"], &checked[0]["stage"]),
                (&json!(false), &json!("define"))
            );
            assert_eq!(drafts[0], misnamed);
        }
    }
    assert_eq!(
        results["stores"][0]["by_set"]["shown"]["by_role"],
        json!({
            "selecting-gate.made_1_checks": 1,
            "selecting-gate.made_2_checks": 1,
            "selecting-gate.took_the_first_that_passed": 2,
            "selecting-gate.took_the_answer_of.solver-2": 2,
        })
    );
    // The node is the selecting gate at its version, and checks in the
    // image of the task set.
    let manifest = json_of(&report.manifest);
    let node = &manifest["stores"][0]["nodes"]["selecting-gate"];
    assert_eq!(node["component"], "SelectingGate");
    assert_eq!(node["version"], selecting_gate_version().as_str());
    assert_eq!(
        node["props"]["solvers"],
        json!(["solver-1", "solver-2", "solver-3"])
    );
    assert_eq!(
        node["props"]["image"],
        TaskSet::load(&tasks().join("shown"))
            .unwrap()
            .image
            .as_str()
    );

    // The gate is no judge. Where the answer tried first does what the
    // task shows and no more, it passes the gate, is taken, and fails
    // the tests the task does not show, though a right answer stood
    // behind it.
    let (_, results) = carry_out(
        plan(
            &stub,
            "first-and-not-best",
            selecting(["stub-narrow", "stub-good", "stub-stubborn"]),
            &["stub-narrow", "stub-good", "stub-stubborn"],
        ),
        dir.path(),
    );
    let [halve, total] = lines(&results, 0);
    assert_eq!(halve["measures"]["passed"], true);
    assert_eq!(total["measures"]["passed"], false);
    let last = total["trail"].as_array().unwrap().last().unwrap();
    assert_eq!(
        (
            &last["chosen"],
            &last["chosen_from"],
            &last["passed_the_gate"]
        ),
        (&json!(1), &json!("solver-1"), &json!(true))
    );
    assert_eq!(last["checked"].as_array().unwrap().len(), 1);

    // One text among the three: there is nothing to choose between, and
    // no check is made. It is taken though it would not have passed.
    let (_, results) = carry_out(
        plan(
            &stub,
            "one-text-and-no-check",
            selecting(["stub-stubborn", "stub-mute", "stub-stubborn"]),
            &["stub-stubborn", "stub-mute"],
        ),
        dir.path(),
    );
    let root = dir.path().join(STORES).join("one-text-and-no-check/first");
    assert!(asked_of(&root, GATE_ADAPTER).is_empty());
    for line in lines(&results, 0) {
        assert_eq!(line["outcome"], "answer");
        assert_eq!(line["measures"]["passed"], false);
        assert_eq!(line["calls"], 3);
        let last = line["trail"].as_array().unwrap().last().unwrap();
        assert_eq!(
            (&last["of"], &last["checked"], &last["passed_the_gate"]),
            (&json!(1), &json!([]), &Value::Null)
        );
    }
    assert_eq!(
        results["stores"][0]["by_set"]["shown"]["by_role"],
        json!({
            "selecting-gate.made_0_checks": 2,
            "selecting-gate.had_one_answer_and_took_it": 2,
            "selecting-gate.took_the_answer_of.solver-1": 1,
            "selecting-gate.took_the_answer_of.solver-3": 1,
        })
    );

    // No answer that can be used: the outcome is unusable, and says
    // that is why.
    let (_, results) = carry_out(
        plan(
            &stub,
            "nothing-to-take",
            selecting(["stub-mute", "stub-mute", "stub-mute"]),
            &["stub-mute"],
        ),
        dir.path(),
    );
    for line in lines(&results, 0) {
        assert_eq!(
            (&line["outcome"], &line["why"]),
            (&json!("unusable"), &json!("none_usable"))
        );
    }
    // None of the answers passes: the first of them all is taken, and
    // the outcome says the gate passed none. The first family's `total`
    // is under another name, the second's is wrong, and the third wrote
    // no code.
    let families = families();
    let (_, results) = carry_out(
        plan(&families, "none-passes", selecting(FAMILIES), &FAMILIES),
        dir.path(),
    );
    let [_, total] = lines(&results, 0);
    let last = total["trail"].as_array().unwrap().last().unwrap();
    assert_eq!(
        (&last["chosen"], &last["chosen_from"], &last["of"]),
        (&json!(1), &json!("solver-1"), &json!(2))
    );
    assert_eq!(last["passed_the_gate"], false);
    let checked = last["checked"].as_array().unwrap();
    assert_eq!(checked.len(), 2);
    assert!(checked.iter().all(|check| check["passed"] == false));
    assert_eq!(
        total["answer_sha256"],
        graphreact_lab::answer_digest(TOTAL[2]).as_str()
    );
    assert_eq!(total["measures"]["passed"], false);
    assert_eq!(
        results["stores"][0]["by_set"]["shown"]["by_role"]
            ["selecting-gate.none_passed_and_took_the_first"],
        1
    );

    // A check that could not be made is another thing: nothing is
    // taken, and the outcome is that no answer came. Here the container
    // runtime makes any container but the gate's.
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let shut = dir.path().join("docker-with-no-gate");
        std::fs::write(
            &shut,
            "#!/bin/sh\nfor arg; do\n  if [ \"$arg\" = /checker/gate.py ]; then echo 'the gate is shut' >&2; exit 1; fi\ndone\nexec docker \"$@\"\n",
        )
        .unwrap();
        std::fs::set_permissions(&shut, std::fs::Permissions::from_mode(0o755)).unwrap();
        let name = "a-check-that-cannot-be-made";
        let report = Runner::new(
            plan(
                &stub,
                name,
                selecting(["stub-stubborn", "stub-good", "stub-narrow"]),
                &["stub-stubborn", "stub-good", "stub-narrow"],
            ),
            dir.path().join("out").join(name),
        )
        .with_stores(dir.path().join(STORES).join(name))
        .with_patience(PATIENCE)
        .with_judge(CodeJudge::with_docker(shut.to_str().unwrap()))
        .run()
        .unwrap();
        let results = json_of(&report.results);
        for line in lines(&results, 0) {
            assert_eq!(line["outcome"], "no_answer", "{line}");
            assert_eq!(line["from"], "selecting-gate");
            assert_eq!(line["measures"]["passed"], false);
            assert_eq!(
                trail(line).last().unwrap(),
                "selecting-gate>answers:no_answer"
            );
        }
    }

    // A selecting gate takes one of three.
    let refused = |plan: Plan| {
        Runner::new(plan, dir.path().join("refused"))
            .with_patience(PATIENCE)
            .run()
            .unwrap_err()
            .to_string()
    };
    let two = plan(
        &stub,
        "p",
        StructureSpec::SelectingGate {
            solvers: vec![
                SolverSpec::plain("stub-good"),
                SolverSpec::plain("stub-good"),
            ],
        },
        &["stub-good"],
    );
    assert!(refused(two).contains("names 2"));
}

/// A wrong `total` under the right name: it fails the one example the
/// task shows.
const NOUGHT: &str = "def total(numbers):\n    return 0\n";

/// Three stub models, each a family of its own, whose answers are set
/// so that the order they are tried in decides what is taken.
///
/// `halve`: the first's does what the task shows and no more, the
/// second's is under another name, the third's is right. `total`: the
/// first's is under another name, the second's is wrong, and the third
/// writes no code.
fn families() -> Stub {
    Stub::start(|request| {
        let model = request["model"].as_str().unwrap_or_default();
        let asked = request["messages"]
            .as_array()
            .and_then(|messages| messages.last())
            .and_then(|message| message["content"].as_str())
            .unwrap_or_default();
        let code = match (model, asked.contains("halve")) {
            ("fam-a", true) => HALVE[1],
            ("fam-a", false) => TOTAL[2],
            ("fam-b", true) => HALVE[2],
            ("fam-b", false) => NOUGHT,
            ("fam-c", true) => HALVE[0],
            _ => return StubAnswer::text("I would rather not."),
        };
        StubAnswer::text(format!("Here it is.\n\n{}", block(code)))
    })
}

const FAMILIES: [&str; 3] = ["fam-a", "fam-b", "fam-c"];

/// A plan of each of `models` alone, as stage 2's were: the solver that
/// emits its answer and nothing with it.
fn alone(stub: &Stub, name: &str, models: &[&str]) -> Plan {
    let mut alone = plan(stub, name, solo(models[0]), models);
    alone.experiment = Experiment::EachModelAlone {
        same_offset_again: false,
    };
    alone.structure = None;
    alone.prompts = Prompts::default();
    alone.more_room = None;
    alone
}

/// The three families' recorded stores: two of one experiment and the
/// third of another.
fn recorded_of(third: &str) -> Experiment {
    let of = |experiment: &str, store: &str| RecordedOf {
        experiment: experiment.to_owned(),
        store: store.to_owned(),
        left_out: false,
    };
    Experiment::RecordedAnswers {
        of: vec![
            of("solos-ab", "model-0-fam-a"),
            of("solos-ab", "model-1-fam-b"),
            of(third, "model-0-fam-c"),
        ],
        answers: HandedInAs::AsRecorded,
    }
}

#[test]
fn recorded_answers_of_three_stores_are_handed_to_a_selecting_gate_and_to_a_selector_with_no_solver_asked(
) {
    let dir = tempfile::tempdir().unwrap();
    let stub = families();
    // Each family alone, recorded: two in one experiment and the third
    // in another, and the third once more over the first task only.
    let (_, ab) = carry_out(alone(&stub, "solos-ab", &FAMILIES[..2]), dir.path());
    let (_, c) = carry_out(alone(&stub, "solo-c", &FAMILIES[2..]), dir.path());
    let mut short = alone(&stub, "solo-c-short", &FAMILIES[2..]);
    short.first_tasks = Some(1);
    carry_out(short, dir.path());
    assert_eq!(stub.count(), 7);
    // The first family once more with a reviewer after it: a store that
    // is more than a solver and a collector.
    carry_out(
        plan(
            &stub,
            "reviewed-a",
            reviewed("fam-a", Some("fam-b")),
            &FAMILIES[..2],
        ),
        dir.path(),
    );
    // And the third family once more, left part done: `halve` was
    // answered, and `total` was put to it and never answered before the
    // runner gave up.
    let mut part = alone(&stub, "solo-c-part", &FAMILIES[2..]);
    part.first_tasks = Some(1);
    carry_out(part.clone(), dir.path());
    stub.tell_model("fam-c", Fault::Hang);
    part.first_tasks = None;
    let gave_up = Runner::new(part, dir.path().join("out/solo-c-part"))
        .with_stores(dir.path().join(STORES).join("solo-c-part"))
        .with_patience(Duration::from_secs(3))
        .run()
        .unwrap_err();
    assert!(matches!(gave_up, RunError::StillAtWork { .. }), "{gave_up}");
    stub.forget();
    // What the three wrote for each task, in tokens, where they were
    // recorded.
    let written = |task: usize| -> u64 {
        [&ab["stores"][0], &ab["stores"][1], &c["stores"][0]]
            .iter()
            .map(|store| store["tasks"][task]["completion_tokens"].as_u64().unwrap())
            .sum()
    };
    assert!(written(0) > 0 && written(1) > 0);

    // The plans are made while the families' server is there to name,
    // and carried out once it is gone: whatever asked a solver for
    // anything would fail.
    let mut by_gate = plan(&stub, "handed-to-a-gate", selecting(FAMILIES), &FAMILIES);
    by_gate.experiment = recorded_of("solo-c");
    let picker = models();
    let mut by_selector = plan(
        &stub,
        "handed-to-a-selector",
        selected(FAMILIES, "stub-picker"),
        &FAMILIES,
    );
    by_selector.models.push(model(&picker, "stub-picker"));
    by_selector.experiment = recorded_of("solo-c");
    let mut one_task = plan(&stub, "handed-in-short", selecting(FAMILIES), &FAMILIES);
    one_task.experiment = recorded_of("solo-c-short");
    drop(stub);
    let recorded: Vec<PathBuf> = [
        "solos-ab",
        "solo-c",
        "solo-c-short",
        "solo-c-part",
        "reviewed-a",
    ]
    .iter()
    .map(|name| dir.path().join(STORES).join(name))
    .collect();
    let before: Vec<_> = recorded.iter().map(|dir| every_file(dir)).collect();

    // The selecting gate.
    let (report, results) = carry_out(by_gate.clone(), dir.path());
    assert_eq!((report.sent, report.judged), (2, 2));
    assert_eq!(report.stores, ["first"]);
    let root = dir.path().join(STORES).join("handed-to-a-gate/first");
    // No model was asked for anything.
    assert!(asked_of(&root, MODEL).is_empty());
    let store = &results["stores"][0];
    assert_eq!(
        store["answers_handed_in_from"],
        json!({
            "solver-1": { "experiment": "solos-ab", "store": "model-0-fam-a" },
            "solver-2": { "experiment": "solos-ab", "store": "model-1-fam-b" },
            "solver-3": { "experiment": "solo-c", "store": "model-0-fam-c" },
        })
    );
    assert_eq!(store["tasks_left_out"], json!({}));
    let [halve, total] = lines(&results, 0);
    // `halve`, turned one place: the second family's is tried first and
    // is under another name, and the third's passes and is taken. It
    // is the right one, and the judge passes it.
    let last = halve["trail"].as_array().unwrap().last().unwrap();
    assert_eq!(
        (&last["chosen"], &last["chosen_from"], &last["of"]),
        (&json!(2), &json!("solver-3"), &json!(3))
    );
    assert_eq!(last["shown"], json!(["solver-2", "solver-3", "solver-1"]));
    assert_eq!(last["passed_the_gate"], true);
    let checked = last["checked"].as_array().unwrap();
    assert_eq!(checked.len(), 2);
    assert_eq!(
        (
            &checked[0]["answer"],
            &checked[0]["from"],
            &checked[0]["passed"],
            &checked[0]["stage"]
        ),
        (
            &json!(1),
            &json!("solver-2"),
            &json!(false),
            &json!("define")
        )
    );
    assert_eq!(
        (
            &checked[1]["answer"],
            &checked[1]["from"],
            &checked[1]["passed"],
            &checked[1]["stage"]
        ),
        (
            &json!(2),
            &json!("solver-3"),
            &json!(true),
            &json!("passed")
        )
    );
    // The task shows two examples, and the answer that passed was
    // tried with both.
    assert_eq!(checked[1]["examples"], 2);
    assert_eq!(halve["measures"]["passed"], true);
    assert_eq!(checked_for(&root, "halve"), [HALVE[2], HALVE[0]]);
    // `total`: the third family gave no code, and neither of the other
    // two passes, so the first of them is taken, and fails.
    let last = total["trail"].as_array().unwrap().last().unwrap();
    assert_eq!(
        (&last["chosen"], &last["chosen_from"], &last["of"]),
        (&json!(1), &json!("solver-1"), &json!(2))
    );
    assert_eq!(last["shown"], json!(["solver-1", "solver-2"]));
    assert_eq!(last["passed_the_gate"], false);
    assert_eq!(
        (&last["checked"][0]["stage"], &last["checked"][1]["stage"]),
        (&json!("define"), &json!("examples"))
    );
    assert_eq!(total["measures"]["passed"], false);
    assert_eq!(
        total["answer_sha256"],
        graphreact_lab::answer_digest(TOTAL[2]).as_str()
    );
    assert_eq!(checked_for(&root, "total"), [TOTAL[2], NOUGHT]);
    assert_eq!(
        store["by_set"]["shown"]["by_role"],
        json!({
            "selecting-gate.made_2_checks": 2,
            "selecting-gate.none_passed_and_took_the_first": 1,
            "selecting-gate.took_the_first_that_passed": 1,
            "selecting-gate.took_the_answer_of.solver-1": 1,
            "selecting-gate.took_the_answer_of.solver-3": 1,
        })
    );
    for (at, line) in [halve, total].into_iter().enumerate() {
        // Each node in a solver's place emitted what was recorded for
        // it, as a solver would have.
        let mut steps = trail(line);
        let last = steps.len() - 1;
        steps[..last].sort();
        assert_eq!(steps[last], "selecting-gate>answers:answer");
        assert_eq!(
            steps[..2],
            [
                "solver-1>selecting-gate:answer",
                "solver-2>selecting-gate:answer"
            ]
        );
        // The store's own counts hold two checks and no token. What the
        // answers cost where they were recorded is said apart.
        assert_eq!(line["calls"], 2, "{line}");
        assert_eq!(line["completion_tokens"], 0);
        let handed_in = &line["handed_in"];
        assert_eq!(handed_in["calls"], 3);
        assert_eq!(handed_in["completion_tokens"], written(at));
        assert_eq!(handed_in["thinking_exact"], true);
        assert_eq!(
            handed_in["by_node"]["solver-1"]["from"]["experiment"],
            "solos-ab"
        );
        assert_eq!(
            handed_in["by_node"]["solver-2"]["from"]["store"],
            "model-1-fam-b"
        );
        assert_eq!(
            handed_in["by_node"]["solver-2"]["counted"]["completion_tokens"],
            ab["stores"][1]["tasks"][at]["completion_tokens"]
        );
        assert_eq!(
            handed_in["by_node"]["solver-3"]["from"]["run"],
            c["stores"][0]["tasks"][at]["run"]
        );
    }
    assert_eq!(steps_of(halve)[2], "solver-3>selecting-gate:answer");
    assert_eq!(steps_of(total)[2], "solver-3>selecting-gate:unusable");
    assert_eq!(
        halve["handed_in"]["by_node"]["solver-3"]["text_sha256"],
        graphreact_lab::answer_digest(HALVE[0]).as_str()
    );
    assert_eq!(
        (
            &total["handed_in"]["by_node"]["solver-3"]["outcome"],
            &total["handed_in"]["by_node"]["solver-3"]["text_sha256"]
        ),
        (&json!("unusable"), &Value::Null)
    );
    // The structure says whose answers each node handed in.
    let manifest = json_of(&report.manifest);
    let nodes = &manifest["stores"][0]["nodes"];
    assert_eq!(nodes["solver-1"]["component"], "Recorded");
    assert_eq!(
        nodes["solver-3"]["props"],
        json!({
            "experiment": "solo-c",
            "store": "model-0-fam-c",
            "model": { "name": "fam-c", "digest": "sha256:fam-c" },
        })
    );
    let handed_in = &manifest["stores"][0]["answers_handed_in"];
    assert_eq!(handed_in["tasks_taken_up"], 2);
    assert_eq!(handed_in["from"][2]["node"], "solver-3");
    assert_eq!(handed_in["from"][2]["experiment"], "solo-c");
    // No runtime was asked about any of the families' models.
    assert_eq!(manifest["models"][0]["runtime"], Value::Null);
    // A second run sends nothing, judges nothing, and writes the same
    // bytes.
    let out = dir.path().join("out/handed-to-a-gate");
    let written_files = every_file(&out);
    let (again, _) = carry_out(by_gate.clone(), dir.path());
    assert_eq!((again.sent, again.judged), (0, 0));
    assert_eq!(every_file(&out), written_files);

    // The selector, of a model that is there to be asked. It is shown
    // the same answers in the same order, and asked once a task.
    let (report, results) = carry_out(by_selector, dir.path());
    assert_eq!((report.sent, report.judged), (2, 2));
    let asked = sent_to(&picker);
    assert_eq!(asked.len(), 2);
    assert!(asked
        .iter()
        .all(|(model, asked)| model == "stub-picker" && asked.starts_with("SELECT")));
    let [halve, total] = lines(&results, 0);
    let last = halve["trail"].as_array().unwrap().last().unwrap();
    assert_eq!(
        (&last["asked"], &last["chosen"], &last["chosen_from"]),
        (&json!(true), &json!(2), &json!("solver-3"))
    );
    assert_eq!(last["shown"], json!(["solver-2", "solver-3", "solver-1"]));
    assert_eq!(halve["measures"]["passed"], true);
    // Neither answer to `total` is right, and the selector names none.
    assert_eq!(
        (&total["outcome"], &total["why"]),
        (&json!("unusable"), &json!("no_choice"))
    );
    for (at, line) in [halve, total].into_iter().enumerate() {
        assert_eq!(line["calls"], 1);
        assert!(line["completion_tokens"].as_u64().unwrap() > 0);
        assert_eq!(line["handed_in"]["completion_tokens"], written(at));
    }
    // An arm read from these results counts, for a task, what the
    // selector wrote and what the three answers had cost.
    let arm = read_arm(&ArmSpec::of("handed in", &report.results, &["first"])).unwrap();
    for (at, line) in [halve, total].into_iter().enumerate() {
        let judged = &arm.stores[0][line["task"].as_str().unwrap()];
        assert_eq!(
            judged.written,
            line["completion_tokens"].as_u64().unwrap() + written(at)
        );
        assert_eq!(judged.calls, 4);
    }

    // A task is taken up only if every one of the recorded stores was
    // sent it.
    let (report, results) = carry_out(one_task, dir.path());
    assert_eq!((report.sent, report.judged), (1, 1));
    assert_eq!(
        results["stores"][0]["tasks_left_out"],
        json!({ "not_in_a_recorded_store": ["shown/total"] })
    );
    assert_eq!(results["stores"][0]["tasks"].as_array().unwrap().len(), 1);
    // Nor is it taken up where its run in one of them never ended.
    let mut part_done = by_gate.clone();
    part_done.name = "handed-in-part-done".to_owned();
    part_done.experiment = recorded_of("solo-c-part");
    let (report, results) = carry_out(part_done, dir.path());
    assert_eq!((report.sent, report.judged), (1, 1));
    assert_eq!(
        results["stores"][0]["tasks_left_out"],
        json!({ "not_ended_in_a_recorded_store": ["shown/total"] })
    );
    assert_eq!(results["stores"][0]["tasks"][0]["task"], "shown/halve");
    // Nor where the task is now put in other words than the recorded
    // stores were sent it in.
    let sets = dir.path().join("sets");
    copy_dir(&tasks().join("shown"), &sets.join("shown"));
    let reworded_prompt = sets.join("shown/total/prompt.md");
    let mut words = std::fs::read_to_string(&reworded_prompt).unwrap();
    words.push_str("\nAn empty list comes to nought.\n");
    std::fs::write(&reworded_prompt, words).unwrap();
    let mut reworded = by_gate.clone();
    reworded.name = "handed-in-reworded".to_owned();
    reworded.task_sets = vec![sets.join("shown")];
    let (report, results) = carry_out(reworded, dir.path());
    assert_eq!((report.sent, report.judged), (1, 1));
    assert_eq!(
        results["stores"][0]["tasks_left_out"],
        json!({ "another_prompt": ["shown/total"] })
    );
    assert_eq!(results["stores"][0]["tasks"][0]["task"], "shown/halve");

    // The recorded stores are what they were, byte for byte.
    for (dir, before) in recorded.iter().zip(&before) {
        assert_eq!(&every_file(dir), before);
    }

    // What cannot be handed in is refused before anything is made.
    let refused = |plan: Plan| {
        let out = dir.path().join("refused");
        let error = Runner::new(plan, &out)
            .with_stores(dir.path().join(STORES).join("refused"))
            .with_patience(PATIENCE)
            .run()
            .unwrap_err()
            .to_string();
        assert!(!out.exists(), "{error}");
        error
    };
    // A store for each solver, and no fewer.
    let mut two = by_gate.clone();
    let Experiment::RecordedAnswers { of, .. } = &mut two.experiment else {
        unreachable!()
    };
    of.pop();
    assert!(refused(two).contains("one recorded store for each solver"));
    // And no more.
    let mut four = by_gate.clone();
    let Experiment::RecordedAnswers { of, .. } = &mut four.experiment else {
        unreachable!()
    };
    of.push(RecordedOf {
        experiment: "solo-c-short".to_owned(),
        store: "model-0-fam-c".to_owned(),
        left_out: false,
    });
    let error = refused(four);
    assert!(
        error.contains("has 3 solvers") && error.contains("handed in for 4"),
        "{error}"
    );
    // A structure with one solver, which is asked.
    let mut asked = by_gate.clone();
    asked.structure = Some(solo("fam-a"));
    asked.experiment = recorded_of("solo-c");
    assert!(refused(asked).contains("where a desk hands a task to several solvers"));
    // A store that put its tasks to another model than the structure
    // names for that solver.
    let mut other_model = by_gate.clone();
    other_model.structure = Some(selecting(["fam-b", "fam-a", "fam-c"]));
    let error = refused(other_model);
    assert!(
        error.contains("it put its tasks to `fam-a") && error.contains("`solver-1` is `fam-b"),
        "{error}"
    );
    // A store recorded under other settings, or under another prompt.
    let mut other_settings = by_gate.clone();
    other_settings.settings.max_tokens += 1;
    assert!(refused(other_settings).contains("under other settings"));
    let mut other_prompt = by_gate.clone();
    other_prompt.prompt.user = "{task}\nOne block of Python, please.".to_owned();
    assert!(refused(other_prompt).contains("which is not this plan's prompt"));
    // A store that is not there, and one that is more than a solver
    // and a collector.
    let mut nowhere = by_gate.clone();
    nowhere.experiment = recorded_of("solo-d");
    assert!(refused(nowhere).contains("no store is at"));
    let mut not_solo = by_gate.clone();
    let Experiment::RecordedAnswers { of, .. } = &mut not_solo.experiment else {
        unreachable!()
    };
    of[0] = RecordedOf {
        experiment: "handed-to-a-gate".to_owned(),
        store: "first".to_owned(),
        left_out: false,
    };
    assert!(refused(not_solo).contains("not a solver and a collector and nothing else"));
    // One whose solver is this plan's own, under its prompt and its
    // settings, with a reviewer after it: what it ended with is not
    // what its solver wrote.
    let mut reviewed_too = by_gate.clone();
    let Experiment::RecordedAnswers { of, .. } = &mut reviewed_too.experiment else {
        unreachable!()
    };
    of[0] = RecordedOf {
        experiment: "reviewed-a".to_owned(),
        store: "first".to_owned(),
        left_out: false,
    };
    assert!(refused(reviewed_too).contains("not a solver and a collector and nothing else"));
    // A solver whose answers are handed in is given no more room.
    let mut roomy = by_gate.clone();
    roomy.structure = Some(StructureSpec::SelectingGate {
        solvers: vec![
            SolverSpec::with_room("fam-a", Room::Plan),
            SolverSpec::plain("fam-b"),
            SolverSpec::plain("fam-c"),
        ],
    });
    assert!(refused(roomy).contains("given no more room"));
    // And names for a recorded store's tasks are for nodes added to
    // one.
    let mut named = by_gate;
    named.recorded_as = [("shown".to_owned(), "other".to_owned())].into();
    assert!(refused(named).contains("adds nodes to none"));
}

/// A task's trail with the solvers' steps in the order of their names.
/// Three stub models, two of which write a line after a function.
///
/// `halve`: the first's is right, the second's is right with a false
/// assertion after it, and the third's does what the task shows and no
/// more. `total`: the first's is right with a line after it that
/// prints what it gives, the second's is right, and the third's is
/// wrong for an empty list.
const TRIERS: [&str; 3] = ["try-a", "try-b", "try-c"];
const HALVE_AND_A_FALSE_ASSERTION: &str =
    "def halve(n: int) -> int:\n    return n // 2\n\nassert halve(7) == 4\n";
const TOTAL_AND_A_PRINT: &str =
    "def total(numbers):\n    return sum(numbers)\n\nprint(total([1, 2]))\n";

fn triers() -> Stub {
    Stub::start(|request| {
        let model = request["model"].as_str().unwrap_or_default();
        let asked = request["messages"]
            .as_array()
            .and_then(|messages| messages.last())
            .and_then(|message| message["content"].as_str())
            .unwrap_or_default();
        let code = match (model, asked.contains("halve")) {
            ("try-a", true) => HALVE[0],
            ("try-a", false) => TOTAL_AND_A_PRINT,
            ("try-b", true) => HALVE_AND_A_FALSE_ASSERTION,
            ("try-b", false) => TOTAL[0],
            (_, true) => HALVE[1],
            (_, false) => TOTAL[1],
        };
        StubAnswer::text(format!("Here it is.\n\n{}", block(code)))
    })
}

#[test]
fn recorded_answers_are_handed_in_without_the_tests_their_models_appended_where_the_plan_says_so() {
    let dir = tempfile::tempdir().unwrap();
    let stub = triers();
    let (_, alone_results) = carry_out(alone(&stub, "triers", &TRIERS), dir.path());
    assert_eq!(stub.count(), 6);
    let of = |answers: HandedInAs| Experiment::RecordedAnswers {
        of: TRIERS
            .iter()
            .enumerate()
            .map(|(at, name)| RecordedOf {
                experiment: "triers".to_owned(),
                store: format!("model-{at}-{name}"),
                left_out: false,
            })
            .collect(),
        answers,
    };
    let mut recorded = plan(&stub, "as-recorded", selecting(TRIERS), &TRIERS);
    recorded.experiment = of(HandedInAs::AsRecorded);
    let mut stripped = plan(&stub, "stripped", selecting(TRIERS), &TRIERS);
    stripped.experiment = of(HandedInAs::WithoutAppendedTests);
    drop(stub);
    let solos = dir.path().join(STORES).join("triers");
    let before = every_file(&solos);
    let written = |task: usize| -> u64 {
        (0..3)
            .map(|store| {
                alone_results["stores"][store]["tasks"][task]["completion_tokens"]
                    .as_u64()
                    .unwrap()
            })
            .sum()
    };
    let last = |line: &Value| line["trail"].as_array().unwrap().last().unwrap().clone();
    // What the rule leaves of the two answers with a line after them:
    // the function, and the empty line that stood between it and what
    // was taken out. So it is not, character for character, the text of
    // the model that wrote the function and stopped.
    let (halve_left, taken_out) =
        graphreact_lab::without_appended_tests(HALVE_AND_A_FALSE_ASSERTION);
    assert_eq!(
        (halve_left.clone(), taken_out.assertions),
        (format!("{}\n", HALVE[0]), 1)
    );
    let (total_left, taken_out) = graphreact_lab::without_appended_tests(TOTAL_AND_A_PRINT);
    assert_eq!(
        (total_left.clone(), taken_out.calls),
        (format!("{}\n", TOTAL[0]), 1)
    );

    // Handed in as recorded. `halve`, turned one place: the second's
    // fails the gate on its own false assertion, and the third's passes
    // it and is taken, and is wrong.
    let (report, results) = carry_out(recorded, dir.path());
    let root = dir.path().join(STORES).join("as-recorded/first");
    let [halve, total] = lines(&results, 0);
    let took = last(halve);
    assert_eq!(
        (&took["chosen"], &took["chosen_from"], &took["of"]),
        (&json!(2), &json!("solver-3"), &json!(3))
    );
    assert_eq!(took["checked"][0]["passed"], false);
    assert_eq!(halve["measures"]["passed"], false);
    assert_eq!(
        checked_for(&root, "halve"),
        [HALVE_AND_A_FALSE_ASSERTION, HALVE[1]]
    );
    // `total`: three texts, and the first, with its line after it, is
    // what the gate is shown and what is judged.
    let took = last(total);
    assert_eq!(
        (&took["chosen_from"], &took["of"]),
        (&json!("solver-1"), &json!(3))
    );
    assert_eq!(checked_for(&root, "total"), [TOTAL_AND_A_PRINT]);
    assert_eq!(
        total["answer_sha256"],
        graphreact_lab::answer_digest(TOTAL_AND_A_PRINT).as_str()
    );
    // Nothing says the answers were taken in any way but as recorded:
    // not the results, the lines, the structure or the manifest.
    assert_eq!(results["stores"][0].get("answers_handed_in_as"), None);
    assert_eq!(halve["handed_in"]["by_node"]["solver-2"].get("taken"), None);
    let manifest = json_of(&report.manifest);
    assert_eq!(
        manifest["stores"][0]["nodes"]["solver-2"]["props"].get("answers"),
        None
    );
    assert_eq!(
        manifest["stores"][0]["answers_handed_in"].get("taken"),
        None
    );
    let as_recorded_structure = manifest["stores"][0]["structure"].clone();

    // Handed in without what was appended. No model is there, and none
    // is asked.
    let (report, results) = carry_out(stripped.clone(), dir.path());
    assert_eq!((report.sent, report.judged), (2, 2));
    let root = dir.path().join(STORES).join("stripped/first");
    assert!(asked_of(&root, MODEL).is_empty());
    let store = &results["stores"][0];
    let [halve, total] = lines(&results, 0);
    // `halve`: the second's, without its assertion, is tried first as
    // it was, and now passes the gate and is taken. It is right.
    let took = last(halve);
    assert_eq!(
        (&took["chosen"], &took["chosen_from"], &took["of"]),
        (&json!(1), &json!("solver-2"), &json!(3))
    );
    assert_eq!(took["shown"], json!(["solver-2", "solver-3", "solver-1"]));
    assert_eq!(took["passed_the_gate"], true);
    assert_eq!(took["checked"].as_array().unwrap().len(), 1);
    assert_eq!(halve["measures"]["passed"], true);
    // What the gate was shown, and what the judge judged, is the answer
    // with the assertion taken out.
    assert_eq!(checked_for(&root, "halve"), [halve_left.as_str()]);
    assert_eq!(
        halve["answer_sha256"],
        graphreact_lab::answer_digest(&halve_left).as_str()
    );
    // `total`: the first's, without its print.
    let took = last(total);
    assert_eq!(
        (&took["chosen_from"], &took["of"]),
        (&json!("solver-1"), &json!(3))
    );
    assert_eq!(checked_for(&root, "total"), [total_left.as_str()]);
    assert_eq!(
        total["answer_sha256"],
        graphreact_lab::answer_digest(&total_left).as_str()
    );
    assert_eq!(total["measures"]["passed"], true);
    // Each line says, for each node, how its answer was taken: the
    // rule, the text as recorded by its digest, what was taken out, and
    // whether that left another text.
    let said = &halve["handed_in"]["by_node"];
    assert_eq!(
        said["solver-2"]["taken"],
        json!({
            "rule": graphreact_lab::APPENDED_RULE,
            "recorded_sha256": graphreact_lab::answer_digest(HALVE_AND_A_FALSE_ASSERTION),
            "changed": true,
            "taken_out": { "assertions": 1, "calls": 0, "run_as_a_program": 0 },
        })
    );
    assert_eq!(
        said["solver-2"]["text_sha256"],
        graphreact_lab::answer_digest(&halve_left).as_str()
    );
    assert_eq!(
        said["solver-3"]["taken"],
        json!({
            "rule": graphreact_lab::APPENDED_RULE,
            "recorded_sha256": graphreact_lab::answer_digest(HALVE[1]),
            "changed": false,
            "taken_out": { "assertions": 0, "calls": 0, "run_as_a_program": 0 },
        })
    );
    assert_eq!(
        said["solver-3"]["text_sha256"],
        graphreact_lab::answer_digest(HALVE[1]).as_str()
    );
    // What the answers cost is what they cost to write whole, where
    // they were recorded.
    for (at, line) in [halve, total].into_iter().enumerate() {
        assert_eq!(line["handed_in"]["completion_tokens"], written(at));
        assert_eq!(line["handed_in"]["calls"], 3);
        assert_eq!(line["completion_tokens"], 0);
    }
    // The store's results say how the answers were taken, and how many
    // of each node's came out another text.
    assert_eq!(
        store["answers_handed_in_as"],
        json!({
            "taken": "without_appended_tests",
            "rule": graphreact_lab::APPENDED_RULE,
            "by_node": {
                "solver-1": {
                    "answers": 2, "changed": 1,
                    "assertions": 0, "calls": 1, "run_as_a_program": 0,
                },
                "solver-2": {
                    "answers": 2, "changed": 1,
                    "assertions": 1, "calls": 0, "run_as_a_program": 0,
                },
                "solver-3": {
                    "answers": 2, "changed": 0,
                    "assertions": 0, "calls": 0, "run_as_a_program": 0,
                },
            },
        })
    );
    // So do the manifest and the structure: each node in a solver's
    // place says it, and the structure is another than the one handed
    // the answers as recorded.
    let manifest = json_of(&report.manifest);
    let made = &manifest["stores"][0];
    assert_eq!(
        (
            &made["answers_handed_in"]["taken"],
            &made["answers_handed_in"]["rule"]
        ),
        (
            &json!("without_appended_tests"),
            &json!(graphreact_lab::APPENDED_RULE)
        )
    );
    for node in ["solver-1", "solver-2", "solver-3"] {
        assert_eq!(
            made["nodes"][node]["props"]["answers"], "without_appended_tests",
            "{node}"
        );
    }
    assert!(as_recorded_structure.is_string());
    assert!(made["structure"].is_string());
    assert_ne!(made["structure"], as_recorded_structure);
    // The recorded stores are as they were.
    assert_eq!(every_file(&solos), before);
    // A second run sends nothing, judges nothing, and writes the same
    // bytes.
    let out = dir.path().join("out/stripped");
    let written_files = every_file(&out);
    let (again, _) = carry_out(stripped.clone(), dir.path());
    assert_eq!((again.sent, again.judged), (0, 0));
    assert_eq!(every_file(&out), written_files);

    // A plan says it in this word, and a plan that hands answers in as
    // recorded is written as it always was, with no word of it.
    let stated = serde_json::to_value(&stripped.experiment).unwrap();
    assert_eq!(stated["answers"], "without_appended_tests");
    assert_eq!(
        serde_json::from_value::<Experiment>(stated.clone()).unwrap(),
        stripped.experiment
    );
    let mut plain = stated.clone();
    plain.as_object_mut().unwrap().remove("answers");
    let read = serde_json::from_value::<Experiment>(plain.clone()).unwrap();
    assert_eq!(read, of(HandedInAs::AsRecorded));
    assert_eq!(serde_json::to_value(&read).unwrap(), plain);
    let mut other = stated;
    other["answers"] = json!("as_one_pleases");
    assert!(serde_json::from_value::<Experiment>(other).is_err());
}

fn steps_of(line: &Value) -> Vec<String> {
    let mut steps = trail(line);
    let last = steps.len() - 1;
    steps[..last].sort();
    steps
}

#[test]
fn a_plan_states_recorded_answers_and_a_selecting_gate_in_these_words() {
    let dir = tempfile::tempdir().unwrap();
    let written = json!({
        "name": "from a file",
        "experiment": {"kind": "recorded_answers", "of": [
            {"experiment": "solo-1", "store": "model-0-x"},
            {"experiment": "solo-2", "store": "model-0-y"},
            {"experiment": "solo-2", "store": "model-1-z"},
        ]},
        "models": [
            {"name": "x", "base_url": "http://127.0.0.1:1/v1", "runtime": "stub"},
            {"name": "y", "base_url": "http://127.0.0.1:1/v1", "runtime": "stub"},
            {"name": "z", "base_url": "http://127.0.0.1:1/v1", "runtime": "stub"},
        ],
        "task_sets": ["sets/strict"],
        "prompt": {"label": "plain", "user": "{task}"},
        "settings": {
            "temperature": 0.0, "top_p": 1.0, "max_tokens": 1024, "stop": [],
            "frequency_penalty": 0.0, "presence_penalty": 0.0,
            "reasoning_effort": "none", "context_length": 4096,
        },
        "structure": {"kind": "selecting_gate",
                      "solvers": [{"model": "x"}, {"model": "y"}, {"model": "z"}]},
    });
    let file = dir.path().join("plan.json");
    std::fs::write(&file, written.to_string()).unwrap();
    let plan = Plan::load(&file).unwrap();
    assert_eq!(
        plan.experiment,
        Experiment::RecordedAnswers {
            of: vec![
                RecordedOf {
                    experiment: "solo-1".into(),
                    store: "model-0-x".into(),
                    left_out: false,
                },
                RecordedOf {
                    experiment: "solo-2".into(),
                    store: "model-0-y".into(),
                    left_out: false,
                },
                RecordedOf {
                    experiment: "solo-2".into(),
                    store: "model-1-z".into(),
                    left_out: false,
                },
            ],
            answers: HandedInAs::AsRecorded,
        }
    );
    assert_eq!(plan.structure, Some(selecting(["x", "y", "z"])));
    let spec = plan.structure.unwrap();
    assert_eq!(spec.entry(), "desk");
    // A selecting gate asks no model: the only nodes that would are
    // its solvers.
    assert_eq!(
        spec.models().into_keys().collect::<Vec<_>>(),
        ["solver-1", "solver-2", "solver-3"]
    );
    // A word neither has a use for is refused.
    let mut wordy = written.clone();
    wordy["structure"]["selector"] = json!({});
    std::fs::write(&file, wordy.to_string()).unwrap();
    assert!(Plan::load(&file).is_err());
    let mut wordy = written;
    wordy["experiment"]["stores"] = json!([]);
    std::fs::write(&file, wordy.to_string()).unwrap();
    assert!(Plan::load(&file).is_err());
}

#[test]
fn a_selector_told_to_read_loosely_takes_a_choice_in_a_fence_or_as_answer_n_and_says_which() {
    let dir = tempfile::tempdir().unwrap();
    let stub = models();
    // Two texts to choose between for each task, the narrow answer and
    // the right one, and a selector that names the right one.
    let run = |name: &str, selector: &str, choice: ReadsChoice| {
        let mut plan = plan(
            &stub,
            name,
            selected(["stub-narrow", "stub-good", "stub-narrow"], selector),
            &["stub-narrow", "stub-good", selector],
        );
        plan.prompts.selector.as_mut().unwrap().choice = choice;
        carry_out(plan, dir.path())
    };
    let by_role = |results: &Value| results["stores"][0]["by_set"]["shown"]["by_role"].clone();
    let version = |report: &Report| {
        json_of(&report.manifest)["stores"][0]["nodes"]["selector"]["version"].clone()
    };
    // What the manifest says of the selector's prompt.
    let stated = |report: &Report| json_of(&report.manifest)["prompts"]["selector"].clone();

    // Read as a selector's reply always was, a number inside a fence is
    // no choice, and the task has no answer.
    let (strict, results) = run("fenced-strictly", "stub-fencer", ReadsChoice::AloneOnALine);
    for line in lines(&results, 0) {
        assert_eq!(
            (&line["outcome"], &line["why"]),
            (&json!("unusable"), &json!("no_choice"))
        );
    }
    // Read loosely, each of the three forms is a choice, the outcome
    // says which, and the set's tally counts it.
    for (name, selector, form) in [
        ("fenced", "stub-fencer", "in_a_fence"),
        ("named", "stub-namer", "as_answer_n"),
        ("alone", "stub-picker", "alone_on_a_line"),
    ] {
        let (report, results) = run(name, selector, ReadsChoice::Loosely);
        let [halve, total] = lines(&results, 0);
        for (line, chosen) in [(halve, 1), (total, 2)] {
            let last = line["trail"].as_array().unwrap().last().unwrap();
            assert_eq!(
                (&last["asked"], &last["chosen"], &last["read_by"]),
                (&json!(true), &json!(chosen), &json!(form)),
                "{name}"
            );
            assert_eq!(last["chosen_from"], "solver-2", "{name}");
            assert_eq!(line["measures"]["passed"], true, "{name}");
        }
        let counted = by_role(&results);
        assert_eq!(
            counted[format!("selector.read_its_choice.{form}")],
            2,
            "{name}: {counted}"
        );
        // How often it took the first answer shown is counted as it
        // always was: once here, of two.
        assert_eq!(
            (&counted["selector.chose_1"], &counted["selector.chose_2"]),
            (&json!(1), &json!(1)),
            "{name}"
        );
        // And it is another version of the selector than the one that
        // reads a number alone on a line and nothing else. The manifest
        // says how it reads.
        assert_ne!(version(&report), version(&strict), "{name}");
        assert_eq!(stated(&report)["choice"], "loosely", "{name}");
        assert_eq!(stated(&report)["version"], version(&report), "{name}");
    }
    // A selector that reads as it always did says nothing of the form:
    // its outcome, its tally and its version are as they were.
    let (report, results) = run("alone-strictly", "stub-picker", ReadsChoice::AloneOnALine);
    for line in lines(&results, 0) {
        let last = line["trail"].as_array().unwrap().last().unwrap();
        assert_eq!(last["chosen_from"], "solver-2");
        assert_eq!(last.get("read_by"), None);
    }
    assert!(by_role(&results)
        .as_object()
        .unwrap()
        .keys()
        .all(|counted| !counted.contains("read_its_choice")));
    assert_eq!(version(&report), version(&strict));
    // Nor is anything written of how it reads: not in the manifest, and
    // not in the plan as it is written out.
    assert_eq!(stated(&report).get("choice"), None);
    let written = serde_json::to_value(prompts().selector.unwrap()).unwrap();
    assert_eq!(written.get("choice"), None, "{written}");
    let mut loose = prompts().selector.unwrap();
    loose.choice = ReadsChoice::Loosely;
    assert_eq!(serde_json::to_value(loose).unwrap()["choice"], "loosely");
}

/// The three families' recorded stores, with those marked left out.
fn recorded_without(left_out: [bool; 3]) -> Experiment {
    let Experiment::RecordedAnswers { mut of, answers } = recorded_of("solo-c") else {
        unreachable!("recorded answers");
    };
    for (of, left_out) in of.iter_mut().zip(left_out) {
        of.left_out = left_out;
    }
    Experiment::RecordedAnswers { of, answers }
}

fn taking_the_first(solvers: [&str; 3]) -> StructureSpec {
    StructureSpec::FirstAnswer {
        solvers: solvers
            .iter()
            .map(|name| SolverSpec::plain(*name))
            .collect(),
    }
}

/// The last step of a task's trail: what the node that took an answer
/// said.
fn taken(line: &Value) -> &Value {
    line["trail"].as_array().unwrap().last().unwrap()
}

#[test]
fn a_family_left_out_keeps_its_place_and_hands_in_nothing_and_a_first_answer_is_taken_unchecked() {
    let dir = tempfile::tempdir().unwrap();
    let stub = families();
    let (_, ab) = carry_out(alone(&stub, "solos-ab", &FAMILIES[..2]), dir.path());
    carry_out(alone(&stub, "solo-c", &FAMILIES[2..]), dir.path());
    let with = |name: &str, structure: StructureSpec, left_out: [bool; 3]| {
        let mut plan = plan(&stub, name, structure, &FAMILIES);
        plan.experiment = recorded_without(left_out);
        plan
    };
    let gate_without_c = with("gate-without-c", selecting(FAMILIES), [false, false, true]);
    let gate_only_c = with("gate-only-c", selecting(FAMILIES), [true, true, false]);
    let first_of_all = with("first-of-all", taking_the_first(FAMILIES), [false; 3]);
    let first_without_b = with(
        "first-without-b",
        taking_the_first(FAMILIES),
        [false, true, false],
    );
    let first_only_c = with(
        "first-only-c",
        taking_the_first(FAMILIES),
        [true, true, false],
    );
    let none = with("none", selecting(FAMILIES), [true; 3]);
    // The families' server is gone: whatever asked a solver would fail.
    drop(stub);
    let recorded: Vec<PathBuf> = ["solos-ab", "solo-c"]
        .iter()
        .map(|name| dir.path().join(STORES).join(name))
        .collect();
    let before: Vec<_> = recorded.iter().map(|dir| every_file(dir)).collect();

    // The selecting gate without the third family, whose answer to
    // `halve` is the right one.
    let (report, results) = carry_out(gate_without_c.clone(), dir.path());
    assert_eq!((report.sent, report.judged), (2, 2));
    let root = dir.path().join(STORES).join("gate-without-c/first");
    assert!(asked_of(&root, MODEL).is_empty());
    let store = &results["stores"][0];
    assert_eq!(
        store["answers_handed_in_from"],
        json!({
            "solver-1": { "experiment": "solos-ab", "store": "model-0-fam-a" },
            "solver-2": { "experiment": "solos-ab", "store": "model-1-fam-b" },
            "solver-3": { "experiment": "solo-c", "store": "model-0-fam-c", "left_out": true },
        })
    );
    let [halve, total] = lines(&results, 0);
    // `halve` is turned one place, as it is with all three: the second
    // family's is tried first and is under another name. The third's
    // place is empty. The first's passes the gate and is taken, and it
    // does what the task shows and no more: the judge fails it.
    let last = taken(halve);
    assert_eq!(last["shown"], json!(["solver-2", "solver-1"]));
    assert_eq!(
        (
            &last["chosen"],
            &last["chosen_from"],
            &last["of"],
            &last["turn"]
        ),
        (&json!(2), &json!("solver-1"), &json!(2), &json!(1))
    );
    assert_eq!(last["passed_the_gate"], true);
    assert_eq!(halve["measures"]["passed"], false);
    assert_eq!(checked_for(&root, "halve"), [HALVE[2], HALVE[1]]);
    // The node in the third family's place said that it gave no
    // answer, and is marked as left out.
    assert_eq!(steps_of(halve)[2], "solver-3>selecting-gate:no_answer");
    let from_the_third: Vec<&Value> = halve["trail"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|step| step["from"] == "solver-3")
        .collect();
    assert_eq!(from_the_third.len(), 1);
    assert_eq!(from_the_third[0]["left_out"], true);
    // Nothing of its store is handed in, and nothing it counted there
    // is counted here.
    for (at, line) in [halve, total].into_iter().enumerate() {
        let handed_in = &line["handed_in"];
        let third = &handed_in["by_node"]["solver-3"];
        assert_eq!(
            (&third["outcome"], &third["left_out"], &third["text_sha256"]),
            (&json!("no_answer"), &json!(true), &Value::Null)
        );
        assert_eq!(third["from"]["store"], "model-0-fam-c");
        assert_eq!(
            (
                &third["counted"]["calls"],
                &third["counted"]["completion_tokens"]
            ),
            (&json!(0), &json!(0))
        );
        assert!(handed_in["by_node"]["solver-1"].get("left_out").is_none());
        assert_eq!(handed_in["calls"], 2);
        let written: u64 = [&ab["stores"][0], &ab["stores"][1]]
            .iter()
            .map(|store| store["tasks"][at]["completion_tokens"].as_u64().unwrap())
            .sum();
        assert_eq!(handed_in["completion_tokens"], written);
    }
    // `total`: neither of the two passes, so the first of them is taken.
    let last = taken(total);
    assert_eq!(last["shown"], json!(["solver-1", "solver-2"]));
    assert_eq!(last["passed_the_gate"], false);
    // The structure and the manifest say which store is left out.
    let manifest = json_of(&report.manifest);
    let made = &manifest["stores"][0];
    assert_eq!(made["nodes"]["solver-3"]["component"], "Recorded");
    assert_eq!(made["nodes"]["solver-3"]["props"]["left_out"], true);
    assert!(made["nodes"]["solver-1"]["props"].get("left_out").is_none());
    assert_eq!(made["answers_handed_in"]["from"][2]["left_out"], true);
    assert!(made["answers_handed_in"]["from"][0]
        .get("left_out")
        .is_none());
    assert_eq!(made["answers_handed_in"]["tasks_taken_up"], 2);
    // A second run sends nothing, judges nothing, and writes the same
    // bytes.
    let out = dir.path().join("out/gate-without-c");
    let written_files = every_file(&out);
    let (again, _) = carry_out(gate_without_c, dir.path());
    assert_eq!((again.sent, again.judged), (0, 0));
    assert_eq!(every_file(&out), written_files);

    // The selecting gate with the third family alone: one answer, so
    // no check is made, and it is taken.
    let (_, results) = carry_out(gate_only_c, dir.path());
    let root = dir.path().join(STORES).join("gate-only-c/first");
    assert!(asked_of(&root, GATE_ADAPTER).is_empty());
    let [halve, total] = lines(&results, 0);
    let last = taken(halve);
    assert_eq!(last["shown"], json!(["solver-3"]));
    assert_eq!(
        (&last["chosen_from"], &last["of"], &last["turn"]),
        (&json!("solver-3"), &json!(1), &json!(1))
    );
    assert_eq!(last["passed_the_gate"], Value::Null);
    assert_eq!(halve["measures"]["passed"], true);
    // To `total` it wrote no code, and the others are left out: there
    // is no answer to take.
    assert_eq!(total["outcome"], "unusable");
    assert_eq!(total["measures"]["passed"], false);
    assert_eq!(
        results["stores"][0]["by_set"]["shown"]["by_role"]
            ["selecting-gate.had_one_answer_and_took_it"],
        1
    );

    // The first answer taken, of all three: no check is made, and no
    // model is asked.
    let (report, results) = carry_out(first_of_all, dir.path());
    assert_eq!((report.sent, report.judged), (2, 2));
    let root = dir.path().join(STORES).join("first-of-all/first");
    assert!(asked_of(&root, GATE_ADAPTER).is_empty());
    assert!(asked_of(&root, MODEL).is_empty());
    let store = &results["stores"][0];
    assert_eq!(store["structure"]["kind"], "first_answer");
    let [halve, total] = lines(&results, 0);
    // `halve`, in the order a selecting gate tries them in: the second
    // family's stands first, under another name. Unchecked, it is
    // taken, and fails, where the gate went on to the third's.
    let last = taken(halve);
    assert_eq!(last["from"], "first-answer");
    assert_eq!(last["shown"], json!(["solver-2", "solver-3", "solver-1"]));
    assert_eq!(
        (
            &last["chosen"],
            &last["chosen_from"],
            &last["of"],
            &last["turn"],
            &last["took"]
        ),
        (
            &json!(1),
            &json!("solver-2"),
            &json!(3),
            &json!(1),
            &json!("the_first_shown")
        )
    );
    assert!(last.get("checked").is_none() && last.get("passed_the_gate").is_none());
    assert_eq!(halve["measures"]["passed"], false);
    assert_eq!(
        halve["answer_sha256"],
        graphreact_lab::answer_digest(HALVE[2]).as_str()
    );
    // No call was made for it, and the line counts none: as a selecting
    // gate's line does where it had one answer and made no check.
    assert_eq!(halve["calls"], Value::Null);
    // `total`, turned by nought: the first family's, of the two there
    // are.
    let last = taken(total);
    assert_eq!(last["shown"], json!(["solver-1", "solver-2"]));
    assert_eq!(last["chosen_from"], "solver-1");
    assert_eq!(
        store["by_set"]["shown"]["by_role"],
        json!({
            "first-answer.took_the_answer_of.solver-1": 1,
            "first-answer.took_the_answer_of.solver-2": 1,
            "first-answer.took_the_first_shown_of_2": 1,
            "first-answer.took_the_first_shown_of_3": 1,
        })
    );
    let manifest = json_of(&report.manifest);
    let taker = &manifest["stores"][0]["nodes"]["first-answer"];
    assert_eq!(
        (&taker["component"], &taker["version"]),
        (&json!("FirstAnswer"), &json!("first-answer/1"))
    );
    assert_eq!(
        taker["props"],
        json!({ "solvers": ["solver-1", "solver-2", "solver-3"] })
    );

    // The first answer with the second family left out: for `halve`
    // the third's now stands first, and passes.
    let (_, results) = carry_out(first_without_b, dir.path());
    let [halve, _] = lines(&results, 0);
    let last = taken(halve);
    assert_eq!(last["shown"], json!(["solver-3", "solver-1"]));
    assert_eq!(
        (&last["chosen_from"], &last["turn"]),
        (&json!("solver-3"), &json!(1))
    );
    assert_eq!(halve["measures"]["passed"], true);

    // The first answer of the third family alone: it is what the
    // selecting gate took of it alone, and where it wrote no code
    // there is no answer to take.
    let (_, results) = carry_out(first_only_c, dir.path());
    let [halve, total] = lines(&results, 0);
    let last = taken(halve);
    assert_eq!(
        (&last["shown"], &last["of"], &last["took"]),
        (&json!(["solver-3"]), &json!(1), &json!("the_first_shown"))
    );
    assert_eq!(halve["measures"]["passed"], true);
    assert_eq!(
        (&total["outcome"], &total["why"]),
        (&json!("unusable"), &json!("none_usable"))
    );
    assert_eq!(total["measures"]["passed"], false);
    assert_eq!(taken(total)["from"], "first-answer");

    // A plan that leaves out every store hands in nothing, and is
    // refused before anything is made.
    let refused = Runner::new(none, dir.path().join("refused"))
        .with_patience(PATIENCE)
        .run()
        .unwrap_err()
        .to_string();
    assert!(
        refused.contains("leaves out every recorded store"),
        "{refused}"
    );
    assert!(!dir.path().join("refused").exists());
    // The recorded stores were only read.
    let after: Vec<_> = recorded.iter().map(|dir| every_file(dir)).collect();
    assert_eq!(after, before);

    // A plan says which store is left out in these words, and says
    // nothing of one that is not.
    let stated = json!({ "kind": "recorded_answers", "of": [
        { "experiment": "solo-1", "store": "model-0-x", "left_out": true },
        { "experiment": "solo-2", "store": "model-0-y" },
    ]});
    let read: Experiment = serde_json::from_value(stated.clone()).unwrap();
    let Experiment::RecordedAnswers { of, .. } = &read else {
        panic!("recorded answers");
    };
    assert_eq!((of[0].left_out, of[1].left_out), (true, false));
    assert_eq!(serde_json::to_value(&read).unwrap(), stated);
}
