//! The two task sets the lab ships: HumanEval, and a sample of MBPP's
//! hand-checked set. They were made by `tasks/convert.py`.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use graphreact_lab::{CodeJudge, TaskSet};
use sha2::{Digest, Sha256};

fn tasks() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tasks")
}

/// One digest over a whole set: each task's name and digest, in order.
fn digest_of(set: &TaskSet) -> String {
    let mut hash = Sha256::new();
    for task in &set.tasks {
        hash.update(format!("{} {}\n", task.name, task.digest));
    }
    hash.finalize().iter().fold(String::new(), |mut hex, byte| {
        use std::fmt::Write as _;
        let _ = write!(hex, "{byte:02x}");
        hex
    })
}

#[test]
fn the_two_sets_are_the_ones_that_were_converted_with_their_notices_beside_them() {
    let humaneval = TaskSet::load(&tasks().join("humaneval")).unwrap();
    let mbpp = TaskSet::load(&tasks().join("mbpp")).unwrap();
    // All of HumanEval, and two hundred of MBPP.
    assert_eq!((humaneval.tasks.len(), mbpp.tasks.len()), (164, 200));
    assert_eq!(humaneval.tasks[0].name, "humaneval/000");
    assert_eq!(humaneval.tasks[163].name, "humaneval/163");
    assert_eq!(mbpp.tasks[0].name, "mbpp/0014");
    for set in [&humaneval, &mbpp] {
        assert!(set.image.starts_with("python@sha256:"));
        for task in &set.tasks {
            assert_eq!(task.run, ["python3", "/checker/check.py"]);
            assert!(!task.prompt.trim().is_empty(), "{}", task.name);
            for part in ["check.py", "prelude.py", "test.py"] {
                assert!(task.checker.join(part).is_file(), "{} {part}", task.name);
            }
            // The solution that passes it is beside the sets, and is no
            // part of the task.
            let reference = tasks().join("reference").join(format!("{}.py", task.name));
            assert!(reference.is_file(), "{}", reference.display());
            assert!(!task.checker.join("reference.py").exists());
        }
    }
    // Where each came from, and under what licence.
    for notice in [
        "humaneval/LICENSE",
        "humaneval/SOURCE.md",
        "mbpp/NOTICE.md",
        "mbpp/SOURCE.md",
        "mbpp/LICENSE-google-research",
    ] {
        assert!(tasks().join(notice).is_file(), "{notice}");
    }
    let said = |file: &str| std::fs::read_to_string(tasks().join(file)).unwrap();
    assert!(said("humaneval/LICENSE").starts_with("The MIT License"));
    assert!(said("humaneval/SOURCE.md")
        .contains("b796127e635a67f93fb35c04f4cb03cf06f38c8072ee7cee8833d7bee06979ef"));
    assert!(said("mbpp/SOURCE.md")
        .contains("ca95deaa9a01ef0a6f439f88bcf0dd3db3563d22f22aad6cae04ebb9a8d8c8e9"));
    assert!(said("mbpp/SOURCE.md").contains("the seed 20261201"));
    assert!(said("mbpp/NOTICE.md").contains("CC BY 4.0"));
    // The sets as they stand. A change to any task's prompt or checker
    // changes one of these, and has to be meant.
    assert_eq!(
        (digest_of(&humaneval), digest_of(&mbpp)),
        (HUMANEVAL_DIGEST.to_owned(), MBPP_DIGEST.to_owned())
    );
}

const HUMANEVAL_DIGEST: &str = "624bf27dccd5c6cfe925ad3e3910551971ea8a9a916c681904a9fabc080f8f27";
const MBPP_DIGEST: &str = "f180bbae1784e95721e2a43bbca32997fa2bfb82740ec02a51428c3ff5de00b0";

/// Each set's own solutions pass, and something that is not a solution
/// fails. This puts 364 solutions through real containers, which takes
/// some minutes, so it is run when asked for:
///
/// `cargo test -p graphreact-lab --test task_sets -- --ignored`
#[test]
#[ignore = "runs 364 checkers in containers; takes some minutes"]
fn every_tasks_own_solution_passes_its_checker_and_a_non_solution_fails() {
    let judge = CodeJudge::new();
    let mut work = Vec::new();
    for name in ["humaneval", "mbpp"] {
        let set = TaskSet::load(&tasks().join(name)).unwrap();
        for task in set.tasks {
            work.push((set.image.clone(), task));
        }
    }
    let total = work.len();
    let work = Mutex::new(work);
    let failed = Mutex::new(Vec::new());
    std::thread::scope(|scope| {
        for _ in 0..4 {
            scope.spawn(|| loop {
                let Some((image, task)) = work.lock().unwrap().pop() else {
                    break;
                };
                let reference = std::fs::read_to_string(
                    tasks().join("reference").join(format!("{}.py", task.name)),
                )
                .unwrap();
                let right = judge.check(&image, &task, &reference).unwrap();
                let wrong = judge.check(&image, &task, "nothing = None\n").unwrap();
                if !right.passed || wrong.passed {
                    failed.lock().unwrap().push(format!(
                        "{}: its own solution passed: {}; a non-solution passed: {}; said: {}",
                        task.name,
                        right.passed,
                        wrong.passed,
                        right.stdout.trim()
                    ));
                }
            });
        }
    });
    let failed = failed.into_inner().unwrap();
    assert!(
        failed.is_empty(),
        "{} of {total} tasks:\n{}",
        failed.len(),
        failed.join("\n")
    );
}
