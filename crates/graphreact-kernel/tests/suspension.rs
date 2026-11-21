//! Suspension: a node whose handler fails too many times in a row takes
//! no more work until its funder resumes or replaces it, or the host
//! resumes it. The failure that suspends it says so in its own record.

mod support;

use std::path::Path;
use std::time::Duration;

use graphreact_kernel::{
    flow_view, read_model, ActivationCtx, Branch, BranchPlan, ChangeAsk, Changeset, Components,
    Consent, Contract, EdgeSpec, EffectRequest, HandlerError, Incoming, Kernel, KernelConfig,
    SendError, Structure, Suspended, ValidationWarning, FLOW,
};
use graphreact_persistence::{
    ActivationFlow, DeadLetterCause, DurableMessage, EffectAdapterRegistry, RunId, RunStatus,
    RuntimeRecordV1, NODE_SUSPENDED, SEND_UNDELIVERED,
};
use serde_json::{json, Value};
use support::{
    desk_registry, eventually, note, noted, AnswerOnDrop, Desk, Gate, OpenOnDrop, PATIENCE,
};

/// A worker that does the jobs it is given, and fails on a bad one. A
/// mender does every job. A lead funds the worker and is told when it is
/// suspended; what it does then is its policy. A feeder sends jobs on to
/// the worker. A stranger funds nothing and takes no word of suspension.
fn crew() -> Components {
    let open = Gate::default();
    open.open();
    crew_with(&open)
}

/// The crew, with a gate at which the worker waits before a job that
/// says to.
fn crew_with(gate: &Gate) -> Components {
    let worker = |fails: bool| {
        let gate = gate.clone();
        move |ctx: &mut ActivationCtx<'_>, message: &Incoming| -> Result<(), HandlerError> {
            if message.payload["wait"] == true {
                gate.pass();
            }
            if fails && message.payload["bad"] == true {
                return Err(String::from("this job cannot be done").into());
            }
            note(ctx, "done", message.payload["name"].clone());
            Ok(())
        }
    };
    let asks = |ctx: &mut ActivationCtx<'_>, message: &Incoming| -> Result<bool, HandlerError> {
        match message.message_type.as_str() {
            "resume" => {
                let node = message.payload["node"].as_str().unwrap_or_default();
                ctx.resume_node(node);
                if message.payload["twice"] == true {
                    ctx.resume_node(node);
                }
                Ok(true)
            }
            // Keeps a seat taken until the desk answers.
            "busy" => {
                ctx.effect(EffectRequest {
                    key: "busy".into(),
                    adapter: "desk".into(),
                    operation: "busy".into(),
                    input: json!({ "name": message.payload["name"] }),
                    result_type: "answered".into(),
                    error_type: "unanswered".into(),
                })?;
                Ok(true)
            }
            "answered" | "unanswered" => Ok(true),
            _ => Ok(false),
        }
    };
    Components::new()
        .with(
            "Worker",
            Contract::new().accepts_external(["job"]).accepts(["job"]),
            worker(true),
        )
        .with(
            "Mender",
            Contract::new().accepts_external(["job"]).accepts(["job"]),
            worker(false),
        )
        .with(
            "Lead",
            Contract::new()
                .accepts_external(["policy", "resume", "busy"])
                .accepts([
                    NODE_SUSPENDED,
                    "replaced",
                    "not.replaced",
                    "answered",
                    "unanswered",
                ]),
            move |ctx: &mut ActivationCtx<'_>, message: &Incoming| -> Result<(), HandlerError> {
                if asks(ctx, message)? {
                    return Ok(());
                }
                match message.message_type.as_str() {
                    "policy" => ctx.set_state("policy", message.payload["on_suspension"].clone()),
                    NODE_SUSPENDED => {
                        note(ctx, "told", message.payload.clone());
                        let node = message.payload["node"].as_str().unwrap_or_default();
                        let policy = ctx.state("policy").and_then(Value::as_str).unwrap_or("");
                        match policy {
                            "resume" => ctx.resume_node(node),
                            "replace" => {
                                ctx.request_change(ChangeAsk {
                                    changeset: replacement(),
                                    reason: format!("`{node}` is suspended"),
                                    committed_type: "replaced".into(),
                                    refused_type: "not.replaced".into(),
                                })?;
                            }
                            _ => {}
                        }
                    }
                    other => note(ctx, "outcomes", json!(other)),
                }
                Ok(())
            },
        )
        .with(
            "Stranger",
            Contract::new()
                .accepts_external(["resume", "busy"])
                .accepts(["answered", "unanswered"]),
            move |ctx: &mut ActivationCtx<'_>, message: &Incoming| -> Result<(), HandlerError> {
                asks(ctx, message)?;
                Ok(())
            },
        )
        .with(
            "Feeder",
            Contract::new()
                .accepts_external(["feed"])
                .accepts([SEND_UNDELIVERED])
                .emits(["job"])
                // Anyone may be given an edge that takes jobs from it.
                .consent_to_emit("job", Consent::accept_any()),
            |ctx: &mut ActivationCtx<'_>, message: &Incoming| -> Result<(), HandlerError> {
                if message.message_type == "feed" {
                    ctx.emit("job", message.payload.clone())?;
                    note(ctx, "fed", message.payload["name"].clone());
                } else {
                    note(
                        ctx,
                        "undelivered",
                        message.payload["payload"]["name"].clone(),
                    );
                }
                Ok(())
            },
        )
}

/// What a lead asks for when its policy is to replace: the worker out,
/// and a mender in under the same id, fed as the worker was.
fn replacement() -> Changeset {
    Changeset::new()
        .remove_node("worker")
        .add_node(crew().node("worker", "Mender").unwrap().with_queue_limit(2))
        .add_edge(EdgeSpec::new("feeder", "worker", "work").carrying(["job"]))
}

/// lead funds worker; feeder -> worker. The worker has one seat and
/// room for `queue` to wait. `funder` is the node that funds it, or
/// `None` for the host.
fn floor(queue: u32, funder: Option<&str>) -> Structure {
    let components = crew();
    let mut worker = components
        .node("worker", "Worker")
        .unwrap()
        .with_queue_limit(queue);
    if let Some(funder) = funder {
        worker = worker.funded_by(funder);
    }
    Structure::new()
        .with_node(components.node("lead", "Lead").unwrap().with_budget(5))
        .with_node(
            components
                .node("stranger", "Stranger")
                .unwrap()
                .with_budget(5),
        )
        .with_node(
            components
                .node("feeder", "Feeder")
                .unwrap()
                .with_capacity(4),
        )
        .with_node(worker)
        .with_edge(EdgeSpec::new("feeder", "worker", "work").carrying(["job"]))
}

fn start_at(root: &Path, desk: &Desk, structure: Structure) -> Kernel {
    Kernel::create(
        &KernelConfig::new(root),
        crew(),
        desk_registry(desk),
        structure,
    )
    .unwrap()
}

fn start(queue: u32, funder: Option<&str>) -> (tempfile::TempDir, Kernel, Desk, AnswerOnDrop) {
    let dir = tempfile::tempdir().unwrap();
    let desk = Desk::default();
    let kernel = start_at(dir.path(), &desk, floor(queue, funder));
    let guard = AnswerOnDrop(desk.clone());
    (dir, kernel, desk, guard)
}

fn job(kernel: &Kernel, name: &str, bad: bool) -> RunId {
    kernel
        .send("worker", "job", json!({ "name": name, "bad": bad }))
        .unwrap()
}

fn ended(kernel: &Kernel, run: &RunId) -> Option<RunStatus> {
    assert!(kernel.wait_until(PATIENCE, |model| {
        model.run_status(run).is_some_and(RunStatus::is_terminal)
    }));
    kernel.run_status(run)
}

/// Send `count` bad jobs, one after the other, and wait for each to fail.
fn fail(kernel: &Kernel, count: usize) -> Vec<RunId> {
    (0..count)
        .map(|index| {
            let run = job(kernel, &format!("bad-{index}"), true);
            assert_eq!(ended(kernel, &run), Some(RunStatus::Failed));
            run
        })
        .collect()
}

/// For each failed handler in a log, whether its record suspends.
fn failures(log: &[RuntimeRecordV1]) -> Vec<bool> {
    log.iter()
        .filter_map(|record| match record {
            RuntimeRecordV1::MessageDeadLettered {
                cause: DeadLetterCause::HandlerFailed,
                suspends_node,
                ..
            } => Some(*suspends_node),
            _ => None,
        })
        .collect()
}

/// Each word of a suspension in a log: the message, and the node it is
/// about.
fn notices(log: &[RuntimeRecordV1]) -> Vec<(DurableMessage, String)> {
    log.iter()
        .filter_map(|record| match record {
            RuntimeRecordV1::SuspensionNoticed { message, node, .. } => {
                Some((message.clone(), node.clone()))
            }
            _ => None,
        })
        .collect()
}

fn suspended(kernel: &Kernel, node: &str) -> bool {
    let mut suspended = false;
    kernel.wait_until(Duration::ZERO, |model| {
        suspended = model.suspension(node).is_some();
        true
    });
    suspended
}

fn failures_in_a_row(kernel: &Kernel, node: &str) -> u32 {
    let mut failures = 0;
    kernel.wait_until(Duration::ZERO, |model| {
        failures = model.failures_in_a_row(node);
        true
    });
    failures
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

fn done(kernel: &Kernel) -> Vec<Value> {
    noted(kernel, "worker", "done")
}

fn policy(kernel: &Kernel, on_suspension: &str) {
    let run = kernel
        .send("lead", "policy", json!({ "on_suspension": on_suspension }))
        .unwrap();
    assert_eq!(ended(kernel, &run), Some(RunStatus::Succeeded));
}

#[test]
fn a_node_whose_handler_fails_three_times_in_a_row_is_suspended_by_the_third_failure() {
    let (dir, kernel, _desk, _guard) = start(5, None);
    // Two failures, and then a job done: the count starts again.
    fail(&kernel, 2);
    assert_eq!(failures_in_a_row(&kernel, "worker"), 2);
    let good = job(&kernel, "g1", false);
    assert_eq!(ended(&kernel, &good), Some(RunStatus::Succeeded));
    assert_eq!(failures_in_a_row(&kernel, "worker"), 0);
    fail(&kernel, 2);
    assert!(!suspended(&kernel, "worker"));

    // A third in a row. The record of that failure itself says the
    // node is suspended, and no other failure's does.
    fail(&kernel, 1);
    assert!(suspended(&kernel, "worker"));
    assert_eq!(
        failures(&kernel.log().unwrap()),
        [false, false, false, false, true]
    );
    assert_eq!(kernel.version(), 1, "the structure is as it was");

    // It takes no more work. A job sent now has the seat, and is not
    // handled, however long it is left.
    let waiting = job(&kernel, "g2", false);
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(kernel.run_status(&waiting), Some(RunStatus::Running));
    assert_eq!(done(&kernel), [json!("g1")]);
    assert_eq!(kernel.mailbox_len("worker"), 1);
    // The kernel has nothing more to do: that mail stays where it is
    // until someone sees to the node.
    assert!(kernel.wait_idle(PATIENCE));

    // The same from the log alone.
    kernel.shutdown();
    let model = read_model(dir.path()).unwrap();
    let suspension = model.suspension("worker").unwrap();
    assert_eq!(suspension.failures, 3);
    assert!(suspension.reason.contains("this job cannot be done"));
    assert!(!suspension.told);
    assert_eq!(model.meter("worker").unwrap().failed_activations, 5);
}

#[test]
fn how_many_failures_suspend_a_node_is_a_setting_of_the_kernel() {
    let dir = tempfile::tempdir().unwrap();
    let kernel = Kernel::create(
        &KernelConfig::new(dir.path()).with_suspend_after(1),
        crew(),
        desk_registry(&Desk::default()),
        floor(5, None),
    )
    .unwrap();
    fail(&kernel, 1);
    assert!(suspended(&kernel, "worker"));
    assert_eq!(failures(&kernel.log().unwrap()), [true]);
    assert_eq!(graphreact_kernel::DEFAULT_SUSPEND_AFTER, 3);
}

#[test]
fn a_suspended_node_still_takes_mail_until_it_is_full_and_then_senders_wait() {
    // One seat, and room for two to wait.
    let (_dir, kernel, _desk, _guard) = start(2, Some("lead"));
    fail(&kernel, 3);
    assert!(suspended(&kernel, "worker"));
    // Three jobs go in: one to the seat and two to the queue.
    for name in ["a", "b", "c"] {
        job(&kernel, name, false);
    }
    assert_eq!(kernel.mailbox_len("worker"), 3);
    // Then it is full. The host is refused, and a node's send waits to
    // leave, keeping its seat at the sender.
    assert!(matches!(
        kernel.send("worker", "job", json!({ "name": "d" })),
        Err(SendError::Full(node)) if node == "worker"
    ));
    let fed = kernel
        .send("feeder", "feed", json!({ "name": "e" }))
        .unwrap();
    assert!(kernel.wait_until(PATIENCE, graphreact_kernel::Model::has_waiting_sends));
    assert_eq!(kernel.run_status(&fed), Some(RunStatus::Running));
    let view = flow_view(_dir.path()).unwrap();
    assert_eq!(view.nodes["feeder"].sends_waiting, 1);
    assert_eq!(view.nodes["worker"].queue_depth, 2);
    assert_eq!(done(&kernel), Vec::<Value>::new());
}

#[test]
fn the_funder_is_told_once_by_a_message_that_starts_a_run_of_its_own() {
    let (dir, kernel, _desk, _guard) = start(5, Some("lead"));
    let failed = fail(&kernel, 3);
    assert!(eventually(|| noted(&kernel, "lead", "told").len() == 1));
    let log = kernel.log().unwrap();
    let told = notices(&log);
    assert_eq!(told.len(), 1);
    let (message, node) = &told[0];
    assert_eq!(node, "worker");
    assert_eq!((message.from.as_str(), message.to.as_str()), (FLOW, "lead"));
    assert_eq!(message.message_type, NODE_SUSPENDED);
    assert_eq!(message.payload["node"], "worker");
    assert_eq!(message.payload["failures"], 3);
    assert!(message.payload["reason"]
        .as_str()
        .unwrap()
        .contains("this job cannot be done"));
    // The word belongs to none of the runs that failed.
    assert!(failed.iter().all(|run| *run != message.run_id));
    assert_eq!(ended(&kernel, &message.run_id), Some(RunStatus::Succeeded));
    // It comes after the failure that suspended the node.
    let suspending = log
        .iter()
        .position(|record| {
            matches!(
                record,
                RuntimeRecordV1::MessageDeadLettered {
                    suspends_node: true,
                    ..
                }
            )
        })
        .unwrap();
    let noticed = log
        .iter()
        .position(|record| matches!(record, RuntimeRecordV1::SuspensionNoticed { .. }))
        .unwrap();
    assert!(noticed > suspending);

    // One word for one suspension, however long it lasts.
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(notices(&kernel.log().unwrap()).len(), 1);
    assert!(suspended(&kernel, "worker"), "telling is not resuming");
    // A view says who was told.
    let view = flow_view(dir.path()).unwrap();
    assert_eq!(
        view.nodes["worker"].suspended,
        Some(Suspended {
            since_ms: view.nodes["worker"].suspended.as_ref().unwrap().since_ms,
            failures: 3,
            funder: Some("lead".into()),
            funder_told: true,
        })
    );
    assert_eq!(view.nodes["worker"].failures_in_a_row, 3);
    assert_eq!(view.nodes["lead"].suspended, None);
}

#[test]
fn a_funder_that_is_full_is_told_when_it_has_room() {
    let dir = tempfile::tempdir().unwrap();
    let desk = Desk::default();
    // The lead has one seat and no room for anything to wait.
    let mut structure = floor(5, Some("lead"));
    if let Some(lead) = structure.nodes.get_mut("lead") {
        lead.queue_limit = 0;
    }
    let kernel = start_at(dir.path(), &desk, structure);
    let _guard = AnswerOnDrop(desk.clone());
    kernel
        .send("lead", "busy", json!({ "name": "busy" }))
        .unwrap();
    assert!(desk.wait_asked("busy"));
    fail(&kernel, 3);
    assert!(suspended(&kernel, "worker"));
    // The word is work like any other. The lead has no room for it,
    // and nothing is written.
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(notices(&kernel.log().unwrap()).len(), 0);
    // The lead gets room, and is told.
    desk.answer("busy");
    assert!(eventually(|| noted(&kernel, "lead", "told").len() == 1));
    assert_eq!(notices(&kernel.log().unwrap()).len(), 1);
}

#[test]
fn the_funder_resumes_the_node_and_it_works_again_with_its_count_begun_afresh() {
    let (_dir, kernel, _desk, _guard) = start(5, Some("lead"));
    policy(&kernel, "resume");
    fail(&kernel, 2);
    // The third failure suspends it, with a job already waiting.
    let third = job(&kernel, "bad-2", true);
    let waiting = job(&kernel, "g1", false);
    assert_eq!(ended(&kernel, &third), Some(RunStatus::Failed));
    // The lead is told, and asks for the worker to be resumed. That is
    // in the commit of the activation that asked, and by it the worker
    // works again: the job that was waiting is done.
    assert_eq!(ended(&kernel, &waiting), Some(RunStatus::Succeeded));
    assert_eq!(done(&kernel), [json!("g1")]);
    let told = notices(&kernel.log().unwrap());
    let flow = flows(&kernel, &told[0].0.run_id).remove(0);
    assert_eq!(flow.resumed, ["worker"]);
    assert_eq!(flow.refused_resumes, Vec::<String>::new());
    assert!(!suspended(&kernel, "worker"));
    assert_eq!(kernel.version(), 1, "resuming is not a structural change");

    // Its count of failures began again: two more do not suspend it,
    // and a third does, and the lead is told afresh.
    fail(&kernel, 2);
    assert!(!suspended(&kernel, "worker"));
    assert_eq!(notices(&kernel.log().unwrap()).len(), 1);
    fail(&kernel, 1);
    assert!(eventually(|| notices(&kernel.log().unwrap()).len() == 2));
    assert!(eventually(|| !suspended(&kernel, "worker")));
    assert_eq!(noted(&kernel, "lead", "told").len(), 2);
}

#[test]
fn a_resume_of_a_node_that_is_not_suspended_or_is_not_the_askers_to_resume_is_refused() {
    let (_dir, kernel, _desk, _guard) = start(5, Some("lead"));
    // The worker is not suspended. Its funder's ask is refused.
    let early = kernel
        .send("lead", "resume", json!({ "node": "worker" }))
        .unwrap();
    assert_eq!(ended(&kernel, &early), Some(RunStatus::Succeeded));
    let flow = flows(&kernel, &early).remove(0);
    assert_eq!(flow.resumed, Vec::<String>::new());
    assert_eq!(flow.refused_resumes, ["worker"]);

    fail(&kernel, 3);
    assert!(eventually(|| noted(&kernel, "lead", "told").len() == 1));
    // A node that does not fund it may not resume it. Nor may the
    // worker's funder resume a node that does not exist.
    let meddling = kernel
        .send("stranger", "resume", json!({ "node": "worker" }))
        .unwrap();
    assert_eq!(ended(&kernel, &meddling), Some(RunStatus::Succeeded));
    let flow = flows(&kernel, &meddling).remove(0);
    assert_eq!(flow.resumed, Vec::<String>::new());
    assert_eq!(flow.refused_resumes, ["worker"]);
    assert!(suspended(&kernel, "worker"));
    let nobody = kernel
        .send("lead", "resume", json!({ "node": "nobody" }))
        .unwrap();
    assert_eq!(ended(&kernel, &nobody), Some(RunStatus::Succeeded));
    assert_eq!(flows(&kernel, &nobody)[0].refused_resumes, ["nobody"]);

    // Its funder may, by any activation of its own. Asked twice in one
    // activation, it is resumed once, and the second ask is refused.
    let resuming = kernel
        .send("lead", "resume", json!({ "node": "worker", "twice": true }))
        .unwrap();
    assert_eq!(ended(&kernel, &resuming), Some(RunStatus::Succeeded));
    let flow = flows(&kernel, &resuming).remove(0);
    assert_eq!(flow.resumed, ["worker"]);
    assert_eq!(flow.refused_resumes, ["worker"]);
    assert!(!suspended(&kernel, "worker"));
    // Its count of failures began again with the resume itself, before
    // it has done any job: one more failure is one, not a fourth.
    assert_eq!(failures_in_a_row(&kernel, "worker"), 0);
    fail(&kernel, 1);
    assert_eq!(failures_in_a_row(&kernel, "worker"), 1);
    assert!(!suspended(&kernel, "worker"));
}

#[test]
fn a_node_the_host_funds_is_suspended_with_nobody_told_and_a_view_says_so() {
    let (dir, kernel, _desk, _guard) = start(5, None);
    fail(&kernel, 3);
    assert!(suspended(&kernel, "worker"));
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(notices(&kernel.log().unwrap()).len(), 0);
    let view = flow_view(dir.path()).unwrap();
    let shown = view.nodes["worker"].suspended.clone().unwrap();
    assert_eq!((shown.funder, shown.funder_told), (None, false));
    assert_eq!(shown.failures, 3);
}

#[test]
fn a_funder_that_takes_no_word_of_suspension_is_not_told_and_the_structure_warns_of_it() {
    let dir = tempfile::tempdir().unwrap();
    let desk = Desk::default();
    // The stranger funds the worker, and does not accept the word.
    let structure = floor(5, Some("stranger"));
    let warning = ValidationWarning::FunderWouldNotBeTold {
        funder: "stranger".into(),
        node: "worker".into(),
    };
    assert_eq!(structure.warnings(), vec![warning.clone()]);
    assert_eq!(structure.validate(), Vec::new(), "a warning, not an error");
    // A lead that funds it is warned of nothing.
    assert_eq!(floor(5, Some("lead")).warnings(), Vec::new());

    let kernel = start_at(dir.path(), &desk, structure);
    fail(&kernel, 3);
    assert!(suspended(&kernel, "worker"));
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(notices(&kernel.log().unwrap()).len(), 0);
    assert_eq!(kernel.dead_letters().len(), 3, "the three failures");

    // A change that brings such a pair about says so in its plan.
    let second = crew()
        .node("worker-2", "Worker")
        .unwrap()
        .funded_by("stranger");
    let planned = kernel.door().plan(&Changeset::new().add_node(second));
    assert_eq!(
        planned.warnings,
        vec![ValidationWarning::FunderWouldNotBeTold {
            funder: "stranger".into(),
            node: "worker-2".into(),
        }]
    );
    assert!(planned.is_ok());
}

#[test]
fn the_funder_replaces_the_node_through_the_door_and_work_resumes() {
    let dir = tempfile::tempdir().unwrap();
    let gate = Gate::default();
    // One seat, and room for two to wait.
    let kernel = Kernel::create(
        &KernelConfig::new(dir.path()),
        crew_with(&gate),
        desk_registry(&Desk::default()),
        floor(2, Some("lead")),
    )
    .unwrap();
    let _open = OpenOnDrop(vec![gate.clone()]);
    policy(&kernel, "replace");
    fail(&kernel, 2);
    // The third bad job has the seat, and is held at the gate while
    // the rest is put in place: two jobs behind it in the queue, and
    // two more that wait to leave the feeder because the worker is
    // full.
    let third = kernel
        .send(
            "worker",
            "job",
            json!({ "name": "bad-2", "bad": true, "wait": true }),
        )
        .unwrap();
    assert!(gate.wait_entered(1));
    let queued = [job(&kernel, "q1", false), job(&kernel, "q2", false)];
    let fed: Vec<RunId> = ["f1", "f2"]
        .iter()
        .map(|name| {
            kernel
                .send("feeder", "feed", json!({ "name": name }))
                .unwrap()
        })
        .collect();
    assert!(kernel.wait_until(PATIENCE, |model| model.waiting_sends().count() == 2));
    // It fails. The seat it gives up goes to the first job queued, and
    // one of the feeder's sends gets into the queue. The other still
    // waits: the worker is full, and takes nothing from its hand.
    gate.open();
    assert_eq!(ended(&kernel, &third), Some(RunStatus::Failed));

    // The lead is told and replaces the worker: out, and a mender in
    // under its id. That is a structural change, by the lead's request.
    assert!(eventually(|| kernel.version() == 2));
    assert_eq!(kernel.structure().nodes["worker"].component, "Mender");
    assert!(eventually(
        || noted(&kernel, "lead", "outcomes") == [json!("replaced")]
    ));
    // The node that has the id now is not suspended, and has failed
    // at nothing.
    assert!(!suspended(&kernel, "worker"));
    assert_eq!(failures_in_a_row(&kernel, "worker"), 0);
    // What the old worker had in its hand and its queue went with it.
    // The feeder is told of the send that never got in.
    for run in queued.iter().chain([&fed[0]]) {
        assert_eq!(ended(&kernel, run), Some(RunStatus::Failed));
    }
    assert_eq!(ended(&kernel, &fed[1]), Some(RunStatus::Succeeded));
    assert_eq!(noted(&kernel, "feeder", "undelivered"), [json!("f2")]);

    // Work resumes: jobs are done again, bad ones too, from outside
    // and along the edge.
    let after = [job(&kernel, "bad-3", true), job(&kernel, "g1", false)];
    let fed = kernel
        .send("feeder", "feed", json!({ "name": "f3" }))
        .unwrap();
    for run in after.iter().chain([&fed]) {
        assert_eq!(ended(&kernel, run), Some(RunStatus::Succeeded));
    }
    assert!(eventually(|| done(&kernel).len() == 3));
    assert_eq!(kernel.fault(), None);
}

#[test]
fn suspension_is_read_back_from_the_log_and_a_restarted_kernel_keeps_to_it() {
    let dir = tempfile::tempdir().unwrap();
    let desk = Desk::default();
    let kernel = start_at(dir.path(), &desk, floor(5, Some("lead")));
    fail(&kernel, 3);
    assert!(eventually(|| noted(&kernel, "lead", "told").len() == 1));
    let waiting = job(&kernel, "g1", false);
    kernel.shutdown();

    let kernel =
        Kernel::recover(&KernelConfig::new(dir.path()), crew(), desk_registry(&desk)).unwrap();
    // Still suspended, with the job still in its hand and not handled,
    // and the lead is not told a second time.
    assert!(suspended(&kernel, "worker"));
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(kernel.run_status(&waiting), Some(RunStatus::Running));
    assert_eq!(notices(&kernel.log().unwrap()).len(), 1);
    // Resumed after the restart, it does the job.
    let resuming = kernel
        .send("lead", "resume", json!({ "node": "worker" }))
        .unwrap();
    assert_eq!(ended(&kernel, &resuming), Some(RunStatus::Succeeded));
    assert_eq!(ended(&kernel, &waiting), Some(RunStatus::Succeeded));
    assert_eq!(done(&kernel), [json!("g1")]);
}

/// Make a branch of `parent` for these runs and replay it.
fn replay(parent: &Path, root: &Path, plan_for: &BranchPlan) -> Kernel {
    Branch::create(parent, root, plan_for).unwrap();
    let branch = Branch::open(
        &KernelConfig::new(root),
        parent,
        crew(),
        desk_registry(&Desk::default()),
        EffectAdapterRegistry::default(),
    )
    .unwrap();
    branch.replay().unwrap();
    branch
}

#[test]
fn a_replay_suspends_the_node_where_the_recording_did_and_sends_the_recorded_word_again() {
    let dir = tempfile::tempdir().unwrap();
    let parent_root = dir.path().join("parent");
    let desk = Desk::default();
    let parent = start_at(&parent_root, &desk, floor(5, Some("lead")));
    // The recording: the lead's policy, three failures, the word to the
    // lead and its resuming the worker, and a job done after that.
    let mut runs = vec![parent
        .send("lead", "policy", json!({ "on_suspension": "resume" }))
        .unwrap()];
    assert_eq!(ended(&parent, &runs[0]), Some(RunStatus::Succeeded));
    runs.extend(fail(&parent, 3));
    assert!(eventually(
        || !suspended(&parent, "worker") && notices(&parent.log().unwrap()).len() == 1
    ));
    let recorded = notices(&parent.log().unwrap()).remove(0);
    runs.push(recorded.0.run_id.clone());
    let good = job(&parent, "g1", false);
    assert_eq!(ended(&parent, &good), Some(RunStatus::Succeeded));
    runs.push(good);
    parent.shutdown();

    let branch = replay(
        &parent_root,
        &dir.path().join("branch"),
        &BranchPlan::new("no change", runs),
    );
    // The same failure suspends the node, and says so. The word to the
    // lead is the recorded one, sent again, and no other is raised.
    let log = branch.log().unwrap();
    assert_eq!(failures(&log), [false, false, true]);
    let again = notices(&log);
    assert_eq!(again.len(), 1);
    assert_eq!(again[0].0.id, recorded.0.id);
    assert_eq!(again[0].1, "worker");
    let followed = branch.followed().unwrap();
    assert!(followed.reproduced(), "{followed}");
    assert_eq!(done(&branch), [json!("g1")]);
    assert!(!suspended(&branch, "worker"));
}

#[test]
fn a_recorded_word_of_suspension_sent_again_to_a_full_funder_does_not_count_as_the_word() {
    let dir = tempfile::tempdir().unwrap();
    let parent_root = dir.path().join("parent");
    let desk = Desk::default();
    // The lead has one seat and room for one to wait.
    let mut structure = floor(5, Some("lead"));
    if let Some(lead) = structure.nodes.get_mut("lead") {
        lead.queue_limit = 1;
    }
    let parent = start_at(&parent_root, &desk, structure);
    let _guard = AnswerOnDrop(desk.clone());
    // The recording: the lead's seat is taken when the worker is
    // suspended, so the word waits in the lead's queue.
    let busy = parent
        .send("lead", "busy", json!({ "name": "busy" }))
        .unwrap();
    assert!(desk.wait_asked("busy"));
    let mut runs = vec![busy.clone()];
    runs.extend(fail(&parent, 3));
    assert!(eventually(|| notices(&parent.log().unwrap()).len() == 1));
    let recorded = notices(&parent.log().unwrap()).remove(0);
    runs.push(recorded.0.run_id.clone());
    desk.answer("busy");
    assert!(eventually(|| noted(&parent, "lead", "told").len() == 1));
    assert_eq!(ended(&parent, &busy), Some(RunStatus::Succeeded));
    parent.shutdown();

    // The change under test leaves the lead no room for anything to
    // wait. The recorded word is sent again to a lead that is full.
    let branch = replay(
        &parent_root,
        &dir.path().join("branch"),
        &BranchPlan::new("no room to wait", runs)
            .with_changeset(Changeset::new().set_queue_limit("lead", 0)),
    );
    let log = branch.log().unwrap();
    let first = log
        .iter()
        .position(|record| matches!(record, RuntimeRecordV1::SuspensionNoticed { .. }))
        .unwrap();
    assert!(matches!(
        &log[first + 1],
        RuntimeRecordV1::MessageDeadLettered { message_id, cause: DeadLetterCause::Full, .. }
            if *message_id == recorded.0.id
    ));
    // The lead was never able to take it, so it does not count. The
    // lead is told by the clock when it has room: a word of the clock's
    // own, in a run the recording does not have.
    assert!(eventually(|| noted(&branch, "lead", "told").len() == 1));
    let told = notices(&branch.log().unwrap());
    assert_eq!(told.len(), 2);
    assert_ne!(told[1].0.id, recorded.0.id);
    assert_eq!(told[1].1, "worker");
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(notices(&branch.log().unwrap()).len(), 2);
}
