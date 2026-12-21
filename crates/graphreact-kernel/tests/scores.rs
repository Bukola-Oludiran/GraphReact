//! Scores: who may give one, what the kernel adds to it, and what is
//! recorded when one is refused.
mod support;

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use graphreact_kernel::{
    read_model, ActivationCtx, ChangeAsk, Changeset, Component, Components, Contract, EdgeSpec,
    HandlerError, Incoming, Kernel, KernelConfig, ScoreError, Structure,
};
use graphreact_persistence::{
    EffectAdapterRegistry, Judge, Measure, MessageId, RunId, RuntimeRecordV1, ScoreRefusal,
    ScoreSubject,
};
use serde_json::json;
use support::PATIENCE;

type KernelSlot = Arc<Mutex<Option<Arc<Kernel>>>>;

/// A worker that hands its brief to a judge, and a judge that scores the
/// run and the message it was sent.
///
/// A brief can tell the worker to try to score, and tell the judge to
/// score something that does not exist. `slot` lets the judge reach the
/// kernel itself, to show the host's way in is closed to a handler.
fn bench(slot: KernelSlot) -> Components {
    Components::new()
        .with(
            "Worker",
            Contract::new()
                .accepts_external(["brief", "plan"])
                .accepts(["added", "not_added"])
                .emits(["work"]),
            |ctx: &mut ActivationCtx<'_>, message: &Incoming| -> Result<(), HandlerError> {
                match message.message_type.as_str() {
                    "brief" => {
                        if message.payload["cheat"] == json!(true) {
                            let attempt = ctx.score(
                                ScoreSubject::Run(message.run_id.clone()),
                                [("quality", Measure::Number(1.0))],
                            );
                            let told = matches!(attempt, Err(ScoreError::NotAJudge(_)));
                            ctx.set_state("told_it_is_not_a_judge", json!(told));
                        }
                        ctx.emit("work", message.payload.clone())?;
                    }
                    // Change the structure, then hand over the work.
                    "plan" => {
                        ctx.request_change(ChangeAsk {
                            changeset: Changeset::new().add_node(graphreact_kernel::NodeSpec {
                                capacity: graphreact_kernel::DEFAULT_CAPACITY,
                                queue_limit: graphreact_kernel::DEFAULT_QUEUE_LIMIT,
                                schedules: std::collections::BTreeMap::new(),
                                id: "helper".into(),
                                component: "Helper".into(),
                                version: "1".into(),
                                judge: false,
                                contract: Contract::new(),
                                props: json!({}),
                                funder: None,
                                budget: 0,
                            }),
                            reason: "a helper".into(),
                            committed_type: "added".into(),
                            refused_type: "not_added".into(),
                        })?;
                    }
                    "added" => {
                        ctx.emit("work", json!({"quality": 0.5}))?;
                    }
                    other => return Err(format!("worker cannot handle `{other}`").into()),
                }
                Ok(())
            },
        )
        .with(
            "Helper",
            Contract::new(),
            |_: &mut ActivationCtx<'_>, _: &Incoming| -> Result<(), HandlerError> { Ok(()) },
        )
        .register(
            "Judge",
            Component::new(
                Contract::new().accepts(["work"]),
                move |ctx: &mut ActivationCtx<'_>,
                      message: &Incoming|
                      -> Result<(), HandlerError> {
                    assert!(ctx.is_judge());
                    let quality = message.payload["quality"].as_f64().unwrap_or(0.0);
                    ctx.score(
                        ScoreSubject::Run(message.run_id.clone()),
                        [
                            ("quality", Measure::Number(quality)),
                            ("acceptable", Measure::YesNo(quality >= 0.5)),
                        ],
                    )?;
                    ctx.score(
                        ScoreSubject::Message(message.id.clone()),
                        [("readable", Measure::YesNo(true))],
                    )?;
                    if message.payload["score_a_ghost"] == json!(true) {
                        // Accepted here; the kernel finds out at commit.
                        ctx.score(
                            ScoreSubject::Message(MessageId::new()),
                            [("quality", Measure::Number(1.0))],
                        )?;
                    }
                    // A score needs a measure, and a number has to be one.
                    assert!(matches!(
                        ctx.score(
                            ScoreSubject::Run(message.run_id.clone()),
                            Vec::<(String, Measure)>::new()
                        ),
                        Err(ScoreError::NoMeasures)
                    ));
                    assert!(matches!(
                        ctx.score(
                            ScoreSubject::Run(message.run_id.clone()),
                            [("quality", Measure::Number(f64::NAN))]
                        ),
                        Err(ScoreError::NotFinite(name)) if name == "quality"
                    ));
                    if message.payload["score_as_the_host"] == json!(true) {
                        let kernel = slot.lock().unwrap().clone().unwrap();
                        let attempt = kernel.score(
                            ScoreSubject::Run(message.run_id.clone()),
                            "a judge in disguise",
                            [("quality", Measure::Number(1.0))],
                        );
                        let refused = matches!(attempt, Err(ScoreError::CalledFromHandler));
                        ctx.set_state("host_way_refused", json!(refused));
                    }
                    Ok(())
                },
            )
            .version("7")
            .judge(),
        )
}

fn floor(components: &Components) -> Structure {
    Structure::new()
        .with_node(components.node("worker", "Worker").unwrap().with_budget(1))
        .with_node(components.node("judge", "Judge").unwrap())
        .with_edge(EdgeSpec::new("worker", "judge", "work").carrying(["work"]))
}

fn start(dir: &tempfile::TempDir) -> (Kernel, KernelSlot) {
    let slot = KernelSlot::default();
    let components = bench(Arc::clone(&slot));
    let kernel = Kernel::create(
        &KernelConfig::new(dir.path()),
        components.clone(),
        EffectAdapterRegistry::default(),
        floor(&components),
    )
    .unwrap();
    (kernel, slot)
}

fn the_judge() -> Judge {
    Judge::Node {
        node_id: "judge".into(),
        component: "Judge".into(),
        version: "7".into(),
    }
}

#[test]
fn a_judge_scores_a_run_and_a_message_and_the_kernel_says_what_they_ran_under() {
    let dir = tempfile::tempdir().unwrap();
    let (kernel, _) = start(&dir);
    let run = kernel
        .send("worker", "brief", json!({"quality": 0.8}))
        .unwrap();
    assert!(kernel.wait_idle(PATIENCE));

    let scores = kernel.scores();
    assert_eq!(scores.len(), 2);
    assert_eq!(scores[0].subject, ScoreSubject::Run(run));
    assert_eq!(scores[0].judge, the_judge());
    assert_eq!(
        scores[0].measures,
        BTreeMap::from([
            ("quality".to_owned(), Measure::Number(0.8)),
            ("acceptable".to_owned(), Measure::YesNo(true)),
        ])
    );
    // The judge named no structure. The kernel did: the only one so far.
    assert_eq!(scores[0].digests, vec![kernel.digest()]);
    assert!(matches!(scores[1].subject, ScoreSubject::Message(_)));
    assert_eq!(scores[1].digests, vec![kernel.digest()]);
    assert!(kernel.refused_scores().is_empty());

    // Scores are in the log, in the judge's activation, and come back
    // from it.
    kernel.shutdown();
    let model = read_model(dir.path()).unwrap();
    assert_eq!(model.scores(), scores.as_slice());
}

#[test]
fn a_workers_attempt_to_score_is_refused_and_recorded() {
    let dir = tempfile::tempdir().unwrap();
    let (kernel, _) = start(&dir);
    let run = kernel
        .send("worker", "brief", json!({"quality": 0.2, "cheat": true}))
        .unwrap();
    assert!(kernel.wait_idle(PATIENCE));

    assert_eq!(
        kernel.state("worker", "told_it_is_not_a_judge"),
        Some(json!(true))
    );
    // The worker's flattering score is nowhere among the scores.
    let scores = kernel.scores();
    assert!(scores.iter().all(|score| score.judge == the_judge()));
    assert_eq!(scores[0].measures["quality"], Measure::Number(0.2));

    let refused = kernel.refused_scores();
    assert_eq!(refused.len(), 1);
    assert_eq!(refused[0].node_id, "worker");
    assert_eq!(refused[0].refused.kind, ScoreRefusal::NotAJudge);
    assert_eq!(refused[0].refused.subject, ScoreSubject::Run(run));
    assert_eq!(refused[0].refused.measures["quality"], Measure::Number(1.0));

    // It is in the record of the activation that tried.
    let recorded = kernel.log().unwrap().into_iter().any(|record| {
        matches!(
            record,
            RuntimeRecordV1::ActivationCommitted(commit)
                if commit.refused_scores.len() == 1 && commit.scores.is_empty()
        )
    });
    assert!(recorded);
}

#[test]
fn a_score_for_a_subject_the_store_does_not_know_is_refused_and_recorded() {
    let dir = tempfile::tempdir().unwrap();
    let (kernel, _) = start(&dir);
    kernel
        .send(
            "worker",
            "brief",
            json!({"quality": 0.9, "score_a_ghost": true}),
        )
        .unwrap();
    assert!(kernel.wait_idle(PATIENCE));

    // The two honest scores stand; the third is refused, by the kernel.
    assert_eq!(kernel.scores().len(), 2);
    let refused = kernel.refused_scores();
    assert_eq!(refused.len(), 1);
    assert_eq!(refused[0].node_id, "judge");
    assert_eq!(refused[0].refused.kind, ScoreRefusal::UnknownSubject);
    assert!(refused[0]
        .refused
        .reason
        .contains("the store knows no message"));
}

#[test]
fn a_run_that_changed_its_own_structure_is_scored_under_both_digests() {
    let dir = tempfile::tempdir().unwrap();
    let (kernel, _) = start(&dir);
    let before = kernel.digest();
    let run = kernel.send("worker", "plan", json!({})).unwrap();
    assert!(kernel.wait_idle(PATIENCE));
    let after = kernel.digest();
    assert_eq!(kernel.version(), 2);
    assert_ne!(before, after);

    let scores = kernel.scores();
    let of_the_run = scores
        .iter()
        .find(|score| score.subject == ScoreSubject::Run(run.clone()))
        .unwrap();
    assert_eq!(of_the_run.digests, vec![before, after]);
    // The message the judge was sent was written after the change, so it
    // ran under the second structure only.
    let of_the_message = scores
        .iter()
        .find(|score| matches!(score.subject, ScoreSubject::Message(_)))
        .unwrap();
    assert_eq!(of_the_message.digests, vec![after]);

    // A later run never saw the first structure.
    let later = kernel
        .send("worker", "brief", json!({"quality": 1.0}))
        .unwrap();
    assert!(kernel.wait_idle(PATIENCE));
    let of_the_later = kernel
        .scores()
        .into_iter()
        .find(|score| score.subject == ScoreSubject::Run(later.clone()))
        .unwrap();
    assert_eq!(of_the_later.digests, vec![after]);
}

#[test]
fn the_host_scores_under_a_label_and_a_refused_score_writes_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let (kernel, _) = start(&dir);
    let run = kernel
        .send("worker", "brief", json!({"quality": 0.4}))
        .unwrap();
    assert!(kernel.wait_idle(PATIENCE));
    let records = kernel.log().unwrap().len();

    for refused in [
        kernel.score(
            ScoreSubject::Run(RunId::new()),
            "by hand",
            [("quality", Measure::Number(1.0))],
        ),
        kernel.score(
            ScoreSubject::Run(run.clone()),
            "by hand",
            Vec::<(String, Measure)>::new(),
        ),
        kernel.score(
            ScoreSubject::Run(run.clone()),
            "by hand",
            [("quality", Measure::Number(f64::INFINITY))],
        ),
    ] {
        assert!(refused.is_err());
    }
    assert_eq!(kernel.log().unwrap().len(), records, "nothing was written");

    let score = kernel
        .score(
            ScoreSubject::Run(run.clone()),
            "by hand",
            [("quality", Measure::Number(0.6))],
        )
        .unwrap();
    assert_eq!(
        score.judge,
        Judge::Host {
            label: "by hand".into()
        }
    );
    assert_eq!(score.digests, vec![kernel.digest()]);
    assert_eq!(kernel.scores().last(), Some(&score));
    assert!(matches!(
        kernel.log().unwrap().last(),
        Some(RuntimeRecordV1::ScoreRecorded(recorded)) if *recorded == score
    ));
}

#[test]
fn the_hosts_way_of_scoring_is_refused_from_inside_a_handler() {
    let dir = tempfile::tempdir().unwrap();
    let (kernel, slot) = start(&dir);
    let kernel = Arc::new(kernel);
    *slot.lock().unwrap() = Some(Arc::clone(&kernel));
    kernel
        .send(
            "worker",
            "brief",
            json!({"quality": 0.1, "score_as_the_host": true}),
        )
        .unwrap();
    assert!(kernel.wait_idle(PATIENCE));

    assert_eq!(kernel.state("judge", "host_way_refused"), Some(json!(true)));
    assert!(kernel
        .scores()
        .iter()
        .all(|score| matches!(score.judge, Judge::Node { .. })));
    assert!(kernel.fault().is_none());
    // Let go of the kernel the handler was holding, so it can stop.
    slot.lock().unwrap().take();
}
