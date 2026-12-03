//! Judging a store's recorded answers again under another set's
//! checkers: against stores the runner made with the stub server, and
//! real containers.
//!
//! These tests need Docker running and the judge's image on this
//! machine, as the judge's own tests do.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use graphreact_lab::stub::{Stub, StubAnswer};
use graphreact_lab::{
    CodeJudge, Experiment, ModelSpec, Plan, PromptSpec, Prompts, RejudgePlan, Rejudger, RunError,
    Runner, Sampling, TaskSet, Under, CHECKS, JUDGE_LABEL, STORES,
};
use serde_json::{json, Value};

const PATIENCE: Duration = Duration::from_secs(120);

fn tasks() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/tasks")
}

/// What three stub models say. The good one writes the function it is
/// asked for. The narrow one writes an `add` that is right for the
/// three cases `sums/add` tries and for no others. The poor one writes
/// no code for `add`, and gets `double` wrong.
fn three_models() -> Stub {
    Stub::start(|request| {
        let model = request["model"].as_str().unwrap_or_default();
        let asked = request["messages"]
            .as_array()
            .and_then(|messages| messages.last())
            .and_then(|message| message["content"].as_str())
            .unwrap_or_default();
        let code = if asked.contains("`add(") {
            match model {
                "stub-narrow" => {
                    "def add(a, b):\n    return a + b if (a, b) in [(2, 3), (-1, 1), (10, 5)] else -1"
                }
                "stub-poor" => return StubAnswer::text("Adding is easy. You can do it yourself."),
                _ => "def add(a, b):\n    return a + b",
            }
        } else if asked.contains("`double(") {
            match model {
                "stub-poor" => "def double(n):\n    return n",
                _ => "def double(n):\n    return 2 * n",
            }
        } else {
            "def reverse(text):\n    return text[::-1]"
        };
        StubAnswer::text(format!("Here it is.\n\n```python\n{code}\n```\n"))
    })
}

const MODELS: [&str; 3] = ["stub-good", "stub-narrow", "stub-poor"];

fn plan(stub: &Stub) -> Plan {
    Plan {
        name: "first".to_owned(),
        experiment: Experiment::EachModelAlone {
            same_offset_again: false,
        },
        models: MODELS
            .iter()
            .map(|name| ModelSpec {
                name: (*name).to_owned(),
                digest: Some(format!("sha256:{name}")),
                base_url: stub.base_url(),
                runtime: "stub".to_owned(),
                runtime_version: Some("1".to_owned()),
                thinking: None,
            })
            .collect(),
        task_sets: vec![tasks().join("words"), tasks().join("sums")],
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
        offset: 0,
        first_tasks: None,
        only_tasks: None,
        structure: None,
        prompts: Prompts::default(),
        more_room: None,
        recorded_as: BTreeMap::new(),
    }
}

/// Carry the first experiment out under `dir`, and give where its
/// stores are and how many times its models were asked. Its server is
/// gone when this returns: whatever is done with the stores after, no
/// model is there to be called.
fn first(dir: &Path) -> (PathBuf, usize) {
    let stub = three_models();
    let out = dir.join("first");
    let report = Runner::new(plan(&stub), &out)
        .with_patience(PATIENCE)
        .run()
        .unwrap();
    assert_eq!((report.sent, report.judged), (9, 9));
    let asked = stub.requests().len();
    assert_eq!(asked, 9);
    drop(stub);
    (out.join(STORES), asked)
}

fn again(sets: &[(&str, PathBuf)]) -> RejudgePlan {
    RejudgePlan {
        name: "again".to_owned(),
        of: "first".to_owned(),
        recorded_judge: JUDGE_LABEL.to_owned(),
        sets: sets
            .iter()
            .map(|(recorded, under)| Under {
                recorded: (*recorded).to_owned(),
                under: under.clone(),
            })
            .collect(),
    }
}

fn strict() -> RejudgePlan {
    again(&[("sums", tasks().join("sums-strict"))])
}

/// A judge that can run no container: any check it is asked for fails.
fn no_judge() -> CodeJudge {
    CodeJudge::with_docker("/usr/bin/false")
}

fn json_of(path: &Path) -> Value {
    serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap()
}

/// Every file under a directory, by its path, with its bytes.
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

fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        if entry.path().is_dir() {
            copy_dir(&entry.path(), &target);
        } else {
            std::fs::copy(entry.path(), &target).unwrap();
        }
    }
}

#[test]
fn recorded_answers_are_put_to_another_sets_checkers_with_the_stores_only_read_and_no_model_there()
{
    let dir = tempfile::tempdir().unwrap();
    let (stores, _) = first(dir.path());
    let before = every_file(&stores);
    let out = dir.path().join("again");

    let report = Rejudger::new(strict(), &out, &stores).run().unwrap();

    // The good model's `add` and the narrow one's were put to a
    // checker. The poor one's reply held no code, and was put to none.
    assert_eq!(report.checked, 2);
    assert_eq!(
        report.stores,
        [
            "model-0-stub-good",
            "model-1-stub-narrow",
            "model-2-stub-poor"
        ]
    );
    // The stores are what they were, byte for byte, and nothing was
    // added beside them.
    assert_eq!(every_file(&stores), before);

    let results = json_of(&report.results);
    assert_eq!(results["judging_again"], "again");
    assert_eq!(results["of"], "first");
    assert_eq!(results["recorded_judge"], JUDGE_LABEL);
    assert_eq!(results["judge"], JUDGE_LABEL);
    let sums = |store: usize| &results["stores"][store]["by_set"]["sums"];
    for store in 0..3 {
        let sums = sums(store);
        assert_eq!(sums["under"], "sums-strict", "{store}");
        // Two tasks of `sums` are in the store, and one of them is in
        // the other set.
        assert_eq!(sums["tasks_recorded"], 2, "{store}");
        assert_eq!(
            sums["left_out"],
            json!({
                "no_recorded_score": [],
                "not_in_the_other_set": ["sums/double"],
                "another_prompt": [],
            }),
            "{store}"
        );
        assert_eq!(sums["tasks_compared"], 1, "{store}");
        assert_eq!(sums["passed_under_and_not_recorded"], json!([]), "{store}");
        // A set the plan does not name is not judged again.
        assert!(results["stores"][store]["by_set"].get("words").is_none());
        // One set was named, so all sets together are that one.
        let mut all = results["stores"][store]["all_sets"].clone();
        all["under"] = json!("sums-strict");
        assert_eq!(&all, sums, "{store}");
    }
    // The good model passed then and passes now.
    assert_eq!(sums(0)["usable"], 1);
    assert_eq!(
        (&sums(0)["passed_recorded"], &sums(0)["passed_under"]),
        (&json!(1), &json!(1))
    );
    assert_eq!(sums(0)["passed_recorded_rate"], 1.0);
    assert_eq!(sums(0)["passed_under_rate"], 1.0);
    assert_eq!(sums(0)["passed_recorded_and_not_under"], json!([]));
    // The narrow one passed then and does not now.
    assert_eq!(
        (&sums(1)["passed_recorded"], &sums(1)["passed_under"]),
        (&json!(1), &json!(0))
    );
    assert_eq!(sums(1)["passed_recorded_rate"], 1.0);
    assert_eq!(sums(1)["passed_under_rate"], 0.0);
    assert_eq!(
        sums(1)["passed_recorded_and_not_under"],
        json!(["sums/add"])
    );
    // The poor one's reply could not be used: it is compared, was put
    // to no checker, and passed neither time.
    assert_eq!(sums(2)["usable"], 0);
    assert_eq!(
        (&sums(2)["passed_recorded"], &sums(2)["passed_under"]),
        (&json!(0), &json!(0))
    );
    assert_eq!(sums(2)["passed_recorded_and_not_under"], json!([]));
    // The store's own verdicts over all it scored of the set, compared
    // or not: the good model passed both tasks, the narrow one both,
    // the poor one neither.
    for (store, passed, rate) in [(0, 2, 1.0), (1, 2, 1.0), (2, 0, 0.0)] {
        assert_eq!(
            sums(store)["recorded_over_all_it_scored"],
            json!({ "tasks": 2, "passed": passed, "rate": rate }),
            "{store}"
        );
    }
    // Each task compared has a line, and the model is the store's own.
    // The line says which task the answer was judged as, exactly, and
    // what the answer cost to write: the stub counts a token a word.
    let strict_add = TaskSet::load(&tasks().join("sums-strict")).unwrap();
    assert_eq!(
        results["stores"][1]["tasks"],
        json!([{
            "task": "sums/add",
            "under": "sums-strict/add",
            "under_digest": strict_add.tasks[0].digest,
            "outcome": "answer",
            // The answer that was judged, by its digest: the block the
            // model wrote, to the letter.
            "answer_sha256": graphreact_lab::answer_digest(
                "def add(a, b):\n    return a + b if (a, b) in [(2, 3), (-1, 1), (10, 5)] else -1\n"
            ),
            "passed_recorded": true,
            "passed_under": false,
            "timed_out_under": false,
            "out_of_memory_under": false,
            "said_under": "{\"cases\": 5, \"cases_right\": 3}",
            "prompt_tokens": 21,
            "completion_tokens": 24,
            "thinking_tokens": 0,
            "answer_tokens": 24,
            "calls": 1,
            "thinking_exact": true,
        }])
    );
    assert_eq!(results["stores"][2]["tasks"][0]["outcome"], "unusable");
    // Where there was no answer there is no digest of one.
    assert_eq!(
        results["stores"][2]["tasks"][0]["answer_sha256"],
        Value::Null
    );
    assert_eq!(results["stores"][2]["tasks"][0]["passed_under"], false);
    assert_eq!(results["stores"][2]["tasks"][0]["said_under"], Value::Null);
    assert_eq!(
        results["stores"][1]["model"],
        json!({ "name": "stub-narrow", "digest": "sha256:stub-narrow" })
    );

    // The checks made, a line each.
    let checks = std::fs::read_to_string(out.join(CHECKS)).unwrap();
    let checks: Vec<Value> = checks
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(checks.len(), 2);
    assert_eq!(checks[1]["store"], "model-1-stub-narrow");
    assert_eq!(checks[1]["task"], "sums/add");
    assert_eq!(checks[1]["under"], "sums-strict/add");
    assert_eq!(checks[1]["passed"], false);
    assert_eq!(checks[0]["passed"], true);
    assert_eq!(checks[0]["said"], "");

    // The manifest: what was read, and what it was judged under.
    let manifest = json_of(&report.manifest);
    assert_eq!(manifest["models_called"], 0);
    assert_eq!(manifest["of"], "first");
    assert_eq!(manifest["recorded_judge"], JUDGE_LABEL);
    assert_eq!(manifest["judge"]["label"], JUDGE_LABEL);
    assert_eq!(manifest["judge"]["container_runtime"]["runtime"], "docker");
    assert!(manifest["code"][0]["commit"].is_string());
    assert_eq!(manifest["stores"][2]["store"], "model-2-stub-poor");
    assert_eq!(manifest["stores"][2]["model"]["name"], "stub-poor");
    assert!(manifest["stores"][2]["records"].as_u64().unwrap() > 0);
    let set = &manifest["sets"][0];
    assert_eq!(set["recorded"], "sums");
    assert_eq!(set["under"]["set"], "sums-strict");
    assert!(set["under"]["image_digest"]
        .as_str()
        .unwrap()
        .starts_with("sha256:"));
    assert_eq!(set["under"]["tasks"][0]["task"], "sums-strict/add");
    assert!(set["under"]["tasks"][0]["digest"].is_string());
}

#[test]
fn sets_judged_again_under_themselves_give_their_own_verdicts_again() {
    let dir = tempfile::tempdir().unwrap();
    let (stores, _) = first(dir.path());
    let out = dir.path().join("again");
    let plan = again(&[
        ("words", tasks().join("words")),
        ("sums", tasks().join("sums")),
    ]);
    let report = Rejudger::new(plan, &out, &stores).run().unwrap();
    // Every answer that could be used: all nine but the poor model's
    // `add`.
    assert_eq!(report.checked, 8);
    let results = json_of(&report.results);
    // What each model passed in the first experiment: of `sums`, then
    // of `words`.
    for (store, sums, words) in [(0, 2, 1), (1, 2, 1), (2, 0, 1)] {
        let by_set = &results["stores"][store]["by_set"];
        for (set, tasks, passed) in [("sums", 2, sums), ("words", 1, words)] {
            let one = &by_set[set];
            assert_eq!(one["under"], set, "{store} {set}");
            assert_eq!(one["tasks_compared"], tasks, "{store} {set}");
            assert_eq!(one["passed_recorded"], passed, "{store} {set}");
            assert_eq!(one["passed_under"], passed, "{store} {set}");
            assert_eq!(one["passed_recorded_and_not_under"], json!([]));
            assert_eq!(one["passed_under_and_not_recorded"], json!([]));
            assert_eq!(
                one["left_out"],
                json!({
                    "no_recorded_score": [],
                    "not_in_the_other_set": [],
                    "another_prompt": [],
                }),
                "{store} {set}"
            );
        }
        // The two sets together.
        let all = &results["stores"][store]["all_sets"];
        assert_eq!(all["tasks_recorded"], 3, "{store}");
        assert_eq!(all["tasks_compared"], 3, "{store}");
        assert_eq!(all["passed_recorded"], sums + words, "{store}");
        assert_eq!(all["passed_under"], sums + words, "{store}");
        assert_eq!(all["recorded_over_all_it_scored"]["tasks"], 3, "{store}");
        assert_eq!(
            results["stores"][store]["tasks"].as_array().unwrap().len(),
            3
        );
    }
    assert_eq!(results["stores"][2]["all_sets"]["usable"], 2);
}

#[test]
fn a_second_run_checks_nothing_and_writes_the_same_bytes_and_a_kill_costs_one_check() {
    let dir = tempfile::tempdir().unwrap();
    let (stores, _) = first(dir.path());
    let out = dir.path().join("again");
    let report = Rejudger::new(strict(), &out, &stores).run().unwrap();
    assert_eq!(report.checked, 2);
    let written = every_file(&out);

    // A second run needs no judge: with one that can run no container
    // it checks nothing and writes what was there.
    let second = Rejudger::new(strict(), &out, &stores)
        .with_judge(no_judge())
        .run()
        .unwrap();
    assert_eq!(second.checked, 0);
    assert_eq!(every_file(&out), written);

    // A kill while a line was being written leaves it cut short.
    let checks = std::fs::read_to_string(out.join(CHECKS)).unwrap();
    std::fs::write(out.join(CHECKS), &checks[..checks.len() - 25]).unwrap();
    // That check is not made: without a judge the run cannot go on.
    let stopped = Rejudger::new(strict(), &out, &stores)
        .with_judge(no_judge())
        .run();
    assert!(matches!(stopped, Err(RunError::Judge(_))), "{stopped:?}");
    // With one, that check alone is made again, and everything is as
    // it was.
    let third = Rejudger::new(strict(), &out, &stores).run().unwrap();
    assert_eq!(third.checked, 1);
    assert_eq!(every_file(&out), written);

    // A kill may also leave the last line whole and without its end.
    // The check stands, and the next line will not run into it.
    std::fs::write(out.join(CHECKS), checks.trim_end_matches('\n')).unwrap();
    let fourth = Rejudger::new(strict(), &out, &stores)
        .with_judge(no_judge())
        .run()
        .unwrap();
    assert_eq!(fourth.checked, 0);
    assert_eq!(every_file(&out), written);
}

#[test]
fn an_answer_is_not_put_to_a_task_that_was_put_in_other_words() {
    let dir = tempfile::tempdir().unwrap();
    let (stores, _) = first(dir.path());
    let out = dir.path().join("again");
    // `sums-reworded/add` checks what `sums/add` checks, and its prompt
    // is another. No container is needed: nothing is checked.
    let report = Rejudger::new(
        again(&[("sums", tasks().join("sums-reworded"))]),
        &out,
        &stores,
    )
    .with_judge(no_judge())
    .run()
    .unwrap();
    assert_eq!(report.checked, 0);
    let results = json_of(&report.results);
    for store in 0..3 {
        let sums = &results["stores"][store]["by_set"]["sums"];
        assert_eq!(
            sums["left_out"],
            json!({
                "no_recorded_score": [],
                "not_in_the_other_set": ["sums/double"],
                "another_prompt": ["sums/add"],
            })
        );
        assert_eq!(sums["tasks_compared"], 0);
        assert_eq!(sums["passed_under"], 0);
        assert_eq!(sums["passed_recorded_rate"], Value::Null);
        assert_eq!(sums["passed_under_rate"], Value::Null);
        assert_eq!(results["stores"][store]["tasks"], json!([]));
    }
    assert!(!out.join(CHECKS).exists());
}

#[test]
fn a_check_is_made_again_when_the_other_sets_task_is_no_longer_what_it_was() {
    let dir = tempfile::tempdir().unwrap();
    let (stores, _) = first(dir.path());
    let out = dir.path().join("again");
    let set = dir.path().join("sums-strict");
    copy_dir(&tasks().join("sums-strict"), &set);
    let plan = again(&[("sums", set.clone())]);
    assert_eq!(
        Rejudger::new(plan.clone(), &out, &stores)
            .run()
            .unwrap()
            .checked,
        2
    );
    assert_eq!(
        Rejudger::new(plan.clone(), &out, &stores)
            .run()
            .unwrap()
            .checked,
        0
    );
    // The checker now wants one case more, which the narrow model's
    // answer happens to get wrong as well.
    let checker = set.join("add/checker/check.py");
    let text = std::fs::read_to_string(&checker).unwrap();
    assert!(text.contains("((0, 0), 0)]"));
    std::fs::write(
        &checker,
        text.replace("((0, 0), 0)]", "((0, 0), 0), ((1, 1), 2)]"),
    )
    .unwrap();
    let report = Rejudger::new(plan, &out, &stores).run().unwrap();
    assert_eq!(report.checked, 2);
    let results = json_of(&report.results);
    assert_eq!(
        results["stores"][1]["tasks"][0]["said_under"],
        "{\"cases\": 6, \"cases_right\": 3}"
    );
    assert_eq!(results["stores"][0]["by_set"]["sums"]["passed_under"], 1);
    // The lines of the first checks are still in the file, and the
    // later ones stand.
    let lines = std::fs::read_to_string(out.join(CHECKS)).unwrap();
    assert_eq!(lines.lines().count(), 4);
}

#[test]
fn the_verdict_a_new_one_is_set_beside_is_the_one_under_the_label_the_plan_names() {
    let dir = tempfile::tempdir().unwrap();
    let (stores, _) = first(dir.path());
    let out = dir.path().join("again");
    let mut plan = strict();
    plan.recorded_judge = "another-judge/1".to_owned();
    // The stores hold no score under that label, so nothing is
    // compared, and nothing checked.
    let report = Rejudger::new(plan, &out, &stores)
        .with_judge(no_judge())
        .run()
        .unwrap();
    assert_eq!(report.checked, 0);
    let results = json_of(&report.results);
    let sums = &results["stores"][0]["by_set"]["sums"];
    assert_eq!(
        sums["left_out"]["no_recorded_score"],
        json!(["sums/add", "sums/double"])
    );
    assert_eq!(sums["tasks_compared"], 0);
    assert_eq!(
        sums["recorded_over_all_it_scored"],
        json!({ "tasks": 0, "passed": 0, "rate": null })
    );
}

#[test]
fn a_judging_that_cannot_be_carried_out_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("again");
    let refused = |plan: RejudgePlan, stores: &Path| match Rejudger::new(plan, &out, stores)
        .with_judge(no_judge())
        .run()
    {
        Err(error) => error.to_string(),
        Ok(report) => panic!("carried out: {report:?}"),
    };
    let empty = dir.path().join("empty");
    std::fs::create_dir_all(empty.join("not-a-store")).unwrap();
    // No set, and one set judged under two.
    assert!(refused(again(&[]), &empty).contains("names no set"));
    let twice = again(&[
        ("sums", tasks().join("sums-strict")),
        ("sums", tasks().join("sums-reworded")),
    ]);
    assert!(refused(twice, &empty).contains("two sets to judge `sums` under"));
    // A directory with no store in it, and one that is not there.
    assert!(refused(strict(), &empty).contains("holds no store"));
    assert!(matches!(
        Rejudger::new(strict(), &out, dir.path().join("nowhere")).run(),
        Err(RunError::Io { .. })
    ));
    // Nothing was written for any of them.
    assert!(!out.exists());
}

#[test]
fn the_command_reads_the_stores_of_the_experiment_the_plan_names_from_under_home() {
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path().join("home");
    std::fs::create_dir_all(&home).unwrap();
    let command = |args: &[&str]| {
        let output = Command::new(env!("CARGO_BIN_EXE_grx-lab"))
            .args(args)
            .env("HOME", &home)
            .output()
            .unwrap();
        (
            output.status.success(),
            format!(
                "{}{}",
                String::from_utf8_lossy(&output.stdout),
                String::from_utf8_lossy(&output.stderr)
            ),
        )
    };
    let path = |path: &Path| path.to_str().unwrap().to_owned();

    // The first experiment, by the command, with its stores where the
    // command keeps them.
    let stub = three_models();
    let first_plan = dir.path().join("first.json");
    std::fs::write(&first_plan, serde_json::to_vec(&plan(&stub)).unwrap()).unwrap();
    let (ran, said) = command(&["run", &path(&first_plan), &path(&dir.path().join("first"))]);
    assert!(ran, "{said}");
    drop(stub);

    // The judging again names that experiment, and its set by a path
    // from where the plan is.
    let sets = dir.path().join("sets");
    copy_dir(&tasks().join("sums-strict"), &sets.join("sums-strict"));
    let again_plan = dir.path().join("again.json");
    std::fs::write(
        &again_plan,
        json!({
            "name": "again",
            "of": "first",
            "recorded_judge": JUDGE_LABEL,
            "sets": [{ "recorded": "sums", "under": "sets/sums-strict" }],
        })
        .to_string(),
    )
    .unwrap();
    let out = dir.path().join("again");
    let (ran, said) = command(&["rejudge", &path(&again_plan), &path(&out)]);
    assert!(ran, "{said}");
    let stores = home.join("graphreact-lab/stores/first");
    assert!(
        said.contains(&format!("stores read: {}", stores.display())),
        "{said}"
    );
    assert!(
        said.contains("put 2 answers to a checker, over 3 stores, and called no model"),
        "{said}"
    );
    let results = json_of(&out.join("results.json"));
    assert_eq!(results["stores"][1]["by_set"]["sums"]["passed_under"], 0);
    // The manifest says where the stores were, from the home directory.
    let manifest = json_of(&out.join("manifest.json"));
    assert_eq!(manifest["stores_read_at"], "~/graphreact-lab/stores/first");

    // Another place for the stores can be named, and a command that is
    // none is refused with the two there are.
    let (ran, said) = command(&[
        "rejudge",
        &path(&again_plan),
        &path(&dir.path().join("elsewhere")),
        "--stores",
        &path(&dir.path().join("nowhere")),
    ]);
    assert!(!ran && said.contains("nowhere"), "{said}");
    let (ran, said) = command(&["judge", &path(&again_plan), &path(&out)]);
    assert!(!ran, "{said}");
    assert!(
        said.contains("there is no `judge`") && said.contains("grx-lab rejudge"),
        "{said}"
    );
}
