//! A branch can itself be branched.
mod support;

use std::path::Path;
use std::sync::Arc;

use graphreact_kernel::{
    apply_ops, compare, plan, read_model, Branch, BranchPlan, Changeset, Kernel, KernelConfig,
    Model,
};
use graphreact_persistence::{
    DurableEffectAdapter, EffectAdapterRegistry, RunId, RuntimeRecordV1, StoreReader,
};
use serde_json::json;
use support::{
    add_editor, add_proofreader, everything_in, models, studio, studio_floor, FakeModel, PATIENCE,
};

fn replayed(parent: &Path, root: &Path, plan: &BranchPlan, model: Arc<dyn DurableEffectAdapter>) {
    Branch::create(parent, root, plan).unwrap();
    let kernel = Branch::open(
        &KernelConfig::new(root),
        parent,
        studio(),
        models(model),
        EffectAdapterRegistry::default(),
    )
    .unwrap();
    kernel.replay().unwrap();
    assert!(kernel.wait_idle(PATIENCE));
    kernel.shutdown();
}

/// One recorded run in a studio with no editor.
fn original(root: &Path) -> RunId {
    let components = studio();
    let kernel = Kernel::create(
        &KernelConfig::new(root),
        components.clone(),
        models(Arc::new(FakeModel::default())),
        studio_floor(&components),
    )
    .unwrap();
    let run = kernel
        .send("writer", "brief", json!({"topic": "a"}))
        .unwrap();
    assert!(kernel.wait_idle(PATIENCE));
    kernel.shutdown();
    run
}

fn state_of_every_node(model: &Model) -> Vec<(String, serde_json::Value)> {
    model
        .structure()
        .nodes
        .keys()
        .map(|node| (node.clone(), json!(model.node_state(node))))
        .collect()
}

#[test]
fn a_branch_of_a_branch_holds_both_origins_and_replays_what_the_first_branch_recorded() {
    let dir = tempfile::tempdir().unwrap();
    let (first, second, third) = (
        dir.path().join("original"),
        dir.path().join("edited"),
        dir.path().join("edited-again"),
    );
    let run = original(&first);
    let model: Arc<FakeModel> = Arc::new(FakeModel::default());
    replayed(
        &first,
        &second,
        &BranchPlan::new("with an editor", [run.clone()]).with_changeset(add_editor(&studio())),
        model.clone(),
    );
    let (first_before, second_before) = (everything_in(&first), everything_in(&second));

    // Branch the branch, with no further change. Its recording is what
    // the first branch wrote: one call reused there, one made there.
    replayed(
        &second,
        &third,
        &BranchPlan::new("the same again", [run.clone()]),
        model.clone(),
    );
    // Both calls are in that recording, so here both are reused and the
    // model is not asked again.
    assert_eq!(model.reviews.load(std::sync::atomic::Ordering::SeqCst), 1);
    let report = Branch::check_reproduction(&second, &third).unwrap();
    assert!(report.reproduced(), "{report}");
    let reused = StoreReader::open(&third)
        .unwrap()
        .read_log()
        .unwrap()
        .records
        .iter()
        .filter(|record| {
            matches!(
                record,
                RuntimeRecordV1::EffectCompleted {
                    source: graphreact_persistence::EffectSource::Reused,
                    ..
                }
            )
        })
        .count();
    assert_eq!(reused, 2);

    // It holds the first branch's records up to the run, which include
    // the first branch's own origin and its change, and then its own
    // origin. Each origin names the store it was taken from.
    let (of_first, of_second, of_third) = (
        read_model(&first).unwrap(),
        read_model(&second).unwrap(),
        read_model(&third).unwrap(),
    );
    assert!(!of_first.is_branch());
    assert_eq!(of_second.origins().len(), 1);
    assert_eq!(of_third.origins().len(), 2);
    assert_eq!(of_third.origins()[0], of_second.origins()[0]);
    let id_of = |root: &Path| StoreReader::open(root).unwrap().deployment_id().clone();
    assert_eq!(of_second.origin().unwrap().parent, id_of(&first));
    assert_eq!(of_third.origin().unwrap().parent, id_of(&second));
    assert_eq!(of_third.origin().unwrap().position, 2);
    // No change of its own, so it is at the version the first branch's
    // change made, with the same structure.
    assert_eq!(of_third.version(), 2);
    assert_eq!(of_third.digest(), of_second.digest());
    assert_eq!(
        state_of_every_node(&of_third),
        state_of_every_node(&of_second)
    );

    // Neither the original nor the first branch was written to.
    assert_eq!(everything_in(&first), first_before);
    assert_eq!(everything_in(&second), second_before);
}

#[test]
fn a_second_change_from_the_first_branch_matches_both_changes_made_together() {
    let dir = tempfile::tempdir().unwrap();
    let (first, edited, step_by_step, together) = (
        dir.path().join("original"),
        dir.path().join("edited"),
        dir.path().join("step-by-step"),
        dir.path().join("together"),
    );
    let run = original(&first);
    let components = studio();
    let (editor, proofreader) = (add_editor(&components), add_proofreader(&components));

    // One at a time: an editor, and then from that branch's result a
    // proofreader. The same fake model throughout, so its reviews go on
    // from where they were: the editor's is its first, the proofreader's
    // its second.
    let one_model: Arc<FakeModel> = Arc::new(FakeModel::default());
    replayed(
        &first,
        &edited,
        &BranchPlan::new("with an editor", [run.clone()]).with_changeset(editor.clone()),
        one_model.clone(),
    );
    replayed(
        &edited,
        &step_by_step,
        &BranchPlan::new("then a proofreader", [run.clone()]).with_changeset(proofreader.clone()),
        one_model.clone(),
    );
    // The proofreader does not fit the original, which has no editor.
    assert!(Branch::create(
        &first,
        dir.path().join("too-soon"),
        &BranchPlan::new("a proofreader alone", [run.clone()]).with_changeset(proofreader.clone()),
    )
    .is_err());

    // Both at once, from the original, with a fresh model. A changeset
    // is a set of operations, not a script, so "both" is the one change
    // that takes the first structure to where the two arrive: the edge
    // the first adds and the second removes is not in it at all.
    let floor = studio_floor(&components);
    let with_editor = apply_ops(&floor, &plan(&floor, 1, &editor).ops).unwrap();
    let with_both = apply_ops(&with_editor, &plan(&with_editor, 2, &proofreader).ops).unwrap();
    let both = Changeset::between(&floor, &with_both);
    assert!(both.ops.len() < editor.ops.len() + proofreader.ops.len());
    replayed(
        &first,
        &together,
        &BranchPlan::new("editor and proofreader", [run.clone()]).with_changeset(both),
        Arc::new(FakeModel::default()),
    );

    // The same structure, by digest. The version numbers differ by one,
    // because one branch got there in two changes and the other in one.
    let (stepwise, at_once) = (
        read_model(&step_by_step).unwrap(),
        read_model(&together).unwrap(),
    );
    assert_eq!(stepwise.digest(), at_once.digest());
    assert_eq!((stepwise.version(), at_once.version()), (3, 2));
    // The same state in every node.
    assert_eq!(
        state_of_every_node(&stepwise),
        state_of_every_node(&at_once)
    );
    assert_eq!(stepwise.node_state("proofreader")["reviewed"], json!(1));
    // The branch point is before the run, so nothing of the original's
    // own publishing is here: only what the replay published.
    assert_eq!(stepwise.node_state("publisher")["published"], json!([0.8]));
    assert_eq!(stepwise.run_status(&run), at_once.run_status(&run));
    assert_eq!(stepwise.scores().len(), at_once.scores().len());

    // And the same figures from the comparison module for the run.
    let comparison = compare([&first, &edited, &step_by_step, &together]).unwrap();
    let (stepwise, at_once) = (
        comparison.one_labelled("then a proofreader").unwrap(),
        comparison.one_labelled("editor and proofreader").unwrap(),
    );
    assert_eq!(stepwise.measures, at_once.measures);
    assert_eq!(stepwise.steps, at_once.steps);
    assert_eq!(stepwise.calls, at_once.calls);
    assert_eq!(
        stepwise.counters["tokens"].total,
        at_once.counters["tokens"].total
    );
    assert_eq!(
        (
            stepwise.stopped_at_cap,
            stepwise.failed,
            stepwise.unfinished
        ),
        (at_once.stopped_at_cap, at_once.failed, at_once.unfinished)
    );
    assert_eq!(stepwise.digest_lists, at_once.digest_lists);
    assert!((stepwise.measures["quality"].average - 0.8).abs() < 1e-9);
    assert!((stepwise.steps.average - 11.0).abs() < 1e-9);

    // One figure differs, by construction: how much was reused. The
    // second branch could reuse the editor's review, which the first
    // branch had made; the branch from the original had to make it.
    assert!((stepwise.reused_calls.average - 2.0).abs() < 1e-9);
    assert!((at_once.reused_calls.average - 1.0).abs() < 1e-9);
}
