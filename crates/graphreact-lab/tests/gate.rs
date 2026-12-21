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
    assert!(halve.error.contains("halve(7)"), "{}", halve.error);
    assert!(halve.error.contains("Expected:"), "{}", halve.error);
    assert!(halve.error.contains("3.5"), "{}", halve.error);
    // The other example gives 4.0 where the task wrote 4. That is the
    // same value, as the task's own tests would have it, and is not
    // held against the draft.
    assert!(!halve.error.contains("halve(8)"), "{}", halve.error);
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
fn a_docstring_that_pythons_doctest_cannot_read_shows_no_example_and_fails_no_draft() {
    // What the second example wants runs on to a line that is set
    // further left than the example, which doctest refuses to read.
    // HumanEval's problem 51 is such a task.
    let prompt = "Complete this.\n\n```python\ndef shout(text):\n    \"\"\"\n    Give the text in capitals.\n    >>> shout('ab')\n    'AB'\n    >>> shout(\"ab\nc\")\n    'AB\nC'\n    \"\"\"\n```\n";
    let verdict = checked(prompt, "def shout(text):\n    return text.upper()\n");
    assert!(verdict.passed, "{}: {}", verdict.stage, verdict.error);
    // The function is still one the task names, and a draft without
    // it is still told so. But no example of the docstring is tried.
    assert_eq!(
        (verdict.named, verdict.examples),
        (vec!["shout".to_owned()], 0)
    );
    let misnamed = checked(prompt, "def yell(text):\n    return text.upper()\n");
    assert_eq!(misnamed.stage, "define");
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
    // Of HumanEval's, 75 tasks show 176 examples under `>>>`, and 21
    // more show theirs in prose alone: 58 claims are read in all.
    assert_eq!(read, [("humaneval", 96, 234), ("mbpp", 200, 200)]);
    // Every task names a function in a way the gate reads.
    assert_eq!(unnamed, Vec::<String>::new());
    // Two tasks' own solutions do not do what their text shows, and
    // the gate fails them. In HumanEval's problem 47 the text gives a
    // median of 15.0 for a list whose median is 8.0. In problem 116 it
    // gives lists sorted by size, where the task and its solution sort
    // by another rule, and one example is not Python.
    let which: Vec<&str> = failed
        .iter()
        .map(|line| line.split(':').next().unwrap_or_default())
        .collect();
    assert_eq!(which, ["humaneval/047", "humaneval/116"]);
}

#[test]
fn an_example_is_held_to_what_the_task_means_and_not_to_how_it_wrote_it() {
    // What the first example gives is written with other marks than
    // Python writes it with. The second has nothing after it.
    let prompt = "Complete this.\n\n```python\ndef greet(name):\n    \"\"\" Greet someone.\n    >>> greet('Ada')\n    \"Hello, Ada\"\n    >>> greet('Bo') == 'Hello, Bo'\n    \"\"\"\n```\n";
    let right = checked(prompt, "def greet(name):\n    return 'Hello, ' + name\n");
    assert!(right.passed, "{}", right.error);
    assert_eq!(right.examples, 2);
    // Another value is still wrong, whatever marks it is written with.
    let wrong = checked(prompt, "def greet(name):\n    return 'Hi, ' + name\n");
    assert_eq!(wrong.stage, "examples");
    assert!(wrong.error.contains("Expected:"), "{}", wrong.error);
    assert!(wrong.error.contains("'Hi, Ada'"), "{}", wrong.error);
    // And an example with nothing after it is a claim. A draft for
    // which it is false is told so, in words that say what it is.
    assert!(
        wrong
            .error
            .contains("The task gives this as true, and with the draft it is false."),
        "{}",
        wrong.error
    );
    assert!(
        wrong.error.contains("greet('Bo') == 'Hello, Bo'"),
        "{}",
        wrong.error
    );
}

#[test]
fn a_claim_made_in_a_docstrings_prose_is_an_example_and_no_other_line_of_prose_is() {
    // As HumanEval writes some of its examples: `f(x) == y` on a line of
    // its own, with no `>>>` before it. Two lines here are such claims.
    // The others are not read: one speaks of a name nothing binds; one
    // is not Python; two claim something other than what the call
    // gives, and the second of them has `==` in a remark after it; one
    // claims two things at once; one has the call on the right; one is
    // of a function nothing binds and one of a function Python has,
    // neither of them the function the docstring is of; and the last is
    // what a `>>>` example prints, which is that example's and no claim.
    let prompt = "Complete this.\n\n```python\ndef double(n):\n    \"\"\" Double a number.\n    Examples:\n    double(2) == 4\n    double(-1) == -2\n    double(n) == n + n\n    double(3) => 6\n    double(3) > 5\n    double(3) > 5  # as double(3) == 6\n    double(4) == 8 == 8\n    8 == double(4)\n    half(4) == 2\n    abs(-2) == 2\n    >>> print(\"double(5) == 11\")\n    double(5) == 11\n    \"\"\"\n```\n";
    let right = checked(prompt, "def double(n):\n    return n * 2\n");
    assert!(right.passed, "{}", right.error);
    assert_eq!(right.examples, 3);
    // A draft for which one claim is false is told which, in the words
    // the task wrote it in, and what the call gave.
    let wrong = checked(prompt, "def double(n):\n    return n + 2\n");
    assert_eq!((wrong.passed, wrong.stage.as_str()), (false, "examples"));
    assert!(
        wrong
            .error
            .contains("This example of the task's does not hold:\n    double(-1) == -2"),
        "{}",
        wrong.error
    );
    assert!(wrong.error.contains("It gave: 1"), "{}", wrong.error);
    // The claim that holds is not held against it.
    assert!(!wrong.error.contains("double(2) == 4"), "{}", wrong.error);
    // A claim under `>>>` is still doctest's, and is read once.
    let both = "Complete this.\n\n```python\ndef double(n):\n    \"\"\"\n    >>> double(2) == 4\n    \"\"\"\n```\n";
    assert_eq!(
        checked(both, "def double(n):\n    return n * 2\n").examples,
        1
    );
}

#[test]
fn a_function_left_to_be_written_is_named_though_an_import_comes_before_its_text() {
    // As HumanEval's problem 115 has it.
    let prompt = "Complete this.\n\n```python\ndef area(radius):\n    import math\n    \"\"\"\n    Give the area of a circle.\n    Example: area(1) is about 3.14\n    \"\"\"\n```\n";
    let verdict = checked(
        prompt,
        "import math\n\ndef area(radius):\n    return math.pi * radius ** 2\n",
    );
    assert!(verdict.passed, "{}", verdict.error);
    assert_eq!(verdict.named, ["area"]);
    let misnamed = checked(
        prompt,
        "def circle(radius):\n    return 3.14 * radius ** 2\n",
    );
    assert_eq!(misnamed.stage, "define");
}
