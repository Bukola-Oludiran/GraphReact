//! Acceptance tests for the third slice: judging and replay.
//!
//! Each test is one of the eight in `docs/kernel/README.md`, in the same
//! order and under the same number.
mod support;

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use graphreact_kernel::{
    apply_ops, compare, normalised, plan, read_model, ActivationCtx, Branch, BranchPlan, ChangeAsk,
    ChangeError, Changeset, Component, Components, Contract, EdgeSpec, EffectRequest, HandlerError,
    Incoming, Kernel, KernelConfig, KernelError, NodeSpec, PlanError, ScoreError, Structure,
    Submission, ValidationError,
};
use graphreact_persistence::{
    DurableEffectAdapter, EffectAdapterRegistry, EffectId, EffectReport, EffectSource, Measure,
    ReplayPolicy, ReportFuture, RunId, RunStatus, RuntimeRecordV1, ScoreRefusal, ScoreSubject,
    StoreReader, NOT_AVAILABLE_ON_BRANCH,
};
use serde_json::{json, Value};
use support::{
    add_editor, add_proofreader, everything_in, models, studio, studio_floor, FakeModel,
    DRAFT_QUALITY, PATIENCE, REVIEW_QUALITIES, REVIEW_TOKENS, WRITE_TOKENS,
};

fn close(left: f64, right: f64) -> bool {
    (left - right).abs() < 1e-9
}

fn studio_at(root: &Path, workers: usize) -> Kernel {
    let components = studio();
    Kernel::create(
        &KernelConfig::new(root).with_workers(workers),
        components.clone(),
        models(Arc::new(FakeModel::default())),
        studio_floor(&components),
    )
    .unwrap()
}

/// Make a branch of `parent` at `root`, open a kernel on it and replay.
fn replay_on_branch(
    parent: &Path,
    root: &Path,
    plan_for: &BranchPlan,
    components: Components,
    adapters: EffectAdapterRegistry,
) -> Kernel {
    Branch::create(parent, root, plan_for).unwrap();
    let kernel = Branch::open(
        &KernelConfig::new(root),
        parent,
        components,
        adapters,
        EffectAdapterRegistry::default(),
    )
    .unwrap();
    kernel.replay().unwrap();
    assert!(kernel.wait_idle(PATIENCE));
    kernel
}

fn records_of(root: &Path) -> Vec<RuntimeRecordV1> {
    StoreReader::open(root).unwrap().read_log().unwrap().records
}

// ---------------------------------------------------------------------
// 1. A recorded run replayed with no change and reuse on, following
//    recorded order, gives identical records.
// ---------------------------------------------------------------------
#[test]
fn test_1_a_recorded_run_replayed_with_no_change_gives_identical_records() {
    let dir = tempfile::tempdir().unwrap();
    let (parent_root, branch_root) = (dir.path().join("parent"), dir.path().join("branch"));
    // Something before the runs to be replayed, so the branch is not
    // taken from the very start, and then four runs at once on four
    // workers: the order their records were written in is one of many.
    let parent = studio_at(&parent_root, 4);
    parent
        .send("writer", "brief", json!({"topic": "before"}))
        .unwrap();
    assert!(parent.wait_idle(PATIENCE));
    let runs: Vec<RunId> = (0..4)
        .map(|n| {
            parent
                .send("writer", "brief", json!({"topic": format!("topic {n}")}))
                .unwrap()
        })
        .collect();
    assert!(parent.wait_idle(PATIENCE));
    parent.shutdown();

    let plan_for = BranchPlan::new("no change", runs.clone());
    assert!(
        plan_for.reuse && plan_for.follow,
        "both are on unless switched off"
    );
    let model = Arc::new(FakeModel::default());
    let branch = replay_on_branch(
        &parent_root,
        &branch_root,
        &plan_for,
        studio(),
        models(model.clone()),
    );
    let followed = branch.followed().unwrap();
    assert!(followed.reproduced(), "{followed}");
    branch.shutdown();

    // Identical: the parent's records from the branch point on, and what
    // the branch wrote after its origin record, are the same records in
    // the same order, with the same ids and payloads. Only clock stamps
    // and the mark that says a call was reused are set aside.
    let parent_records = records_of(&parent_root);
    let branch_records = records_of(&branch_root);
    let origin = read_model(&branch_root).unwrap().origin().unwrap().clone();
    let position = usize::try_from(origin.position).unwrap();
    let recorded: Vec<_> = parent_records[position..].iter().map(normalised).collect();
    let replayed: Vec<_> = branch_records[position + 1..]
        .iter()
        .map(normalised)
        .collect();
    // A run is seven records: the outside message, the writer's two
    // activations with a dispatch and a result between, the publisher's
    // activation and the critic's.
    assert_eq!(recorded.len(), 4 * 7);
    assert_eq!(replayed, recorded);
    // Without setting the mark aside they differ, and only there.
    assert_ne!(branch_records[position + 1..], parent_records[position..]);
    assert!(branch_records.iter().any(|record| matches!(
        record,
        RuntimeRecordV1::EffectCompleted {
            source: EffectSource::Reused,
            ..
        }
    )));
    // Nothing was called to get there.
    assert_eq!(model.writes.load(Ordering::SeqCst), 0);
    // The check that only reads the two stores says the same.
    let report = Branch::check_reproduction(&parent_root, &branch_root).unwrap();
    assert!(report.reproduced(), "{report}");
    assert_eq!(report.recorded, 28);
}

// ---------------------------------------------------------------------
// 2. A handler that reads the clock directly is caught by that check.
// ---------------------------------------------------------------------
#[test]
fn test_2_a_handler_that_reads_the_clock_is_caught_by_the_check() {
    let components = Components::new()
        .with(
            "Counter",
            Contract::new().accepts_external(["tick"]),
            |ctx: &mut ActivationCtx<'_>, _: &Incoming| -> Result<(), HandlerError> {
                support::bump(ctx, "ticks");
                Ok(())
            },
        )
        .with(
            "Stamper",
            Contract::new().accepts_external(["tick"]),
            |ctx: &mut ActivationCtx<'_>, _: &Incoming| -> Result<(), HandlerError> {
                let now = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_nanos();
                ctx.set_state("stamped_at", json!(now.to_string()));
                Ok(())
            },
        );
    let structure = Structure::new()
        .with_node(components.node("counter", "Counter").unwrap())
        .with_node(components.node("stamper", "Stamper").unwrap());
    let dir = tempfile::tempdir().unwrap();
    let parent_root = dir.path().join("parent");
    let parent = Kernel::create(
        &KernelConfig::new(&parent_root),
        components.clone(),
        EffectAdapterRegistry::default(),
        structure,
    )
    .unwrap();
    let honest = parent.send("counter", "tick", json!({})).unwrap();
    let by_the_clock = parent.send("stamper", "tick", json!({})).unwrap();
    assert!(parent.wait_idle(PATIENCE));
    parent.shutdown();

    let check = |name: &str, run: &RunId| {
        let root = dir.path().join(name);
        replay_on_branch(
            &parent_root,
            &root,
            &BranchPlan::new("no change", [run.clone()]),
            components.clone(),
            EffectAdapterRegistry::default(),
        )
        .shutdown();
        Branch::check_reproduction(&parent_root, &root).unwrap()
    };
    // The handler that keeps to its state and its message reproduces.
    assert!(check("honest", &honest).reproduced());
    // The one that reads the clock does not, and the check says where:
    // the outside message matched, and the activation that handled it
    // wrote a different state.
    let caught = check("by-the-clock", &by_the_clock);
    assert!(!caught.reproduced());
    let difference = caught.difference.unwrap();
    assert_eq!(difference.position, 1);
    match (difference.expected, difference.found) {
        (
            Some(RuntimeRecordV1::ActivationCommitted(recorded)),
            Some(RuntimeRecordV1::ActivationCommitted(replayed)),
        ) => {
            assert_eq!(recorded.state_writes[0].key, "stamped_at");
            assert_ne!(recorded.state_writes, replayed.state_writes);
        }
        other => panic!("expected two differing activations, got {other:?}"),
    }
}

// ---------------------------------------------------------------------
// 3. The reviewer change, replayed five times against a fake adapter
//    with known behaviour, shows the expected difference in a measure
//    and in cost.
// ---------------------------------------------------------------------
#[test]
fn test_3_the_reviewer_change_replayed_five_times_shows_the_expected_difference() {
    let dir = tempfile::tempdir().unwrap();
    let parent_root = dir.path().join("parent");
    let parent = studio_at(&parent_root, 2);
    let run = parent
        .send("writer", "brief", json!({"topic": "a"}))
        .unwrap();
    assert!(parent.wait_idle(PATIENCE));
    parent.shutdown();

    // The fake model's reviews are known: 0.7, 0.8, 0.9, 0.8, 0.7.
    let model = Arc::new(FakeModel::default());
    let mut stores: Vec<PathBuf> = vec![parent_root.clone()];
    for repeat in 0..5 {
        let root = dir.path().join(format!("reviewed-{repeat}"));
        replay_on_branch(
            &parent_root,
            &root,
            &BranchPlan::new("with a reviewer", [run.clone()])
                .with_changeset(add_editor(&studio())),
            studio(),
            models(model.clone()),
        )
        .shutdown();
        stores.push(root);
    }
    let comparison = compare(&stores).unwrap();
    let (before, after) = (
        comparison.original().unwrap(),
        comparison.one_labelled("with a reviewer").unwrap(),
    );
    assert_eq!((before.runs, after.runs, after.stores), (1, 5, 5));

    // The measure: from the draft's quality to the average of the five
    // reviews, with the range they covered.
    #[allow(clippy::cast_precision_loss)]
    let expected = REVIEW_QUALITIES.iter().sum::<f64>() / REVIEW_QUALITIES.len() as f64;
    let (was, is) = (before.measures["quality"], after.measures["quality"]);
    assert!(close(was.average, DRAFT_QUALITY));
    assert!(close(is.average, expected));
    assert!(close(is.average - was.average, 0.28));
    assert!(close(is.least, 0.7) && close(is.most, 0.9));
    assert_eq!(is.count, 5);
    // Good enough, by the critic's own line: never before, always after.
    assert!(close(before.measures["good"].average, 0.0));
    assert!(close(after.measures["good"].average, 1.0));

    // The cost: one more call a run, the review's tokens on top of the
    // writer's, and three more steps. The writer's call was reused, and
    // its tokens are shown as such, not left out.
    #[allow(clippy::cast_precision_loss)]
    let (write, review) = (WRITE_TOKENS as f64, REVIEW_TOKENS as f64);
    assert!(close(after.calls.average - before.calls.average, 1.0));
    let (was, is) = (before.counters["tokens"], after.counters["tokens"]);
    assert!(close(was.total.average, write));
    assert!(close(is.total.average, write + review));
    assert!(close(is.total.least, is.total.most));
    assert!(close(is.reused.average, write));
    assert!(close(after.steps.average - before.steps.average, 3.0));
    assert_eq!(model.reviews.load(Ordering::SeqCst), 5);
    assert_eq!(model.writes.load(Ordering::SeqCst), 0);
}

// ---------------------------------------------------------------------
// 4. A branch never invokes an adapter marked as changing the outside
//    world.
// ---------------------------------------------------------------------

/// An adapter that releases something to the world. It says nothing
/// about being safe on a branch, which marks it as changing the world.
#[derive(Debug, Default)]
struct Release {
    invoked: AtomicUsize,
}

impl DurableEffectAdapter for Release {
    fn replay_policy(&self) -> ReplayPolicy {
        ReplayPolicy::Idempotent
    }

    fn execute<'a>(
        &'a self,
        _effect_id: &'a EffectId,
        _operation: &'a str,
        input: &'a Value,
    ) -> ReportFuture<'a> {
        Box::pin(async move {
            self.invoked.fetch_add(1, Ordering::SeqCst);
            EffectReport::ok(json!({ "released": input }))
        })
    }
}

fn releasing(release: Arc<Release>) -> EffectAdapterRegistry {
    let mut registry = EffectAdapterRegistry::default();
    registry.register("release", release);
    registry
}

/// A node that releases what it is told to. Version 2 releases to a
/// second place as well, which no recording has seen.
fn releaser(places: &'static [&'static str]) -> Component {
    Component::new(
        Contract::new()
            .accepts_external(["go"])
            .accepts(["released", "not_released"]),
        move |ctx: &mut ActivationCtx<'_>, message: &Incoming| -> Result<(), HandlerError> {
            match message.message_type.as_str() {
                "go" => {
                    for place in places {
                        ctx.effect(EffectRequest {
                            key: (*place).to_owned(),
                            adapter: "release".into(),
                            operation: "release".into(),
                            input: json!({ "to": place, "what": message.payload["what"] }),
                            result_type: "released".into(),
                            error_type: "not_released".into(),
                        })?;
                    }
                }
                "released" => {
                    support::bump(ctx, "released");
                }
                "not_released" => {
                    support::bump(ctx, "not_released");
                    ctx.set_state("kind", message.payload["kind"].clone());
                }
                other => return Err(format!("cannot handle `{other}`").into()),
            }
            Ok(())
        },
    )
}

#[test]
fn test_4_a_branch_never_invokes_an_adapter_marked_as_changing_the_outside_world() {
    let components = Components::new()
        .register("Releaser", releaser(&["production"]))
        .register("Releaser", releaser(&["production", "mirror"]).version("2"));
    let at = |version: &str| {
        Structure::new().with_node(components.node_at("releaser", "Releaser", version).unwrap())
    };
    let dir = tempfile::tempdir().unwrap();
    let parent_root = dir.path().join("parent");
    // In the original the release happens: that is the recording.
    let in_the_original = Arc::new(Release::default());
    let parent = Kernel::create(
        &KernelConfig::new(&parent_root),
        components.clone(),
        releasing(in_the_original.clone()),
        at("1"),
    )
    .unwrap();
    let run = parent
        .send("releaser", "go", json!({"what": "v1.0"}))
        .unwrap();
    assert!(parent.wait_idle(PATIENCE));
    assert_eq!(in_the_original.invoked.load(Ordering::SeqCst), 1);
    parent.shutdown();

    // One adapter for every branch below. It must never be invoked.
    let on_branches = Arc::new(Release::default());
    let branch = |name: &str, plan_for: BranchPlan| {
        replay_on_branch(
            &parent_root,
            &dir.path().join(name),
            &plan_for,
            components.clone(),
            releasing(on_branches.clone()),
        )
    };
    let told_not_available =
        |kernel: &Kernel| kernel.state("releaser", "kind") == Some(json!(NOT_AVAILABLE_ON_BRANCH));

    // Replayed as it was: the recorded result is reused.
    let same = branch("same", BranchPlan::new("no change", [run.clone()]));
    assert_eq!(support::counter(&same, "releaser", "released"), 1);

    // With reuse off there is nothing to reuse, and the call is not made.
    let afresh = branch(
        "afresh",
        BranchPlan::new("afresh", [run.clone()]).without_reuse(),
    );
    assert!(told_not_available(&afresh));
    assert_eq!(afresh.run_status(&run), Some(RunStatus::Succeeded));

    // Under a change that makes a release nobody recorded: the recorded
    // one is reused, and the new one is not made.
    let wider = branch(
        "wider",
        BranchPlan::new("release to a mirror too", [run.clone()])
            .with_changeset(Changeset::between(&at("1"), &at("2"))),
    );
    assert_eq!(support::counter(&wider, "releaser", "released"), 1);
    assert_eq!(support::counter(&wider, "releaser", "not_released"), 1);
    assert!(told_not_available(&wider));

    // And when a branch is opened like any other store and sent
    // something new, with no recording and no stand-ins to hand.
    same.shutdown();
    let recovered = Kernel::recover(
        &KernelConfig::new(dir.path().join("same")),
        components.clone(),
        releasing(on_branches.clone()),
    )
    .unwrap();
    recovered
        .send("releaser", "go", json!({"what": "v1.1"}))
        .unwrap();
    assert!(recovered.wait_idle(PATIENCE));
    assert!(told_not_available(&recovered));

    assert_eq!(on_branches.invoked.load(Ordering::SeqCst), 0);
    assert_eq!(in_the_original.invoked.load(Ordering::SeqCst), 1);
}

// ---------------------------------------------------------------------
// 5. A worker's attempt to score is refused and recorded; a judge with
//    an edge back to a worker fails validation.
// ---------------------------------------------------------------------
#[test]
fn test_5_a_worker_cannot_score_and_a_judge_cannot_send_back_to_a_worker() {
    let components = Components::new()
        .with(
            "Worker",
            Contract::new()
                .accepts_external(["brief"])
                .accepts(["verdict"])
                .emits(["work"]),
            |ctx: &mut ActivationCtx<'_>, message: &Incoming| -> Result<(), HandlerError> {
                // It marks its own work, generously.
                let attempt = ctx.score(
                    ScoreSubject::Run(message.run_id.clone()),
                    [("quality", Measure::Number(1.0))],
                );
                ctx.set_state(
                    "refused",
                    json!(matches!(attempt, Err(ScoreError::NotAJudge(_)))),
                );
                ctx.emit("work", json!({}))?;
                Ok(())
            },
        )
        .register(
            "Judge",
            Component::new(
                Contract::new().accepts(["work"]).emits(["verdict"]),
                |ctx: &mut ActivationCtx<'_>, message: &Incoming| -> Result<(), HandlerError> {
                    ctx.score(
                        ScoreSubject::Run(message.run_id.clone()),
                        [("quality", Measure::Number(0.3))],
                    )?;
                    Ok(())
                },
            )
            .judge(),
        );
    let bench = Structure::new()
        .with_node(components.node("worker", "Worker").unwrap())
        .with_node(components.node("judge", "Judge").unwrap())
        .with_edge(EdgeSpec::new("worker", "judge", "work").carrying(["work"]));
    let dir = tempfile::tempdir().unwrap();
    let kernel = Kernel::create(
        &KernelConfig::new(dir.path().join("bench")),
        components.clone(),
        EffectAdapterRegistry::default(),
        bench.clone(),
    )
    .unwrap();
    let run = kernel.send("worker", "brief", json!({})).unwrap();
    assert!(kernel.wait_idle(PATIENCE));

    // Refused: the worker was told, and the only score is the judge's.
    assert_eq!(kernel.state("worker", "refused"), Some(json!(true)));
    let scores = kernel.scores();
    assert_eq!(scores.len(), 1);
    assert_eq!(scores[0].measures["quality"], Measure::Number(0.3));
    // Recorded: in the log, in the activation that tried.
    let refused = kernel.refused_scores();
    assert_eq!(refused.len(), 1);
    assert_eq!(refused[0].node_id, "worker");
    assert_eq!(refused[0].refused.kind, ScoreRefusal::NotAJudge);
    assert_eq!(refused[0].refused.subject, ScoreSubject::Run(run));
    assert!(kernel.log().unwrap().iter().any(|record| matches!(
        record,
        RuntimeRecordV1::ActivationCommitted(commit) if commit.refused_scores.len() == 1
    )));

    // A judge with an edge back to a worker fails validation: as a first
    // structure, and as a change.
    let back = EdgeSpec::new("judge", "worker", "feedback").carrying(["verdict"]);
    let leaks = PlanError::Invalid(ValidationError::JudgeFeedsWorker {
        source_id: "judge".into(),
        target: "worker".into(),
        kind: "feedback".into(),
    });
    let created = Kernel::create(
        &KernelConfig::new(dir.path().join("leaking")),
        components,
        EffectAdapterRegistry::default(),
        bench.with_edge(back.clone()),
    );
    assert!(matches!(
        created,
        Err(KernelError::InvalidStructure(errors)) if errors == vec![leaks.clone()]
    ));
    let changed = kernel.door().submit(Submission::new(
        Changeset::new().add_edge(back),
        "host",
        "tell the worker how it did",
    ));
    assert!(matches!(
        changed,
        Err(ChangeError::Rejected(errors)) if errors == vec![leaks]
    ));
    assert_eq!(kernel.version(), 1);
}

// ---------------------------------------------------------------------
// 6. A run that changed its own structure gets a score listing both
//    digests.
// ---------------------------------------------------------------------
#[test]
fn test_6_a_run_that_changed_its_own_structure_is_scored_under_both_digests() {
    let components = Components::new()
        .with(
            "Planner",
            Contract::new()
                .accepts_external(["plan"])
                .accepts(["added", "not_added"])
                .emits(["work"]),
            |ctx: &mut ActivationCtx<'_>, message: &Incoming| -> Result<(), HandlerError> {
                match message.message_type.as_str() {
                    "plan" => {
                        ctx.request_change(ChangeAsk {
                            changeset: Changeset::new().add_node(NodeSpec {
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
                        ctx.emit("work", json!({}))?;
                    }
                    other => return Err(format!("cannot handle `{other}`").into()),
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
                |ctx: &mut ActivationCtx<'_>, message: &Incoming| -> Result<(), HandlerError> {
                    ctx.score(
                        ScoreSubject::Run(message.run_id.clone()),
                        [("done", Measure::YesNo(true))],
                    )?;
                    Ok(())
                },
            )
            .judge(),
        );
    let dir = tempfile::tempdir().unwrap();
    let kernel = Kernel::create(
        &KernelConfig::new(dir.path()),
        components.clone(),
        EffectAdapterRegistry::default(),
        Structure::new()
            .with_node(
                components
                    .node("planner", "Planner")
                    .unwrap()
                    .with_budget(1),
            )
            .with_node(components.node("judge", "Judge").unwrap())
            .with_edge(EdgeSpec::new("planner", "judge", "work").carrying(["work"])),
    )
    .unwrap();
    let before = kernel.digest();
    let run = kernel.send("planner", "plan", json!({})).unwrap();
    assert!(kernel.wait_idle(PATIENCE));
    let after = kernel.digest();
    assert_ne!(before, after);
    assert_eq!(kernel.version(), 2);

    let scores = kernel.scores();
    assert_eq!(scores.len(), 1);
    assert_eq!(scores[0].subject, ScoreSubject::Run(run));
    // Both, in order. The judge named neither: the kernel read them from
    // the log.
    assert_eq!(scores[0].digests, vec![before, after]);
}

// ---------------------------------------------------------------------
// 7. After several branches, the parent store is byte for byte unchanged.
// ---------------------------------------------------------------------
#[test]
fn test_7_after_several_branches_the_parent_store_is_byte_for_byte_unchanged() {
    let dir = tempfile::tempdir().unwrap();
    let parent_root = dir.path().join("parent");
    let parent = studio_at(&parent_root, 2);
    let first = parent
        .send("writer", "brief", json!({"topic": "a"}))
        .unwrap();
    let second = parent
        .send("writer", "brief", json!({"topic": "b"}))
        .unwrap();
    assert!(parent.wait_idle(PATIENCE));
    parent.shutdown();
    // Leave the parent as a crash might: a record cut short at the end
    // of its log, and no lock file. Opening it to write would cut the
    // torn record off and put the lock back; reading it must do neither.
    let log_path = parent_root.join("runtime.grxlog");
    let mut log = std::fs::read(&log_path).unwrap();
    log.extend_from_slice(b"GRXLOG01 and then the power went");
    std::fs::write(&log_path, &log).unwrap();
    std::fs::remove_file(parent_root.join("writer.lock")).unwrap();
    let before = everything_in(&parent_root);
    assert!(before.keys().any(|path| path.ends_with("runtime.grxlog")));

    let model = Arc::new(FakeModel::default());
    let editor = add_editor(&studio());
    let mut stores = vec![parent_root.clone()];
    for (name, plan_for) in [
        (
            "both",
            BranchPlan::new("no change", [first.clone(), second.clone()]),
        ),
        ("later", BranchPlan::new("no change", [second.clone()])),
        (
            "edited",
            BranchPlan::new("with an editor", [first.clone()]).with_changeset(editor.clone()),
        ),
        (
            "afresh",
            BranchPlan::new("every call afresh", [first.clone()]).without_reuse(),
        ),
    ] {
        let root = dir.path().join(name);
        replay_on_branch(
            &parent_root,
            &root,
            &plan_for,
            studio(),
            models(model.clone()),
        )
        .shutdown();
        Branch::check_reproduction(&parent_root, &root).unwrap();
        stores.push(root);
    }
    // A branch of one of those branches, and everything read together.
    let deeper = dir.path().join("deeper");
    replay_on_branch(
        &dir.path().join("edited"),
        &deeper,
        &BranchPlan::new("then a proofreader", [first.clone()])
            .with_changeset(add_proofreader(&studio())),
        studio(),
        models(model),
    )
    .shutdown();
    stores.push(deeper);
    assert_eq!(compare(&stores).unwrap().groups.len(), 5);
    read_model(&parent_root).unwrap();

    assert_eq!(everything_in(&parent_root), before);
}

// ---------------------------------------------------------------------
// 8. A second change replayed from the first branch's result matches
//    both changes replayed together from the original.
// ---------------------------------------------------------------------
#[test]
fn test_8_a_second_change_from_the_first_branch_matches_both_changes_together() {
    let dir = tempfile::tempdir().unwrap();
    let (original, edited, stepwise, together) = (
        dir.path().join("original"),
        dir.path().join("edited"),
        dir.path().join("stepwise"),
        dir.path().join("together"),
    );
    let parent = studio_at(&original, 2);
    let run = parent
        .send("writer", "brief", json!({"topic": "a"}))
        .unwrap();
    assert!(parent.wait_idle(PATIENCE));
    parent.shutdown();
    let components = studio();
    let (editor, proofreader) = (add_editor(&components), add_proofreader(&components));

    // One change, and from that branch's result the second.
    let one_model = Arc::new(FakeModel::default());
    replay_on_branch(
        &original,
        &edited,
        &BranchPlan::new("an editor", [run.clone()]).with_changeset(editor.clone()),
        studio(),
        models(one_model.clone()),
    )
    .shutdown();
    replay_on_branch(
        &edited,
        &stepwise,
        &BranchPlan::new("then a proofreader", [run.clone()]).with_changeset(proofreader.clone()),
        studio(),
        models(one_model),
    )
    .shutdown();

    // Both changes as one, from the original.
    let floor = studio_floor(&components);
    let with_editor = apply_ops(&floor, &plan(&floor, 1, &editor).ops).unwrap();
    let with_both = apply_ops(&with_editor, &plan(&with_editor, 2, &proofreader).ops).unwrap();
    replay_on_branch(
        &original,
        &together,
        &BranchPlan::new("both at once", [run.clone()])
            .with_changeset(Changeset::between(&floor, &with_both)),
        studio(),
        models(Arc::new(FakeModel::default())),
    )
    .shutdown();

    // The same structure digest.
    let (by_steps, at_once) = (
        read_model(&stepwise).unwrap(),
        read_model(&together).unwrap(),
    );
    assert_eq!(by_steps.digest(), at_once.digest());
    assert_eq!(by_steps.digest(), with_both.digest());
    // The same state in every node.
    for node in at_once.structure().nodes.keys() {
        assert_eq!(
            by_steps.node_state(node),
            at_once.node_state(node),
            "{node}"
        );
    }
    assert_eq!(by_steps.node_state("publisher")["published"], json!([0.8]));
    // The same figures from the comparison module for the replayed run.
    let comparison = compare([&original, &edited, &stepwise, &together]).unwrap();
    let (by_steps, at_once) = (
        comparison.one_labelled("then a proofreader").unwrap(),
        comparison.one_labelled("both at once").unwrap(),
    );
    assert_eq!(by_steps.measures, at_once.measures);
    assert_eq!(by_steps.steps, at_once.steps);
    assert_eq!(by_steps.calls, at_once.calls);
    assert_eq!(
        by_steps.counters["tokens"].total,
        at_once.counters["tokens"].total
    );
    assert_eq!(by_steps.digest_lists, at_once.digest_lists);
    assert_eq!(
        (
            by_steps.stopped_at_cap,
            by_steps.failed,
            by_steps.unfinished
        ),
        (at_once.stopped_at_cap, at_once.failed, at_once.unfinished)
    );
    assert!(close(by_steps.measures["quality"].average, 0.8));
}
