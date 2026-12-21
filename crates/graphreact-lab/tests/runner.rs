//! The runner, against the stub server and real containers. Acceptance
//! tests 8 and 9 are here, with the second of the two experiments.
//!
//! These tests need Docker running and the judge's image on this
//! machine, as the judge's own tests do.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use graphreact_kernel::read_model;
use graphreact_lab::stub::{Stub, StubAnswer};
use graphreact_lab::{
    Experiment, ModelSpec, Plan, PromptSpec, Prompts, RunError, Runner, Sampling, JUDGE_LABEL,
    MANIFEST, RESULTS, STORES,
};
use graphreact_persistence::{Judge, RunStatus, RuntimeRecordV1, StoreReader};
use serde_json::{json, Value};

const PATIENCE: Duration = Duration::from_secs(120);

/// Each model alone, and no more.
const ALONE: Experiment = Experiment::EachModelAlone {
    same_offset_again: false,
};

fn tasks() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/tasks")
}

/// What two stub models say. The good one writes the function it is
/// asked for, with the seed it was asked under on a line of its own. The
/// poor one gets `add` wrong and writes no code for `double`.
fn two_models() -> Stub {
    Stub::start(|request| {
        let model = request["model"].as_str().unwrap_or_default();
        let asked = request["messages"]
            .as_array()
            .and_then(|messages| messages.last())
            .and_then(|message| message["content"].as_str())
            .unwrap_or_default();
        let (right, wrong) = if asked.contains("`add(") {
            (
                "def add(a, b):\n    return a + b",
                "def add(a, b):\n    return a - b",
            )
        } else if asked.contains("`double(") {
            ("def double(n):\n    return 2 * n", "")
        } else {
            (
                "def reverse(text):\n    return text[::-1]",
                "def reverse(text):\n    return text[::-1]",
            )
        };
        let code = match model {
            "stub-poor" if wrong.is_empty() => {
                return StubAnswer::text("Doubling is easy. You can do it yourself.");
            }
            "stub-poor" => wrong,
            _ => right,
        };
        StubAnswer::text(format!(
            "Here it is.\n\n```python\n# seed {}\n{code}\n```\n",
            request["seed"]
        ))
    })
}

fn model(stub: &Stub, name: &str) -> ModelSpec {
    ModelSpec {
        name: name.to_owned(),
        digest: Some(format!("sha256:{name}")),
        base_url: stub.base_url(),
        runtime: "stub".to_owned(),
        runtime_version: Some("1".to_owned()),
        thinking: None,
    }
}

fn plan(stub: &Stub, experiment: Experiment, models: &[&str]) -> Plan {
    Plan {
        name: "a test".to_owned(),
        experiment,
        models: models.iter().map(|name| model(stub, name)).collect(),
        task_sets: vec![tasks().join("words"), tasks().join("sums")],
        prompt: PromptSpec {
            label: "plain".to_owned(),
            system: Some("You write Python.".to_owned()),
            user: "{task}\nAnswer with one block of Python.".to_owned(),
        },
        settings: Sampling {
            temperature: 0.8,
            top_p: 0.95,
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
        structure: None,
        prompts: Prompts::default(),
        more_room: None,
        recorded_as: BTreeMap::new(),
    }
}

fn runner(plan: Plan, out: &Path) -> Runner {
    Runner::new(plan, out).with_patience(PATIENCE)
}

fn json_of(path: &Path) -> Value {
    serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap()
}

/// How many records a store holds.
fn records(root: &Path) -> usize {
    StoreReader::open(root)
        .unwrap()
        .read_log()
        .unwrap()
        .records
        .len()
}

/// How many times the server was asked each task of each model: by the
/// model's name and the function the task asks for.
fn asked(stub: &Stub) -> BTreeMap<(String, String), usize> {
    let mut asked = BTreeMap::new();
    for request in stub.requests() {
        let said = request["messages"][1]["content"]
            .as_str()
            .unwrap_or_default();
        let task = ["add", "double", "reverse"]
            .into_iter()
            .find(|name| said.contains(&format!("`{name}(")))
            .unwrap_or("unknown");
        *asked
            .entry((
                request["model"].as_str().unwrap_or_default().to_owned(),
                task.to_owned(),
            ))
            .or_default() += 1;
    }
    asked
}

// 8. Experiment 0 over two stub models and a small task set writes
//    results and a manifest, and a rerun reproduces them.
#[test]
fn test_8_experiment_0_writes_results_and_a_manifest_and_a_rerun_reproduces_them() {
    let dir = tempfile::tempdir().unwrap();
    let stub = two_models();
    let plan = plan(&stub, ALONE, &["stub-good", "stub-poor"]);

    let report = runner(plan.clone(), dir.path()).run().unwrap();
    assert_eq!((report.sent, report.judged), (6, 6));
    assert_eq!(report.stores, ["model-0-stub-good", "model-1-stub-poor"]);
    assert_eq!(stub.count(), 6);

    // The results: for each model, each set's rate of usable answers and
    // its success rate, with tokens and time.
    let results = json_of(&report.results);
    assert_eq!(results["experiment"], "a test");
    assert_eq!(results["judge"], JUDGE_LABEL);
    let (good, poor) = (&results["stores"][0], &results["stores"][1]);
    assert_eq!(good["model"]["name"], "stub-good");
    assert_eq!(good["offset"], 4);
    let rates = |store: &Value, set: &str| {
        let of = &store["by_set"][set];
        (
            of["tasks"].as_u64().unwrap(),
            of["usable_rate"].as_f64().unwrap(),
            of["success_rate"].as_f64().unwrap(),
        )
    };
    assert_eq!(rates(good, "sums"), (2, 1.0, 1.0));
    assert_eq!(rates(good, "words"), (1, 1.0, 1.0));
    // The poor model answered `add` wrongly and wrote no code for
    // `double`: half its answers to the sums are usable, and none passed.
    assert_eq!(rates(poor, "sums"), (2, 0.5, 0.0));
    assert_eq!(rates(poor, "words"), (1, 1.0, 1.0));
    for store in [good, poor] {
        for set in ["sums", "words"] {
            let of = &store["by_set"][set];
            assert_eq!(of["finished"], of["tasks"]);
            assert!(of["prompt_tokens"].as_u64().unwrap() > 0);
            assert!(of["completion_tokens"].as_u64().unwrap() > 0);
            assert!(of["wall_ms"].is_u64() && of["queued_ms"].is_u64());
        }
    }
    // Each task's own line.
    let line = |store: &Value, task: &str| -> Value {
        store["tasks"]
            .as_array()
            .unwrap()
            .iter()
            .find(|line| line["task"] == task)
            .unwrap()
            .clone()
    };
    let add = line(poor, "sums/add");
    assert_eq!(
        (&add["outcome"], &add["status"]),
        (&json!("answer"), &json!("Succeeded"))
    );
    assert_eq!(
        add["measures"],
        json!({
            "cases": 3.0, "cases_right": 0.0, "out_of_memory": false,
            "passed": false, "timed_out": false, "usable": true
        })
    );
    let double = line(poor, "sums/double");
    assert_eq!(
        (&double["outcome"], &double["why"]),
        (&json!("unusable"), &json!("no_block"))
    );
    assert_eq!(double["measures"]["usable"], false);
    assert_eq!(line(good, "words/reverse")["measures"]["passed"], true);
    assert_eq!(line(good, "sums/add")["seeds"].as_array().unwrap().len(), 1);

    // The two models set against each other. The good one alone passes
    // the two sums; both pass the one task of the words; none is passed
    // by neither.
    let (good, poor) = ("model-0-stub-good", "model-1-stub-poor");
    let sums = &results["across_models"]["by_set"]["sums"];
    assert_eq!(sums["stores"], json!([good, poor]));
    assert_eq!(sums["tasks_compared"], 2);
    assert_eq!(sums["tasks_left_out_as_unfinished_in_some_store"], 0);
    assert_eq!(sums["passed"], json!({good: 2, poor: 0}));
    assert_eq!(
        sums["passed_by_it_and_no_other"],
        json!({good: ["sums/add", "sums/double"], poor: []})
    );
    assert_eq!(
        sums["tasks_by_how_many_passed"],
        json!({"0": 0, "1": 2, "2": 0})
    );
    let words = &results["across_models"]["by_set"]["words"];
    assert_eq!(words["passed_by_every"], json!(["words/reverse"]));
    assert_eq!(words["passed_by_both"][good][poor], 1);
    let all = &results["across_models"]["all_sets"];
    assert_eq!(all["tasks_compared"], 3);
    assert_eq!(all["passed"], json!({good: 3, poor: 1}));
    assert_eq!(
        all["passed_by_both"],
        json!({good: {good: 3, poor: 1}, poor: {good: 1, poor: 1}})
    );
    assert_eq!(all["passed_by_none"], json!([]));
    assert_eq!(all["passed_by_every"], json!(["words/reverse"]));

    // The manifest: the code, the models, the seeds, the settings.
    let manifest = json_of(&report.manifest);
    assert_eq!(manifest["code"].as_array().unwrap().len(), 1);
    assert_eq!(manifest["code"][0]["commit"].as_str().unwrap().len(), 40);
    assert_eq!(manifest["models"][1]["name"], "stub-poor");
    assert_eq!(manifest["models"][1]["digest"], "sha256:stub-poor");
    assert_eq!(
        manifest["models"][1]["runtime"],
        json!({"runtime": "stub", "version": "1"})
    );
    assert_eq!(
        manifest["settings"]["sampling"],
        serde_json::to_value(&plan.settings).unwrap()
    );
    assert_eq!(manifest["settings"]["in_flight"], 1);
    assert_eq!(manifest["settings"]["call_limit_ms"], 20_000);
    assert_eq!(manifest["settings"]["declared_deadline_ms"], 86_400_000);
    assert!(manifest["seeds"]["rule"]
        .as_str()
        .unwrap()
        .contains("offset"));
    assert_eq!(manifest["seeds"]["first_offset"], 4);
    assert!(manifest["prompt"]["version"]
        .as_str()
        .unwrap()
        .starts_with("plain-"));
    assert_eq!(manifest["judge"]["label"], JUDGE_LABEL);
    assert_eq!(manifest["judge"]["container_runtime"]["runtime"], "docker");
    let sets = manifest["task_sets"].as_array().unwrap();
    assert_eq!(
        (&sets[0]["set"], &sets[1]["set"]),
        (&json!("sums"), &json!("words"))
    );
    assert!(sets[0]["image_digest"]
        .as_str()
        .unwrap()
        .starts_with("sha256:"));
    assert!(sets[0]["tasks"][0]["digest"]
        .as_str()
        .unwrap()
        .starts_with("sha256:"));
    for store in manifest["stores"].as_array().unwrap() {
        assert_eq!(store["offset"], 4);
        assert_eq!(store["seeds"].as_array().unwrap().len(), 3);
        assert_eq!(store["structure"].as_str().unwrap().len(), 64);
    }
    // The two stores ran two structures: the model is in the structure.
    assert_ne!(
        manifest["stores"][0]["structure"],
        manifest["stores"][1]["structure"]
    );
    // The seeds the manifest lists are the ones the server was sent.
    let sent: Vec<Value> = stub
        .requests()
        .iter()
        .map(|request| request["seed"].clone())
        .collect();
    assert_eq!(manifest["stores"][0]["seeds"], json!(sent[..3]));
    assert_eq!(manifest["stores"][1]["seeds"], json!(sent[3..]));

    // A rerun calls nothing, changes no store, and writes the same two
    // files byte for byte.
    let bytes = |name: &str| std::fs::read(dir.path().join(name)).unwrap();
    let (results_before, manifest_before) = (bytes(RESULTS), bytes(MANIFEST));
    let stores: Vec<PathBuf> = report
        .stores
        .iter()
        .map(|store| dir.path().join(STORES).join(store))
        .collect();
    let records_before: Vec<usize> = stores.iter().map(|root| records(root)).collect();
    let again = runner(plan.clone(), dir.path()).run().unwrap();
    assert_eq!((again.sent, again.judged), (0, 0));
    assert_eq!(stub.count(), 6);
    assert_eq!(bytes(RESULTS), results_before);
    assert_eq!(bytes(MANIFEST), manifest_before);
    assert_eq!(
        stores.iter().map(|root| records(root)).collect::<Vec<_>>(),
        records_before
    );

    // A store keeps the offset it was made under.
    let mut other = plan;
    other.offset = 5;
    assert!(matches!(
        runner(other, dir.path()).run(),
        Err(RunError::AnotherOffset {
            made_under: 4,
            asked: 5,
            ..
        })
    ));
}

/// What a store holds of each task: its run, whether the run has ended,
/// and how many times the judge has scored it.
fn standing(root: &Path) -> BTreeMap<String, (String, bool, usize)> {
    let mut standing = BTreeMap::new();
    let Ok(reader) = StoreReader::open(root) else {
        return standing;
    };
    let (Ok(log), Ok(model)) = (reader.read_log(), read_model(root)) else {
        return standing;
    };
    for record in &log.records {
        if let RuntimeRecordV1::RunStarted { message, .. } = record {
            let Some(task) = message.payload["task"].as_str() else {
                continue;
            };
            let scores = model
                .scores()
                .iter()
                .filter(|score| {
                    score.subject
                        == graphreact_persistence::ScoreSubject::Run(message.run_id.clone())
                        && matches!(&score.judge, Judge::Host { label } if label == JUDGE_LABEL)
                })
                .count();
            standing.insert(
                task.to_owned(),
                (
                    message.run_id.to_string(),
                    model
                        .run_status(&message.run_id)
                        .is_some_and(RunStatus::is_terminal),
                    scores,
                ),
            );
        }
    }
    standing
}

/// Start the experiment as a process of its own, and kill it outright
/// once `when` holds of its first store.
fn run_and_kill(
    plan_file: &Path,
    out: &Path,
    when: impl Fn(&BTreeMap<String, (String, bool, usize)>) -> bool,
) -> BTreeMap<String, (String, bool, usize)> {
    let first = out.join(STORES).join("model-0-stub-good");
    let mut child = Command::new(env!("CARGO_BIN_EXE_grx-lab"))
        .arg("run")
        .arg(plan_file)
        .arg(out)
        .arg("--stores")
        .arg(out.join(STORES))
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let began = Instant::now();
    loop {
        let now = standing(&first);
        if when(&now) {
            child.kill().unwrap();
            child.wait().unwrap();
            // What the store holds now that nothing is writing to it.
            return standing(&first);
        }
        assert!(
            child.try_wait().unwrap().is_none(),
            "the experiment ended before it could be killed: {now:?}"
        );
        assert!(
            began.elapsed() < PATIENCE,
            "the moment to kill never came: {now:?}"
        );
        std::thread::sleep(Duration::from_millis(15));
    }
}

// 9. A kill part-way through an experiment, then a rerun, finishes
//    without redoing completed tasks.
#[test]
fn test_9_a_kill_part_way_and_a_rerun_finish_without_redoing_completed_tasks() {
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("out");
    let stub = two_models();
    // Slow enough that there is a time between the first answer and the
    // last to kill in.
    stub.answer_after(Duration::from_millis(500));
    let plan = plan(&stub, ALONE, &["stub-good", "stub-poor"]);
    let plan_file = dir.path().join("plan.json");
    std::fs::write(&plan_file, serde_json::to_vec_pretty(&plan).unwrap()).unwrap();

    // The first kill: some of the first store's tasks have been answered
    // and some have not. The process is killed outright.
    let ended = |standing: &BTreeMap<String, (String, bool, usize)>| {
        standing.values().filter(|(_, ended, _)| *ended).count()
    };
    let scored = |standing: &BTreeMap<String, (String, bool, usize)>| {
        standing
            .values()
            .filter(|(_, _, scores)| *scores > 0)
            .count()
    };
    let at_first_kill = run_and_kill(&plan_file, &out, |now| (1..3).contains(&ended(now)));
    let answered: Vec<String> = at_first_kill
        .iter()
        .filter(|(_, (_, ended, _))| *ended)
        .map(|(task, _)| task.clone())
        .collect();
    assert!(
        !answered.is_empty() && answered.len() < 3,
        "{at_first_kill:?}"
    );
    assert!(!out.join(RESULTS).exists());

    // The second kill, from a rerun: every task of the first store has
    // been answered, and the judge has scored some and not all.
    let at_second_kill = run_and_kill(&plan_file, &out, |now| {
        ended(now) == 3 && (1..3).contains(&scored(now))
    });
    for task in &answered {
        // Answered before the first kill: the same run, not a new one.
        assert_eq!(at_second_kill[task].0, at_first_kill[task].0, "{task}");
    }
    let judged: Vec<String> = at_second_kill
        .iter()
        .filter(|(_, (_, _, scores))| *scores > 0)
        .map(|(task, _)| task.clone())
        .collect();

    // The rerun that is left alone finishes the experiment.
    let report = runner(Plan::load(&plan_file).unwrap(), &out).run().unwrap();
    let first = out.join(STORES).join("model-0-stub-good");
    let second = out.join(STORES).join("model-1-stub-poor");
    let (first_now, second_now) = (standing(&first), standing(&second));
    assert_eq!((first_now.len(), second_now.len()), (3, 3));
    for (task, (run, ended, scores)) in first_now.iter().chain(&second_now) {
        assert!(*ended, "{task}");
        // Scored once, and no more: a task judged before a kill was not
        // judged again.
        assert_eq!(*scores, 1, "{task} of run {run}");
    }
    // No task was sent twice: each has the run it had when it was first
    // seen.
    for (task, (run, _, _)) in &at_second_kill {
        assert_eq!(first_now[task].0, *run, "{task}");
    }
    for task in &judged {
        assert_eq!(first_now[task].2, 1, "{task}");
    }
    // The rerun sent only what had not been sent, and judged only what
    // had not been judged.
    assert_eq!(report.sent, 3 + (3 - at_second_kill.len()));
    assert_eq!(report.judged, 6 - judged.len());

    // The server was asked each task once. A call that was out when the
    // process was killed is made again when the store is opened, so the
    // one task that was in the server's hand then was asked twice.
    let asked = asked(&stub);
    for task in &answered {
        let name = task.split('/').nth(1).unwrap();
        assert_eq!(
            asked[&("stub-good".to_owned(), name.to_owned())],
            1,
            "{task}: {asked:?}"
        );
    }
    assert!(
        asked.values().all(|times| (1..=2).contains(times)),
        "{asked:?}"
    );
    assert!((6..=7).contains(&stub.count()), "{asked:?}");

    // And the results are whole.
    let results = json_of(&out.join(RESULTS));
    for store in results["stores"].as_array().unwrap() {
        for set in ["sums", "words"] {
            assert_eq!(
                store["by_set"][set]["finished"],
                store["by_set"][set]["tasks"]
            );
        }
    }
    assert_eq!(results["stores"][0]["by_set"]["sums"]["success_rate"], 1.0);
    // The code that did the work is named once: the same code, three times over.
    assert_eq!(
        json_of(&out.join(MANIFEST))["code"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
}

// The second experiment: one structure repeated with different offsets,
// and once with the same offset twice.
#[test]
fn experiment_1_repeats_one_structure_under_other_offsets_and_once_under_the_same() {
    let dir = tempfile::tempdir().unwrap();
    let stub = two_models();
    let experiment = Experiment::Repeats {
        repeats: 3,
        same_offset_again: true,
    };
    let plan = plan(&stub, experiment, &["stub-good"]);
    let report = runner(plan.clone(), dir.path()).run().unwrap();
    assert_eq!(
        report.stores,
        ["first", "repeat-1", "repeat-2", "same-offset"]
    );
    // Only the first store is sent tasks: the others replay its runs.
    assert_eq!((report.sent, report.judged), (3, 12));
    // Every store made every call: another offset is another request,
    // and the store at the same offset reuses nothing.
    assert_eq!(stub.count(), 12);

    let results = json_of(&report.results);
    let stores = results["stores"].as_array().unwrap();
    let offsets: Vec<u64> = stores
        .iter()
        .map(|store| store["offset"].as_u64().unwrap())
        .collect();
    assert_eq!(offsets, [4, 5, 6, 4]);
    for store in stores {
        assert_eq!(store["by_set"]["sums"]["success_rate"], 1.0);
        assert_eq!(store["by_set"]["words"]["success_rate"], 1.0);
        for line in store["tasks"].as_array().unwrap() {
            assert_eq!(line["calls_reused"], 0, "{line}");
            assert_eq!(line["finished"], true);
        }
    }
    // The repeats: the same tasks under other seeds, so other records.
    for repeat in &stores[1..3] {
        assert_eq!(repeat["branch_of"], "first");
        assert_eq!(repeat["label"], "repeat");
        assert_eq!(repeat["against_the_first"]["every_seed_differs"], true);
        assert_eq!(repeat["against_the_first"]["identical_but_for_time"], false);
    }
    // The same offset again: the same seeds, the same answers, and the
    // same records, times apart, though every call was made again.
    let same = &stores[3];
    assert_eq!(same["label"], "same offset");
    assert_eq!(same["calls_reused_where_identical"], false);
    assert_eq!(
        same["against_the_first"]["identical_but_for_time"], true,
        "{same}"
    );
    assert_eq!(same["against_the_first"]["every_seed_differs"], false);
    assert_eq!(same["against_the_first"]["tasks_that_differ"], json!([]));
    assert_eq!(
        same["against_the_first"]["records"],
        json!({"first": 18, "here": 18})
    );
    // Each repeat differs in every task, from the first request on: the
    // record after the task itself.
    let differing = stores[1]["against_the_first"]["tasks_that_differ"]
        .as_array()
        .unwrap();
    assert_eq!(differing.len(), 3);
    assert!(differing
        .iter()
        .all(|task| task["first_difference_at"] == 1));
    // The seeds of each store, in the manifest: the first and the last
    // agree, and no repeat shares a seed with the first.
    let manifest = json_of(&report.manifest);
    let seeds = |at: usize| manifest["stores"][at]["seeds"].as_array().unwrap().clone();
    assert_eq!(seeds(0), seeds(3));
    for at in [1, 2] {
        assert!(seeds(0)
            .iter()
            .zip(seeds(at))
            .all(|(first, repeat)| *first != repeat));
        assert_eq!(manifest["stores"][at]["branch_of"], "first");
    }
    // One structure: every store has the same digest.
    let structure = |at: usize| manifest["stores"][at]["structure"].clone();
    assert!((1..4).all(|at| structure(at) == structure(0)));
    // The same requests went to the server for the first store and for
    // the one at the same offset.
    let sent = stub.requests();
    assert_eq!(sent[..3], sent[9..]);

    // A rerun calls nothing and writes the same bytes.
    let bytes = |name: &str| std::fs::read(dir.path().join(name)).unwrap();
    let before = (bytes(RESULTS), bytes(MANIFEST));
    let again = runner(plan, dir.path()).run().unwrap();
    assert_eq!((again.sent, again.judged, stub.count()), (0, 0, 12));
    assert_eq!((bytes(RESULTS), bytes(MANIFEST)), before);
}

#[test]
fn an_ollama_server_is_asked_its_version_and_whether_the_model_is_the_one_named() {
    let dir = tempfile::tempdir().unwrap();
    let stub = two_models();
    stub.as_ollama("0.40.16", &[("stub-good", "0123abcd"), ("other", "ffff")]);
    let mut plan = plan(&stub, ALONE, &["stub-good"]);
    plan.models[0].runtime = "ollama".to_owned();
    plan.models[0].runtime_version = Some("0.40.16".to_owned());

    // The plan names the model under another digest than the server has.
    plan.models[0].digest = Some("sha256:9999".to_owned());
    let refused = runner(plan.clone(), &dir.path().join("wrong"))
        .run()
        .unwrap_err();
    assert!(
        matches!(&refused, RunError::AnotherModel { named, found, .. }
            if named == "sha256:9999" && found == "0123abcd"),
        "{refused}"
    );
    assert_eq!(stub.count(), 0);

    // A model the server does not have.
    let mut absent = plan.clone();
    absent.models[0].name = "missing".to_owned();
    let refused = runner(absent, &dir.path().join("absent"))
        .run()
        .unwrap_err();
    assert!(
        refused.to_string().contains("it has no model `missing`"),
        "{refused}"
    );
    assert_eq!(stub.count(), 0);

    // Under the digest the server has, the experiment runs, and the
    // manifest holds the runtime and the version it gave.
    plan.models[0].digest = Some("sha256:0123abcd".to_owned());
    let plan_that_ran = plan.clone();

    // The server has the model loaded with another context than the
    // plan states. Every call is answered, and none is taken.
    stub.loads_with_context(2048);
    let report = runner(plan.clone(), &dir.path().join("another-context"))
        .run()
        .unwrap();
    let another = &json_of(&report.results)["stores"][0]["by_set"]["sums"];
    assert_eq!(another["usable"], 0, "{another}");
    assert_eq!(another["no_answer_by_kind"], json!({"final_failure": 2}));
    let asked_so_far = stub.count();
    assert_eq!(asked_so_far, 3);

    // That run asked the server what the model is defined as, and kept
    // what a server says when it is told nothing else: without the
    // licence's text, the model file, or when the machine got it.
    let kept = &json_of(&report.manifest)["models"][0]["runtime"]["definition"];
    assert_eq!(kept["parameters"], "top_k                          40");
    assert_eq!(kept["license_sha256"].as_str().unwrap().len(), 64);
    assert_eq!(kept.as_object().unwrap().len(), 5, "{kept}");

    // Under the context the plan states, the experiment runs. The
    // server now says the model has settings of its own, one of which
    // no request has a word for.
    stub.loads_with_context(4096);
    stub.defines(
        "stub-good",
        json!({
            "license": "Do as you like.",
            "modelfile": "FROM /Users/someone/.ollama/models/blobs/sha256-0123abcd",
            "modified_at": "2026-12-01T16:49:10-06:00",
            "parameters": "temperature                    1\ntop_k                          20",
            "capabilities": ["completion", "thinking"],
        }),
    );
    let report = runner(plan, &dir.path().join("right")).run().unwrap();
    assert_eq!(report.sent, 3);
    let results = json_of(&report.results);
    assert_eq!(results["stores"][0]["by_set"]["sums"]["usable"], 2);
    // One model alone is set against no other.
    assert!(results.get("across_models").is_none());
    let manifest = json_of(&report.manifest);
    assert_eq!(
        manifest["models"][0]["runtime"],
        json!({
            "runtime": "ollama",
            "version": "0.40.16",
            "digest_found": "0123abcd",
            // The model's own definition, as the server gave it.
            "definition": {
                "parameters": "temperature                    1\ntop_k                          20",
                "capabilities": ["completion", "thinking"],
                "license_sha256":
                    "48b609610be4ce97bcb54b0fa828a211ebc1b80610cccc21a1f3cef2186539dd",
            },
        })
    );
    assert!(!std::fs::read_to_string(&report.manifest)
        .unwrap()
        .contains("/Users/someone"));
    // The manifest says what context every request stated, and that the
    // runtime was asked after each call what it ran the model with.
    assert_eq!(
        manifest["models"][0]["context"],
        json!({"stated": 4096, "runtime_asked_after_each_call": true})
    );
    assert_eq!(manifest["settings"]["sampling"]["context_length"], 4096);
    assert_eq!(manifest["settings"]["sampling"]["reasoning_effort"], "none");
    // A rerun of a finished experiment asks nobody anything: the server
    // may be gone, and the same files are written.
    let before = (
        std::fs::read(&report.results).unwrap(),
        std::fs::read(&report.manifest).unwrap(),
    );
    drop(stub);
    let again = runner(plan_that_ran, &dir.path().join("right"))
        .run()
        .unwrap();
    assert_eq!((again.sent, again.judged), (0, 0));
    assert_eq!(
        (
            std::fs::read(&again.results).unwrap(),
            std::fs::read(&again.manifest).unwrap()
        ),
        before
    );
}

#[test]
fn no_call_is_made_under_another_version_of_the_server_than_the_plan_names() {
    let dir = tempfile::tempdir().unwrap();
    let stub = two_models();
    let serves = |version: &str| {
        stub.as_ollama(version, &[("stub-good", "0123abcd")]);
        stub.loads_with_context(4096);
    };
    serves("0.40.19");
    let mut plan = plan(&stub, ALONE, &["stub-good"]);
    plan.models[0].runtime = "ollama".to_owned();
    plan.models[0].digest = Some("sha256:0123abcd".to_owned());
    let refused = |plan: &Plan, out: &str| {
        runner(plan.clone(), &dir.path().join(out))
            .run()
            .unwrap_err()
    };
    // What was refused before any call left no results behind it.
    let no_results = |out: &str| !dir.path().join(out).join(RESULTS).exists();

    // The plan names another version than the server says it is.
    plan.models[0].runtime_version = Some("0.40.16".to_owned());
    let another = refused(&plan, "another");
    assert!(
        matches!(&another, RunError::AnotherVersion { model, named, found, .. }
            if model == "stub-good" && named == "0.40.16" && found == "0.40.19"),
        "{another}"
    );
    assert_eq!(stub.count(), 0);
    assert!(no_results("another"));

    // A version is the whole of what the server says: one that only
    // begins as the server's does is another.
    plan.models[0].runtime_version = Some("0.40.1".to_owned());
    let shorter = refused(&plan, "shorter");
    assert!(
        matches!(&shorter, RunError::AnotherVersion { named, found, .. }
            if named == "0.40.1" && found == "0.40.19"),
        "{shorter}"
    );
    assert_eq!(stub.count(), 0);
    assert!(no_results("shorter"));

    // The plan names none.
    plan.models[0].runtime_version = None;
    let none = refused(&plan, "none");
    assert!(
        matches!(&none, RunError::NoVersionNamed { model, found, .. }
            if model == "stub-good" && found == "0.40.19"),
        "{none}"
    );
    assert_eq!(stub.count(), 0);
    assert!(no_results("none"));

    // Under the server's own version, the first task of each set is
    // asked.
    plan.models[0].runtime_version = Some("0.40.19".to_owned());
    plan.first_tasks = Some(1);
    let began = runner(plan.clone(), &dir.path().join("right"))
        .run()
        .unwrap();
    assert_eq!((began.sent, stub.count()), (2, 2));

    // The server is then of another version, and the plan asks for the
    // rest of its tasks. The experiment is not gone on with.
    serves("0.40.20");
    plan.first_tasks = None;
    let later = refused(&plan, "right");
    assert!(
        matches!(&later, RunError::AnotherVersion { named, found, .. }
            if named == "0.40.19" && found == "0.40.20"),
        "{later}"
    );
    assert_eq!(stub.count(), 2);

    // Back under the version the plan names, it is.
    serves("0.40.19");
    let rest = runner(plan, &dir.path().join("right")).run().unwrap();
    assert_eq!((rest.sent, stub.count()), (1, 3));
    assert_eq!(
        json_of(&rest.manifest)["models"][0]["runtime"]["version"],
        "0.40.19"
    );
}

/// A set of `count` tasks, made for a test. Its checkers are never run.
fn many_tasks(root: &Path, count: usize) -> PathBuf {
    let set = root.join("many");
    let image = json_of(&tasks().join("sums/set.json"))["image"].clone();
    std::fs::create_dir_all(&set).unwrap();
    std::fs::write(set.join("set.json"), json!({ "image": image }).to_string()).unwrap();
    for at in 0..count {
        let task = set.join(format!("t{at:03}"));
        std::fs::create_dir_all(task.join("checker")).unwrap();
        std::fs::write(task.join("prompt.md"), format!("Task number {at}.\n")).unwrap();
        std::fs::write(task.join("task.json"), r#"{"run": ["true"]}"#).unwrap();
        std::fs::write(task.join("checker/check"), "").unwrap();
    }
    set
}

#[test]
fn more_tasks_than_a_node_has_room_for_are_sent_in_as_the_node_takes_them() {
    let dir = tempfile::tempdir().unwrap();
    // A node has one seat and a hundred places in its queue. This is
    // more than that, so the kernel refuses the host part of the way
    // through, and the runner asks again. No answer here is code, so no
    // checker is run.
    let stub = Stub::start(|_| StubAnswer::text("I have no code for you."));
    let mut plan = plan(&stub, ALONE, &["stub-good"]);
    plan.task_sets = vec![many_tasks(dir.path(), 130)];
    let report = runner(plan, &dir.path().join("out")).run().unwrap();
    assert_eq!((report.sent, report.judged), (130, 130));
    assert_eq!(stub.count(), 130);
    let results = json_of(&report.results);
    let many = &results["stores"][0]["by_set"]["many"];
    assert_eq!(
        (&many["tasks"], &many["finished"]),
        (&json!(130), &json!(130))
    );
    assert_eq!(
        (&many["usable_rate"], &many["success_rate"]),
        (&json!(0.0), &json!(0.0))
    );
}

#[test]
fn a_second_message_for_a_task_does_not_take_the_tasks_place() {
    use graphreact_kernel::{Components, Kernel, KernelConfig};
    use graphreact_lab::{
        collector, solver, InFlight, ModelAdapter, Seeds, COLLECTOR, MODEL, SOLVER, TASK,
    };
    use graphreact_persistence::EffectAdapterRegistry;

    let dir = tempfile::tempdir().unwrap();
    // No answer here is code, so no checker is run.
    let stub = Stub::start(|_| StubAnswer::text("I have no code for you."));
    let mut plan = plan(&stub, ALONE, &["stub-good"]);
    plan.task_sets = vec![many_tasks(dir.path(), 2)];
    let out = dir.path().join("out");
    let report = runner(plan.clone(), &out).run().unwrap();
    assert_eq!((report.sent, report.judged), (2, 2));
    let first_runs = json_of(&report.results)["stores"][0]["tasks"].clone();

    // Somebody sends one of the tasks in again, by hand, on the store.
    let root = out.join(STORES).join(&report.stores[0]);
    let mut adapters = EffectAdapterRegistry::default();
    adapters.register(
        MODEL,
        std::sync::Arc::new(
            ModelAdapter::new(InFlight::new(1))
                .with_model(plan.models[0].identity(), &stub.base_url())
                .unwrap(),
        ),
    );
    let kernel = Kernel::recover(
        &KernelConfig::new(&root),
        Components::new()
            .register(
                SOLVER,
                solver(
                    plan.prompt.prompt().unwrap(),
                    Seeds::with_offset(plan.offset),
                ),
            )
            .register(COLLECTOR, collector()),
        adapters,
    )
    .unwrap();
    let again = kernel
        .send(
            "solver",
            TASK,
            json!({"task": "many/t000", "prompt": "Task number 0, again."}),
        )
        .unwrap();
    assert!(kernel.wait_until(PATIENCE, |model| {
        model.run_status(&again).is_some_and(RunStatus::is_terminal)
    }));
    kernel.shutdown();
    assert_eq!(stub.count(), 3);

    // The task's run is the one it was first sent in as. The runner has
    // nothing to judge, and the results name the same runs as before.
    let rerun = runner(plan, &out).run().unwrap();
    assert_eq!((rerun.sent, rerun.judged), (0, 0));
    let tasks = json_of(&rerun.results)["stores"][0]["tasks"].clone();
    assert_eq!(tasks, first_runs);
    assert_ne!(tasks[0]["run"], json!(again.as_str()));
}

/// The run a task of a store was first sent in as.
fn run_of(root: &Path, task: &str) -> graphreact_persistence::RunId {
    StoreReader::open(root)
        .unwrap()
        .read_log()
        .unwrap()
        .records
        .iter()
        .find_map(|record| match record {
            RuntimeRecordV1::RunStarted { message, .. } if message.payload["task"] == task => {
                Some(message.run_id.clone())
            }
            _ => None,
        })
        .unwrap_or_else(|| panic!("no run of `{task}`"))
}

/// Bukola's ruling on point 391. A run that ended otherwise than well
/// is no finished run: a store that holds one for a task gives no
/// scores and no results.
///
/// The last of three tasks is cancelled by hand while the model hangs.
/// The other two then end well. Nothing is judged, the two that ended
/// well too. Then every run is given a score by hand, as the runner
/// gave one before the ruling: the store has nothing left to do, and
/// its results are refused all the same.
#[test]
fn a_store_with_a_run_that_ended_otherwise_than_well_gives_no_scores_and_no_results() {
    use graphreact_kernel::{Components, Kernel, KernelConfig};
    use graphreact_lab::stub::Fault;
    use graphreact_lab::{
        collector, solver, InFlight, ModelAdapter, Seeds, COLLECTOR, MODEL, SOLVER,
    };
    use graphreact_persistence::{EffectAdapterRegistry, Measure, ScoreSubject};

    let dir = tempfile::tempdir().unwrap();
    // No answer here is code, so no checker is run.
    let stub = Stub::start(|_| StubAnswer::text("I have no code for you."));
    let mut plan = plan(&stub, ALONE, &["stub-good"]);
    plan.task_sets = vec![many_tasks(dir.path(), 3)];
    let out = dir.path().join("out");

    // The model hangs, and the runner gives up waiting. The three tasks
    // are sent and none has ended.
    stub.tell(Fault::Hang);
    let waited = Runner::new(plan.clone(), &out)
        .with_patience(Duration::from_secs(2))
        .run()
        .unwrap_err();
    assert!(matches!(waited, RunError::StillAtWork { .. }), "{waited}");
    let root = out.join(STORES).join("model-0-stub-good");
    let by_hand = || {
        let mut adapters = EffectAdapterRegistry::default();
        adapters.register(
            MODEL,
            std::sync::Arc::new(
                ModelAdapter::new(InFlight::new(1))
                    .with_model(plan.models[0].identity(), &stub.base_url())
                    .unwrap(),
            ),
        );
        Kernel::recover(
            &KernelConfig::new(&root),
            Components::new()
                .register(
                    SOLVER,
                    solver(
                        plan.prompt.prompt().unwrap(),
                        Seeds::with_offset(plan.offset),
                    ),
                )
                .register(COLLECTOR, collector()),
            adapters,
        )
        .unwrap()
    };
    let last = run_of(&root, "many/t002");
    let kernel = by_hand();
    kernel.cancel_run(&last).unwrap();
    assert_eq!(kernel.run_status(&last), Some(RunStatus::Cancelled));
    kernel.shutdown();

    // The model answers again. The other two tasks end well, and the
    // runner refuses the store before it judges anything.
    stub.forget();
    let refused = runner(plan.clone(), &out).run().unwrap_err();
    assert!(matches!(refused, RunError::Plan(_)), "{refused}");
    let said = refused.to_string();
    for part in [
        "store `model-0-stub-good` holds `many/t002`",
        "ended as Cancelled",
        "not as one that finished",
        "gives no scores and no results",
    ] {
        assert!(said.contains(part), "{part}: {said}");
    }
    let standing_now = standing(&root);
    for task in ["many/t000", "many/t001", "many/t002"] {
        let (_, ended, scores) = &standing_now[task];
        assert_eq!((*ended, *scores), (true, 0), "{task}");
    }
    let model = read_model(&root).unwrap();
    for task in ["many/t000", "many/t001"] {
        assert_eq!(
            model.run_status(&run_of(&root, task)),
            Some(RunStatus::Succeeded),
            "{task}"
        );
    }
    assert!(!out.join(RESULTS).exists());

    // Each run is scored by hand, the cancelled one as an answer that
    // could not be used. Every task has ended and has a score, so the
    // runner has nothing to send or to judge, and goes on to the
    // results: they are refused too.
    let kernel = by_hand();
    for task in ["many/t000", "many/t001", "many/t002"] {
        kernel
            .score(
                ScoreSubject::Run(run_of(&root, task)),
                JUDGE_LABEL,
                [
                    ("usable", Measure::YesNo(false)),
                    ("passed", Measure::YesNo(false)),
                ],
            )
            .unwrap();
    }
    kernel.shutdown();
    let asked_before = stub.count();
    let refused = runner(plan, &out).run().unwrap_err();
    assert!(matches!(refused, RunError::Plan(_)), "{refused}");
    assert!(
        refused
            .to_string()
            .contains("holds `many/t002` with a run that ended as Cancelled"),
        "{refused}"
    );
    assert_eq!(stub.count(), asked_before);
    assert!(!out.join(RESULTS).exists());
}

#[test]
fn a_plan_may_ask_for_the_first_so_many_tasks_of_each_set() {
    let dir = tempfile::tempdir().unwrap();
    // No answer here is code, so no checker is run.
    let stub = Stub::start(|_| StubAnswer::text("I have no code for you."));
    let mut plan = plan(&stub, ALONE, &["stub-good"]);
    plan.task_sets = vec![many_tasks(dir.path(), 12), tasks().join("sums")];
    plan.first_tasks = Some(1);
    let report = runner(plan.clone(), &dir.path().join("out")).run().unwrap();
    // One task of each of the two sets, and the first of each by name.
    assert_eq!((report.sent, stub.count()), (2, 2));
    let results = json_of(&report.results);
    let sent: Vec<&str> = results["stores"][0]["tasks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|line| line["task"].as_str().unwrap())
        .collect();
    assert_eq!(sent, ["many/t000", "sums/add"]);
    assert_eq!(results["stores"][0]["by_set"]["many"]["tasks"], 1);
    // The manifest says so, and names only the tasks that were used.
    let manifest = json_of(&report.manifest);
    assert_eq!(manifest["first_tasks_of_each_set"], 1);
    assert_eq!(
        manifest["task_sets"][0]["tasks"].as_array().unwrap().len(),
        1
    );
    // None at all is refused.
    plan.first_tasks = Some(0);
    assert!(runner(plan, &dir.path().join("none")).run().is_err());
}

/// Run the experiment as a process of its own, with `home` for its home
/// directory. Gives whether it succeeded and what it said.
fn run_at_home(home: &Path, plan_file: &Path, out: &Path, stores: Option<&Path>) -> (bool, String) {
    let mut command = Command::new(env!("CARGO_BIN_EXE_grx-lab"));
    command.arg("run").arg(plan_file).arg(out).env("HOME", home);
    if let Some(stores) = stores {
        command.arg("--stores").arg(stores);
    }
    let output = command.output().unwrap();
    (
        output.status.success(),
        format!(
            "{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        ),
    )
}

#[test]
fn an_experiments_stores_are_kept_apart_from_its_files_and_never_where_icloud_syncs() {
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path().join("home");
    std::fs::create_dir_all(&home).unwrap();
    let stub = Stub::start(|_| StubAnswer::text("I have no code for you."));
    let mut plan = plan(&stub, ALONE, &["stub-good"]);
    plan.task_sets = vec![many_tasks(dir.path(), 2)];
    let plan_file = dir.path().join("plan.json");
    std::fs::write(&plan_file, serde_json::to_vec_pretty(&plan).unwrap()).unwrap();

    // A place under a folder iCloud can sync is refused, and nothing is
    // made or sent.
    for synced in ["Desktop", "Documents", "Library/Mobile Documents"] {
        let out = dir.path().join("refused");
        let (ok, said) = run_at_home(
            &home,
            &plan_file,
            &out,
            Some(&home.join(synced).join("stores")),
        );
        assert!(!ok && said.contains("a folder iCloud can sync"), "{said}");
        assert!(!home.join(synced).exists() && !out.exists());
    }
    assert_eq!(stub.count(), 0);

    // With no place named, the stores go under the home directory, in a
    // folder of the lab's own named for the plan.
    let out = dir.path().join("out");
    let (ok, said) = run_at_home(&home, &plan_file, &out, None);
    assert!(ok, "{said}");
    assert_eq!(stub.count(), 2);
    let kept = home.join("graphreact-lab/stores/a-test");
    assert!(kept.join("model-0-stub-good/bundles").is_dir(), "{said}");
    // The experiment's own directory holds its files and no store.
    let mut files: Vec<String> = std::fs::read_dir(&out)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    files.sort();
    assert_eq!(files, ["manifest.json", "results.json", "setup.json"]);
    // The manifest says where they are, with the home directory as `~`.
    let manifest = json_of(&out.join(MANIFEST));
    assert_eq!(manifest["stores_kept_at"], "~/graphreact-lab/stores/a-test");
    assert_eq!(manifest["stores"][0]["path"], "model-0-stub-good");

    // A place that is named is the place.
    let elsewhere = dir.path().join("elsewhere");
    let (ok, said) = run_at_home(
        &home,
        &plan_file,
        &dir.path().join("out-2"),
        Some(&elsewhere),
    );
    assert!(ok, "{said}");
    assert!(elsewhere.join("model-0-stub-good/bundles").is_dir());
}

#[test]
fn each_model_alone_and_again_makes_every_call_again_and_says_whether_the_two_matched() {
    let dir = tempfile::tempdir().unwrap();
    // A model that thinks unless it is told not to. The plan tells it
    // not to.
    let stub = Stub::start(|request| {
        let answer = StubAnswer::text(format!(
            "```python\n# seed {}\ndef add(a, b):\n    return a + b\n```\n",
            request["seed"]
        ));
        if request["reasoning_effort"] == "none" {
            answer
        } else {
            answer.thinking("let me think about adding")
        }
    });
    let again = Experiment::EachModelAlone {
        same_offset_again: true,
    };
    let mut plan = plan(&stub, again, &["stub-good", "stub-poor"]);
    plan.task_sets = vec![tasks().join("sums")];
    let report = runner(plan.clone(), dir.path()).run().unwrap();
    assert_eq!(
        report.stores,
        [
            "model-0-stub-good",
            "model-0-stub-good-same-offset",
            "model-1-stub-poor",
            "model-1-stub-poor-same-offset"
        ]
    );
    // Two tasks to each of two models, and each made again: eight calls.
    assert_eq!((report.sent, report.judged), (4, 8));
    assert_eq!(stub.count(), 8);
    let results = json_of(&report.results);
    for at in [1, 3] {
        let store = &results["stores"][at];
        assert_eq!(store["calls_reused_where_identical"], false);
        assert_eq!(
            store["against_the_first"]["identical_but_for_time"], true,
            "{store}"
        );
        assert_eq!(store["by_set"]["sums"]["tasks"], 2);
    }
    // The two models are set against each other by their own stores,
    // and a store made again is no model of its own. This model writes
    // `add` whatever it is asked: both pass the one, and neither the
    // other.
    let across = &results["across_models"]["by_set"]["sums"];
    assert_eq!(
        across["stores"],
        json!(["model-0-stub-good", "model-1-stub-poor"])
    );
    assert_eq!(across["passed_by_every"], json!(["sums/add"]));
    assert_eq!(across["passed_by_none"], json!(["sums/double"]));
    // No model thought, and the results say so.
    for store in results["stores"].as_array().unwrap() {
        let sums = &store["by_set"]["sums"];
        assert_eq!(sums["tasks_thought_on"], 0, "{sums}");
        assert_eq!(sums["thinking_tokens"], 0);
        assert_eq!(sums["answer_tokens"], sums["completion_tokens"]);
        assert_eq!(sums["tasks_with_think_tag_in_reply"], 0);
        assert_eq!(store["tasks"][0]["finish_reason"], "stop");
        assert_eq!(store["tasks"][0]["thinking_counted"], "exactly");
    }

    // The same plan with thinking asked for is another experiment. The
    // model thinks, and the results say on how many tasks.
    plan.settings.reasoning_effort = "high".to_owned();
    plan.experiment = ALONE;
    plan.models.truncate(1);
    let report = runner(plan, &dir.path().join("thinking")).run().unwrap();
    let results = json_of(&report.results);
    let sums = &results["stores"][0]["by_set"]["sums"];
    assert_eq!(sums["tasks_thought_on"], 2, "{sums}");
    // Five words of thought on each of two tasks, counted by the
    // pieces the stream brought.
    assert_eq!(sums["thinking_tokens"], 10);
    assert_eq!(
        sums["thinking_tokens"].as_u64().unwrap() + sums["answer_tokens"].as_u64().unwrap(),
        sums["completion_tokens"].as_u64().unwrap()
    );
    let task = &results["stores"][0]["tasks"][0];
    assert_eq!(task["thinking_chars"], "let me think about adding".len());
    assert_eq!(task["thinking_counted"], "by_pieces");
}

#[test]
fn the_results_say_why_each_answer_that_could_not_be_used_could_not() {
    let dir = tempfile::tempdir().unwrap();
    // Three replies, none of them an answer: one cut off, one with no
    // code, one with two blocks and a `<think>` tag written into it.
    let stub = Stub::start(|request| {
        let asked = request["messages"][1]["content"]
            .as_str()
            .unwrap_or_default();
        if asked.contains("number 0") {
            StubAnswer::text("```python\ndef f():").cut_off()
        } else if asked.contains("number 1") {
            StubAnswer::text("I would rather not.")
        } else {
            StubAnswer::text("<think>two ways</think>\n```\na = 1\n```\nor\n```\na = 2\n```\n")
        }
    });
    let mut plan = plan(&stub, ALONE, &["stub-good"]);
    plan.task_sets = vec![many_tasks(dir.path(), 3)];
    let report = runner(plan, &dir.path().join("out")).run().unwrap();
    let results = json_of(&report.results);
    let many = &results["stores"][0]["by_set"]["many"];
    assert_eq!(many["usable"], 0);
    assert_eq!(
        many["unusable_by_why"],
        json!({"cut_off": 1, "no_block": 1, "several_blocks": 1})
    );
    assert_eq!(many["no_answer_by_kind"], json!({}));
    assert_eq!(many["tasks_with_think_tag_in_reply"], 1);
    let tasks = results["stores"][0]["tasks"].as_array().unwrap();
    assert_eq!(tasks[0]["finish_reason"], "length");
    assert_eq!(tasks[2]["think_tag_in_reply"], true);
    assert_eq!(tasks[1]["think_tag_in_reply"], false);
}
