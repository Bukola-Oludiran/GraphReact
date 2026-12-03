//! The gate's check, against real containers.
//!
//! These tests need Docker running and the judge's image on this
//! machine. They fail without, and do not skip.
//!
//! Each puts a draft to the gate with a task's text and reads the
//! verdict. The tasks are those of `tests/tasks/shown`, whose text
//! shows examples in the two ways the gate reads, and whose checkers
//! hold tests the text does not show.

use std::path::{Path, PathBuf};

use graphreact_lab::{script_digest, GateAdapter, GateRequest, GateVerdict, Limits, TaskSet};

fn tasks() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/tasks")
}

fn shown() -> TaskSet {
    TaskSet::load(&tasks().join("shown")).unwrap()
}

/// The text of one of the set's tasks.
fn text_of(task: &str) -> String {
    shown()
        .task(&format!("shown/{task}"))
        .unwrap()
        .prompt
        .clone()
}

fn checked_under(prompt: &str, draft: &str, limits: Limits) -> GateVerdict {
    GateAdapter::new()
        .check(&GateRequest {
            image: shown().image,
            script: script_digest(),
            limits,
            prompt: prompt.to_owned(),
            draft: draft.to_owned(),
        })
        .unwrap()
}

fn checked(prompt: &str, draft: &str) -> GateVerdict {
    checked_under(prompt, draft, Limits::default())
}

const HALVE: &str = "def halve(n: int) -> int:\n    return n // 2\n";
const TOTAL: &str = "def total(numbers):\n    return sum(numbers)\n";

#[test]
fn a_draft_that_does_what_the_task_shows_passes_and_the_verdict_says_what_was_read() {
    // A function with a docstring and no body, and two `>>>` examples.
    let halve = checked(&text_of("halve"), HALVE);
    assert_eq!(
        halve,
        GateVerdict {
            passed: true,
            stage: "passed".into(),
            error: String::new(),
            named: vec!["halve".into()],
            examples: 2,
        }
    );
    // One `assert`, which names the function by calling it.
    let total = checked(&text_of("total"), TOTAL);
    assert_eq!(
        (total.passed, total.named, total.examples),
        (true, vec!["total".to_owned()], 1)
    );
}

#[test]
fn a_draft_that_is_not_python_fails_at_the_first_thing_asked() {
    let verdict = checked(&text_of("halve"), "def halve(n):\n    return n //\n");
    assert_eq!((verdict.passed, verdict.stage.as_str()), (false, "parse"));
    assert!(verdict.error.contains("not Python"), "{}", verdict.error);
    assert!(verdict.error.contains("Line 2"), "{}", verdict.error);
    assert!(verdict.error.contains("return n //"), "{}", verdict.error);
}

#[test]
fn a_draft_under_another_name_fails_and_is_told_both_names() {
    // The right body under the wrong name, in each of the two ways a
    // task names its function.
    let halve = checked(
        &text_of("halve"),
        "def half(n: int) -> int:\n    return n // 2\n",
    );
    assert_eq!((halve.passed, halve.stage.as_str()), (false, "define"));
    assert!(halve.error.contains("`halve`"), "{}", halve.error);
    assert!(halve.error.contains("`half`"), "{}", halve.error);
    let total = checked(
        &text_of("total"),
        "def add_up(numbers):\n    return sum(numbers)\n",
    );
    assert_eq!((total.passed, total.stage.as_str()), (false, "define"));
    assert!(total.error.contains("`total`"), "{}", total.error);
    assert!(total.error.contains("`add_up`"), "{}", total.error);
    assert_eq!(total.named, ["total"]);
    // A draft that defines nothing is told so.
    let nothing = checked(&text_of("total"), "print('hello')\n");
    assert_eq!(nothing.stage, "define");
    assert!(
        nothing.error.contains("defines: nothing"),
        "{}",
        nothing.error
    );
    // A name bound some other way than by `def` is still defined.
    let by_assignment = checked(&text_of("total"), "total = lambda numbers: sum(numbers)\n");
    assert!(by_assignment.passed, "{}", by_assignment.error);
    let under_an_if = checked(
        &text_of("total"),
        "import sys\nif sys.version_info >= (3,):\n    def total(numbers):\n        return sum(numbers)\n",
    );
    assert!(under_an_if.passed, "{}", under_an_if.error);
}

#[test]
fn a_draft_that_fails_an_example_is_told_which_and_what_it_gave() {
    // A `>>>` example: what was wanted and what was got.
    let halve = checked(
        &text_of("halve"),
        "def halve(n: int) -> int:\n    return n / 2\n",
    );
    assert_eq!((halve.passed, halve.stage.as_str()), (false, "examples"));
    assert_eq!(halve.examples, 2);
    assert!(halve.error.contains("halve(8)"), "{}", halve.error);
    assert!(halve.error.contains("Expected:"), "{}", halve.error);
    assert!(halve.error.contains("4.0"), "{}", halve.error);
    // An `assert`: the example, and what the call gave.
    let total = checked(
        &text_of("total"),
        "def total(numbers):\n    return len(numbers)\n",
    );
    assert_eq!((total.passed, total.stage.as_str()), (false, "examples"));
    assert!(
        total.error.contains("assert total([1, 2, 3]) == 6"),
        "{}",
        total.error
    );
    assert!(total.error.contains("It gave: 3"), "{}", total.error);
    // An example that raises is told what it raised.
    let raises = checked(&text_of("total"), "def total():\n    return 6\n");
    assert_eq!(raises.stage, "examples");
    assert!(raises.error.contains("TypeError"), "{}", raises.error);
}

#[test]
fn a_draft_that_cannot_be_run_or_ends_the_program_fails_and_does_not_pass_by_leaving() {
    let raises = checked(
        &text_of("halve"),
        "import nothing_of_the_kind\n\ndef halve(n):\n    return n // 2\n",
    );
    assert_eq!((raises.passed, raises.stage.as_str()), (false, "run"));
    assert!(
        raises.error.contains("ModuleNotFoundError"),
        "{}",
        raises.error
    );
    // Leaving with status nought before the examples is no pass.
    let leaves = checked(
        &text_of("halve"),
        "import sys\n\ndef halve(n):\n    return 0\n\nsys.exit(0)\n",
    );
    assert_eq!((leaves.passed, leaves.stage.as_str()), (false, "run"));
    assert!(
        leaves.error.contains("ended the program"),
        "{}",
        leaves.error
    );
}

#[test]
fn a_draft_that_never_ends_is_stopped_at_the_limit_and_told_so() {
    let limits = Limits {
        time_ms: 2_000,
        ..Limits::default()
    };
    let verdict = checked_under(
        &text_of("halve"),
        "def halve(n):\n    while True:\n        pass\n",
        limits,
    );
    assert_eq!((verdict.passed, verdict.stage.as_str()), (false, "time"));
    assert!(verdict.error.contains("2 seconds"), "{}", verdict.error);
}

#[test]
fn the_tasks_own_code_is_there_for_the_draft_and_its_own_examples_are_not_the_drafts() {
    // A helper with a body, and a function to be written that uses it.
    let prompt = "Complete this.\n\n```python\nimport math\n\n\ndef twice(n):\n    \"\"\" Double n.\n    >>> twice(2)\n    4\n    \"\"\"\n    return n * 2\n\n\ndef four_times(n):\n    \"\"\" Four times n.\n    >>> four_times(3)\n    12\n    \"\"\"\n```\n";
    let verdict = checked(
        prompt,
        "def four_times(n):\n    return twice(twice(n)) + math.floor(0.5)\n",
    );
    assert!(verdict.passed, "{}", verdict.error);
    // Only the function with no body is one the task names, and only
    // its example is tried.
    assert_eq!(verdict.named, ["four_times"]);
    assert_eq!(verdict.examples, 1);
}

#[test]
fn an_example_that_speaks_of_a_module_nothing_imported_is_given_it() {
    let prompt = "Find a root.\n\nYour code will be checked by tests like this one:\n\n```python\nassert math.isclose(root(2), 1.4142135623730951, rel_tol=0.001)\n```\n";
    let verdict = checked(prompt, "def root(n):\n    return n ** 0.5\n");
    assert!(verdict.passed, "{}", verdict.error);
    // `math` is no function of the task's, and `isclose` is not a name
    // the draft is asked for.
    assert_eq!(verdict.named, ["root"]);
    // Nor is a built-in an example calls: `sorted` and `len` are
    // Python's own.
    let prompt = "Keep the even numbers.\n\n```python\nassert sorted(evens([3, 2, 4])) == [2, 4] and len(evens([])) == 0\n```\n";
    let verdict = checked(
        prompt,
        "def evens(numbers):\n    return [n for n in numbers if n % 2 == 0]\n",
    );
    assert!(verdict.passed, "{}", verdict.error);
    assert_eq!(verdict.named, ["evens"]);
}

#[test]
fn a_task_that_shows_nothing_the_gate_reads_lets_any_python_through() {
    let prompt = "Write a function `add(a, b)` that returns the sum of two numbers.\n";
    let verdict = checked(prompt, "def plus(a, b):\n    return a - b\n");
    assert_eq!(
        (verdict.passed, verdict.named.len(), verdict.examples),
        (true, 0, 0)
    );
    // A block that is not Python is not read as code.
    let prose = "Do this:\n\n```\nadd 2 3 -> 5\n```\n";
    assert!(checked(prose, "x = 1\n").passed);
}

#[test]
fn the_gates_container_holds_the_script_the_tasks_text_and_the_draft_and_no_test() {
    // A draft that leaves with the names of every file it can find
    // where a checker's files are put, and beside itself.
    let draft = "import os\n\ndef halve(n):\n    return n // 2\n\nraise SystemExit(repr(sorted(os.listdir('/checker')) + sorted(os.listdir('/answer'))))\n";
    let verdict = checked(&text_of("halve"), draft);
    assert_eq!(verdict.stage, "run");
    assert!(
        verdict
            .error
            .ends_with("['gate.py', 'prompt.md', 'answer']"),
        "{}",
        verdict.error
    );
    // The task has a test with 4107 in it, which its text does not
    // show. Nothing the gate was given holds it.
    let task = shown().task("shown/halve").unwrap().clone();
    let hidden = std::fs::read_to_string(task.checker.join("test.py")).unwrap();
    assert!(hidden.contains("4107") && !task.prompt.contains("4107"));
}

/// Every task of the two sets the lab ships, with its own solution put
/// to the gate: 364 checks through real containers. Run when asked for.
///
/// It says what the gate makes of a right answer. A task whose own
/// solution the gate fails is one whose text shows an example that its
/// own solution does not meet, or that the gate reads otherwise than
/// the task means it.
#[test]
#[ignore = "364 checks through real containers; run with --ignored"]
fn every_shipped_tasks_own_solution_is_put_to_the_gate() {
    let shipped = Path::new(env!("CARGO_MANIFEST_DIR")).join("tasks");
    let mut failed: Vec<String> = Vec::new();
    let mut unnamed: Vec<String> = Vec::new();
    let mut read = Vec::new();
    for name in ["humaneval", "mbpp"] {
        let set = TaskSet::load(&shipped.join(name)).unwrap();
        let (mut with_examples, mut examples) = (0, 0);
        for task in &set.tasks {
            let solution = std::fs::read_to_string(
                shipped.join("reference").join(format!("{}.py", task.name)),
            )
            .unwrap();
            let verdict = GateAdapter::new()
                .check(&GateRequest {
                    image: set.image.clone(),
                    script: script_digest(),
                    limits: Limits::default(),
                    prompt: task.prompt.clone(),
                    draft: solution,
                })
                .unwrap();
            with_examples += usize::from(verdict.examples > 0);
            examples += verdict.examples;
            if verdict.named.is_empty() {
                unnamed.push(task.name.clone());
            }
            if !verdict.passed {
                failed.push(format!(
                    "{}: {}: {}",
                    task.name,
                    verdict.stage,
                    verdict.error.replace('\n', " | ")
                ));
            }
        }
        println!("{name}: {with_examples} tasks show examples the gate reads, {examples} examples");
        read.push((name, with_examples, examples));
    }
    println!("names no function: {unnamed:?}");
    for line in &failed {
        println!("FAILED {line}");
    }
    assert_eq!(read, [("humaneval", 75, 176), ("mbpp", 200, 200)]);
    assert_eq!(unnamed, ["humaneval/000"; 0]);
    assert_eq!(failed, Vec::<String>::new());
}
