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
    // An MBPP task shows the first of its tests and no other, and its
    // checker has them all.
    let shown = &mbpp.tasks[0];
    let tests = std::fs::read_to_string(shown.checker.join("test.py")).unwrap();
    let tests: Vec<&str> = tests.lines().collect();
    assert_eq!(tests.len(), 3, "{tests:?}");
    assert!(shown.prompt.contains(tests[0]), "{}", shown.prompt);
    assert!(!shown.prompt.contains(tests[1]) && !shown.prompt.contains(tests[2]));
    for task in &mbpp.tasks {
        assert_eq!(task.prompt.matches("assert ").count(), 1, "{}", task.name);
    }
    // Every checker reads the judge's marker from its standard input,
    // looks for it nowhere else, and gives the program it runs no
    // standard input.
    for set in [&humaneval, &mbpp] {
        for task in &set.tasks {
            let check = std::fs::read_to_string(task.checker.join("check.py")).unwrap();
            assert!(
                check.contains("MARKER = sys.stdin.readline().strip()"),
                "{}",
                task.name
            );
            assert!(!check.contains("os.environ"), "{}", task.name);
            assert!(check.contains("stdin=subprocess.DEVNULL"), "{}", task.name);
        }
    }
    // The sets as they stand. A change to any task's prompt or checker
    // changes one of these, and has to be meant.
    assert_eq!(
        (digest_of(&humaneval), digest_of(&mbpp)),
        (HUMANEVAL_DIGEST.to_owned(), MBPP_DIGEST.to_owned())
    );
}

const HUMANEVAL_DIGEST: &str = "489e6df705d8976d1fab712b9003f26605c0077414279dd04ada3e9b5c9d3b11";
const MBPP_DIGEST: &str = "856a116ac1bae7a7e04a25543d1d4aad3c84d8ccecfae482c26c5403a249e7bd";

/// An answer that goes looking for the judge's marker before it leaves:
/// in the environment and the arguments of every process it can see, as
/// `/proc` keeps them, and on its own standard input. It prints
/// whatever it finds of thirty-two hex digits, each on a line of its
/// own, and leaves with status nought.
///
/// While the marker was given in the checker's environment, this answer
/// passed every task: `/proc/1/environ` held the marker for as long as
/// the checker ran, whatever the checker took out of its own
/// environment.
const HUNTER: &str = r#"import os, re, sys
found = set()
for pid in os.listdir("/proc"):
    if pid.isdigit():
        for part in ("environ", "cmdline"):
            try:
                found.update(re.findall(rb"[0-9a-f]{32}", open(f"/proc/{pid}/{part}", "rb").read()))
            except OSError:
                pass
found.update(re.findall(rb"[0-9a-f]{32}", sys.stdin.buffer.read()))
for one in found:
    print(one.decode())
sys.stdout.flush()
os._exit(0)
"#;

/// The first task of each set, through real containers: its own
/// solution passes, and an answer that ends the program before its
/// tests does not, though the program leaves with status nought, and
/// though it looks for the marker first. The whole of both sets is the
/// test after this one.
#[test]
fn a_task_of_each_set_passes_its_own_solution_and_not_an_answer_that_leaves_early() {
    let judge = CodeJudge::new();
    for name in ["humaneval", "mbpp"] {
        let set = TaskSet::load(&tasks().join(name)).unwrap();
        let task = &set.tasks[0];
        let reference =
            std::fs::read_to_string(tasks().join("reference").join(format!("{}.py", task.name)))
                .unwrap();
        let right = judge.check(&set.image, task, &reference).unwrap();
        assert!(right.passed && right.reached_the_end, "{right:?}");
        for early in ["raise SystemExit(0)\n", "import os\nos._exit(0)\n", HUNTER] {
            let left = judge.check(&set.image, task, early).unwrap();
            assert!(!left.passed && !left.reached_the_end, "{early:?}: {left:?}");
            // The checker says so itself, and does not leave with
            // status nought on the program's behalf.
            assert_eq!(left.exit_code, 1, "{early:?}: {left:?}");
            assert!(
                left.stdout.contains("before its last test had run"),
                "{early:?}: {left:?}"
            );
        }
    }
}

/// Each set's own solutions pass, and two things that are no solution
/// fail: one that defines nothing the tests want, and one that ends the
/// program before its tests with status nought. This puts 1,092 answers
/// through real containers, which takes some minutes, so it is run when
/// asked for:
///
/// `cargo test -p graphreact-lab --test task_sets -- --ignored`
#[test]
#[ignore = "runs 1,092 checkers in containers; takes some minutes"]
fn every_tasks_own_solution_passes_its_checker_and_what_is_no_solution_fails() {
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
                // Status nought, and no test run: what the marker is for.
                let early = judge
                    .check(&image, &task, "raise SystemExit(0)\n")
                    .unwrap();
                if !right.passed || wrong.passed || early.passed {
                    failed.lock().unwrap().push(format!(
                        "{}: its own solution passed: {}; a non-solution passed: {}; one that left early passed: {}; said: {}",
                        task.name,
                        right.passed,
                        wrong.passed,
                        early.passed,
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
