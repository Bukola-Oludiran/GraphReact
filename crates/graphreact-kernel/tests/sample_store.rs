//! Stored samples of stores in a log format, and their migration.
//!
//! From the seventh slice on, every change of the log or bundle format
//! ships with a migration, and with a stored sample of the format it
//! replaces to test the migration against.
//!
//! The first sample is of log format 7: two stores written by the
//! kernel as it stood at the end of the sixth slice, a store and a
//! branch of it, kept under `tests/samples/log-format-7` as `parent` and
//! `branch`, with what each held written beside them in `expected.json`.
//! This code no longer reads that format. The tests here migrate the
//! sample by copy and read the copies: they are the tests of the
//! migration from 7 to 8.
//!
//! A sample is never opened where it lies, and is never written again.

mod support;

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use graphreact_kernel::{
    is_timer, read_model, skew_clock_for_tests, ActivationCtx, Branch, BranchPlan, ChangeAsk,
    Changeset, Component, Components, Contract, HandlerError, HostHold, Incoming, Kernel,
    KernelConfig, Model, ScheduleSpec, Structure, Submission,
};
use graphreact_persistence::{
    migrate_together, store_format, EffectAdapterRegistry, Judge, Measure, RunId, RunStatus,
    RuntimeRecordV1, ScoreSubject, FORMAT_VERSION, HOLD_EXPIRED, MIGRATES_FROM,
};
use serde_json::{json, Map, Value};
use support::{
    crew_floor, crew_with, eventually, everything_in, note, noted, with_caller, Desk, Flaky, Gate,
    PATIENCE,
};

/// Ten years, in milliseconds: long enough that nothing set for it comes
/// due while anyone is looking.
const TEN_YEARS_MS: u64 = 10 * 365 * 24 * 60 * 60 * 1_000;

/// The stored sample of the log format before this one.
fn sample_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("tests/samples/log-format-{MIGRATES_FROM}"))
}

/// Where a sample of the present format is written, for the next change
/// of format to migrate.
fn next_sample_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("tests/samples/log-format-{FORMAT_VERSION}"))
}

/// The crew and a caller, and three components of the sample's own: a
/// keeper that holds what it is given, a founder that asks for a node of
/// its own, and a marker, a judge that scores the run it is sent.
fn components() -> Components {
    let open = Gate::default();
    open.open();
    with_caller(crew_with(&open))
        .with(
            "Keeper",
            Contract::new()
                .accepts_external(["part"])
                .accepts([HOLD_EXPIRED]),
            |ctx: &mut ActivationCtx<'_>, message: &Incoming| -> Result<(), HandlerError> {
                if message.message_type == "part" {
                    let hold_ms = message.payload["hold_ms"].as_u64().unwrap_or(TEN_YEARS_MS);
                    ctx.hold_for(Duration::from_millis(hold_ms));
                    note(ctx, "kept", message.payload["name"].clone());
                } else {
                    note(ctx, "ran out", message.payload["after_ms"].clone());
                }
                Ok(())
            },
        )
        .with(
            "Founder",
            Contract::new()
                .accepts_external(["found"])
                .accepts(["founded", "not.founded"]),
            |ctx: &mut ActivationCtx<'_>, message: &Incoming| -> Result<(), HandlerError> {
                if message.message_type == "found" {
                    let annex = components().node("annex", "Mender").unwrap();
                    ctx.request_change(ChangeAsk {
                        changeset: Changeset::new().add_node(annex),
                        reason: "an annex of the founder's own".into(),
                        committed_type: "founded".into(),
                        refused_type: "not.founded".into(),
                    })?;
                } else {
                    note(ctx, "outcomes", json!(message.message_type));
                }
                Ok(())
            },
        )
        .register(
            "Marker",
            Component::new(
                Contract::new().accepts_external(["mark"]),
                |ctx: &mut ActivationCtx<'_>, message: &Incoming| -> Result<(), HandlerError> {
                    let run = RunId::parse(message.payload["run"].as_str().unwrap_or_default())?;
                    ctx.score(
                        ScoreSubject::Run(run),
                        [
                            ("quality", Measure::Number(0.75)),
                            ("good", Measure::YesNo(true)),
                        ],
                    )?;
                    Ok(())
                },
            )
            .judge(),
        )
}

fn registry() -> EffectAdapterRegistry {
    let mut registry = EffectAdapterRegistry::default();
    registry.register("desk", Arc::new(Desk::default()));
    registry.register("flaky", Arc::new(Flaky::default()));
    registry
}

/// The crew's floor, a caller, a clockwork (a mender the lead funds,
/// with one seat, that is sent a job every second), a keeper with two
/// seats, a founder with a budget of three, and a marker.
fn floor() -> Structure {
    let components = components();
    crew_floor(2, Some("lead"))
        .with_node(components.node("caller", "Caller").unwrap())
        .with_node(
            components
                .node("clockwork", "Mender")
                .unwrap()
                .funded_by("lead")
                .with_schedule(
                    "beat",
                    ScheduleSpec::every(Duration::from_secs(1), "job", json!({ "name": "beat" })),
                ),
        )
        .with_node(
            components
                .node("keeper", "Keeper")
                .unwrap()
                .with_capacity(2),
        )
        .with_node(
            components
                .node("founder", "Founder")
                .unwrap()
                .with_budget(3),
        )
        .with_node(components.node("marker", "Marker").unwrap())
}

/// What a store holds, as plain facts that do not depend on how this
/// code keeps them: enough to tell whether another reading of the same
/// store, or of a migrated copy of it, came to the same state.
fn facts(model: &Model) -> Value {
    let structure = model.structure();
    let mut nodes = Map::new();
    for (id, spec) in &structure.nodes {
        let seats: Vec<Value> = model
            .seats(id)
            .iter()
            .map(|seat| {
                json!({
                    "item": seat.item.as_str(),
                    "run": seat.run_id.as_str(),
                    "outstanding": seat.outstanding,
                    "held": seat.held,
                })
            })
            .collect();
        let queue: Vec<&str> = model.queue(id).map(|message| message.id.as_str()).collect();
        let mail: Vec<&str> = model
            .mailbox(id)
            .into_iter()
            .flatten()
            .map(|message| message.id.as_str())
            .collect();
        let hold = match model.host_hold(id) {
            HostHold::Open => "open",
            HostHold::Paused => "paused",
            HostHold::Draining => "draining",
        };
        let suspended = model.suspension(id).map(|suspension| {
            json!({
                "since_ms": suspension.since_ms,
                "failures": suspension.failures,
                "told": suspension.told,
            })
        });
        let meter = model.meter(id).map(|meter| {
            json!({
                "activations": meter.activations,
                "failed_activations": meter.failed_activations,
                "effect_dispatches": meter.effect_dispatches,
                "failed_attempts": meter.failed_attempts,
                "counters": meter.counters,
            })
        });
        nodes.insert(
            id.clone(),
            json!({
                "component": spec.component,
                "version": spec.version,
                "funder": spec.funder,
                "capacity": spec.capacity,
                "queue_limit": spec.queue_limit,
                "schedules": spec.schedules.keys().collect::<Vec<_>>(),
                "seats": seats,
                "queue": queue,
                "mail": mail,
                "host_hold": hold,
                "suspended": suspended,
                "failures_in_a_row": model.failures_in_a_row(id),
                "state": model.node_state(id),
                "meter": meter,
            }),
        );
    }
    let waiting: Vec<Value> = model
        .waiting_sends()
        .map(|sent| {
            json!({
                "message": sent.message.id.as_str(),
                "from": sent.message.from,
                "to": sent.message.to,
                "since_ms": sent.since_ms,
                "wait_ms": sent.wait_ms,
            })
        })
        .collect();
    let effects: Vec<Value> = model
        .pending_effects()
        .iter()
        .map(|(id, pending)| {
            json!({
                "id": id.as_str(),
                "node": pending.intent.node_id,
                "timer": is_timer(&pending.intent),
                "dispatched": pending.dispatched,
                "attempt": pending.attempt,
                "max_attempts": pending.intent.max_attempts,
                "retry_at_ms": pending.retry_at_ms,
                "due_at_ms": pending.due_at_ms,
            })
        })
        .collect();
    let letters: Vec<Value> = model
        .dead_letters()
        .iter()
        .map(|letter| {
            json!({
                "message": letter.message_id.as_str(),
                "run": letter.run_id.as_str(),
                "node": letter.node_id,
                "reason": letter.reason,
                "sent_again_as": model
                    .resent(&letter.message_id)
                    .iter()
                    .map(graphreact_persistence::RunId::as_str)
                    .collect::<Vec<_>>(),
            })
        })
        .collect();
    let runs: Vec<Value> = model
        .known_runs()
        .iter()
        .map(|run| {
            json!({
                "run": run.as_str(),
                "status": format!("{:?}", model.run_status(run).unwrap_or(RunStatus::Queued)),
                "steps": model.run_steps(run).map(|steps| steps.steps),
            })
        })
        .collect();
    let schedules: Map<String, Value> = model
        .schedule_states()
        .iter()
        .map(|((node, name), state)| {
            (
                format!("{node}/{name}"),
                json!({ "anchor_ms": state.anchor_ms, "last_slot": state.last_slot }),
            )
        })
        .collect();
    let scores: Vec<Value> = model
        .scores()
        .iter()
        .map(|score| {
            let judge = match &score.judge {
                Judge::Node {
                    node_id,
                    component,
                    version,
                } => format!("node {node_id}, {component} {version}"),
                Judge::Host { label } => format!("host, {label}"),
            };
            json!({
                "subject": score.subject.to_string(),
                "judge": judge,
                "measures": score.measures.iter().map(|(name, measure)| {
                    (name.clone(), json!(measure.as_number()))
                }).collect::<Map<String, Value>>(),
                "ran_under": score.digests.iter().map(graphreact_persistence::DeploymentDigest::hex).collect::<Vec<_>>(),
            })
        })
        .collect();
    let history: Vec<Value> = model
        .history()
        .iter()
        .map(|entry| {
            json!({
                "version": entry.version,
                "digest": entry.digest.hex(),
                "author": entry.author,
                "reason": entry.reason,
                "asked_in": entry.asked_in.as_ref().map(graphreact_persistence::MessageId::as_str),
            })
        })
        .collect();
    let origin = model.origin().map(|origin| {
        json!({
            "parent": origin.parent.as_str(),
            "position": origin.position,
            "label": origin.label,
            "chosen": origin.chosen.iter().map(RunId::as_str).collect::<Vec<_>>(),
            "reuse": origin.settings.reuse,
            "follow": origin.settings.follow,
        })
    });
    json!({
        "version": model.version(),
        "digest": model.digest().hex(),
        "versions": model.history().len(),
        "history": history,
        "as_of_ms": model.now_ms(),
        "balances": model.balances(),
        "nodes": nodes,
        "waiting_sends": waiting,
        "pending_effects": effects,
        "dead_letters": letters,
        "runs": runs,
        "schedules": schedules,
        "scores": scores,
        "refused_scores": model.refused_scores().len(),
        "pending_requests": model.pending_requests().len(),
        "origin": origin,
        "host_changed_since_origin": model.host_changed_since_origin(),
        "replay_interruptions": model.replay_interruptions().len(),
    })
}

/// How many records of each kind a log holds, by the kind's name.
fn kinds(log: &[RuntimeRecordV1]) -> Map<String, Value> {
    let mut counts = std::collections::BTreeMap::<String, u64>::new();
    for record in log {
        let debug = format!("{record:?}");
        let name = debug
            .split(|c: char| !c.is_alphanumeric())
            .next()
            .unwrap_or_default()
            .to_owned();
        *counts.entry(name).or_default() += 1;
    }
    counts
        .into_iter()
        .map(|(name, count)| (name, json!(count)))
        .collect()
}

fn ended(kernel: &Kernel, run: &graphreact_persistence::RunId) -> Option<RunStatus> {
    assert!(kernel.wait_until(PATIENCE, |model| {
        model.run_status(run).is_some_and(RunStatus::is_terminal)
    }));
    kernel.run_status(run)
}

/// Wait until the kernel has written nothing for a while. A store with a
/// timer armed and a send waiting is never idle, so this is how a test
/// tells that nothing more is on its way.
fn settled(kernel: &Kernel) -> usize {
    let mut records = kernel.log().unwrap().len();
    loop {
        std::thread::sleep(Duration::from_millis(400));
        let now = kernel.log().unwrap().len();
        if now == records {
            return records;
        }
        records = now;
    }
}

/// Copy a store's segments and bundles, and nothing else of it. The
/// lock file and the empty directories a store also has are made again
/// when it is opened.
fn keep(store: &Path, target: &Path) {
    for part in ["segments", "bundles"] {
        std::fs::create_dir_all(target.join(part)).unwrap();
        for entry in std::fs::read_dir(store.join(part)).unwrap() {
            let path = entry.unwrap().path();
            std::fs::copy(&path, target.join(part).join(path.file_name().unwrap())).unwrap();
        }
    }
}

/// What is written beside a stored store: how many records it has, of
/// which kinds, and the state they come to.
fn written_beside(store: &Path) -> Value {
    let log = graphreact_persistence::StoreReader::open(store)
        .unwrap()
        .read_log()
        .unwrap();
    json!({
        "records": log.records.len(),
        "record_kinds": kinds(&log.records),
        "state": facts(&read_model(store).unwrap()),
    })
}

/// Write the sample. This is run by hand, once, when the format is
/// settled:
///
/// ```text
/// GRX_WRITE_SAMPLE=1 cargo test -p graphreact-kernel --test sample_store \
///     -- --ignored --exact write_the_sample
/// ```
///
/// It refuses to write over a sample that is already there.
#[test]
#[ignore = "writes the stored sample of this log format; run by hand, once"]
#[allow(clippy::too_many_lines)]
fn write_the_sample() {
    if std::env::var("GRX_WRITE_SAMPLE").is_err() {
        return;
    }
    let target = next_sample_dir();
    assert!(
        !target.join("expected.json").exists(),
        "{} already holds a sample; a stored sample is written once and then left alone",
        target.display()
    );
    let dir = tempfile::tempdir().unwrap();
    let parent_root = dir.path().join("parent");
    let kernel = Kernel::create(
        &KernelConfig::new(&parent_root),
        components(),
        registry(),
        floor(),
    )
    .unwrap();
    let send = |node: &str, message_type: &str, payload: Value| {
        kernel.send(node, message_type, payload).unwrap()
    };
    let policy = |on_suspension: &str| {
        let run = send("lead", "policy", json!({ "on_suspension": on_suspension }));
        assert_eq!(ended(&kernel, &run), Some(RunStatus::Succeeded));
    };
    let fail_three = || {
        for index in 0..3 {
            let run = send(
                "worker",
                "job",
                json!({ "name": format!("bad-{index}"), "bad": true }),
            );
            assert_eq!(ended(&kernel, &run), Some(RunStatus::Failed));
        }
    };

    // A schedule that has fired once, and a job done.
    assert!(eventually(|| noted(&kernel, "clockwork", "done").len() == 1));
    let good = send("worker", "job", json!({ "name": "done before" }));
    assert_eq!(ended(&kernel, &good), Some(RunStatus::Succeeded));

    // The run the branch is taken for: a call that fails once and then
    // succeeds. Everything before it is what the branch copies.
    let replayed = send(
        "caller",
        "call",
        json!({ "name": "twice", "fail": 1, "attempts": 2, "wait_ms": 20 }),
    );
    assert_eq!(ended(&kernel, &replayed), Some(RunStatus::Succeeded));
    // Two scores of that run: the host's, and a judge node's.
    kernel
        .score(
            ScoreSubject::Run(replayed.clone()),
            "sample",
            [("good", Measure::YesNo(true))],
        )
        .unwrap();
    let marked = send("marker", "mark", json!({ "run": replayed.as_str() }));
    assert_eq!(ended(&kernel, &marked), Some(RunStatus::Succeeded));

    // The schedule is changed, which makes a second version of the
    // structure.
    kernel
        .door()
        .submit(Submission::new(
            Changeset::new().set_schedule(
                "clockwork",
                "beat",
                ScheduleSpec::every(
                    Duration::from_secs(60 * 60),
                    "job",
                    json!({ "name": "beat" }),
                ),
            ),
            "sample",
            "hourly from here on",
        ))
        .unwrap();
    // A change a node asked for, which makes a third: the founder asks
    // for an annex and pays for it. It asks again, and is refused: there
    // is an annex.
    for outcomes in 1..=2 {
        let asked = send("founder", "found", json!({}));
        assert_eq!(ended(&kernel, &asked), Some(RunStatus::Succeeded));
        assert_eq!(noted(&kernel, "founder", "outcomes").len(), outcomes);
    }
    assert_eq!(kernel.version(), 3);

    // A hold that ran out, and a hold that will not for ten years.
    let brief = send("keeper", "part", json!({ "name": "brief", "hold_ms": 200 }));
    assert_eq!(ended(&kernel, &brief), Some(RunStatus::Succeeded));
    send("keeper", "part", json!({ "name": "kept" }));
    assert!(eventually(|| noted(&kernel, "keeper", "kept").len() == 2));

    // A seat taken by an item with a timer that will not fire for ten
    // years, and a job queued behind it.
    send(
        "clockwork",
        "job",
        json!({ "name": "napper", "nap_ms": TEN_YEARS_MS }),
    );
    assert!(eventually(|| noted(&kernel, "clockwork", "done").len() == 2));
    send("clockwork", "job", json!({ "name": "behind the napper" }));

    // A call whose first attempt failed, with the next ten years off.
    send(
        "caller",
        "call",
        json!({ "name": "r", "fail": 1, "attempts": 3, "wait_ms": TEN_YEARS_MS }),
    );
    assert!(eventually(|| kernel
        .log()
        .unwrap()
        .iter()
        .filter(|record| matches!(record, RuntimeRecordV1::EffectAttemptFailed { .. }))
        .count()
        == 2));

    // A suspension with a resume: three failures suspend the worker,
    // its funder is told, and resumes it.
    policy("resume");
    fail_three();
    assert!(kernel.wait_until(PATIENCE, |model| {
        model.suspension("worker").is_none() && model.failures_in_a_row("worker") == 0
    }));
    assert!(eventually(|| noted(&kernel, "lead", "told").len() == 1));
    // And a suspension that stands: three more, and this time the lead
    // is told and does nothing.
    policy("nothing");
    fail_three();
    assert!(eventually(|| noted(&kernel, "lead", "told").len() == 2));
    // One of the set-aside jobs is sent again, and takes the worker's
    // seat. Two more jobs fill its queue, and a job the feeder sends
    // waits to leave the feeder.
    let letter = kernel.dead_letters().remove(0).message_id;
    kernel.resend(&letter).unwrap();
    send("worker", "job", json!({ "name": "queued-1" }));
    send("worker", "job", json!({ "name": "queued-2" }));
    send("feeder", "feed", json!({ "name": "waiting to leave" }));
    assert!(kernel.wait_until(PATIENCE, |model| model.waiting_sends().count() == 1));
    // The feeder is set draining, with that send still in its hand.
    kernel.drain_node("feeder").unwrap();

    // A node the host paused and resumed, and a paused node with a
    // message it has not handled, and a second message whose run was
    // cancelled.
    kernel.pause_node("founder").unwrap();
    kernel.resume_node("founder").unwrap();
    kernel.pause_node("stranger").unwrap();
    send("stranger", "resume", json!({ "node": "nobody" }));
    let dropped = send("stranger", "resume", json!({ "node": "nobody" }));
    kernel.cancel_run(&dropped).unwrap();

    settled(&kernel);
    assert_eq!(kernel.fault(), None);
    kernel.shutdown();

    // A branch of it, taken for the call that failed once: replayed
    // with the caller given more room in its queue, which changes
    // nothing the run does.
    let branch_root = dir.path().join("branch");
    Branch::create(
        &parent_root,
        &branch_root,
        &BranchPlan::new("sample", [replayed.clone()])
            .with_changeset(Changeset::new().set_queue_limit("caller", 7)),
    )
    .unwrap();
    let branch = Branch::open(
        &KernelConfig::new(&branch_root),
        &parent_root,
        components(),
        registry(),
        EffectAdapterRegistry::default(),
    )
    .unwrap();
    branch.replay().unwrap();
    assert!(branch.followed().unwrap().reproduced());
    // The host scores the replayed run on the branch too.
    branch
        .score(
            ScoreSubject::Run(replayed),
            "sample",
            [("good", Measure::YesNo(true))],
        )
        .unwrap();
    settled(&branch);
    assert_eq!(branch.fault(), None);
    branch.shutdown();

    keep(&parent_root, &target.join("parent"));
    keep(&branch_root, &target.join("branch"));
    let expected = json!({
        "log_format": FORMAT_VERSION,
        "parent": written_beside(&target.join("parent")),
        "branch": written_beside(&target.join("branch")),
    });
    std::fs::write(
        target.join("expected.json"),
        serde_json::to_string_pretty(&expected).unwrap() + "\n",
    )
    .unwrap();
}

/// What was written beside the sample when it was made.
fn expected() -> Value {
    let path = sample_dir().join("expected.json");
    serde_json::from_str(&std::fs::read_to_string(&path).unwrap_or_else(|error| {
        panic!("{}: {error}", path.display());
    }))
    .unwrap()
}

/// The sample, migrated by copy to the present format: both stores,
/// side by side, in a place of their own.
fn copy_of_the_sample() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let stores: Vec<(PathBuf, PathBuf)> = ["parent", "branch"]
        .iter()
        .map(|store| (sample_dir().join(store), dir.path().join(store)))
        .collect();
    let reports = migrate_together(&stores).unwrap();
    for report in &reports {
        assert_eq!(
            (report.from_format, report.to_format),
            (MIGRATES_FROM, FORMAT_VERSION)
        );
        assert_eq!(report.torn_bytes, 0);
    }
    // Only a branch has an origin record to hash again.
    assert_eq!(
        (reports[0].origins_rehashed, reports[1].origins_rehashed),
        (0, 1)
    );
    dir
}

#[test]
fn the_stored_sample_migrated_by_copy_holds_what_it_held_when_it_was_written() {
    let expected = expected();
    // The sample is in the format before this one, and this code does
    // not read it where it lies.
    assert_eq!(expected["log_format"], json!(MIGRATES_FROM));
    for store in ["parent", "branch"] {
        assert_eq!(
            store_format(&sample_dir().join(store)).unwrap(),
            Some(MIGRATES_FROM)
        );
        assert!(matches!(
            read_model(sample_dir().join(store)),
            Err(graphreact_kernel::KernelError::Persistence(
                graphreact_persistence::PersistenceError::NeedsMigration { found, .. }
            )) if found == MIGRATES_FROM
        ));
    }
    let untouched = everything_in(&sample_dir());

    // Migrated by copy, each store holds the records it held, of the
    // kinds it held, and they come to the state it was in.
    let copy = copy_of_the_sample();
    for store in ["parent", "branch"] {
        assert_eq!(
            store_format(&copy.path().join(store)).unwrap(),
            Some(FORMAT_VERSION)
        );
        assert_eq!(
            written_beside(&copy.path().join(store)),
            expected[store],
            "{store}"
        );
    }
    // Neither migrating nor reading touched the sample itself.
    assert_eq!(everything_in(&sample_dir()), untouched);
}

#[test]
#[allow(clippy::too_many_lines)]
fn the_stored_sample_holds_what_a_sample_of_this_format_is_meant_to_hold() {
    let copy = copy_of_the_sample();
    let model = read_model(copy.path().join("parent")).unwrap();
    // Mail queued, and seats taken.
    assert_eq!(model.queue("worker").count(), 2);
    assert_eq!(model.queue("clockwork").count(), 1);
    assert_eq!(model.seats("worker").len(), 1);
    assert_eq!(model.seats("clockwork").len(), 1);
    assert_eq!(model.seats("caller").len(), 1);
    // A send waiting to leave.
    assert_eq!(model.waiting_sends().count(), 1);
    assert_eq!(model.seats("feeder").len(), 1);
    // A hold: an item that keeps its seat with nothing outstanding. And
    // one that ran out, of which the keeper was told.
    let kept = model.seats("keeper");
    assert_eq!(kept.len(), 1);
    assert!(kept[0].held && kept[0].outstanding == 0);
    assert_eq!(kept[0].hold.unwrap().for_ms, TEN_YEARS_MS);
    assert_eq!(model.node_state("keeper")["ran out"], json!([200]));
    // A timer, armed, and a call between attempts.
    let effects: Vec<_> = model.pending_effects().values().collect();
    assert_eq!(effects.len(), 2);
    let timer = effects
        .iter()
        .find(|pending| is_timer(&pending.intent))
        .unwrap();
    assert!(timer.dispatched && timer.due_at_ms.is_some());
    let call = effects
        .iter()
        .find(|pending| !is_timer(&pending.intent))
        .unwrap();
    assert_eq!((call.attempt, call.dispatched), (2, false));
    assert!(call.retry_at_ms.is_some());
    // A schedule, changed once, that has fired once.
    let schedule = model.schedule_states()[&("clockwork".to_owned(), "beat".to_owned())];
    assert!(schedule.anchor_ms.is_some());
    assert_eq!(
        model.structure().nodes["clockwork"].schedules["beat"].every_ms,
        60 * 60 * 1_000
    );
    // Three versions: the first, the host's change of the schedule, and
    // a change a node asked for, which names the activation that asked.
    assert_eq!(model.version(), 3);
    let asked = &model.history()[2];
    assert_eq!(asked.author, "node founder");
    assert!(asked.asked_in.is_some());
    assert_eq!(
        model.structure().nodes["annex"].funder.as_deref(),
        Some("founder")
    );
    assert_eq!(
        model.node_state("founder")["outcomes"],
        json!(["founded", "not.founded"])
    );
    // Two scores of one run: the host's, and a judge node's.
    let scores = model.scores();
    assert_eq!(scores.len(), 2);
    assert!(matches!(&scores[0].judge, Judge::Host { label } if label == "sample"));
    assert!(matches!(&scores[1].judge, Judge::Node { node_id, .. } if node_id == "marker"));
    assert_eq!(scores[0].subject, scores[1].subject);
    assert_eq!(scores[1].digests.len(), 1);
    // A paused node, a draining node and a suspended node, and a node
    // that was paused and resumed.
    assert_eq!(model.host_hold("stranger"), HostHold::Paused);
    assert_eq!(model.host_hold("feeder"), HostHold::Draining);
    assert_eq!(model.host_hold("founder"), HostHold::Open);
    let suspension = model.suspension("worker").unwrap();
    assert_eq!((suspension.failures, suspension.told), (3, true));
    // A suspension with a resume: the lead was told twice, and resumed
    // the worker the first time.
    assert_eq!(
        model.node_state("lead")["told"].as_array().unwrap().len(),
        2
    );
    // Set-aside messages, one of them sent again, and a cancelled run.
    assert_eq!(model.dead_letters().len(), 7);
    assert_eq!(model.resent(&model.dead_letters()[0].message_id).len(), 1);
    let cancelled = model
        .known_runs()
        .iter()
        .filter(|run| model.run_status(run) == Some(RunStatus::Cancelled))
        .count();
    assert_eq!(cancelled, 1);
    // Balances: the lead began with five, and has paid for the worker's
    // seat, the clockwork's seat and the clockwork's schedule. The
    // founder began with three and has paid for the annex.
    assert_eq!(model.balance("lead"), Some(2));
    assert_eq!(model.balance("stranger"), Some(5));
    assert_eq!(model.balance("founder"), Some(2));
    assert!(!model.is_branch());

    // The branch, with its parent. It holds the parent's records up to
    // the run it was taken for, the record of where it came from, the
    // change under test, and the run replayed.
    let branch = read_model(copy.path().join("branch")).unwrap();
    let origin = branch.origin().unwrap();
    let parent_log = graphreact_persistence::StoreReader::open(copy.path().join("parent")).unwrap();
    assert_eq!(origin.parent, *parent_log.deployment_id());
    assert!(origin.position > 0, "it copied something");
    assert_eq!(origin.chosen.len(), 1);
    assert_eq!(
        scores[0].subject,
        ScoreSubject::Run(origin.chosen[0].clone())
    );
    assert_eq!(
        branch.run_status(&origin.chosen[0]),
        Some(RunStatus::Succeeded)
    );
    assert!(branch.host_changed_since_origin());
    assert_eq!(branch.structure().nodes["caller"].queue_limit, 7);
    assert_eq!(branch.scores().len(), 1, "the host's, on the branch");
    // The replay on the branch reproduced the recording, and reused
    // both of its attempts.
    let check =
        Branch::check_reproduction(copy.path().join("parent"), copy.path().join("branch")).unwrap();
    assert!(check.reproduced(), "{check}");
    assert_eq!(branch.meter("caller").unwrap().reused_calls, 2);

    // Every kind of record the kernel writes that a store can come to
    // hold is in one or the other.
    let expected = expected();
    for kind in [
        "RunStarted",
        "ActivationCommitted",
        "EffectDispatched",
        "EffectCompleted",
        "EffectAttemptFailed",
        "MessageDeadLettered",
        "StructureChanged",
        "ChangeRefused",
        "ScoreRecorded",
        "HoldExpired",
        "ScheduleFired",
        "SuspensionNoticed",
        "NodeControlled",
        "RunCancelled",
        "MessageResent",
    ] {
        assert!(
            expected["parent"]["record_kinds"][kind]
                .as_u64()
                .unwrap_or(0)
                > 0,
            "no `{kind}` record in the parent"
        );
    }
    for kind in ["BranchStarted", "StructureChanged", "ScoreRecorded"] {
        assert!(
            expected["branch"]["record_kinds"][kind]
                .as_u64()
                .unwrap_or(0)
                > 0,
            "no `{kind}` record in the branch"
        );
    }
}

/// Puts the clock right again, whatever becomes of the test.
struct ClockPutRight;

impl Drop for ClockPutRight {
    fn drop(&mut self) {
        skew_clock_for_tests(0);
    }
}

/// Have every kernel in this process read the clock as a second after
/// the sample's last record. The sample has a schedule and a timer in
/// it, and time with no process running counts toward both: started by
/// the true time, a kernel would fire the schedule for every hour since
/// the sample was written, and in ten years the timer. A test of the
/// sample must come to the same thing whenever it is run.
fn at_the_samples_own_time() -> ClockPutRight {
    let expected = expected();
    let last = ["parent", "branch"]
        .iter()
        .filter_map(|store| expected[*store]["state"]["as_of_ms"].as_u64())
        .max()
        .unwrap();
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_millis();
    let back = i64::try_from(now).unwrap() - i64::try_from(last + 1_000).unwrap();
    skew_clock_for_tests(-back);
    ClockPutRight
}

#[test]
fn a_kernel_starts_on_a_copy_of_the_stored_sample_and_goes_on_from_it() {
    let _clock = at_the_samples_own_time();
    let copy = copy_of_the_sample();
    let parent_root = copy.path().join("parent");
    let before = facts(&read_model(&parent_root).unwrap());
    let kernel =
        Kernel::recover(&KernelConfig::new(&parent_root), components(), registry()).unwrap();
    settled(&kernel);
    assert_eq!(kernel.fault(), None);
    // Starting made no call and settled nothing. It wrote one record,
    // that the store was down, because a send and a hold are waiting on
    // deadlines.
    let log = kernel.log().unwrap();
    assert_eq!(json!(log.len() - 1), expected()["parent"]["records"]);
    assert!(matches!(log.last(), Some(RuntimeRecordV1::Resumed { .. })));
    let mut after = Value::Null;
    kernel.wait_until(Duration::ZERO, |model| {
        after = facts(model);
        true
    });
    for part in [
        "version",
        "digest",
        "history",
        "balances",
        "nodes",
        "waiting_sends",
        "pending_effects",
        "dead_letters",
        "runs",
        "schedules",
        "scores",
    ] {
        assert_eq!(after[part], before[part], "{part}");
    }

    // It goes on from there. The worker is resumed: the job that was
    // sent again fails again, and the two that were queued are done,
    // and the feeder's send gets in and is done.
    kernel.resume_node("worker").unwrap();
    assert!(eventually(|| noted(&kernel, "worker", "done")
        == [
            json!("done before"),
            json!("queued-1"),
            json!("queued-2"),
            json!("waiting to leave")
        ]));
    // The stranger is resumed, and handles the message it had.
    kernel.resume_node("stranger").unwrap();
    assert!(kernel.wait_until(PATIENCE, |model| model
        .mailbox("stranger")
        .is_none_or(std::collections::VecDeque::is_empty)));
    assert_eq!(kernel.fault(), None);
    kernel.shutdown();

    // The branch opens against that parent, which has since been
    // written to: the records the branch copied are still the parent's
    // first. Its replay was finished, so there is nothing for it to do.
    let branch_root = copy.path().join("branch");
    let before = facts(&read_model(&branch_root).unwrap());
    let branch = Branch::open(
        &KernelConfig::new(&branch_root),
        &parent_root,
        components(),
        registry(),
        EffectAdapterRegistry::default(),
    )
    .unwrap();
    settled(&branch);
    assert_eq!(branch.fault(), None);
    assert_eq!(
        json!(branch.log().unwrap().len()),
        expected()["branch"]["records"]
    );
    let mut after = Value::Null;
    branch.wait_until(Duration::ZERO, |model| {
        after = facts(model);
        true
    });
    assert_eq!(after, before);
    // A branch can be taken of the branch, for the run it replayed.
    let chosen = read_model(&branch_root)
        .unwrap()
        .origin()
        .unwrap()
        .chosen
        .clone();
    branch.shutdown();
    Branch::create(
        &branch_root,
        copy.path().join("branch-of-branch"),
        &BranchPlan::new("again", chosen),
    )
    .unwrap();
}
