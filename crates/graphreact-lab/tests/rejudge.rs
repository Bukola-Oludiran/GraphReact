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
    answer_digest, read_arm, Answers, ArmSpec, CallerSpec, CodeJudge, Experiment, HandedInAs,
    ModelSpec, Plan, PromptSpec, Prompts, ReadsChoice, ReadsVerdict, RecordedOf, RejudgePlan,
    Rejudger, ReviewerPromptSpec, RunError, Runner, Sampling, SelectorPromptSpec, SolverSpec,
    StructureSpec, TaskSet, Under, APPENDED_RULE, CHECKS, JUDGE_LABEL, LOOSE_RULE, STORES,
    WORDS_RULE,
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
        answers: Answers::AsRecorded,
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

/// The same two sets, each judged again under itself, with the answers
/// taken as `answers` says.
fn under_themselves(answers: Answers) -> RejudgePlan {
    RejudgePlan {
        answers,
        ..again(&[
            ("sums", tasks().join("sums")),
            ("words", tasks().join("words")),
        ])
    }
}

/// Two stub models that write lines after their functions. `stub-tries`
/// asserts something false of a right `add`, and prints what a right
/// `double` gives. `stub-plain` writes a right `add` and nothing after
/// it, and after a wrong `double` an assertion that holds.
const TRIED: [&str; 2] = ["stub-tries", "stub-plain"];
const ADD_AND_A_FALSE_ASSERTION: &str =
    "def add(a, b):\n    return a + b\n\nassert add(1, 1) == 3\n";
const DOUBLE_AND_A_PRINT: &str = "def double(n):\n    return 2 * n\n\nprint(double(2))\n";
const WRONG_DOUBLE_AND_AN_ASSERTION: &str =
    "def double(n):\n    return n\n\nassert double(0) == 0\n";

fn models_that_try_their_functions() -> Stub {
    Stub::start(|request| {
        let model = request["model"].as_str().unwrap_or_default();
        let asked = request["messages"]
            .as_array()
            .and_then(|messages| messages.last())
            .and_then(|message| message["content"].as_str())
            .unwrap_or_default();
        let tries = model == "stub-tries";
        let code = if asked.contains("`add(") {
            if tries {
                ADD_AND_A_FALSE_ASSERTION
            } else {
                "def add(a, b):\n    return a + b\n"
            }
        } else if asked.contains("`double(") {
            if tries {
                DOUBLE_AND_A_PRINT
            } else {
                WRONG_DOUBLE_AND_AN_ASSERTION
            }
        } else {
            "def reverse(text):\n    return text[::-1]\n"
        };
        StubAnswer::text(format!("Here it is.\n\n```python\n{code}```\n"))
    })
}

#[test]
fn answers_are_judged_again_without_the_tests_their_models_appended_and_the_rest_keep_their_verdicts(
) {
    let dir = tempfile::tempdir().unwrap();
    let stub = models_that_try_their_functions();
    let mut first = plan(&stub);
    first.models.truncate(2);
    for (model, name) in first.models.iter_mut().zip(TRIED) {
        model.name = name.to_owned();
        model.digest = Some(format!("sha256:{name}"));
    }
    let out = dir.path().join("first");
    let report = Runner::new(first, &out)
        .with_patience(PATIENCE)
        .run()
        .unwrap();
    assert_eq!((report.sent, report.judged), (6, 6));
    drop(stub);
    let stores = out.join(STORES);
    let before = every_file(&stores);

    let out = dir.path().join("again");
    let plan = under_themselves(Answers::WithoutAppendedTests);
    let report = Rejudger::new(plan.clone(), &out, &stores).run().unwrap();
    // Three answers come out another text than the stores hold, and
    // those three alone are put to a checker: the two of the model that
    // tries its functions, and the other's `double`.
    assert_eq!(report.checked, 3);
    assert_eq!(every_file(&stores), before);
    let checks = std::fs::read_to_string(out.join(CHECKS)).unwrap();
    let checked: Vec<Value> = checks
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(
        checked
            .iter()
            .map(|check| (
                check["store"].as_str().unwrap(),
                check["task"].as_str().unwrap()
            ))
            .collect::<Vec<_>>(),
        [
            ("model-0-stub-tries", "sums/add"),
            ("model-0-stub-tries", "sums/double"),
            ("model-1-stub-plain", "sums/double"),
        ]
    );
    // What was checked is the answer without its last lines.
    assert_eq!(
        checked[0]["answer"],
        answer_digest("def add(a, b):\n    return a + b\n\n").as_str()
    );

    let results = json_of(&report.results);
    assert_eq!(
        results["answers"],
        json!({ "taken": "without_appended_tests", "rule": APPENDED_RULE })
    );
    let tries = &results["stores"][0];
    // Its `add` failed for its own false assertion, and passes without
    // it. Its `double` passed, and passes.
    assert_eq!(
        (
            &tries["all_sets"]["passed_recorded"],
            &tries["all_sets"]["passed_under"]
        ),
        (&json!(2), &json!(3))
    );
    assert_eq!(
        tries["by_set"]["sums"]["passed_under_and_not_recorded"],
        json!(["sums/add"])
    );
    assert_eq!(
        tries["answers"],
        json!({
            "taken": "without_appended_tests",
            "rule": APPENDED_RULE,
            "answers": 3,
            "changed_and_checked_again": 2,
            "of_those": {
                "failed_and_now_pass": ["sums/add"],
                "passed_and_now_fail": [],
                "pass_as_before": 1,
                "fail_as_before": 0,
            },
            "taken_out": { "assertions": 1, "calls": 1, "run_as_a_program": 0 },
        })
    );
    let line = |store: usize, task: &str| {
        results["stores"][store]["tasks"]
            .as_array()
            .unwrap()
            .iter()
            .find(|line| line["task"] == task)
            .unwrap()
            .clone()
    };
    let add = line(0, "sums/add");
    assert_eq!(
        (&add["passed_recorded"], &add["passed_under"]),
        (&json!(false), &json!(true))
    );
    assert_eq!(add["checked_again"], true);
    assert_eq!(
        add["taken_out"],
        json!({ "assertions": 1, "calls": 0, "run_as_a_program": 0 })
    );
    // The line holds both digests: of the answer as the store holds
    // it, and of the text that was judged.
    assert_eq!(
        add["answer_sha256"],
        answer_digest(ADD_AND_A_FALSE_ASSERTION).as_str()
    );
    assert_eq!(
        add["judged_sha256"],
        answer_digest("def add(a, b):\n    return a + b\n\n").as_str()
    );
    // An answer nothing is taken out of is put to no checker, and
    // keeps the verdict the store holds for it.
    let reverse = line(0, "words/reverse");
    assert_eq!(reverse["checked_again"], false);
    assert_eq!(
        (&reverse["passed_recorded"], &reverse["passed_under"]),
        (&json!(true), &json!(true))
    );
    assert_eq!(reverse["judged_sha256"], reverse["answer_sha256"]);
    assert_eq!(reverse["said_under"], Value::Null);
    // The other model's wrong `double` is wrong without its assertion
    // too, and its `add` was never checked again.
    let plain = &results["stores"][1];
    assert_eq!(
        (
            &plain["all_sets"]["passed_recorded"],
            &plain["all_sets"]["passed_under"]
        ),
        (&json!(2), &json!(2))
    );
    assert_eq!(plain["answers"]["changed_and_checked_again"], 1);
    assert_eq!(plain["answers"]["of_those"]["fail_as_before"], 1);
    assert_eq!(
        plain["answers"]["taken_out"],
        json!({ "assertions": 1, "calls": 0, "run_as_a_program": 0 })
    );
    assert_eq!(line(1, "sums/add")["checked_again"], false);
    assert_eq!(line(1, "sums/double")["passed_under"], false);
    let manifest = json_of(&report.manifest);
    assert_eq!(
        manifest["answers"],
        json!({ "taken": "without_appended_tests", "rule": APPENDED_RULE })
    );
    assert_eq!(manifest["models_called"], 0);

    // A second run checks nothing and writes the same bytes, with a
    // judge that can run no container.
    let written = every_file(&out);
    let second = Rejudger::new(plan, &out, &stores)
        .with_judge(no_judge())
        .run()
        .unwrap();
    assert_eq!(second.checked, 0);
    assert_eq!(every_file(&out), written);

    // The same stores with the answers taken as recorded: every usable
    // answer is checked, the verdicts are the stores' own, and nothing
    // is said of how the answers were taken.
    let as_recorded = dir.path().join("as-recorded");
    let report = Rejudger::new(under_themselves(Answers::AsRecorded), &as_recorded, &stores)
        .run()
        .unwrap();
    assert_eq!(report.checked, 6);
    let results = json_of(&report.results);
    assert!(results.get("answers").is_none());
    for store in 0..2 {
        let all = &results["stores"][store]["all_sets"];
        assert_eq!(all["passed_recorded"], all["passed_under"], "{store}");
        assert!(results["stores"][store].get("answers").is_none());
        for line in results["stores"][store]["tasks"].as_array().unwrap() {
            assert!(line.get("checked_again").is_none(), "{line}");
            assert!(line.get("judged_sha256").is_none(), "{line}");
            assert!(line.get("taken_out").is_none(), "{line}");
        }
    }
    assert!(json_of(&report.manifest).get("answers").is_none());
}

/// What a stub reviewer replies to each task, none of it readable by
/// the last line that is a verdict: its verdict inside a fence, a
/// misspelt verdict and then code, and code with no verdict at all.
const FIXED_ADD: &str = "def add(a, b):\n    return a + b\n";
const BROKEN_DOUBLE: &str = "def double(n):\n    return n + n + 1\n";
const ANOTHER_REVERSE: &str = "def reverse(text):\n    return \"\".join(reversed(text))\n";

fn a_solver_and_a_reviewer_that_cannot_be_read() -> Stub {
    Stub::start(|request| {
        let asked = request["messages"]
            .as_array()
            .and_then(|messages| messages.last())
            .and_then(|message| message["content"].as_str())
            .unwrap_or_default();
        let block = |code: &str| format!("```python\n{code}```\n");
        let (add, double) = (asked.contains("`add("), asked.contains("`double("));
        // One reviewer says what it did and then gives its verdict on a
        // line of its own: a reply the first word reads no verdict in.
        if asked.starts_with("REVIEW") && request["model"] == MODELS[2] {
            return StubAnswer::text("I ran the examples.\n\nAPPROVED");
        }
        if asked.starts_with("REVIEW") {
            return StubAnswer::text(if add {
                format!(
                    "The draft takes away.\n\n```\nREVISED\n```\n\n{}",
                    block(FIXED_ADD)
                )
            } else if double {
                format!("It should add one.\n\nREVISD\n\n{}", block(BROKEN_DOUBLE))
            } else {
                format!("I would write it so.\n\n{}", block(ANOTHER_REVERSE))
            });
        }
        // The drafts: a wrong `add`, and the other two right.
        StubAnswer::text(block(if add {
            "def add(a, b):\n    return a - b\n"
        } else if double {
            "def double(n):\n    return 2 * n\n"
        } else {
            "def reverse(text):\n    return text[::-1]\n"
        }))
    })
}

#[test]
fn reviews_that_could_not_be_read_are_read_again_by_the_looser_rule_and_the_revisions_judged() {
    let dir = tempfile::tempdir().unwrap();
    let stub = a_solver_and_a_reviewer_that_cannot_be_read();
    let mut first = plan(&stub);
    first.models.truncate(2);
    first.experiment = Experiment::Structure {
        offsets: 1,
        same_offset_again: false,
    };
    first.structure = Some(StructureSpec::SolverReviewer {
        solver: SolverSpec::plain(MODELS[0]),
        reviewer: CallerSpec {
            model: Some(MODELS[1].to_owned()),
        },
    });
    first.prompts.reviewer = Some(ReviewerPromptSpec {
        label: "review-and-say".to_owned(),
        system: None,
        user: "REVIEW\n{task}\n\nThe draft:\n```python\n{draft}```\n\nSay what you checked, then APPROVED or REVISED on a line of its own.".to_owned(),
        verdict: ReadsVerdict::LastLine,
    });
    let out = dir.path().join("first");
    let report = Runner::new(first, &out)
        .with_patience(PATIENCE)
        .run()
        .unwrap();
    assert_eq!((report.sent, report.judged), (3, 3));
    // Three drafts and three reviews.
    assert_eq!(stub.requests().len(), 6);
    drop(stub);
    let stores = out.join(STORES);
    let before = every_file(&stores);
    // As the store has it, no review could be read, and each draft
    // stood: the wrong `add` failed and the other two passed.
    let ran = json_of(&report.results);
    assert_eq!(
        ran["stores"][0]["by_set"]["sums"]["by_role"],
        json!({ "reviewer.unreadable.no_verdict": 2 })
    );

    let out = dir.path().join("again");
    let plan = under_themselves(Answers::ReviewedLoosely);
    let report = Rejudger::new(plan.clone(), &out, &stores).run().unwrap();
    // Each review is read as a revision, and each revision is judged.
    assert_eq!(report.checked, 3);
    assert_eq!(every_file(&stores), before);
    let results = json_of(&report.results);
    assert_eq!(
        results["answers"],
        json!({ "taken": "reviewed_loosely", "rule": LOOSE_RULE })
    );
    let store = &results["stores"][0];
    assert_eq!(
        store["answers"],
        json!({
            "taken": "reviewed_loosely",
            "rule": LOOSE_RULE,
            "answers": 3,
            "changed_and_checked_again": 3,
            "of_those": {
                // The revision of `add` is right where the draft was
                // not, the revision of `double` is wrong where the
                // draft was right, and `reverse` is right either way.
                "failed_and_now_pass": ["sums/add"],
                "passed_and_now_fail": ["sums/double"],
                "pass_as_before": 1,
                "fail_as_before": 0,
            },
            "reviews": {
                "as_recorded": { "unreadable.no_verdict": 3 },
                "read_loosely": { "revised": 3 },
                "read_by": {
                    "code_with_no_verdict": 1,
                    "misspelt_verdict": 1,
                    "verdict_in_a_fence": 1,
                },
            },
            // The replies found in the store are the ones it read, by
            // the rule it read them by.
            "strict_reading_differs": [],
        })
    );
    assert_eq!(
        (
            &store["all_sets"]["passed_recorded"],
            &store["all_sets"]["passed_under"]
        ),
        (&json!(2), &json!(2))
    );
    for (task, form, draft, revision, then, now) in [
        (
            "sums/add",
            "verdict_in_a_fence",
            "def add(a, b):\n    return a - b\n",
            FIXED_ADD,
            false,
            true,
        ),
        (
            "sums/double",
            "misspelt_verdict",
            "def double(n):\n    return 2 * n\n",
            BROKEN_DOUBLE,
            true,
            false,
        ),
        (
            "words/reverse",
            "code_with_no_verdict",
            "def reverse(text):\n    return text[::-1]\n",
            ANOTHER_REVERSE,
            true,
            true,
        ),
    ] {
        let line = store["tasks"]
            .as_array()
            .unwrap()
            .iter()
            .find(|line| line["task"] == task)
            .unwrap();
        assert_eq!(
            (&line["review"], &line["why"]),
            (&json!("unreadable"), &json!("no_verdict")),
            "{task}"
        );
        assert_eq!(line["review_read_loosely"], "revised", "{task}");
        assert_eq!(line["read_by"], form, "{task}");
        assert_eq!(line["strict_reading_differs"], false, "{task}");
        assert_eq!(line["checked_again"], true, "{task}");
        assert_eq!(
            line["answer_sha256"],
            answer_digest(draft).as_str(),
            "{task}"
        );
        assert_eq!(
            line["judged_sha256"],
            answer_digest(revision).as_str(),
            "{task}"
        );
        assert_eq!(
            (&line["passed_recorded"], &line["passed_under"]),
            (&json!(then), &json!(now)),
            "{task}"
        );
    }
    // A second run checks nothing and writes the same bytes.
    let written = every_file(&out);
    let second = Rejudger::new(plan, &out, &stores)
        .with_judge(no_judge())
        .run()
        .unwrap();
    assert_eq!(second.checked, 0);
    assert_eq!(every_file(&out), written);

    // A store with no reviewer has no review to read again: nothing is
    // checked, and every verdict stands.
    let (solo, _) = first_of_three(dir.path());
    let out = dir.path().join("no-reviewer");
    let report = Rejudger::new(under_themselves(Answers::ReviewedLoosely), &out, &solo)
        .with_judge(no_judge())
        .run()
        .unwrap();
    assert_eq!(report.checked, 0);
    let results = json_of(&report.results);
    for store in 0..3 {
        let said = &results["stores"][store];
        assert_eq!(
            said["all_sets"]["passed_recorded"],
            said["all_sets"]["passed_under"]
        );
        assert_eq!(said["answers"]["changed_and_checked_again"], 0);
        assert_eq!(
            said["answers"]["reviews"],
            json!({ "as_recorded": {}, "read_loosely": {}, "read_by": {} })
        );
    }
}

#[test]
fn a_review_the_store_read_by_another_rule_is_said_to_read_otherwise_by_the_stricter_one() {
    let dir = tempfile::tempdir().unwrap();
    let stub = a_solver_and_a_reviewer_that_cannot_be_read();
    // A reviewer read by its first word, whose reply gives its verdict
    // last: as the store has it, no review could be read.
    let mut first = plan(&stub);
    first.models.remove(1);
    first.experiment = Experiment::Structure {
        offsets: 1,
        same_offset_again: false,
    };
    first.structure = Some(StructureSpec::SolverReviewer {
        solver: SolverSpec::plain(MODELS[0]),
        reviewer: CallerSpec {
            model: Some(MODELS[2].to_owned()),
        },
    });
    first.prompts.reviewer = Some(ReviewerPromptSpec {
        label: "review".to_owned(),
        system: None,
        user: "REVIEW\n{task}\n\nThe draft:\n```python\n{draft}```\n\nSay APPROVED, or REVISED and the whole answer in one block.".to_owned(),
        verdict: ReadsVerdict::FirstWord,
    });
    let out = dir.path().join("first");
    let report = Runner::new(first, &out)
        .with_patience(PATIENCE)
        .run()
        .unwrap();
    assert_eq!((report.sent, report.judged), (3, 3));
    drop(stub);
    let stores = out.join(STORES);
    let ran = json_of(&report.results);
    assert_eq!(
        ran["stores"][0]["by_set"]["sums"]["by_role"],
        json!({ "reviewer.unreadable.no_verdict": 2 })
    );

    // The stricter rule this judging puts to each reply reads an
    // approval where the store has none. That is said of each task, in
    // its line and in the store's count. An approval leaves the draft,
    // which is what the store ended with: nothing is checked.
    let report = Rejudger::new(
        under_themselves(Answers::ReviewedLoosely),
        dir.path().join("again"),
        &stores,
    )
    .with_judge(no_judge())
    .run()
    .unwrap();
    assert_eq!(report.checked, 0);
    let results = json_of(&report.results);
    let store = &results["stores"][0];
    assert_eq!(
        store["answers"]["strict_reading_differs"],
        json!(["sums/add", "sums/double", "words/reverse"])
    );
    assert_eq!(
        store["answers"]["reviews"],
        json!({
            "as_recorded": { "unreadable.no_verdict": 3 },
            "read_loosely": { "approved": 3 },
            "read_by": {},
        })
    );
    assert_eq!(store["answers"]["changed_and_checked_again"], 0);
    // Nothing was checked, so the judge's runtime was asked nothing. The
    // manifest still says what code read the stores.
    let manifest = json_of(&report.manifest);
    assert!(manifest["code"][0]["commit"].is_string(), "{manifest}");
    assert_eq!(manifest["code"].as_array().unwrap().len(), 1);
    assert_eq!(manifest["judge"]["container_runtime"], Value::Null);
    for line in store["tasks"].as_array().unwrap() {
        assert_eq!(line["strict_reading_differs"], true, "{line}");
        assert_eq!(
            (
                &line["review"],
                &line["review_read_loosely"],
                &line["read_by"]
            ),
            (&json!("unreadable"), &json!("approved"), &Value::Null),
            "{line}"
        );
        assert_eq!(line["checked_again"], false, "{line}");
        assert_eq!(line["passed_recorded"], line["passed_under"], "{line}");
    }
}

/// Three stub solvers. For `add` and for `double` the first writes
/// the right function and the other two each a wrong one. For
/// `reverse` the first is right, the second wrong, and the third
/// writes no code.
const SOLVERS: [&str; 3] = ["sol-a", "sol-b", "sol-c"];
const ADDS: [&str; 3] = [
    "def add(a, b):\n    return a + b\n",
    "def add(a, b):\n    return a - b\n",
    "def add(a, b):\n    return a * b\n",
];
const DOUBLES: [&str; 3] = [
    "def double(n):\n    return 2 * n\n",
    "def double(n):\n    return n\n",
    "def double(n):\n    return n + 1\n",
];
const REVERSES: [&str; 2] = [
    "def reverse(text):\n    return text[::-1]\n",
    "def reverse(text):\n    return text\n",
];

/// The three solvers, and three selectors that give their choices
/// otherwise than they were asked to.
///
/// `sel-words` says its choice in words: the right `add` in a sentence
/// of choosing, the second solver's wrong `double` as a label; and for
/// `reverse` it gives the right one's number on a line of its own after
/// saying in words that it chooses the other.
///
/// `sel-left` gives no choice the rule reads: for `add` it writes past
/// its cap, for `double` its words name two answers, and for `reverse`
/// they name none.
///
/// `sel-named` names the right answer by the word it was shown under.
fn solvers_and_selectors_that_say_it_in_words() -> Stub {
    Stub::start(|request| {
        let model = request["model"].as_str().unwrap_or_default();
        let asked = request["messages"]
            .as_array()
            .and_then(|messages| messages.last())
            .and_then(|message| message["content"].as_str())
            .unwrap_or_default();
        let block = |code: &str| format!("```python\n{code}```\n");
        let (add, double) = (asked.contains("`add("), asked.contains("`double("));
        if asked.starts_with("SELECT") {
            // The number an answer is shown under.
            let shown = |text: &str| {
                (1..=3)
                    .find(|n| asked.contains(&format!("Answer {n}:\n{}", block(text))))
                    .unwrap_or(0)
            };
            let (right, wrong) = if add {
                (shown(ADDS[0]), shown(ADDS[1]))
            } else if double {
                (shown(DOUBLES[0]), shown(DOUBLES[1]))
            } else {
                (shown(REVERSES[0]), shown(REVERSES[1]))
            };
            return StubAnswer::text(match (model, add, double) {
                ("sel-words", true, _) => format!(
                    "Answer {right} is the most likely to be right for every input the task allows.\n\nThe number of the answer I choose is {right}."
                ),
                ("sel-words", _, true) => {
                    format!("They differ in what they give back.\n\n**Number:** {wrong}")
                }
                ("sel-words", ..) => {
                    format!("I choose Answer {wrong} because it is the shorter.\n\n{right}")
                }
                ("sel-left", true, _) => {
                    format!("I choose Answer {right}. {}", "And so on. ".repeat(200))
                }
                ("sel-left", _, true) => format!(
                    "Answer {right} is the most likely to be right.\n\nThe number of the answer I choose is {wrong}."
                ),
                ("sel-left", ..) => "Both of them turn the text about.".to_owned(),
                _ => format!("The others are wrong.\n\nAnswer {right}"),
            });
        }
        let texts: &[&str] = if add {
            &ADDS
        } else if double {
            &DOUBLES
        } else {
            &REVERSES
        };
        let at = SOLVERS.iter().position(|name| *name == model).unwrap_or(0);
        match texts.get(at) {
            Some(code) => StubAnswer::text(format!("Here it is.\n\n{}", block(code))),
            None => StubAnswer::text("I would rather not."),
        }
    })
}

/// A selector of `selecting` over the three solvers' recorded answers.
fn handed_to(stub: &Stub, selecting: &str, choice: ReadsChoice) -> Plan {
    let mut handed = plan(stub);
    handed.name = format!("handed-to-{selecting}");
    handed.models = SOLVERS
        .iter()
        .chain([&selecting])
        .map(|name| ModelSpec {
            name: (*name).to_owned(),
            ..handed.models[0].clone()
        })
        .collect();
    handed.experiment = Experiment::RecordedAnswers {
        of: SOLVERS
            .iter()
            .enumerate()
            .map(|(at, name)| RecordedOf {
                experiment: "solvers".to_owned(),
                store: format!("model-{at}-{name}"),
                left_out: false,
            })
            .collect(),
        answers: HandedInAs::AsRecorded,
    };
    handed.structure = Some(StructureSpec::Selector {
        solvers: SOLVERS
            .iter()
            .map(|name| SolverSpec::plain(*name))
            .collect(),
        selector: CallerSpec {
            model: Some(selecting.to_owned()),
        },
    });
    handed.prompts.selector = Some(SelectorPromptSpec {
        label: "pick".to_owned(),
        system: None,
        user: "SELECT\n{task}\n\n{answers}Say why, then give the number of the answer that is right on a line of its own.".to_owned(),
        each: "Answer {n}:\n```python\n{answer}```\n\n".to_owned(),
        choice,
    });
    handed
}

fn line_of<'a>(store: &'a Value, task: &str) -> &'a Value {
    store["tasks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|line| line["task"] == task)
        .unwrap()
}

#[test]
fn a_selectors_choice_given_in_words_is_read_and_the_answer_it_names_judged_with_no_model_there() {
    let dir = tempfile::tempdir().unwrap();
    let stub = solvers_and_selectors_that_say_it_in_words();
    let carry_out = |plan: Plan| {
        let name = plan.name.clone();
        let report = Runner::new(plan, dir.path().join("out").join(&name))
            .with_stores(dir.path().join(STORES).join(&name))
            .with_patience(PATIENCE)
            .run()
            .unwrap();
        (json_of(&report.results), dir.path().join(STORES).join(name))
    };
    // The three solvers alone, recorded.
    let mut solvers = plan(&stub);
    solvers.name = "solvers".to_owned();
    solvers.models = SOLVERS
        .iter()
        .map(|name| ModelSpec {
            name: (*name).to_owned(),
            ..solvers.models[0].clone()
        })
        .collect();
    let (alone, alone_stores) = carry_out(solvers);
    // What the three wrote for a task, in tokens, where they were
    // recorded.
    let written = |task: &str| -> u64 {
        (0..3)
            .map(|store| {
                line_of(&alone["stores"][store], task)["completion_tokens"]
                    .as_u64()
                    .unwrap()
            })
            .sum()
    };
    // Each selector over their recorded answers, read by the looser
    // rule but for the last, which is read as a selector always was.
    let (words, words_stores) = carry_out(handed_to(&stub, "sel-words", ReadsChoice::Loosely));
    let (_, left_stores) = carry_out(handed_to(&stub, "sel-left", ReadsChoice::Loosely));
    let (_, named_stores) = carry_out(handed_to(&stub, "sel-named", ReadsChoice::AloneOnALine));
    // Nine answers, and three selectors asked three times each.
    assert_eq!(stub.requests().len(), 18);
    drop(stub);
    // As the first store has it: the two choices given in words alone
    // are no choice, and the one given by its number is the right
    // `reverse`.
    let ran = &words["stores"][0];
    for task in ["sums/add", "sums/double"] {
        assert_eq!(
            (&line_of(ran, task)["outcome"], &line_of(ran, task)["why"]),
            (&json!("unusable"), &json!("no_choice")),
            "{task}"
        );
    }
    assert_eq!(line_of(ran, "words/reverse")["measures"]["passed"], true);
    let before = every_file(&words_stores);

    let out = dir.path().join("again");
    let plan = under_themselves(Answers::ChoiceReadInWords);
    let report = Rejudger::new(plan.clone(), &out, &words_stores)
        .run()
        .unwrap();
    // The two answers named in words are judged, and nothing else is.
    assert_eq!(report.checked, 2);
    assert_eq!(every_file(&words_stores), before);
    let results = json_of(&report.results);
    // The rule is named by its revision, which a change to the rule
    // must change: what is written here is what the judgings made
    // under it say.
    assert_eq!(WORDS_RULE, "choice-in-words/1");
    assert_eq!(
        results["answers"],
        json!({ "taken": "choice_read_in_words", "rule": WORDS_RULE })
    );
    assert_eq!(
        json_of(&report.manifest)["answers"],
        json!({ "taken": "choice_read_in_words", "rule": WORDS_RULE })
    );
    let store = &results["stores"][0];
    assert_eq!(
        store["answers"],
        json!({
            "taken": "choice_read_in_words",
            "rule": WORDS_RULE,
            "answers": 3,
            "changed_and_checked_again": 2,
            "of_those": {
                // The `add` named in words is the right one. The
                // `double` named in words is a wrong one.
                "failed_and_now_pass": ["sums/add"],
                "passed_and_now_fail": [],
                "pass_as_before": 0,
                "fail_as_before": 1,
            },
            "choices": {
                "as_recorded": { "alone_on_a_line": 1 },
                "not_asked": 0,
                "read_in_words": { "as_a_label": 1, "in_a_sentence_of_choosing": 1 },
                "none": {},
            },
            // The reply to `reverse` gives one answer's number and says
            // in words that it chooses the other. The number stands.
            "words_beside_a_choice_recorded": {
                "name_the_same_answer": 0,
                "name_another": ["words/reverse"],
            },
            "order_made_again_differs": [],
            "reading_made_again_differs": [],
        })
    );
    assert_eq!(
        (
            &store["all_sets"]["passed_recorded"],
            &store["all_sets"]["passed_under"],
            // What the store could use is as the store has it.
            &store["all_sets"]["usable"],
        ),
        (&json!(1), &json!(2), &json!(1))
    );
    for (task, form, from, text, of, now) in [
        (
            "sums/add",
            "in_a_sentence_of_choosing",
            "solver-1",
            ADDS[0],
            3,
            true,
        ),
        (
            "sums/double",
            "as_a_label",
            "solver-2",
            DOUBLES[1],
            3,
            false,
        ),
    ] {
        let line = line_of(store, task);
        assert_eq!(
            (&line["choice"], &line["read_by"], &line["chosen_from"]),
            (&json!("in_words"), &json!(form), &json!(from)),
            "{task}"
        );
        assert_eq!(line["no_choice_because"], Value::Null, "{task}");
        assert_eq!(line["of"], of, "{task}");
        // The answer chosen is the one shown under the number named.
        let shown = line["shown"].as_array().unwrap();
        let chosen = usize::try_from(line["chosen"].as_u64().unwrap()).unwrap();
        assert_eq!(shown.len(), of, "{task}");
        assert_eq!(shown[chosen - 1], from, "{task}");
        // The store has no answer for the task, and the one judged is
        // the one named.
        assert_eq!(line["outcome"], "unusable", "{task}");
        assert_eq!(line["answer_sha256"], Value::Null, "{task}");
        assert_eq!(
            line["judged_sha256"],
            answer_digest(text).as_str(),
            "{task}"
        );
        assert_eq!(line["checked_again"], true, "{task}");
        assert_eq!(
            (&line["passed_recorded"], &line["passed_under"]),
            (&json!(false), &json!(now)),
            "{task}"
        );
        // What the three answers cost to write where they were recorded
        // is on the line, apart from what the selector's own call cost.
        assert_eq!(line["handed_in"]["calls"], 3, "{task}");
        assert_eq!(
            line["handed_in"]["completion_tokens"],
            written(task),
            "{task}"
        );
        assert_eq!(line["calls"], 1, "{task}");
        assert!(line["completion_tokens"].as_u64().unwrap() > 0, "{task}");
    }
    let line = line_of(store, "words/reverse");
    assert_eq!(
        (&line["choice"], &line["read_by"], &line["chosen_from"]),
        (
            &json!("as_recorded"),
            &json!("alone_on_a_line"),
            &json!("solver-1")
        )
    );
    // Two answers were shown: the third solver wrote no code.
    assert_eq!(
        (&line["of"], &line["words_agree"]),
        (&json!(2), &json!(false))
    );
    assert_eq!(line["checked_again"], false);
    assert_eq!(
        (&line["passed_recorded"], &line["passed_under"]),
        (&json!(true), &json!(true))
    );
    assert_eq!(
        line["handed_in"]["completion_tokens"],
        written("words/reverse")
    );
    // The order each line says is the order the store's own results say
    // the answers were shown in, where they say it.
    let said = line_of(ran, "words/reverse")["trail"]
        .as_array()
        .unwrap()
        .last()
        .unwrap();
    assert_eq!(line["shown"], said["shown"]);
    assert_eq!(line["chosen"], said["chosen"]);
    // An arm read from this judging counts, for each task, what the
    // selector wrote and what the three answers had cost, as an arm
    // read from the store's own results does; and its verdicts are the
    // ones given here.
    let ran_at = dir.path().join("out/handed-to-sel-words/results.json");
    let as_ran = read_arm(&ArmSpec::of("as it ran", &ran_at, &["first"])).unwrap();
    let in_words = read_arm(&ArmSpec::of("in words", &report.results, &["first"])).unwrap();
    assert!(in_words.judged_again && !as_ran.judged_again);
    for (task, then, now) in [
        ("sums/add", false, true),
        ("sums/double", false, false),
        ("words/reverse", true, true),
    ] {
        let (before, after) = (&as_ran.stores[0][task], &in_words.stores[0][task]);
        assert_eq!((before.passed, after.passed), (then, now), "{task}");
        assert_eq!(
            after.written,
            line_of(store, task)["completion_tokens"].as_u64().unwrap() + written(task),
            "{task}"
        );
        assert_eq!((after.written, after.calls), (before.written, 4), "{task}");
    }
    // A second run checks nothing and writes the same bytes.
    let written_files = every_file(&out);
    let second = Rejudger::new(plan.clone(), &out, &words_stores)
        .with_judge(no_judge())
        .run()
        .unwrap();
    assert_eq!(second.checked, 0);
    assert_eq!(every_file(&out), written_files);

    // The selector whose replies give no choice the rule reads: nothing
    // is judged, and each line says why.
    let report = Rejudger::new(plan.clone(), dir.path().join("left"), &left_stores)
        .with_judge(no_judge())
        .run()
        .unwrap();
    assert_eq!(report.checked, 0);
    let results = json_of(&report.results);
    let store = &results["stores"][0];
    assert_eq!(
        store["answers"]["choices"],
        json!({
            "as_recorded": {},
            "not_asked": 0,
            "read_in_words": {},
            "none": { "cut_off": 1, "names_more_than_one": 1, "no_words_of_choice": 1 },
        })
    );
    assert_eq!(store["answers"]["answers"], 0);
    assert_eq!(store["answers"]["reading_made_again_differs"], json!([]));
    assert_eq!(store["all_sets"]["passed_under"], 0);
    for (task, why) in [
        ("sums/add", "cut_off"),
        ("sums/double", "names_more_than_one"),
        ("words/reverse", "no_words_of_choice"),
    ] {
        let line = line_of(store, task);
        assert_eq!(
            (&line["choice"], &line["no_choice_because"]),
            (&json!("none"), &json!(why)),
            "{task}"
        );
        assert_eq!(line.get("judged_sha256"), None, "{task}");
        assert_eq!(line["passed_under"], false, "{task}");
    }

    // The selector that was read as a selector always was, and named
    // its answers as `Answer 2`: the looser rule has a place to read
    // each choice at, and its words are not read for one.
    let report = Rejudger::new(plan.clone(), dir.path().join("named"), &named_stores)
        .with_judge(no_judge())
        .run()
        .unwrap();
    assert_eq!(report.checked, 0);
    let results = json_of(&report.results);
    assert_eq!(
        results["stores"][0]["answers"]["choices"]["none"],
        json!({ "a_choice_in_another_form": 3 })
    );
    assert_eq!(
        results["stores"][0]["answers"]["reading_made_again_differs"],
        json!([])
    );

    // Stores with no selector have no choice to read: nothing is
    // checked, every verdict stands, and no line speaks of a choice.
    let report = Rejudger::new(plan, dir.path().join("alone"), &alone_stores)
        .with_judge(no_judge())
        .run()
        .unwrap();
    assert_eq!(report.checked, 0);
    let results = json_of(&report.results);
    for store in 0..3 {
        let said = &results["stores"][store];
        assert_eq!(
            said["all_sets"]["passed_recorded"],
            said["all_sets"]["passed_under"]
        );
        assert_eq!(said["answers"]["changed_and_checked_again"], 0);
        assert_eq!(
            said["answers"]["choices"],
            json!({ "as_recorded": {}, "not_asked": 0, "read_in_words": {}, "none": {} })
        );
        for line in said["tasks"].as_array().unwrap() {
            assert_eq!(line.get("choice"), None, "{line}");
            assert_eq!(line.get("handed_in"), None, "{line}");
        }
    }
}

/// The first experiment, three solvers alone, under a directory of its
/// own.
fn first_of_three(dir: &Path) -> (PathBuf, usize) {
    first(&dir.join("three-alone"))
}

#[test]
fn a_plan_for_judging_again_says_how_its_answers_are_taken_or_takes_them_as_recorded() {
    let stated = |answers: Option<&str>| {
        let mut plan = json!({
            "name": "again",
            "of": "first",
            "recorded_judge": JUDGE_LABEL,
            "sets": [{ "recorded": "sums", "under": "sums" }],
        });
        if let Some(answers) = answers {
            plan["answers"] = json!(answers);
        }
        serde_json::from_value::<RejudgePlan>(plan)
    };
    assert_eq!(stated(None).unwrap().answers, Answers::AsRecorded);
    assert_eq!(
        stated(Some("without_appended_tests")).unwrap().answers,
        Answers::WithoutAppendedTests
    );
    assert_eq!(
        stated(Some("reviewed_loosely")).unwrap().answers,
        Answers::ReviewedLoosely
    );
    assert_eq!(
        stated(Some("choice_read_in_words")).unwrap().answers,
        Answers::ChoiceReadInWords
    );
    assert!(stated(Some("as_one_pleases")).is_err());
    // A plan that takes its answers as recorded is written as it
    // always was, with no word of it.
    let written = serde_json::to_value(stated(None).unwrap()).unwrap();
    assert!(written.get("answers").is_none());
    let written = serde_json::to_value(stated(Some("reviewed_loosely")).unwrap()).unwrap();
    assert_eq!(written["answers"], "reviewed_loosely");
}
