//! Comparing replays: grouped by what was tested, read from stores.
mod support;

use std::path::{Path, PathBuf};
use std::sync::Arc;

use graphreact_kernel::{
    changeset_digest, compare, Branch, BranchPlan, CallCounts, Changeset, Kernel, KernelConfig,
    Tested, Warning,
};
use graphreact_persistence::{
    DurableEffectAdapter, EffectAdapterRegistry, Judge, Measure, RunId, ScoreSubject,
};
use serde_json::json;
use support::{
    add_editor, everything_in, models, published, studio, studio_floor, FakeModel, DRAFT_QUALITY,
    PATIENCE, REVIEW_TOKENS, WRITE_TOKENS,
};

fn close(left: f64, right: f64) -> bool {
    (left - right).abs() < 1e-9
}

fn studio_at(root: &Path, model: Arc<dyn DurableEffectAdapter>) -> Kernel {
    let components = studio();
    Kernel::create(
        &KernelConfig::new(root),
        components.clone(),
        models(model),
        studio_floor(&components),
    )
    .unwrap()
}

/// Make a branch, replay it, and shut it down.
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

#[test]
fn runs_are_grouped_by_what_was_tested_and_each_group_shows_what_its_runs_came_to() {
    let dir = tempfile::tempdir().unwrap();
    let parent_root = dir.path().join("parent");
    let parent = studio_at(&parent_root, Arc::new(FakeModel::default()));
    // A run that will not be chosen, and the one that will.
    parent
        .send("writer", "brief", json!({"topic": "logs"}))
        .unwrap();
    assert!(parent.wait_idle(PATIENCE));
    let run = parent
        .send("writer", "brief", json!({"topic": "kernels"}))
        .unwrap();
    assert!(parent.wait_idle(PATIENCE));
    assert_eq!(published(&parent), [DRAFT_QUALITY, DRAFT_QUALITY]);
    let first_structure = parent.digest();
    parent.shutdown();

    // Five replays with an editor, against one fake model, whose reviews
    // go 0.7, 0.8, 0.9, 0.8, 0.7. And two replays with no change.
    let change = add_editor(&studio());
    let model: Arc<FakeModel> = Arc::new(FakeModel::default());
    let mut stores: Vec<PathBuf> = vec![parent_root.clone()];
    for repeat in 0..5 {
        let root = dir.path().join(format!("edited-{repeat}"));
        let plan = BranchPlan::new("with an editor", [run.clone()]).with_changeset(change.clone());
        replayed(&parent_root, &root, &plan, model.clone());
        stores.push(root);
    }
    for repeat in 0..2 {
        let root = dir.path().join(format!("plain-{repeat}"));
        replayed(
            &parent_root,
            &root,
            &BranchPlan::new("no change", [run.clone()]),
            model.clone(),
        );
        stores.push(root);
    }
    // The writer's call was reused every time; only the reviews were new.
    assert_eq!(model.writes.load(std::sync::atomic::Ordering::SeqCst), 0);
    assert_eq!(model.reviews.load(std::sync::atomic::Ordering::SeqCst), 5);

    let before: Vec<_> = stores.iter().map(|root| everything_in(root)).collect();
    let comparison = compare(&stores).unwrap();
    let after: Vec<_> = stores.iter().map(|root| everything_in(root)).collect();
    assert_eq!(before, after, "comparing changed a store");

    // The original recording first, then each label as first met.
    let labels: Vec<Option<&str>> = comparison
        .groups
        .iter()
        .map(|group| group.tested.label())
        .collect();
    assert_eq!(labels, [None, Some("with an editor"), Some("no change")]);

    // The original: the one run the branches chose, not the earlier one.
    let original = comparison.original().unwrap();
    assert_eq!((original.stores, original.runs), (1, 1));
    assert_eq!(original.tested, Tested::Original);
    assert_eq!(original.tested.changeset(), None);
    assert!(close(original.measures["quality"].average, DRAFT_QUALITY));
    assert!(close(original.measures["good"].average, 0.0));
    assert!(close(original.steps.average, 5.0));
    assert!(close(original.calls.average, 1.0));
    assert!(close(original.reused_calls.average, 0.0));
    #[allow(clippy::cast_precision_loss)]
    let (write, review) = (WRITE_TOKENS as f64, REVIEW_TOKENS as f64);
    assert!(close(original.counters["tokens"].total.average, write));
    assert!(close(original.counters["tokens"].reused.average, 0.0));
    assert_eq!(original.digest_lists, vec![vec![first_structure]]);

    // With an editor: five repeats as one group.
    let edited = comparison.one_labelled("with an editor").unwrap();
    assert_eq!((edited.stores, edited.runs), (5, 5));
    assert_eq!(
        edited.tested,
        Tested::change("with an editor", changeset_digest(&change))
    );
    let quality = edited.measures["quality"];
    assert_eq!(quality.count, 5);
    assert!(close(quality.average, 0.78));
    assert!(close(quality.least, 0.7) && close(quality.most, 0.9));
    assert!(close(edited.measures["good"].average, 1.0));
    // Three more steps: the editor's two activations and its call.
    assert!(close(edited.steps.average, 8.0));
    assert!(close(edited.steps.least, 8.0) && close(edited.steps.most, 8.0));
    assert!(close(edited.calls.average, 2.0));
    assert!(close(edited.reused_calls.average, 1.0));
    // The cost: the writer's tokens again, shown as reused, and a review.
    assert!(close(
        edited.counters["tokens"].total.average,
        write + review
    ));
    assert!(close(edited.counters["tokens"].reused.average, write));
    // Every run in the group ran under the one changed structure.
    assert_eq!(edited.digest_lists.len(), 1);
    assert_eq!(edited.digest_lists[0].len(), 1);
    assert_ne!(edited.digest_lists[0][0], first_structure);
    assert_eq!(
        (edited.stopped_at_cap, edited.failed, edited.unfinished),
        (0, 0, 0)
    );

    // No change: the same as the original, with its one call reused.
    let plain = comparison.one_labelled("no change").unwrap();
    assert_eq!((plain.stores, plain.runs), (2, 2));
    assert_eq!(
        plain.tested.changeset(),
        Some(changeset_digest(&Changeset::new()))
    );
    assert!(close(plain.measures["quality"].average, DRAFT_QUALITY));
    assert!(close(plain.steps.average, original.steps.average));
    assert!(close(plain.reused_calls.average, 1.0));
    assert!(close(plain.counters["tokens"].reused.average, write));
    assert_eq!(plain.digest_lists, original.digest_lists);

    // How the calls were settled, in all. In the original every call was
    // made. With an editor, each of the five repeats reused the writer's
    // call and made the review afresh. With no change, nothing was made
    // afresh at all.
    let counts = |fresh, reused| CallCounts {
        fresh,
        reused,
        not_made: 0,
    };
    assert_eq!(original.call_counts, counts(1, 0));
    assert_eq!(edited.call_counts, counts(5, 5));
    assert_eq!(plain.call_counts, counts(0, 2));
    // So the two repeats with no change are the same by construction,
    // and the comparison says their range means nothing. The repeats
    // with an editor each made a call of their own, and the original is
    // not a replay; neither is warned about.
    assert_eq!(plain.warnings, vec![Warning::EveryRepeatReused]);
    assert!(edited.warnings.is_empty());
    assert!(original.warnings.is_empty());

    let shown = comparison.to_string();
    assert!(shown.contains("with an editor (changeset "));
    assert!(shown.contains("5 run(s) from 5 store(s)"));
    assert!(shown.contains("measure quality: 0.780 (0.700 to 0.900, n=5)"));
    assert!(shown.contains("calls in all: 5 ran fresh, 5 were reused, 0 were not made"));
    assert!(shown.contains(
        "warning: no repeat made any call afresh, so the range across repeats says nothing about variance"
    ));
}

#[test]
fn the_judges_own_spread_is_shown_where_it_scored_one_subject_more_than_once() {
    let dir = tempfile::tempdir().unwrap();
    let kernel = studio_at(dir.path(), Arc::new(FakeModel::default()));
    let run = kernel
        .send("writer", "brief", json!({"topic": "a"}))
        .unwrap();
    assert!(kernel.wait_idle(PATIENCE));
    let subject = ScoreSubject::Run(run.clone());
    // The same judge, the same subject, twice: it does not agree with
    // itself. Another judge scores it once.
    for quality in [0.4, 0.9] {
        kernel
            .score(
                subject.clone(),
                "by hand",
                [("quality", Measure::Number(quality))],
            )
            .unwrap();
    }
    kernel
        .score(
            subject.clone(),
            "a second opinion",
            [("quality", Measure::Number(0.6))],
        )
        .unwrap();
    kernel.shutdown();

    let comparison = compare([dir.path()]).unwrap();
    let group = comparison.original().unwrap();
    // With no branch given, every run in the store is taken.
    assert_eq!(group.runs, 1);
    // Every score of the run counts towards the measure: the critic's,
    // the two by hand, and the second opinion.
    assert_eq!(group.measures["quality"].count, 4);
    assert_eq!(group.judge_spread.len(), 1);
    let spread = &group.judge_spread[0];
    assert_eq!(spread.subject, subject);
    assert_eq!(
        spread.judge,
        Judge::Host {
            label: "by hand".into()
        }
    );
    assert_eq!((spread.measure.as_str(), spread.count), ("quality", 2));
    assert!(close(spread.least, 0.4) && close(spread.most, 0.9));
    assert!(comparison
        .to_string()
        .contains("judge's own spread on quality"));
}

#[test]
fn runs_stopped_at_the_cap_are_counted_and_a_label_used_for_two_changes_shows_both() {
    let dir = tempfile::tempdir().unwrap();
    let parent_root = dir.path().join("parent");
    let parent = studio_at(&parent_root, Arc::new(FakeModel::default()));
    // Five steps are needed and three are allowed.
    let run: RunId = parent
        .send_with_cap("writer", "brief", json!({"topic": "a"}), 3)
        .unwrap();
    assert!(parent.wait_idle(PATIENCE));
    parent.shutdown();

    // The same label, carelessly, for two different changes.
    let model: Arc<FakeModel> = Arc::new(FakeModel::default());
    let (one, two) = (dir.path().join("one"), dir.path().join("two"));
    replayed(
        &parent_root,
        &one,
        &BranchPlan::new("a try", [run.clone()]),
        model.clone(),
    );
    replayed(
        &parent_root,
        &two,
        &BranchPlan::new("a try", [run.clone()]).with_changeset(add_editor(&studio())),
        model,
    );

    let comparison = compare([&parent_root, &one, &two]).unwrap();
    let original = comparison.original().unwrap();
    assert_eq!(original.stopped_at_cap, 1);
    assert!(close(original.steps.average, 3.0));
    assert!(original.measures.is_empty(), "the critic was never reached");

    // One label over two changesets is two groups, not one: they tested
    // different things.
    assert_eq!(comparison.groups.len(), 3);
    assert_eq!(comparison.groups[0].tested, Tested::Original);
    assert!(comparison.one_labelled("a try").is_none());
    let tried = comparison.labelled("a try");
    assert_eq!(tried.len(), 2);
    assert_eq!(
        tried[0].tested,
        Tested::change("a try", changeset_digest(&Changeset::new()))
    );
    assert_eq!(
        tried[1].tested,
        Tested::change("a try", changeset_digest(&add_editor(&studio())))
    );
    // The replays stop at the same cap. A reused call is a step, so the
    // replay with no change stops exactly where the recording did.
    for group in tried {
        assert_eq!((group.stores, group.runs, group.stopped_at_cap), (1, 1, 1));
        assert!(close(group.steps.average, 3.0));
    }
}

/// A model that never answers.
#[derive(Debug)]
struct SilentModel;

impl DurableEffectAdapter for SilentModel {
    fn replay_policy(&self) -> graphreact_persistence::ReplayPolicy {
        graphreact_persistence::ReplayPolicy::Idempotent
    }

    fn safe_on_branch(&self) -> bool {
        true
    }

    fn execute<'a>(
        &'a self,
        _effect_id: &'a graphreact_persistence::EffectId,
        _operation: &'a str,
        _input: &'a serde_json::Value,
    ) -> graphreact_persistence::ReportFuture<'a> {
        Box::pin(std::future::pending())
    }
}

#[test]
fn a_replay_that_was_interrupted_or_never_finished_is_flagged() {
    let dir = tempfile::tempdir().unwrap();
    let parent_root = dir.path().join("parent");
    let parent = studio_at(&parent_root, Arc::new(FakeModel::default()));
    // The second brief arrived after the first run had ended, so a
    // replay does not send it until the first has ended there too.
    let first = parent
        .send("writer", "brief", json!({"topic": "a"}))
        .unwrap();
    assert!(parent.wait_idle(PATIENCE));
    let second = parent
        .send("writer", "brief", json!({"topic": "b"}))
        .unwrap();
    assert!(parent.wait_idle(PATIENCE));
    parent.shutdown();

    // A sound replay of both, for comparison.
    let sound = dir.path().join("sound");
    replayed(
        &parent_root,
        &sound,
        &BranchPlan::new("no change", [first.clone(), second.clone()]),
        Arc::new(FakeModel::default()),
    );

    // A replay that makes every call afresh, against a model that never
    // answers. The first run never ends, the wait runs out, and the
    // replay gives up with the second run unsent.
    let stuck = dir.path().join("stuck");
    Branch::create(
        &parent_root,
        &stuck,
        &BranchPlan::new("afresh", [first.clone(), second.clone()])
            .without_reuse()
            .with_wait(std::time::Duration::from_millis(300)),
    )
    .unwrap();
    let kernel = Branch::open(
        &KernelConfig::new(&stuck),
        &parent_root,
        studio(),
        models(Arc::new(SilentModel)),
        EffectAdapterRegistry::default(),
    )
    .unwrap();
    assert!(kernel.replay().is_err());
    kernel.shutdown();

    let comparison = compare([&parent_root, &sound, &stuck]).unwrap();
    // The sound replay is not flagged for interruption.
    let sound_group = comparison.one_labelled("no change").unwrap();
    assert_eq!(sound_group.warnings, vec![Warning::EveryRepeatReused]);
    assert_eq!(sound_group.runs, 2);

    // The stuck one is, twice over: its log says the replay gave up, and
    // it can be seen that one run was never sent and one never ended.
    let stuck_group = comparison.one_labelled("afresh").unwrap();
    assert_eq!(
        stuck_group.warnings,
        vec![
            Warning::ReplayInterrupted {
                store: stuck.clone(),
                times: 1
            },
            Warning::ReplayIncomplete {
                store: stuck.clone(),
                unsent: 1,
                unfinished: 1
            },
        ]
    );
    // Its figures cover only the run that began.
    assert_eq!((stuck_group.runs, stuck_group.unfinished), (1, 1));
    assert_eq!(stuck_group.call_counts.fresh, 1);
    let shown = comparison.to_string();
    assert!(shown.contains("was interrupted 1 time(s); it is not one unbroken replay"));
    assert!(shown.contains("did not finish: 1 run(s) never sent, 1 begun and not ended"));
}
