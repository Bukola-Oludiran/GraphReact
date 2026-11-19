//! The acceptance test for the slice, from the reviewer walkthrough.
//!
//! In one process: while a builder is mid-activation and other nodes keep
//! working, a reviewer is added between builder and shipper as one new
//! version; a slow node does not block the others; the change is reverted
//! as a further version. That process is then killed outright, and a new
//! one recovers on the right version without running finished effects
//! again.
//!
//! The first process is a child of the test, so the kill is a real one:
//! no destructors, no flushes, an effect left in flight.

mod support;

use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use graphreact_kernel::{Components, Kernel, KernelConfig, Submission};
use graphreact_persistence::{
    DurableEffectAdapter, EffectAdapterRegistry, EffectId, EffectReport, ReplayPolicy,
    ReportFuture, RunId, RunStatus, RuntimeRecordV1,
};
use serde_json::{json, Value};
use support::{counter, insert_reviewer, shipped, shop, shop_floor, Gate, PATIENCE};

const MODE_ENV: &str = "GRX_KERNEL_ACCEPTANCE_MODE";
const ROOT_ENV: &str = "GRX_KERNEL_ACCEPTANCE_ROOT";

/// An adapter whose side effects outlive the process: every call appends a
/// line to a file. With `hang_on_slow` it never returns from a
/// `slow-compile`, which leaves that effect in flight when the process dies.
#[derive(Debug)]
struct FileAdapter {
    calls: PathBuf,
    hang_on_slow: bool,
}

impl DurableEffectAdapter for FileAdapter {
    fn replay_policy(&self) -> ReplayPolicy {
        ReplayPolicy::Idempotent
    }

    fn execute<'a>(
        &'a self,
        effect_id: &'a EffectId,
        operation: &'a str,
        input: &'a Value,
    ) -> ReportFuture<'a> {
        Box::pin(async move {
            let mut file = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(&self.calls)
                .unwrap();
            writeln!(file, "{effect_id} {operation}").unwrap();
            file.sync_all().unwrap();
            if self.hang_on_slow && operation == "slow-compile" {
                std::future::pending::<()>().await;
            }
            EffectReport::ok(input.clone())
        })
    }
}

/// Every call any process has made, as `(effect id, operation)`.
fn calls(root: &Path) -> Vec<(String, String)> {
    std::fs::read_to_string(root.join("calls.log"))
        .unwrap_or_default()
        .lines()
        .filter_map(|line| line.split_once(' '))
        .map(|(id, operation)| (id.to_owned(), operation.to_owned()))
        .collect()
}

fn adapters(root: &Path, hang_on_slow: bool) -> EffectAdapterRegistry {
    let mut registry = EffectAdapterRegistry::default();
    registry.register(
        "tool",
        Arc::new(FileAdapter {
            calls: root.join("calls.log"),
            hang_on_slow,
        }),
    );
    registry
}

fn config(root: &Path) -> KernelConfig {
    KernelConfig::new(root.join("store"))
}

/// The first process. Runs the walkthrough up to `mode`, writes what it
/// saw to `ready.json`, and then waits to be killed.
#[test]
#[ignore = "child process; started by the acceptance tests"]
fn acceptance_worker() {
    let (Ok(mode), Ok(root)) = (std::env::var(MODE_ENV), std::env::var(ROOT_ENV)) else {
        return;
    };
    let root = PathBuf::from(root);
    let builder_gate = Gate::default();
    let reviewer_gate = Gate::default();
    reviewer_gate.open();
    let components = shop(builder_gate.clone(), reviewer_gate);
    let kernel = Kernel::create(
        &config(&root),
        components.clone(),
        adapters(&root, true),
        shop_floor(&components),
    )
    .unwrap();
    let first_digest = kernel.digest();

    // A builder is mid-activation.
    let run_one = kernel.send("builder", "brief", json!({"n": 1})).unwrap();
    assert!(builder_gate.wait_entered(1));
    assert!(kernel.is_running("builder"));

    // A reviewer is submitted as one change. The door waits for the builder.
    let door = kernel.door();
    let change = Submission::new(insert_reviewer(&components), "acceptance", "add a reviewer");
    let (sender, pending) = mpsc::channel();
    std::thread::spawn(move || {
        let _ = sender.send(door.submit(change));
    });

    // The slow builder does not block the other nodes.
    for _ in 0..20 {
        kernel.send("ticker", "tick", Value::Null).unwrap();
    }
    assert!(kernel.wait_until(PATIENCE, |model| {
        model.node_state("ticker").get("ticks") == Some(&json!(20))
    }));
    assert!(pending.recv_timeout(Duration::from_millis(100)).is_err());
    assert!(kernel.is_running("builder"));
    assert_eq!(kernel.version(), 1);

    // The builder finishes; the change commits as version 2.
    builder_gate.open();
    let added = pending.recv_timeout(PATIENCE).unwrap().unwrap();
    assert_eq!(added.version, 2);

    let run_two = kernel.send("builder", "brief", json!({"n": 2})).unwrap();
    assert!(kernel.wait_idle(PATIENCE));
    assert_eq!(
        shipped(&kernel),
        vec![
            json!({"from": "builder", "reviewed": false}),
            json!({"from": "reviewer", "reviewed": true}),
        ]
    );

    if mode == "killed-at-version-3" {
        // The change is reverted as a further version.
        let reverted = kernel
            .door()
            .revert(2, "acceptance", "take the reviewer out")
            .unwrap();
        assert_eq!(reverted.version, 3);
        assert_eq!(reverted.digest, first_digest);
    }

    // One more brief, whose build never returns in this process.
    let run_three = kernel
        .send(
            "builder",
            "brief",
            json!({"n": 3, "operation": "slow-compile"}),
        )
        .unwrap();
    assert!(support::eventually(|| calls(&root).len() == 3));
    assert_eq!(
        kernel.run_status(&run_three),
        Some(RunStatus::WaitingEffect)
    );

    let ready = json!({
        "version": kernel.version(),
        "digest": kernel.digest().hex(),
        "first_digest": first_digest.hex(),
        "runs": [run_one.as_str(), run_two.as_str(), run_three.as_str()],
    });
    std::fs::write(root.join("ready.tmp"), ready.to_string()).unwrap();
    std::fs::rename(root.join("ready.tmp"), root.join("ready.json")).unwrap();
    loop {
        std::thread::park();
    }
}

/// Run the first process until it reports ready, then kill it.
fn run_and_kill(mode: &str, root: &Path) -> Value {
    let stderr = std::fs::File::create(root.join("child-stderr.log")).unwrap();
    let mut child = Command::new(std::env::current_exe().unwrap())
        .args(["--ignored", "--exact", "acceptance_worker", "--nocapture"])
        .env(MODE_ENV, mode)
        .env(ROOT_ENV, root)
        .stdout(Stdio::null())
        .stderr(stderr)
        .spawn()
        .unwrap();
    let deadline = Instant::now() + Duration::from_secs(60);
    let ready = root.join("ready.json");
    while !ready.exists() {
        if let Some(status) = child.try_wait().unwrap() {
            panic!(
                "the first process exited ({status}) before it was ready:\n{}",
                std::fs::read_to_string(root.join("child-stderr.log")).unwrap_or_default()
            );
        }
        assert!(
            Instant::now() < deadline,
            "the first process did not become ready"
        );
        std::thread::sleep(Duration::from_millis(20));
    }
    child.kill().unwrap();
    let status = child.wait().unwrap();
    assert!(!status.success(), "the first process must die by the kill");
    serde_json::from_str(&std::fs::read_to_string(ready).unwrap()).unwrap()
}

fn recover(root: &Path) -> (Kernel, Components) {
    let gate = Gate::default();
    gate.open();
    let components = shop(gate.clone(), gate);
    let kernel = Kernel::recover(&config(root), components.clone(), adapters(root, false)).unwrap();
    (kernel, components)
}

fn count(log: &[RuntimeRecordV1], wanted: fn(&RuntimeRecordV1) -> bool) -> usize {
    log.iter().filter(|record| wanted(record)).count()
}

fn runs(ready: &Value) -> Vec<RunId> {
    ready["runs"]
        .as_array()
        .unwrap()
        .iter()
        .map(|id| RunId::parse(id.as_str().unwrap()).unwrap())
        .collect()
}

#[test]
fn reviewer_added_mid_activation_then_reverted_then_killed_recovers_on_version_3() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let ready = run_and_kill("killed-at-version-3", root);
    assert_eq!(ready["version"], json!(3));

    // What the dead process left behind: three effects called once each,
    // the third still in flight.
    let before = calls(root);
    assert_eq!(
        before.iter().map(|(_, op)| op.as_str()).collect::<Vec<_>>(),
        vec!["compile", "compile", "slow-compile"]
    );
    let interrupted = before[2].0.clone();

    let (kernel, components) = recover(root);

    // The right version: 3, which is the first structure again.
    assert_eq!(kernel.version(), 3);
    assert_eq!(kernel.digest().hex(), ready["digest"].as_str().unwrap());
    assert_eq!(
        kernel.digest().hex(),
        ready["first_digest"].as_str().unwrap()
    );
    assert_eq!(*kernel.structure(), shop_floor(&components));
    assert!(!kernel.structure().nodes.contains_key("reviewer"));
    assert_eq!(
        kernel
            .history()
            .iter()
            .map(|entry| (entry.version, entry.reverts))
            .collect::<Vec<_>>(),
        vec![(1, None), (2, None), (3, Some(2))]
    );

    // State is back, and the interrupted work carries on to the end under
    // version 3: straight from builder to shipper.
    assert_eq!(counter(&kernel, "ticker", "ticks"), 20);
    assert!(kernel.wait_idle(PATIENCE));
    assert_eq!(
        shipped(&kernel),
        vec![
            json!({"from": "builder", "reviewed": false}),
            json!({"from": "reviewer", "reviewed": true}),
            json!({"from": "builder", "reviewed": false}),
        ]
    );
    for run in runs(&ready) {
        assert_eq!(kernel.run_status(&run), Some(RunStatus::Succeeded));
    }

    // Finished effects were not run again. The interrupted one was, once,
    // under the same effect id.
    let after = calls(root);
    assert_eq!(after.len(), 4, "{after:#?}");
    assert_eq!(after[..3], before[..]);
    assert_eq!(after[3], (interrupted.clone(), "slow-compile".to_owned()));
    for (finished, _) in &before[..2] {
        assert_eq!(after.iter().filter(|(id, _)| id == finished).count(), 1);
    }
    let log = kernel.log().unwrap();
    assert_eq!(
        count(&log, |record| matches!(
            record,
            RuntimeRecordV1::EffectDispatched { .. }
        )),
        4,
        "every invocation is recorded, so the interrupted effect has two dispatch records"
    );
    assert_eq!(
        count(&log, |record| matches!(
            record,
            RuntimeRecordV1::EffectCompleted { .. }
        )),
        3
    );
    assert_eq!(
        count(&log, |record| matches!(
            record,
            RuntimeRecordV1::StructureChanged(_)
        )),
        2
    );

    // New work runs under the recovered version.
    kernel.send("builder", "brief", json!({"n": 4})).unwrap();
    assert!(kernel.wait_idle(PATIENCE));
    assert_eq!(
        shipped(&kernel).last(),
        Some(&json!({"from": "builder", "reviewed": false}))
    );
    assert_eq!(calls(root).len(), 5);

    // A clean stop and a second recovery changes nothing and reruns nothing.
    let records = kernel.log().unwrap().len();
    kernel.shutdown();
    let (again, _) = recover(root);
    assert!(again.wait_idle(PATIENCE));
    assert_eq!(again.version(), 3);
    assert_eq!(shipped(&again).len(), 4);
    assert_eq!(calls(root).len(), 5);
    assert_eq!(again.log().unwrap().len(), records);
}

#[test]
fn killed_before_the_revert_recovers_on_version_2_with_the_reviewer_in_place() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let ready = run_and_kill("killed-at-version-2", root);
    assert_eq!(ready["version"], json!(2));
    let before = calls(root);
    assert_eq!(before.len(), 3);

    let (kernel, _) = recover(root);
    assert_eq!(kernel.version(), 2);
    assert_eq!(kernel.digest().hex(), ready["digest"].as_str().unwrap());
    assert_ne!(
        kernel.digest().hex(),
        ready["first_digest"].as_str().unwrap()
    );
    assert!(kernel.structure().nodes.contains_key("reviewer"));
    assert_eq!(counter(&kernel, "reviewer", "reviewed"), 1);

    // The interrupted brief finishes under version 2: through the reviewer.
    assert!(kernel.wait_idle(PATIENCE));
    assert_eq!(
        shipped(&kernel),
        vec![
            json!({"from": "builder", "reviewed": false}),
            json!({"from": "reviewer", "reviewed": true}),
            json!({"from": "reviewer", "reviewed": true}),
        ]
    );
    assert_eq!(counter(&kernel, "reviewer", "reviewed"), 2);
    for run in runs(&ready) {
        assert_eq!(kernel.run_status(&run), Some(RunStatus::Succeeded));
    }
    let after = calls(root);
    assert_eq!(after.len(), 4);
    assert_eq!(after[3].0, before[2].0, "same effect id on the second call");

    // The revert still works after recovery, from the inverse in the log.
    let reverted = kernel
        .door()
        .revert(2, "acceptance", "take the reviewer out")
        .unwrap();
    assert_eq!(reverted.version, 3);
    assert_eq!(
        reverted.digest.hex(),
        ready["first_digest"].as_str().unwrap()
    );
}
