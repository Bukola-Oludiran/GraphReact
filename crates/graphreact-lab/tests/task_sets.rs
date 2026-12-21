//! The task sets the lab ships. HumanEval, and a sample of MBPP's
//! hand-checked set, were made by `tasks/convert.py`. The same tasks
//! under EvalPlus's many more tests, `humaneval-plus` and `mbpp-plus`,
//! were made beside them by `tasks/convert_plus.py`.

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

/// The two stricter sets: the tasks of the first two under EvalPlus's
/// tests. A task of one is the task of the same name in the set it was
/// made beside, but for its tests.
#[test]
fn the_two_stricter_sets_are_the_first_two_under_other_tests_and_nothing_else_is_changed() {
    let read =
        |path: PathBuf| std::fs::read_to_string(&path).unwrap_or_else(|_| panic!("{path:?}"));
    let own = |task: &graphreact_lab::Task| task.name.split_once('/').unwrap().1.to_owned();
    let mut digests = Vec::new();
    for (name, of, count) in [
        ("humaneval-plus", "humaneval", 163),
        ("mbpp-plus", "mbpp", 168),
    ] {
        let plus = TaskSet::load(&tasks().join(name)).unwrap();
        let first = TaskSet::load(&tasks().join(of)).unwrap();
        assert_eq!(plus.tasks.len(), count, "{name}");
        assert_eq!(plus.image, first.image);
        for task in &plus.tasks {
            let Some(same) = first.tasks.iter().find(|one| own(one) == own(task)) else {
                panic!("{} is a task of no task of `{of}`", task.name);
            };
            // The prompt, and what is run before the answer, byte for
            // byte: an answer to the one is an answer to the other.
            assert_eq!(task.prompt, same.prompt, "{}", task.name);
            assert_eq!(task.run, same.run, "{}", task.name);
            // Sixty seconds for all of a task's tests, which is the most
            // EvalPlus gives a task, and the first set's limits besides.
            assert_eq!(task.limits.time_ms, 60_000, "{}", task.name);
            assert_eq!(
                graphreact_lab::Limits {
                    time_ms: same.limits.time_ms,
                    ..task.limits
                },
                same.limits,
                "{}",
                task.name
            );
            for part in ["check.py", "prelude.py"] {
                assert_eq!(
                    read(task.checker.join(part)),
                    read(same.checker.join(part)),
                    "{} {part}",
                    task.name
                );
            }
            // The tests are not the same, and ask for nothing the
            // checker's image does not have.
            let tests = read(task.checker.join("test.py"));
            assert_ne!(tests, read(same.checker.join("test.py")), "{}", task.name);
            assert!(
                tests.len() > read(same.checker.join("test.py")).len(),
                "{}",
                task.name
            );
            assert!(!tests.contains("import numpy"), "{}", task.name);
            let reference = tasks().join("reference").join(format!("{}.py", task.name));
            assert!(reference.is_file(), "{}", reference.display());
        }
        digests.push(digest_of(&plus));
    }
    // The problems whose own solutions do not pass their tests as
    // released, where this lab runs them, are no tasks.
    for left_out in ["humaneval-plus/032", "mbpp-plus/0255", "mbpp-plus/0590"] {
        assert!(!tasks().join(left_out).exists(), "{left_out}");
        assert!(!tasks()
            .join("reference")
            .join(format!("{left_out}.py"))
            .exists());
    }
    // Where each came from, and under what licence.
    let said = |file: &str| read(tasks().join(file));
    for set in ["humaneval-plus", "mbpp-plus"] {
        assert!(
            said(&format!("{set}/LICENSE")).contains("Apache License"),
            "{set}"
        );
    }
    assert!(said("humaneval-plus/SOURCE.md")
        .contains("daa7661c8189924068069b0872a440b491edb60f8bdf431d5957adc88d18bae5"));
    assert!(said("humaneval-plus/SOURCE.md").contains("Problem 32"));
    assert!(said("mbpp-plus/SOURCE.md")
        .contains("7a5aec547b134fa297ee6c45f829298aa3f58de02547b8d8a5c3d85d9cb10efc"));
    assert!(said("mbpp-plus/SOURCE.md").contains("CC BY 4.0"));
    assert!(said("mbpp-plus/SOURCE.md").contains("Problem 255"));
    assert!(said("mbpp-plus/SOURCE.md").contains("Problem 590"));
    // The sets as they stand.
    assert_eq!(digests, [HUMANEVAL_PLUS_DIGEST, MBPP_PLUS_DIGEST]);
}

const HUMANEVAL_PLUS_DIGEST: &str =
    "492439c9e0f80078749bde010e9d1e394d01d8604eeb26ca8d41b2211e5ede10";
const MBPP_PLUS_DIGEST: &str = "41cbdd6516eac4c6dca61b5042b5155fd4c2e14b11e9be6839b30e6f3b35053c";

/// The stricter tests ask whether two numbers are close with numpy,
/// which the checker's image does not have. What stands in for it takes
/// an answer that is out by a rounding and not one that is out by more.
#[test]
fn a_stricter_task_takes_a_number_that_is_close_and_not_one_that_is_not() {
    let judge = CodeJudge::new();
    let set = TaskSet::load(&tasks().join("mbpp-plus")).unwrap();
    let task = set
        .tasks
        .iter()
        .find(|task| task.name == "mbpp-plus/0014")
        .unwrap();
    let out_by =
        |much: &str| format!("def find_Volume(l, b, h):\n    return (l * b * h) / 2 + {much}\n");
    let exact = judge.check(&set.image, task, &out_by("0")).unwrap();
    let close = judge.check(&set.image, task, &out_by("1e-9")).unwrap();
    let far = judge.check(&set.image, task, &out_by("1e-3")).unwrap();
    assert!(exact.passed, "{exact:?}");
    assert!(close.passed, "{close:?}");
    assert!(!far.passed, "{far:?}");
    assert!(far.stdout.contains("AssertionError"), "{far:?}");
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
    for name in ["humaneval", "mbpp", "humaneval-plus", "mbpp-plus"] {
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

/// Put each task's own solution through its checker, and two things
/// that are no solution: one that defines nothing the tests want, and
/// one that ends the program before its tests with status nought. The
/// first has to pass and the other two to fail.
fn own_solutions_pass_and_what_is_no_solution_fails(sets: &[&str]) {
    let judge = CodeJudge::new();
    let mut work = Vec::new();
    for name in sets {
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

/// Each set's own solutions pass, and two things that are no solution
/// fail. This puts 1,092 answers through real containers, which takes
/// some minutes, so it is run when asked for:
///
/// `cargo test -p graphreact-lab --test task_sets -- --ignored`
#[test]
#[ignore = "runs 1,092 checkers in containers; takes some minutes"]
fn every_tasks_own_solution_passes_its_checker_and_what_is_no_solution_fails() {
    own_solutions_pass_and_what_is_no_solution_fails(&["humaneval", "mbpp"]);
}

/// The same for the two stricter sets: 993 answers through real
/// containers, each task's tests many times those of the first two.
#[test]
#[ignore = "runs 993 checkers in containers; takes some minutes"]
fn every_stricter_tasks_own_solution_passes_its_checker_and_what_is_no_solution_fails() {
    own_solutions_pass_and_what_is_no_solution_fails(&["humaneval-plus", "mbpp-plus"]);
}
