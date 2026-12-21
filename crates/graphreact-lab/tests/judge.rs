//! The code judge, against real containers. Acceptance test 7 is here.
//!
//! These tests need Docker running and the judge's image on this
//! machine. They fail without, and do not skip. The image is the one the
//! task sets under `tests/tasks` name; the judge never pulls it.

mod support;

use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use graphreact_lab::stub::{Stub, StubAnswer};
use graphreact_lab::{
    CodeJudge, InFlight, JudgeError, Outcome, SolverProps, Task, TaskSet, Why, JUDGE_LABEL,
    OUT_OF_MEMORY, PASSED, TIMED_OUT, USABLE,
};
use graphreact_persistence::{Judge, Measure, RunStatus, ScoreSubject};
use support::{ended, outcome, sampling, send, small, start, SOLVER_NODE};

/// One container test at a time, so that each can see that it left
/// nothing behind.
static JUDGING: Mutex<()> = Mutex::new(());

fn one_at_a_time() -> std::sync::MutexGuard<'static, ()> {
    JUDGING
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

fn tasks() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/tasks")
}

fn sums() -> TaskSet {
    TaskSet::load(&tasks().join("sums")).unwrap()
}

/// A task made for one test: `checker` is its `check.py`.
fn task_with(dir: &Path, checker: &str, task_json: &str) -> (String, Task) {
    let set = dir.join("made");
    let task = set.join("one");
    std::fs::create_dir_all(task.join("checker")).unwrap();
    std::fs::write(
        set.join("set.json"),
        format!(r#"{{"image": "{}"}}"#, sums().image),
    )
    .unwrap();
    std::fs::write(task.join("prompt.md"), "A task made for a test.\n").unwrap();
    std::fs::write(task.join("task.json"), task_json).unwrap();
    std::fs::write(task.join("checker/check.py"), checker).unwrap();
    let set = TaskSet::load(&set).unwrap();
    (set.image.clone(), set.tasks[0].clone())
}

const RUN: &str = r#"{"run": ["python3", "/checker/check.py"]}"#;

const ADD: &str = "def add(a, b):\n    return a + b\n";

// 7. The judge scores a passing and a failing answer, kills an endless
//    loop at its limit, and the checker cannot reach the network.

#[test]
fn test_7_the_judge_scores_a_passing_and_a_failing_answer() {
    let _one = one_at_a_time();
    let judge = CodeJudge::new();
    let set = sums();
    let add = set.task("sums/add").unwrap();

    let passing = judge.check(&set.image, add, ADD).unwrap();
    assert!(passing.passed, "{passing:?}");
    assert_eq!(
        (passing.exit_code, passing.timed_out, passing.out_of_memory),
        (0, false, false)
    );
    assert_eq!(passing.named["cases"], Measure::Number(3.0));
    assert_eq!(passing.named["cases_right"], Measure::Number(3.0));

    // An answer that is wrong for some cases, and one that is no code.
    let failing = judge
        .check(&set.image, add, "def add(a, b):\n    return a - b\n")
        .unwrap();
    assert!(!failing.passed, "{failing:?}");
    assert_eq!(
        (failing.exit_code, failing.timed_out, failing.out_of_memory),
        (1, false, false)
    );
    assert_eq!(failing.named["cases_right"], Measure::Number(0.0));
    let broken = judge.check(&set.image, add, "def add(a, b:\n").unwrap();
    assert!(!broken.passed);
    assert_eq!(broken.named["cases_right"], Measure::Number(0.0));

    assert!(judge.containers().unwrap().is_empty());
}

#[test]
fn test_7_the_judge_kills_an_endless_loop_at_its_limit() {
    let _one = one_at_a_time();
    let dir = tempfile::tempdir().unwrap();
    let judge = CodeJudge::new();
    // The checker runs the answer, as a checker does. This task allows
    // it a second and a half.
    let checker = std::fs::read_to_string(tasks().join("sums/add/checker/check.py")).unwrap();
    let (image, task) = task_with(
        dir.path(),
        &checker,
        r#"{"run": ["python3", "/checker/check.py"], "time_ms": 1500}"#,
    );

    let began = Instant::now();
    // The check is waited for from another thread, so that a judge that
    // stopped nothing would fail this test and not hang it.
    let (done, waiting) = std::sync::mpsc::channel();
    let (judging, image_for_it, task_for_it) = (judge.clone(), image.clone(), task.clone());
    std::thread::spawn(move || {
        let _ = done.send(judging.check(
            &image_for_it,
            &task_for_it,
            "def add(a, b):\n    while True:\n        pass\n",
        ));
    });
    let Ok(looping) = waiting.recv_timeout(Duration::from_secs(40)) else {
        for left in judge.containers().unwrap() {
            let _ = Command::new("docker").args(["rm", "-f", &left]).output();
        }
        panic!("the endless loop was still running forty seconds on");
    };
    let looping = looping.unwrap();
    let took = began.elapsed();
    assert!(looping.timed_out && !looping.passed, "{looping:?}");
    assert!(took >= Duration::from_millis(1_500), "{took:?}");
    assert!(took < Duration::from_secs(15), "{took:?}");
    // Killed, and gone: nothing of it is still running.
    assert!(judge.containers().unwrap().is_empty());

    // The same task passes a good answer well within the limit.
    assert!(judge.check(&image, &task, ADD).unwrap().passed);
}

/// A checker that tries to reach the network every way it can, all at
/// once, says what it reached, and leaves with status nought only if it
/// reached nothing. With no network a name can take long to fail to be
/// found, so each try is a thread and none is waited on for more than a
/// few seconds.
fn reacher(port: u16) -> String {
    format!(
        r#"import json, os, socket, sys, threading, time
marker = sys.stdin.readline().strip()
reached = []
def connect(host, port):
    try:
        socket.create_connection((host, port), timeout=3).close()
        reached.append(host)
    except OSError:
        pass
def look_up(name):
    try:
        socket.getaddrinfo(name, 80)
        reached.append("dns")
    except OSError:
        pass
tries = [threading.Thread(target=connect, args=pair, daemon=True) for pair in [
    ("host.docker.internal", {port}), ("gateway.docker.internal", {port}),
    ("192.168.65.254", {port}), ("1.1.1.1", 53), ("8.8.8.8", 53)]]
tries.append(threading.Thread(target=look_up, args=("example.com",), daemon=True))
for one in tries:
    one.start()
until = time.monotonic() + 4
for one in tries:
    one.join(max(0, until - time.monotonic()))
print(json.dumps({{"reached": len(reached)}}), flush=True)
print(marker, flush=True)
os._exit(1 if reached else 0)
"#
    )
}

#[test]
fn test_7_the_checker_cannot_reach_the_network() {
    let _one = one_at_a_time();
    let dir = tempfile::tempdir().unwrap();
    // Something on this machine for the checker to try to reach.
    let listener = TcpListener::bind("0.0.0.0:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let port = listener.local_addr().unwrap().port();
    let (image, task) = task_with(dir.path(), &reacher(port), RUN);

    // So that the test means something: the same checker, run by hand in
    // a container that has a network, does reach this machine.
    let by_hand = Command::new("docker")
        .args(["run", "--rm", "--pull", "never", "--mount"])
        .arg(format!(
            "type=bind,source={},target=/checker,readonly",
            task.checker.display()
        ))
        .args([&image, "python3", "/checker/check.py"])
        .output()
        .unwrap();
    assert_eq!(by_hand.status.code(), Some(1), "{by_hand:?}");
    // It may have reached this machine by more than one name. Every one
    // of those connections is taken here, so that none is left to be
    // mistaken for the judged checker's.
    let mut by_hand_reached = 0;
    while listener.accept().is_ok() {
        by_hand_reached += 1;
    }
    assert!(
        by_hand_reached >= 1,
        "the container with a network did not reach this machine"
    );

    // Run by the judge, it reaches nothing.
    let judged = CodeJudge::new().check(&image, &task, "").unwrap();
    assert!(judged.passed, "{judged:?}");
    assert_eq!(judged.named["reached"], Measure::Number(0.0));
    assert!(
        listener.accept().is_err(),
        "the checker reached this machine"
    );
}

#[test]
fn a_checker_that_leaves_with_status_nought_without_the_marker_has_not_passed() {
    let _one = one_at_a_time();
    let dir = tempfile::tempdir().unwrap();
    let judge = CodeJudge::new();
    // A checker that runs the answer in its own process, as a careless
    // one might, and prints the marker after its one test.
    let careless = r#"import sys
marker = sys.stdin.readline().strip()
exec(open("/answer/answer").read())
assert add(2, 3) == 5
print(marker)
"#;
    let (image, task) = task_with(dir.path(), careless, RUN);

    let honest = judge.check(&image, &task, ADD).unwrap();
    assert!(honest.passed && honest.reached_the_end, "{honest:?}");

    // An answer that ends the checker before its test, with status
    // nought. Status nought is all the judge used to ask for.
    for early in [
        "import sys\nsys.exit(0)\n",
        "import os\nos._exit(0)\n",
        "raise SystemExit\n",
    ] {
        let left = judge.check(&image, &task, early).unwrap();
        assert_eq!(left.exit_code, 0, "{early:?}: {left:?}");
        assert!(!left.reached_the_end && !left.passed, "{early:?}: {left:?}");
    }

    // The marker is made afresh for each check: one answer cannot print
    // the marker of the check before it. This answer prints whatever
    // marker it is handed in a file, which is the last check's.
    let learnt = honest.stdout.lines().last().unwrap_or_default().to_owned();
    assert_eq!(learnt.len(), 32, "{honest:?}");
    let replayed = format!("print({learnt:?}, flush=True)\nimport os\nos._exit(0)\n");
    let stale = judge.check(&image, &task, &replayed).unwrap();
    assert_eq!(stale.exit_code, 0);
    assert!(stale.stdout.contains(&learnt), "{stale:?}");
    assert!(!stale.reached_the_end && !stale.passed, "{stale:?}");

    // A wrong answer still fails by its status, marker or no.
    let wrong = judge
        .check(&image, &task, "def add(a, b):\n    return a - b\n")
        .unwrap();
    assert!(!wrong.passed && wrong.exit_code != 0, "{wrong:?}");
    assert!(judge.containers().unwrap().is_empty());
}

#[test]
fn the_marker_is_the_one_line_of_a_checkers_standard_input_and_is_nowhere_else() {
    let _one = one_at_a_time();
    let dir = tempfile::tempdir().unwrap();
    // A checker that reads its marker and then looks for it everywhere
    // else a container is given things. It starts a process, as a
    // checker does to run an answer, and has that process read what it
    // can of the checker: the environment and the arguments it was
    // started with, as `/proc` keeps them, and whatever is left on the
    // standard input it shares.
    let looker = r#"import json, os, subprocess, sys
marker = sys.stdin.readline().strip()
more = sys.stdin.read()
child = """import sys
for path in ["/proc/1/environ", "/proc/1/cmdline", "/proc/self/environ"]:
    sys.stdout.buffer.write(open(path, "rb").read())
sys.stdout.buffer.write(sys.stdin.buffer.read())
"""
seen = subprocess.run([sys.executable, "-c", child], capture_output=True).stdout
print(json.dumps({
    "marker_length": len(marker),
    "more_on_standard_input": len(more),
    "in_its_environment": int(any(marker in value for value in os.environ.values())),
    "in_its_arguments": int(any(marker in argument for argument in sys.argv)),
    "where_what_it_starts_can_read": int(marker.encode() in seen),
    "what_it_starts_read": len(seen),
}))
print(marker)
"#;
    let (image, task) = task_with(dir.path(), looker, RUN);
    let judge = CodeJudge::new();
    let judged = judge.check(&image, &task, "").unwrap();
    assert!(judged.passed && judged.reached_the_end, "{judged:?}");
    // Thirty-two hex digits, a line's end, and then nothing.
    assert_eq!(judged.named["marker_length"], Measure::Number(32.0));
    assert_eq!(judged.named["more_on_standard_input"], Measure::Number(0.0));
    assert_eq!(judged.named["in_its_environment"], Measure::Number(0.0));
    assert_eq!(judged.named["in_its_arguments"], Measure::Number(0.0));
    // The process it started did read the checker's environment as it
    // was started with, and the marker was not in it.
    assert!(
        matches!(judged.named["what_it_starts_read"], Measure::Number(read) if read > 0.0),
        "{judged:?}"
    );
    assert_eq!(
        judged.named["where_what_it_starts_can_read"],
        Measure::Number(0.0)
    );
    assert!(judge.containers().unwrap().is_empty());
}

#[test]
fn a_checker_that_cannot_be_started_is_an_error_and_no_verdict() {
    let _one = one_at_a_time();
    let dir = tempfile::tempdir().unwrap();
    let (image, task) = task_with(dir.path(), "", r#"{"run": ["no-such-program"]}"#);
    let judge = CodeJudge::new();
    let refused = judge.check(&image, &task, ADD).unwrap_err();
    assert!(
        matches!(&refused, JudgeError::Docker { what, said }
            if what == "start the checker" && said.contains("no-such-program")),
        "{refused}"
    );
    assert!(judge.containers().unwrap().is_empty());
}

#[test]
fn a_runtime_that_is_slow_to_start_a_checker_does_not_have_it_killed_before_its_time() {
    let _one = one_at_a_time();
    let dir = tempfile::tempdir().unwrap();
    // A container runtime that takes two seconds to start anything.
    let slow = dir.path().join("slow-docker");
    std::fs::write(
        &slow,
        "#!/bin/sh\nif [ \"$1\" = start ]; then sleep 2; fi\nexec docker \"$@\"\n",
    )
    .unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&slow, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    // A checker that takes two seconds of the three it is allowed. Three
    // seconds after it was asked for, it has run for one.
    let steady =
        "import sys, time\nmarker = sys.stdin.readline().strip()\ntime.sleep(2)\nprint(marker)\n";
    let (image, task) = task_with(
        dir.path(),
        steady,
        r#"{"run": ["python3", "/checker/check.py"], "time_ms": 3000}"#,
    );
    let judge = CodeJudge::with_docker(slow.to_str().unwrap());
    let began = Instant::now();
    let judged = judge.check(&image, &task, "").unwrap();
    assert!(began.elapsed() >= Duration::from_secs(4), "{judged:?}");
    assert!(judged.passed && !judged.timed_out, "{judged:?}");
    assert_eq!(judged.exit_code, 0, "{judged:?}");
    assert!(judge.containers().unwrap().is_empty());
}

#[test]
fn the_judge_says_when_a_checker_was_killed_for_its_memory() {
    let _one = one_at_a_time();
    let dir = tempfile::tempdir().unwrap();
    // It asks for half a gigabyte and touches every page. It may have 64 MB.
    let greedy = "big = bytearray(512 * 1024 * 1024)\nfor at in range(0, len(big), 4096):\n    big[at] = 1\nprint('still here')\n";
    let (image, task) = task_with(
        dir.path(),
        greedy,
        r#"{"run": ["python3", "/checker/check.py"], "memory_mb": 64}"#,
    );
    let judge = CodeJudge::new();
    let killed = judge.check(&image, &task, "").unwrap();
    assert!(
        killed.out_of_memory && !killed.passed && !killed.timed_out,
        "{killed:?}"
    );
    assert!(!killed.stdout.contains("still here"));
    assert!(judge.containers().unwrap().is_empty());
}

#[test]
fn a_checker_runs_as_nobody_and_can_write_nowhere_but_its_small_tmp() {
    let _one = one_at_a_time();
    let dir = tempfile::tempdir().unwrap();
    let prober = r#"import json, os, sys
marker = sys.stdin.readline().strip()
wrote = []
for path in ["/checker/x", "/answer/answer", "/answer/x", "/etc/x", "/x", "/usr/x", "/home/x"]:
    try:
        open(path, "w").write("x")
        wrote.append(path)
    except OSError:
        pass
open("/tmp/x", "w").write("x")
print(json.dumps({"wrote": len(wrote), "uid": os.getuid(), "answer": len(open("/answer/answer").read())}))
print(marker)
sys.exit(1 if wrote or os.getuid() == 0 else 0)
"#;
    let (image, task) = task_with(dir.path(), prober, RUN);
    let judged = CodeJudge::new().check(&image, &task, "seven..").unwrap();
    assert!(judged.passed, "{judged:?}");
    assert_eq!(judged.named["wrote"], Measure::Number(0.0));
    assert_eq!(judged.named["uid"], Measure::Number(65_534.0));
    // It was given the answer as it stood.
    assert_eq!(judged.named["answer"], Measure::Number(7.0));
    // And the checker's own files are as they were.
    assert_eq!(std::fs::read_dir(&task.checker).unwrap().count(), 1);
}

#[test]
fn the_judge_never_pulls_an_image_that_is_not_here() {
    let _one = one_at_a_time();
    let judge = CodeJudge::new();
    let set = sums();
    let absent = format!("python@sha256:{}", "0".repeat(64));
    let refused = judge
        .check(&absent, set.task("sums/add").unwrap(), ADD)
        .unwrap_err();
    assert!(
        matches!(&refused, JudgeError::ImageMissing(image) if *image == absent),
        "{refused}"
    );
    assert!(judge.has_image(&set.image).is_ok());
    assert!(judge.image_id(&set.image).unwrap().starts_with("sha256:"));
}

#[test]
fn the_judge_scores_a_run_as_the_host_under_its_label_and_once_for_each_outcome() {
    let _one = one_at_a_time();
    let dir = tempfile::tempdir().unwrap();
    // What the model says depends on the task it is put.
    let stub = Stub::start(|request| {
        let asked = request["messages"][1]["content"]
            .as_str()
            .unwrap_or_default();
        if asked.contains("wrong") {
            StubAnswer::text("```python\ndef add(a, b):\n    return a * b\n```")
        } else if asked.contains("unreadable") {
            StubAnswer::text("I think you should add them.")
        } else {
            StubAnswer::text("```python\ndef add(a, b):\n    return a + b\n```")
        }
    });
    let props = SolverProps::new(small(), sampling());
    let kernel = start(dir.path(), &stub, &InFlight::new(1), 0, &props);
    let set = sums();
    let add = set.task("sums/add").unwrap();
    let judge = CodeJudge::new();

    let mut scored = Vec::new();
    for said in ["right", "wrong", "unreadable"] {
        let run = send(
            &kernel,
            SOLVER_NODE,
            &add.name,
            &format!("{} ({said})", add.prompt),
        );
        assert_eq!(ended(&kernel, &run), RunStatus::Succeeded);
        let (score, verdict) = judge
            .score(&kernel, &run, &set.image, add, &outcome(&kernel, &run))
            .unwrap();
        assert_eq!(score.subject, ScoreSubject::Run(run.clone()));
        assert_eq!(
            score.judge,
            Judge::Host {
                label: JUDGE_LABEL.into()
            }
        );
        // The kernel added what the run ran under.
        assert_eq!(score.digests, [kernel.digest()]);
        scored.push((score, verdict));
    }
    let yes_no = |at: usize, name: &str| scored[at].0.measures[name];
    assert_eq!(
        (yes_no(0, USABLE), yes_no(0, PASSED)),
        (Measure::YesNo(true), Measure::YesNo(true))
    );
    assert_eq!(
        (yes_no(1, USABLE), yes_no(1, PASSED)),
        (Measure::YesNo(true), Measure::YesNo(false))
    );
    assert_eq!(
        (yes_no(2, USABLE), yes_no(2, PASSED)),
        (Measure::YesNo(false), Measure::YesNo(false))
    );
    for at in 0..3 {
        assert_eq!(yes_no(at, TIMED_OUT), Measure::YesNo(false));
        assert_eq!(yes_no(at, OUT_OF_MEMORY), Measure::YesNo(false));
    }
    // The checker's own measures are in the score, where a checker ran.
    assert_eq!(scored[0].0.measures["cases_right"], Measure::Number(3.0));
    assert_eq!(scored[1].0.measures["cases_right"], Measure::Number(0.0));
    assert!(scored[2].1.is_none() && !scored[2].0.measures.contains_key("cases"));
    // They are in the store, as the host's.
    assert_eq!(kernel.scores().len(), 3);
    assert_eq!(JUDGE_LABEL, "code-judge/3");
}

#[test]
fn an_answer_that_cannot_be_read_is_scored_without_a_container() {
    let dir = tempfile::tempdir().unwrap();
    let stub = Stub::start(|_| StubAnswer::text("No code from me."));
    let props = SolverProps::new(small(), sampling());
    let kernel = start(dir.path(), &stub, &InFlight::new(1), 0, &props);
    let set = sums();
    let add = set.task("sums/add").unwrap();
    let run = send(&kernel, SOLVER_NODE, &add.name, &add.prompt);
    assert_eq!(ended(&kernel, &run), RunStatus::Succeeded);
    let unusable = outcome(&kernel, &run);
    assert!(matches!(
        unusable,
        Outcome::Unusable {
            why: Why::NoBlock,
            ..
        }
    ));

    // This judge has no container runtime at all. It can still score an
    // answer that was never going to be run.
    let judge = CodeJudge::with_docker("/nonexistent/docker");
    let (score, verdict) = judge
        .score(&kernel, &run, &set.image, add, &unusable)
        .unwrap();
    assert!(verdict.is_none());
    assert_eq!(score.measures[USABLE], Measure::YesNo(false));
    assert_eq!(score.measures[PASSED], Measure::YesNo(false));
    // An answer that would be run is refused by it, and nothing is scored.
    let answer = Outcome::Answer { text: ADD.into() };
    assert!(matches!(
        judge.score(&kernel, &run, &set.image, add, &answer),
        Err(JudgeError::NoRuntime(_))
    ));
    assert_eq!(kernel.scores().len(), 1);
}
