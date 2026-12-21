//! The stored samples of a store in a log format, and what reads them.
//!
//! Shared by the tests of the sample and its migration, and by the
//! acceptance test that migrates it.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use graphreact_kernel::{
    is_timer, read_model, skew_clock_for_tests, ActivationCtx, ChangeAsk, Changeset, Component,
    Components, Contract, HandlerError, HostHold, Incoming, Model, ScheduleSpec, Structure,
};
use graphreact_persistence::{
    migrate_together, EffectAdapterRegistry, Judge, Measure, RunId, RunStatus, RuntimeRecordV1,
    ScoreSubject, FORMAT_VERSION, HOLD_EXPIRED, MIGRATES_FROM,
};
use serde_json::{json, Map, Value};

use super::tellers::{answers, n_to_total, teller};
use super::{crew_floor, crew_with, note, with_caller, Desk, Flaky, Gate};

/// Ten years, in milliseconds: long enough that nothing set for it comes
/// due while anyone is looking.
pub const TEN_YEARS_MS: u64 = 10 * 365 * 24 * 60 * 60 * 1_000;

/// The stored sample of the log format before this one.
pub fn sample_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("tests/samples/log-format-{MIGRATES_FROM}"))
}

/// Where a sample of the present format is written, for the next change
/// of format to migrate.
pub fn next_sample_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("tests/samples/log-format-{FORMAT_VERSION}"))
}

/// The crew and a caller, and three components of the sample's own: a
/// keeper that holds what it is given, a founder that asks for a node of
/// its own, and a marker, a judge that scores the run it is sent.
///
/// And, for the sample of format 8 and those after it, a teller at two
/// versions with a converter from the first to the second. The sample of
/// format 7 has no teller, and reads the same with these registered.
pub fn components() -> Components {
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
        .register(
            "Teller",
            teller(
                "1",
                Contract::new()
                    .accepts_external(["count", "legacy"])
                    .accepts(answers()),
                "v1",
                "n",
                true,
            ),
        )
        .register(
            "Teller",
            teller(
                "2",
                Contract::new()
                    .accepts_external(["count"])
                    .accepts(answers()),
                "v2",
                "total",
                false,
            ),
        )
        .with_converter("Teller", "1", "2", n_to_total)
}

pub fn registry() -> EffectAdapterRegistry {
    let mut registry = EffectAdapterRegistry::default();
    registry.register("desk", Arc::new(Desk::default()));
    registry.register("flaky", Arc::new(Flaky::default()));
    registry
}

/// The crew's floor, a caller, a clockwork (a mender the lead funds,
/// with one seat, that is sent a job every second), a keeper with two
/// seats, a founder with a budget of three, and a marker.
pub fn floor() -> Structure {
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
pub fn facts(model: &Model) -> Value {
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
pub fn kinds(log: &[RuntimeRecordV1]) -> Map<String, Value> {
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

/// What is written beside a stored store: how many records it has, of
/// which kinds, and the state they come to.
pub fn written_beside(store: &Path) -> Value {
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

/// What was written beside the sample when it was made.
pub fn expected() -> Value {
    expected_in(&sample_dir())
}

/// What was written beside a sample when it was made.
pub fn expected_in(sample: &Path) -> Value {
    let path = sample.join("expected.json");
    serde_json::from_str(&std::fs::read_to_string(&path).unwrap_or_else(|error| {
        panic!("{}: {error}", path.display());
    }))
    .unwrap()
}

/// How a store is laid out on disk: the segments of its log that are
/// live and those that are archived, each by its first record, and its
/// snapshots by how many records each holds.
pub fn layout(store: &Path) -> Value {
    let reader = graphreact_persistence::StoreReader::open(store).unwrap();
    let segments = reader.segments().unwrap();
    let firsts = |archived: bool| -> Vec<u64> {
        segments
            .iter()
            .filter(|segment| segment.archived == archived)
            .map(|segment| segment.first_sequence)
            .collect()
    };
    let snapshots: Vec<u64> = graphreact_kernel::list_snapshots(store)
        .unwrap()
        .iter()
        .map(|snapshot| snapshot.position)
        .collect();
    json!({
        "live_segments": firsts(false),
        "archived_segments": firsts(true),
        "snapshots": snapshots,
    })
}

/// The sample, migrated by copy to the present format: both stores,
/// side by side, in a place of their own.
pub fn copy_of_the_sample() -> tempfile::TempDir {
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

/// Puts the clock right again, whatever becomes of the test. The clock
/// a kernel reads is one for the whole process, so a test that sets it
/// has it to itself: this holds it.
pub struct ClockPutRight {
    _alone: std::sync::RwLockWriteGuard<'static, ()>,
}

/// Who may read the clock as what. A test that sets the clock holds
/// this alone. A test that runs a kernel by the true time, in a test
/// binary where another test sets the clock, holds it with the others
/// like it: see [`by_the_true_time`].
static CLOCK: std::sync::RwLock<()> = std::sync::RwLock::new(());

/// Keep the clock true for as long as this is held.
///
/// A test of a sample sets the clock back to the sample's own time, for
/// every kernel in the process, and puts it right when it ends. A
/// kernel of another test that has a call out at either moment sees the
/// call's deadline pass by hours in an instant, and the call time out.
/// So every test that runs a kernel in the same binary as such a test
/// holds this while it does, and the test that sets the clock waits for
/// them. Tests that hold this run alongside each other as before.
pub fn by_the_true_time() -> std::sync::RwLockReadGuard<'static, ()> {
    CLOCK
        .read()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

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
pub fn at_the_samples_own_time() -> ClockPutRight {
    at_the_time_of(&expected())
}

/// The same, for any sample, by what was written beside it.
pub fn at_the_time_of(expected: &Value) -> ClockPutRight {
    let alone = CLOCK
        .write()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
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
    ClockPutRight { _alone: alone }
}
