//! Timers: a node asks the kernel's own clock to answer it after a
//! while. The timer keeps its item's seat and its run open, its firing
//! is a record, and it can be cancelled before it fires.

mod support;

use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use graphreact_kernel::{
    read_model, ActivationCtx, Branch, BranchPlan, Changeset, ClockAtOnce, Components, Contract,
    EdgeSpec, EffectRequest, HandlerError, Incoming, Kernel, KernelConfig, KernelError, Structure,
    Submission, CLOCK,
};
use graphreact_persistence::{
    ActivationFlow, DurableEffectAdapter, EffectAdapterRegistry, EffectId, EffectOutcome,
    EffectReport, EffectSource, ReplayPolicy, ReportFuture, RunId, RunStatus, RuntimeRecordV1,
};
use serde_json::{json, Value};
use support::{
    desk_registry, eventually, note, noted, AnswerOnDrop, Desk, Gate, OpenOnDrop, PATIENCE,
};

/// A node that naps: told to, it sets a timer, and notes when it wakes.
/// It can be told to cancel the timer it last set. A starter also sets a
/// ball going round between itself and a wall, to take its run to its
/// cap while its timer is still to fire.
fn sleepers() -> Components {
    Components::new()
        .with(
            "Sleeper",
            Contract::new()
                .accepts_external([
                    "nap",
                    "nap.at",
                    "nap.two",
                    "ask",
                    "cancel",
                    "cancel.id",
                    "start",
                    "alarm.please",
                    "hog",
                ])
                .accepts(["woke", "ball", "hogged"])
                .emits(["ball"]),
            |ctx: &mut ActivationCtx<'_>, message: &Incoming| -> Result<(), HandlerError> {
                match message.message_type.as_str() {
                    "nap" | "start" => {
                        let ms = message.payload["ms"].as_u64().unwrap_or(0);
                        let key = message.payload["key"].as_str().unwrap_or("wake").to_owned();
                        let timer = ctx.timer_after(key, Duration::from_millis(ms), "woke")?;
                        ctx.set_state("timer", json!(timer.as_str()));
                        note(ctx, "napping", message.payload["name"].clone());
                        if message.message_type == "start" {
                            ctx.emit("ball", json!({}))?;
                        }
                    }
                    "nap.at" => {
                        let at = message.payload["at_ms"].as_u64().unwrap_or(0);
                        ctx.timer_at("wake", at, "woke")?;
                    }
                    "cancel" => {
                        let timer = ctx
                            .state("timer")
                            .and_then(Value::as_str)
                            .unwrap_or_default()
                            .to_owned();
                        ctx.cancel_timer(EffectId::parse(timer.clone())?);
                        if message.payload["twice"] == true {
                            ctx.cancel_timer(EffectId::parse(timer)?);
                        }
                    }
                    // Two timers, and word to cancel the second when
                    // the first fires.
                    "nap.two" => {
                        ctx.timer_after("first", Duration::from_millis(50), "woke")?;
                        let second = ctx.timer_after("second", Duration::from_secs(5), "woke")?;
                        ctx.set_state("cancel_on_wake", json!(second.as_str()));
                    }
                    // An ordinary call, kept where a timer's id is kept.
                    "ask" => {
                        let call = ctx.effect(EffectRequest {
                            key: "ask".into(),
                            adapter: "desk".into(),
                            operation: "ask".into(),
                            input: json!({ "name": message.payload["name"] }),
                            result_type: "woke".into(),
                            error_type: "woke".into(),
                        })?;
                        ctx.set_state("timer", json!(call.as_str()));
                    }
                    "cancel.id" => {
                        let id = message.payload["id"].as_str().unwrap_or_default();
                        ctx.cancel_timer(EffectId::parse(id)?);
                    }
                    "ball" => {
                        ctx.emit("ball", json!({}))?;
                    }
                    // A call that keeps hold of one of the threads the
                    // kernel settles effects on. See `Rude`.
                    "hog" => {
                        ctx.effect(EffectRequest {
                            key: "hog".into(),
                            adapter: "rude".into(),
                            operation: "hog".into(),
                            input: json!({}),
                            result_type: "hogged".into(),
                            error_type: "hogged".into(),
                        })?;
                    }
                    "hogged" => {}
                    "woke" => {
                        note(ctx, "woke", message.payload.clone());
                        let other = ctx
                            .state("cancel_on_wake")
                            .and_then(Value::as_str)
                            .map(str::to_owned);
                        if let Some(other) = other {
                            ctx.cancel_timer(EffectId::parse(other)?);
                            ctx.set_state("cancel_on_wake", Value::Null);
                        }
                    }
                    // Asks to be woken by a type its contract does not take.
                    _ => {
                        let refused = ctx.timer_after("wake", Duration::from_millis(1), "alarm");
                        note(ctx, "refused", json!(refused.is_err()));
                    }
                }
                Ok(())
            },
        )
        .with(
            "Wall",
            Contract::new().accepts(["ball"]).emits(["ball"]),
            |ctx: &mut ActivationCtx<'_>, _: &Incoming| -> Result<(), HandlerError> {
                ctx.emit("ball", json!({}))?;
                Ok(())
            },
        )
}

fn floor(seats: u32) -> Structure {
    let components = sleepers();
    Structure::new()
        .with_node(
            components
                .node("sleeper", "Sleeper")
                .unwrap()
                .with_capacity(seats),
        )
        .with_node(components.node("other", "Sleeper").unwrap())
        .with_node(components.node("wall", "Wall").unwrap())
        .with_edge(EdgeSpec::new("sleeper", "wall", "serve").carrying(["ball"]))
        .with_edge(EdgeSpec::new("wall", "sleeper", "return").carrying(["ball"]))
}

fn start_at(root: &Path, seats: u32) -> Kernel {
    Kernel::create(
        &KernelConfig::new(root),
        sleepers(),
        EffectAdapterRegistry::default(),
        floor(seats),
    )
    .unwrap()
}

fn start(seats: u32) -> (tempfile::TempDir, Kernel) {
    let dir = tempfile::tempdir().unwrap();
    let kernel = start_at(dir.path(), seats);
    (dir, kernel)
}

fn nap(kernel: &Kernel, name: &str, ms: u64) -> RunId {
    kernel
        .send("sleeper", "nap", json!({ "name": name, "ms": ms }))
        .unwrap()
}

fn woke(kernel: &Kernel) -> Vec<Value> {
    noted(kernel, "sleeper", "woke")
}

fn napping(kernel: &Kernel) -> Vec<Value> {
    noted(kernel, "sleeper", "napping")
}

/// What the log says of a run's effects: each dispatch with how it was
/// settled, and each completion with when.
fn dispatches(log: &[RuntimeRecordV1]) -> Vec<EffectSource> {
    log.iter()
        .filter_map(|record| match record {
            RuntimeRecordV1::EffectDispatched { source, .. } => Some(*source),
            _ => None,
        })
        .collect()
}

fn completions(log: &[RuntimeRecordV1]) -> Vec<(EffectOutcome, u64, EffectSource)> {
    log.iter()
        .filter_map(|record| match record {
            RuntimeRecordV1::EffectCompleted {
                outcome,
                completed_at_ms,
                source,
                ..
            } => Some((outcome.clone(), *completed_at_ms, *source)),
            _ => None,
        })
        .collect()
}

/// The stamp of the commit in which a run asked for its timer.
fn asked_at(log: &[RuntimeRecordV1], run: &RunId) -> u64 {
    log.iter()
        .find_map(|record| match record {
            RuntimeRecordV1::ActivationCommitted(commit)
                if commit.run_id == *run && !commit.effect_intents.is_empty() =>
            {
                Some(commit.flow.committed_at_ms)
            }
            _ => None,
        })
        .unwrap()
}

fn flows(kernel: &Kernel, run: &RunId) -> Vec<ActivationFlow> {
    kernel
        .log()
        .unwrap()
        .into_iter()
        .filter_map(|record| match record {
            RuntimeRecordV1::ActivationCommitted(commit) if commit.run_id == *run => {
                Some(commit.flow)
            }
            _ => None,
        })
        .collect()
}

fn seats(kernel: &Kernel) -> usize {
    let mut seats = usize::MAX;
    kernel.wait_until(Duration::ZERO, |model| {
        seats = model.seats("sleeper").len();
        true
    });
    seats
}

fn now_ms() -> u64 {
    u64::try_from(
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_millis(),
    )
    .unwrap()
}

#[test]
fn a_timer_fires_when_it_is_due_and_keeps_its_seat_and_its_run_open_until_then() {
    let (_dir, kernel) = start(1);
    let first = nap(&kernel, "n1", 400);
    let second = nap(&kernel, "n2", 10);
    assert!(eventually(|| napping(&kernel) == [json!("n1")]));
    // The handler returned long ago. Its item keeps the one seat while
    // the timer is out, its run is open, and the next nap is not begun.
    assert!(eventually(|| !kernel.is_running("sleeper")));
    std::thread::sleep(Duration::from_millis(100));
    assert_eq!(kernel.run_status(&first), Some(RunStatus::Waiting));
    assert_eq!(seats(&kernel), 1);
    assert_eq!(napping(&kernel), [json!("n1")]);
    assert_eq!(woke(&kernel), Vec::<Value>::new());

    // It fires, and the node is told with the key it gave and the time
    // the timer was due.
    assert!(kernel.wait_until(PATIENCE, |model| {
        model.run_status(&first) == Some(RunStatus::Succeeded)
    }));
    let log = kernel.log().unwrap();
    let asked = asked_at(&log, &first);
    let told = woke(&kernel).remove(0);
    assert_eq!(told["key"], "wake");
    assert_eq!(told["due_at_ms"], asked + 400);
    // It is recorded as any effect is: one dispatch, when it was asked
    // for, and one completion, when it fired. The delay was counted
    // from the commit that asked.
    let fired = completions(&log).remove(0);
    assert!(matches!(fired.0, EffectOutcome::Succeeded(_)));
    assert_eq!(fired.2, EffectSource::Called);
    assert!(
        fired.1 >= asked + 400,
        "fired {} ms after it was asked for",
        fired.1 - asked
    );
    assert_eq!(dispatches(&log)[0], EffectSource::Called);
    // The dispatch is a step, like the two activations.
    assert_eq!(kernel.run_steps(&first).unwrap().steps, 3);

    // The seat is free, and the next nap is taken.
    assert!(kernel.wait_until(PATIENCE, |model| {
        model.run_status(&second) == Some(RunStatus::Succeeded)
    }));
    assert_eq!(napping(&kernel), [json!("n1"), json!("n2")]);
    assert!(kernel.wait_idle(PATIENCE));
    assert_eq!(dispatches(&kernel.log().unwrap()).len(), 2);
}

#[test]
fn a_cancelled_timer_never_fires_and_its_item_gives_up_its_seat() {
    let (_dir, kernel) = start(2);
    let run = nap(&kernel, "n1", 500);
    assert!(eventually(|| dispatches(&kernel.log().unwrap()).len() == 1));
    assert_eq!(seats(&kernel), 1);
    assert_eq!(kernel.run_status(&run), Some(RunStatus::Waiting));

    // Another activation of the same node cancels it, in another run.
    let cancelling = kernel.send("sleeper", "cancel", json!({})).unwrap();
    assert!(kernel.wait_until(PATIENCE, |model| {
        model.run_status(&cancelling) == Some(RunStatus::Succeeded)
    }));
    // The cancel is in that activation's commit, and it settles the
    // timer: nothing is outstanding on the nap, so its seat is free and
    // its run has ended.
    let flow = flows(&kernel, &cancelling).remove(0);
    assert_eq!(flow.cancelled_timers.len(), 1);
    assert_eq!(flow.refused_cancels, Vec::<EffectId>::new());
    assert_eq!(seats(&kernel), 0);
    assert_eq!(kernel.run_status(&run), Some(RunStatus::Succeeded));
    assert!(kernel.wait_idle(PATIENCE));

    // Well past the time it was due: it never fires.
    std::thread::sleep(Duration::from_millis(700));
    assert_eq!(woke(&kernel), Vec::<Value>::new());
    assert_eq!(completions(&kernel.log().unwrap()).len(), 0);
    assert_eq!(kernel.fault(), None);

    // Cancelling it again finds nothing to cancel, and says so. So does
    // a second cancel of one timer in a single activation.
    let again = kernel.send("sleeper", "cancel", json!({})).unwrap();
    assert!(kernel.wait_until(PATIENCE, |model| {
        model.run_status(&again) == Some(RunStatus::Succeeded)
    }));
    let flow = flows(&kernel, &again).remove(0);
    assert_eq!(flow.cancelled_timers, Vec::<EffectId>::new());
    assert_eq!(flow.refused_cancels.len(), 1);

    nap(&kernel, "n2", 5_000);
    assert!(eventually(|| dispatches(&kernel.log().unwrap()).len() == 2));
    let twice = kernel
        .send("sleeper", "cancel", json!({ "twice": true }))
        .unwrap();
    assert!(kernel.wait_until(PATIENCE, |model| {
        model.run_status(&twice) == Some(RunStatus::Succeeded)
    }));
    let flow = flows(&kernel, &twice).remove(0);
    assert_eq!(flow.cancelled_timers.len(), 1);
    assert_eq!(flow.refused_cancels, flow.cancelled_timers);
    assert!(kernel.wait_idle(PATIENCE));
}

#[test]
fn only_a_timer_and_only_the_nodes_own_can_be_cancelled() {
    let dir = tempfile::tempdir().unwrap();
    let desk = Desk::default();
    let kernel = Kernel::create(
        &KernelConfig::new(dir.path()),
        sleepers(),
        desk_registry(&desk),
        floor(2),
    )
    .unwrap();
    let _guard = AnswerOnDrop(desk.clone());

    // An ordinary call is not a timer. A cancel of it is refused, and
    // its answer comes as it would have.
    let asking = kernel
        .send("sleeper", "ask", json!({ "name": "q1" }))
        .unwrap();
    assert!(desk.wait_asked("q1"));
    let cancelling = kernel.send("sleeper", "cancel", json!({})).unwrap();
    assert!(kernel.wait_until(PATIENCE, |model| {
        model.run_status(&cancelling) == Some(RunStatus::Succeeded)
    }));
    let flow = flows(&kernel, &cancelling).remove(0);
    assert_eq!(flow.cancelled_timers, Vec::<EffectId>::new());
    assert_eq!(flow.refused_cancels.len(), 1);
    assert_eq!(kernel.run_status(&asking), Some(RunStatus::Waiting));
    desk.answer("q1");
    assert!(kernel.wait_until(PATIENCE, |model| {
        model.run_status(&asking) == Some(RunStatus::Succeeded)
    }));
    assert_eq!(woke(&kernel).len(), 1);

    // A timer of another node is not this node's to cancel.
    let run = nap(&kernel, "n1", 400);
    assert!(eventually(|| napping(&kernel) == [json!("n1")]));
    let timer = kernel.state("sleeper", "timer").unwrap();
    let meddling = kernel
        .send("other", "cancel.id", json!({ "id": timer }))
        .unwrap();
    assert!(kernel.wait_until(PATIENCE, |model| {
        model.run_status(&meddling) == Some(RunStatus::Succeeded)
    }));
    let flow = flows(&kernel, &meddling).remove(0);
    assert_eq!(flow.cancelled_timers, Vec::<EffectId>::new());
    assert_eq!(flow.refused_cancels.len(), 1);
    // It fires all the same.
    assert!(kernel.wait_until(PATIENCE, |model| {
        model.run_status(&run) == Some(RunStatus::Succeeded)
    }));
    assert_eq!(woke(&kernel).len(), 2);
    assert_eq!(kernel.fault(), None);
}

#[test]
fn a_timer_cancelled_in_its_own_run_lets_the_run_end_by_that_record() {
    let (_dir, kernel) = start(1);
    // Two timers. When the first fires, the node cancels the second.
    let run = kernel.send("sleeper", "nap.two", json!({})).unwrap();
    assert!(kernel.wait_until(PATIENCE, |model| {
        model.run_status(&run) == Some(RunStatus::Succeeded)
    }));
    assert!(kernel.wait_idle(PATIENCE));
    assert_eq!(woke(&kernel).len(), 1);
    assert_eq!(woke(&kernel)[0]["key"], "first");
    // The commit that cancelled the second timer left the run with
    // nothing to wait for, and says so itself.
    let last = kernel
        .log()
        .unwrap()
        .into_iter()
        .filter_map(|record| match record {
            RuntimeRecordV1::ActivationCommitted(commit) if commit.run_id == run => Some(commit),
            _ => None,
        })
        .next_back()
        .unwrap();
    assert_eq!(last.flow.cancelled_timers.len(), 1);
    assert_eq!(last.resulting_status, RunStatus::Succeeded);
    assert_eq!(seats(&kernel), 0);
}

#[test]
fn a_cancel_that_comes_after_the_firing_is_recorded_as_refused() {
    let (dir, kernel) = start(2);
    let run = nap(&kernel, "n1", 30);
    assert!(kernel.wait_until(PATIENCE, |model| {
        model.run_status(&run) == Some(RunStatus::Succeeded)
    }));
    assert_eq!(woke(&kernel).len(), 1);
    let late = kernel.send("sleeper", "cancel", json!({})).unwrap();
    assert!(kernel.wait_until(PATIENCE, |model| {
        model.run_status(&late) == Some(RunStatus::Succeeded)
    }));
    let flow = flows(&kernel, &late).remove(0);
    assert_eq!(flow.cancelled_timers, Vec::<EffectId>::new());
    assert_eq!(flow.refused_cancels.len(), 1);
    assert_eq!(woke(&kernel).len(), 1);
    // The log reads back the same.
    let model = graphreact_kernel::read_model(dir.path()).unwrap();
    assert!(model.pending_effects().is_empty());
    assert_eq!(model.run_status(&run), Some(RunStatus::Succeeded));
}

#[test]
fn a_timer_for_a_time_fires_then_and_one_for_a_time_past_fires_at_once() {
    let (_dir, kernel) = start(2);
    let then = now_ms() + 300;
    let run = kernel
        .send("sleeper", "nap.at", json!({ "at_ms": then }))
        .unwrap();
    assert!(kernel.wait_until(PATIENCE, |model| {
        model.run_status(&run) == Some(RunStatus::Succeeded)
    }));
    let told = woke(&kernel).remove(0);
    assert_eq!(told["due_at_ms"], then);
    let fired = completions(&kernel.log().unwrap()).remove(0);
    assert!(fired.1 >= then, "fired {} ms early", then - fired.1);

    // A time already past: it fires at once, and says when it was due.
    let past = kernel
        .send("sleeper", "nap.at", json!({ "at_ms": 1_000 }))
        .unwrap();
    assert!(kernel.wait_until(PATIENCE, |model| {
        model.run_status(&past) == Some(RunStatus::Succeeded)
    }));
    assert_eq!(woke(&kernel)[1]["due_at_ms"], 1_000);
}

#[test]
fn a_timer_is_armed_again_after_a_restart_with_no_new_dispatch() {
    let dir = tempfile::tempdir().unwrap();
    let kernel = start_at(dir.path(), 2);
    // One timer that will come due while the kernel is down, and one
    // that will still have time to run when it is back.
    let short = nap(&kernel, "short", 300);
    let long = nap(&kernel, "long", 1_500);
    assert!(eventually(|| dispatches(&kernel.log().unwrap()).len() == 2));
    let asked = asked_at(&kernel.log().unwrap(), &long);
    kernel.shutdown();
    std::thread::sleep(Duration::from_millis(600));

    let kernel = Kernel::recover(
        &KernelConfig::new(dir.path()),
        sleepers(),
        EffectAdapterRegistry::default(),
    )
    .unwrap();
    // Time down counts toward a timer. The short one came due while
    // nothing was running, and fires now.
    assert!(kernel.wait_until(PATIENCE, |model| {
        model.run_status(&short) == Some(RunStatus::Succeeded)
    }));
    assert_eq!(woke(&kernel).len(), 1);
    assert_eq!(woke(&kernel)[0]["key"], "wake");
    // The long one is not due yet, and waits out what is left of its
    // time, counted from when it was asked for.
    assert_eq!(kernel.run_status(&long), Some(RunStatus::Waiting));
    assert!(kernel.wait_until(PATIENCE, |model| {
        model.run_status(&long) == Some(RunStatus::Succeeded)
    }));
    let log = kernel.log().unwrap();
    let fired = completions(&log);
    assert_eq!(fired.len(), 2);
    assert!(fired[1].1 >= asked + 1_500);
    // Neither was dispatched again: nothing was called the first time,
    // so there is nothing to call again, and no step is spent.
    assert_eq!(dispatches(&log).len(), 2);
    assert_eq!(kernel.run_steps(&long).unwrap().steps, 3);
    assert_eq!(kernel.meter("sleeper").unwrap().effect_dispatches, 2);
}

#[test]
fn a_run_stopped_at_its_cap_takes_its_timers_with_it() {
    let (dir, kernel) = start(2);
    // Twelve steps. The ball takes them while the timer is still out.
    let run = kernel
        .send_with_cap("sleeper", "start", json!({ "name": "s1", "ms": 400 }), 12)
        .unwrap();
    assert!(kernel.wait_until(PATIENCE, |model| {
        model.run_status(&run) == Some(RunStatus::StoppedAtCap)
    }));
    // A timer is nothing that is out in the world: it goes with its run.
    // Nothing is left for the kernel to wait for.
    assert!(kernel.wait_idle(PATIENCE));
    std::thread::sleep(Duration::from_millis(600));
    assert_eq!(completions(&kernel.log().unwrap()).len(), 0);
    assert_eq!(woke(&kernel), Vec::<Value>::new());
    assert_eq!(kernel.fault(), None);
    let model = graphreact_kernel::read_model(dir.path()).unwrap();
    assert!(model.pending_effects().is_empty());
}

#[test]
fn the_clocks_name_is_the_kernels_own() {
    let dir = tempfile::tempdir().unwrap();
    let mut registry = EffectAdapterRegistry::default();
    registry.register(CLOCK, Arc::new(ClockAtOnce));
    let refused = Kernel::create(
        &KernelConfig::new(dir.path()),
        sleepers(),
        registry,
        floor(1),
    );
    assert!(matches!(refused, Err(KernelError::ReservedAdapter(name)) if name == CLOCK));

    // And a timer answers by a type the node accepts, or not at all.
    let (_dir, kernel) = start(1);
    let run = kernel.send("sleeper", "alarm.please", json!({})).unwrap();
    assert!(kernel.wait_until(PATIENCE, |model| {
        model.run_status(&run) == Some(RunStatus::Succeeded)
    }));
    assert_eq!(noted(&kernel, "sleeper", "refused"), [json!(true)]);
    assert_eq!(dispatches(&kernel.log().unwrap()).len(), 0);
}

/// Make a branch of `parent` for these runs and replay it. Returns the
/// kernel, the branch's own records, and how long the replay took.
fn replay(
    parent: &Path,
    root: &Path,
    plan_for: &BranchPlan,
    stand_ins: EffectAdapterRegistry,
) -> (Kernel, Vec<RuntimeRecordV1>, Duration) {
    Branch::create(parent, root, plan_for).unwrap();
    let branch = Branch::open(
        &KernelConfig::new(root),
        parent,
        sleepers(),
        EffectAdapterRegistry::default(),
        stand_ins,
    )
    .unwrap();
    let began = std::time::Instant::now();
    branch.replay().unwrap();
    let took = began.elapsed();
    let log = branch.log().unwrap();
    (branch, log, took)
}

#[test]
fn a_recorded_firing_is_reused_and_a_new_timer_waits_unless_a_stand_in_answers() {
    let dir = tempfile::tempdir().unwrap();
    let parent_root = dir.path().join("parent");
    let parent = start_at(&parent_root, 1);
    // The recording: a nap of two seconds.
    let run = nap(&parent, "n1", 2_000);
    assert!(parent.wait_until(PATIENCE, |model| {
        model.run_status(&run) == Some(RunStatus::Succeeded)
    }));
    let recorded = woke(&parent).remove(0);
    parent.shutdown();

    // Replayed, the firing is reused: nothing waits two seconds.
    let (branch, log, took) = replay(
        &parent_root,
        &dir.path().join("reused"),
        &BranchPlan::new("no change", [run.clone()]),
        EffectAdapterRegistry::default(),
    );
    assert!(
        took < Duration::from_millis(1_500),
        "the replay took {took:?}"
    );
    assert_eq!(dispatches(&log), [EffectSource::Reused]);
    assert_eq!(completions(&log)[0].2, EffectSource::Reused);
    // The node is told what it was told in the recording, to the word.
    assert_eq!(woke(&branch), std::slice::from_ref(&recorded));
    assert!(branch.followed().unwrap().reproduced());
    branch.shutdown();

    // With nothing reused, the timer is new here. A stand-in for the
    // clock answers it at once, and the node is told in the same form.
    let mut stand_ins = EffectAdapterRegistry::default();
    stand_ins.register(CLOCK, Arc::new(ClockAtOnce));
    let (branch, log, took) = replay(
        &parent_root,
        &dir.path().join("stood-in"),
        &BranchPlan::new("afresh", [run.clone()]).without_reuse(),
        stand_ins,
    );
    assert!(
        took < Duration::from_millis(1_500),
        "the replay took {took:?}"
    );
    assert_eq!(dispatches(&log), [EffectSource::StandIn]);
    let told = woke(&branch).remove(0);
    assert_eq!(told["key"], "wake");
    assert!(told["due_at_ms"].as_u64().unwrap() > recorded["due_at_ms"].as_u64().unwrap());
    branch.shutdown();

    // With neither, the clock is the clock: the timer really waits.
    let (branch, log, took) = replay(
        &parent_root,
        &dir.path().join("waited"),
        &BranchPlan::new("afresh and waited", [run.clone()]).without_reuse(),
        EffectAdapterRegistry::default(),
    );
    assert!(
        took >= Duration::from_millis(2_000),
        "the replay took {took:?}"
    );
    assert_eq!(dispatches(&log), [EffectSource::Called]);
    assert_eq!(woke(&branch).len(), 1);
}

#[test]
fn removing_a_node_cancels_its_timers_and_they_keep_no_run_open() {
    let (dir, kernel) = start(2);
    // A timer that is armed, on a node with no part in anything else.
    let run = kernel
        .send("other", "nap", json!({ "name": "n1", "ms": 600 }))
        .unwrap();
    // And one on a node that stays.
    let kept = nap(&kernel, "n2", 300);
    assert!(eventually(|| dispatches(&kernel.log().unwrap()).len() == 2));
    assert_eq!(kernel.run_status(&run), Some(RunStatus::Waiting));
    let timer = kernel.state("other", "timer").unwrap();

    let receipt = kernel
        .door()
        .submit(Submission::new(
            Changeset::new().remove_node("other"),
            "test",
            "take the napper out",
        ))
        .unwrap();
    // The change cancels the timer, and says which it cancelled.
    let cancelled: Vec<Value> = receipt
        .cancelled_timers
        .iter()
        .map(|id| json!(id.as_str()))
        .collect();
    assert_eq!(cancelled, [timer]);
    assert_eq!(receipt.dead_lettered, Vec::new());
    // The run was waiting on nothing else. It ended by the change
    // record, and is none the worse for it.
    assert_eq!(kernel.run_status(&run), Some(RunStatus::Succeeded));
    // The timer of the node that stays is no part of this. It fires.
    assert_eq!(kernel.run_status(&kept), Some(RunStatus::Waiting));
    assert!(kernel.wait_until(PATIENCE, |model| {
        model.run_status(&kept) == Some(RunStatus::Succeeded)
    }));
    assert!(kernel.wait_idle(PATIENCE));

    // Well past when the cancelled one was due: it never fires, so
    // nothing is there to be dead-lettered.
    std::thread::sleep(Duration::from_millis(900));
    let log = kernel.log().unwrap();
    assert_eq!(completions(&log).len(), 1, "the one that stayed");
    assert_eq!(woke(&kernel).len(), 1);
    assert_eq!(kernel.dead_letters(), Vec::new());
    assert_eq!(kernel.fault(), None);
    kernel.shutdown();

    // The log reads back the same, and a kernel started on it has
    // nothing to arm.
    let model = read_model(dir.path()).unwrap();
    assert!(model.pending_effects().is_empty());
    assert_eq!(model.run_status(&run), Some(RunStatus::Succeeded));
    let again = Kernel::recover(
        &KernelConfig::new(dir.path()),
        sleepers(),
        EffectAdapterRegistry::default(),
    )
    .unwrap();
    assert!(again.wait_idle(PATIENCE));
    std::thread::sleep(Duration::from_millis(100));
    assert_eq!(again.log().unwrap().len(), log.len());
}

/// An adapter that keeps hold of the thread it is called on until its
/// gate opens, where a well-behaved one would step aside. The kernel
/// settles effects on two threads. Two calls to this take both, and
/// nothing else is dispatched until they return.
struct Rude {
    gate: Gate,
}

impl std::fmt::Debug for Rude {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Rude")
    }
}

impl DurableEffectAdapter for Rude {
    fn replay_policy(&self) -> ReplayPolicy {
        ReplayPolicy::Idempotent
    }

    fn execute<'a>(
        &'a self,
        _effect_id: &'a EffectId,
        _operation: &'a str,
        _input: &'a Value,
    ) -> ReportFuture<'a> {
        Box::pin(async move {
            // Come back on one of the runtime's own threads, and keep it.
            tokio::task::yield_now().await;
            self.gate.pass();
            EffectReport::ok(json!({}))
        })
    }
}

#[test]
fn a_cancel_that_comes_before_the_timers_dispatch_record_settles_it_and_nothing_is_dispatched() {
    let dir = tempfile::tempdir().unwrap();
    let gate = Gate::default();
    let mut registry = EffectAdapterRegistry::default();
    registry.register("rude", Arc::new(Rude { gate: gate.clone() }));
    let kernel = Kernel::create(
        &KernelConfig::new(dir.path()),
        sleepers(),
        registry,
        floor(4),
    )
    .unwrap();
    let _open = OpenOnDrop(vec![gate.clone()]);
    // Both of the threads that settle effects are taken.
    for _ in 0..2 {
        kernel.send("sleeper", "hog", json!({})).unwrap();
    }
    assert!(gate.wait_entered(2));
    assert_eq!(dispatches(&kernel.log().unwrap()).len(), 2);

    // A timer is asked for. Its commit is in the log, and its dispatch
    // record cannot be written yet.
    let run = nap(&kernel, "n1", 50);
    assert!(eventually(|| napping(&kernel) == [json!("n1")]));
    assert_eq!(kernel.run_status(&run), Some(RunStatus::Waiting));

    // The cancel comes first. It is taken: the timer is the node's own
    // and has not fired.
    let cancelling = kernel.send("sleeper", "cancel", json!({})).unwrap();
    assert!(kernel.wait_until(PATIENCE, |model| {
        model.run_status(&cancelling) == Some(RunStatus::Succeeded)
    }));
    let flow = flows(&kernel, &cancelling).remove(0);
    assert_eq!(flow.cancelled_timers.len(), 1);
    assert_eq!(flow.refused_cancels, Vec::<EffectId>::new());
    // That settles it. The run has ended, having taken one step: the
    // activation that asked.
    assert_eq!(kernel.run_status(&run), Some(RunStatus::Succeeded));
    assert_eq!(kernel.run_steps(&run).unwrap().steps, 1);
    assert_eq!(dispatches(&kernel.log().unwrap()).len(), 2);

    // The threads come free. The timer's turn to be dispatched comes,
    // and there is nothing to dispatch: no record, no step, no firing.
    gate.open();
    assert!(kernel.wait_idle(PATIENCE));
    std::thread::sleep(Duration::from_millis(300));
    let log = kernel.log().unwrap();
    assert_eq!(dispatches(&log).len(), 2);
    assert_eq!(completions(&log).len(), 2, "the two calls, and no timer");
    assert_eq!(woke(&kernel), Vec::<Value>::new());
    assert_eq!(kernel.run_steps(&run).unwrap().steps, 1);
    assert_eq!(kernel.fault(), None);
    kernel.shutdown();
    assert!(read_model(dir.path()).unwrap().pending_effects().is_empty());
}

#[test]
fn a_timer_for_a_time_replays_to_the_same_word_whether_its_firing_is_reused_or_not() {
    let dir = tempfile::tempdir().unwrap();
    let parent_root = dir.path().join("parent");
    let parent = start_at(&parent_root, 1);
    // The recording: a timer for a time a little way off.
    let then = now_ms() + 600;
    let run = parent
        .send("sleeper", "nap.at", json!({ "at_ms": then }))
        .unwrap();
    assert!(parent.wait_until(PATIENCE, |model| {
        model.run_status(&run) == Some(RunStatus::Succeeded)
    }));
    let recorded = woke(&parent).remove(0);
    assert_eq!(recorded["due_at_ms"], then);
    parent.shutdown();

    // Reused: nothing is asked of the clock, and the node is told the
    // same.
    let (branch, log, _) = replay(
        &parent_root,
        &dir.path().join("reused"),
        &BranchPlan::new("no change", [run.clone()]),
        EffectAdapterRegistry::default(),
    );
    assert_eq!(dispatches(&log), [EffectSource::Reused]);
    assert_eq!(woke(&branch), std::slice::from_ref(&recorded));
    assert!(branch.followed().unwrap().reproduced());
    branch.shutdown();

    // Made afresh, with no stand-in for the clock. The time it names is
    // the same time, and by now it is past, so the clock answers at
    // once. The node is told when the timer was due, which is the time
    // it named and not the time it fired: the same word as before.
    let afresh = dir.path().join("afresh");
    let (branch, log, took) = replay(
        &parent_root,
        &afresh,
        &BranchPlan::new("afresh", [run.clone()]).without_reuse(),
        EffectAdapterRegistry::default(),
    );
    assert!(
        took < Duration::from_millis(1_500),
        "the replay took {took:?}"
    );
    assert_eq!(dispatches(&log), [EffectSource::Called]);
    assert_eq!(woke(&branch), std::slice::from_ref(&recorded));
    branch.shutdown();
    // So the branch's records for the run are the recording's, stamps
    // and how the timer was settled aside.
    let check = Branch::check_reproduction(&parent_root, &afresh).unwrap();
    assert!(check.reproduced(), "{check}");
}
