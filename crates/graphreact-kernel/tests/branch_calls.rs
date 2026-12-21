//! What a call does on a branch: reuse a recorded result, go to a
//! stand-in, be made for real if that is safe, or not be made at all.
mod support;

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use graphreact_kernel::{
    ActivationCtx, Branch, BranchPlan, Changeset, Component, Components, Contract, EffectRequest,
    HandlerError, Incoming, Kernel, KernelConfig, Structure,
};
use graphreact_persistence::{
    DurableEffectAdapter, EffectAdapterError, EffectAdapterRegistry, EffectId, EffectOutcome,
    EffectReport, EffectSource, ReplayPolicy, ReportFuture, RunId, RunStatus, RuntimeRecordV1,
    NOT_AVAILABLE_ON_BRANCH,
};
use serde_json::{json, Value};
use support::PATIENCE;

/// A press that prints what it is asked to, numbers each sheet, and uses
/// ink. It may or may not say it is safe on a branch.
#[derive(Debug, Default)]
struct Press {
    safe: bool,
    fails: bool,
    calls: AtomicUsize,
}

impl Press {
    fn changing_the_world() -> Arc<Self> {
        Arc::new(Self::default())
    }

    fn safe() -> Arc<Self> {
        Arc::new(Self {
            safe: true,
            ..Self::default()
        })
    }

    fn failing() -> Arc<Self> {
        Arc::new(Self {
            fails: true,
            ..Self::default()
        })
    }

    fn calls(&self) -> usize {
        self.calls.load(Ordering::SeqCst)
    }
}

impl DurableEffectAdapter for Press {
    fn replay_policy(&self) -> ReplayPolicy {
        ReplayPolicy::Idempotent
    }

    fn safe_on_branch(&self) -> bool {
        self.safe
    }

    fn execute<'a>(
        &'a self,
        _effect_id: &'a EffectId,
        operation: &'a str,
        input: &'a Value,
    ) -> ReportFuture<'a> {
        Box::pin(async move {
            let serial = self.calls.fetch_add(1, Ordering::SeqCst) + 1;
            if self.fails {
                return EffectReport::err(EffectAdapterError::Operation {
                    operation: operation.to_owned(),
                    message: "out of paper".into(),
                })
                .with_counter("ink", 3);
            }
            EffectReport::ok(json!({ "pressed": input["item"], "serial": serial }))
                .with_counter("ink", 7)
        })
    }
}

fn presses(press: Arc<Press>) -> EffectAdapterRegistry {
    let mut registry = EffectAdapterRegistry::default();
    registry.register("press", press);
    registry
}

/// A maker that has each order pressed a number of times and keeps what
/// comes back, sheet by sheet. Version 2 presses one sheet more.
fn maker(extra: u64) -> Component {
    Component::new(
        Contract::new()
            .accepts_external(["order"])
            .accepts(["made", "not_made"]),
        move |ctx: &mut ActivationCtx<'_>, message: &Incoming| -> Result<(), HandlerError> {
            match message.message_type.as_str() {
                "order" => {
                    let times = message.payload["times"].as_u64().unwrap_or(1) + extra;
                    for sheet in 0..times {
                        ctx.effect(EffectRequest {
                            key: format!("sheet-{sheet}"),
                            adapter: "press".into(),
                            operation: "print".into(),
                            input: json!({ "item": message.payload["item"] }),
                            result_type: "made".into(),
                            error_type: "not_made".into(),
                        })?;
                    }
                }
                kind @ ("made" | "not_made") => {
                    let mut kept = ctx
                        .state(kind)
                        .and_then(|value| value.as_array().cloned())
                        .unwrap_or_default();
                    kept.push(message.payload.clone());
                    ctx.set_state(kind, Value::Array(kept));
                }
                other => return Err(format!("maker cannot handle `{other}`").into()),
            }
            Ok(())
        },
    )
}

fn workshop() -> Components {
    Components::new()
        .register("Maker", maker(0))
        .register("Maker", maker(1).version("2"))
}

fn bench(components: &Components, version: &str) -> Structure {
    Structure::new().with_node(components.node_at("maker", "Maker", version).unwrap())
}

fn kept(kernel: &Kernel, kind: &str) -> Vec<Value> {
    kernel
        .state("maker", kind)
        .and_then(|value| value.as_array().cloned())
        .unwrap_or_default()
}

/// The serial numbers of the sheets the maker has, lowest first.
fn serials(kernel: &Kernel) -> Vec<u64> {
    let mut serials: Vec<u64> = kept(kernel, "made")
        .iter()
        .filter_map(|sheet| sheet["serial"].as_u64())
        .collect();
    serials.sort_unstable();
    serials
}

/// A parent store in which one order was made with `press`.
fn recorded(root: &Path, press: Arc<Press>, order: Value) -> (Kernel, RunId) {
    let components = workshop();
    let kernel = Kernel::create(
        &KernelConfig::new(root),
        components.clone(),
        presses(press),
        bench(&components, "1"),
    )
    .unwrap();
    let run = kernel.send("maker", "order", order).unwrap();
    assert!(kernel.wait_idle(PATIENCE));
    (kernel, run)
}

fn branch(
    parent: &Path,
    root: &Path,
    plan: &BranchPlan,
    registered: Arc<Press>,
    stand_in: Option<Arc<Press>>,
) -> Kernel {
    Branch::create(parent, root, plan).unwrap();
    let kernel = Branch::open(
        &KernelConfig::new(root),
        parent,
        workshop(),
        presses(registered),
        stand_in.map(presses).unwrap_or_default(),
    )
    .unwrap();
    kernel.replay().unwrap();
    assert!(kernel.wait_idle(PATIENCE));
    kernel
}

/// How each effect of a store's log was dispatched and completed.
fn sources(kernel: &Kernel) -> (Vec<EffectSource>, Vec<EffectSource>) {
    let mut dispatched = Vec::new();
    let mut completed = Vec::new();
    for record in kernel.log().unwrap() {
        match record {
            RuntimeRecordV1::EffectDispatched { source, .. } => dispatched.push(source),
            RuntimeRecordV1::EffectCompleted { source, .. } => completed.push(source),
            _ => {}
        }
    }
    (dispatched, completed)
}

#[test]
fn a_call_the_recording_completed_is_reused_and_nothing_is_called() {
    let dir = tempfile::tempdir().unwrap();
    let (parent_root, branch_root) = (dir.path().join("parent"), dir.path().join("branch"));
    let press = Press::changing_the_world();
    let (parent, run) = recorded(
        &parent_root,
        press.clone(),
        json!({"item": "card", "times": 3}),
    );
    assert_eq!(press.calls(), 3);
    assert_eq!(kept(&parent, "made").len(), 3);

    // The same press is registered on the branch. It is not touched.
    let replayed = branch(
        &parent_root,
        &branch_root,
        &BranchPlan::new("no change", [run.clone()]),
        press.clone(),
        None,
    );
    assert_eq!(press.calls(), 3, "the press was called again on the branch");

    // Three identical calls, three different sheets: the first call here
    // got the first call's sheet, the second the second's, the third the
    // third's. So the maker ends up knowing exactly what it knew before.
    assert_eq!(kept(&replayed, "made"), kept(&parent, "made"));
    assert_eq!(serials(&replayed), [1, 2, 3]);

    // Every call is recorded, as a step like any other, and marked.
    let (dispatched, completed) = sources(&replayed);
    assert_eq!(dispatched, [EffectSource::Reused; 3]);
    assert_eq!(completed, [EffectSource::Reused; 3]);
    assert_eq!(replayed.run_steps(&run), parent.run_steps(&run));
    assert_eq!(replayed.run_status(&run), Some(RunStatus::Succeeded));

    // What the calls counted when they were made is metered again here,
    // and also kept apart as reused.
    let meter = replayed.meter("maker").unwrap();
    assert_eq!(meter.effect_dispatches, 3);
    assert_eq!(meter.reused_calls, 3);
    let ink = BTreeMap::from([("ink".to_owned(), 21)]);
    assert_eq!(meter.counters, ink);
    assert_eq!(meter.reused_counters, ink);
    let original = parent.meter("maker").unwrap();
    assert_eq!(original.counters, ink);
    assert_eq!(original.reused_calls, 0);
    assert!(original.reused_counters.is_empty());

    // Apart from that mark, and the clock, the records are the same.
    let report = Branch::check_reproduction(&parent_root, &branch_root).unwrap();
    assert!(report.reproduced(), "{report}");
}

#[test]
fn with_reuse_off_a_call_is_made_only_if_its_adapter_says_it_is_safe() {
    let dir = tempfile::tempdir().unwrap();
    let parent_root = dir.path().join("parent");
    let (_parent, run) = recorded(
        &parent_root,
        Press::changing_the_world(),
        json!({"item": "card"}),
    );
    let afresh = BranchPlan::new("every call afresh", [run.clone()]).without_reuse();

    // An adapter that says it is safe is called for real.
    let safe = Press::safe();
    let replayed = branch(
        &parent_root,
        &dir.path().join("safe"),
        &afresh,
        safe.clone(),
        None,
    );
    assert_eq!(safe.calls(), 1);
    assert_eq!(sources(&replayed).1, [EffectSource::Called]);
    assert_eq!(kept(&replayed, "made")[0]["serial"], json!(1));

    // One that says nothing may change the outside world. It is never
    // called. The node is told, in a way it can tell from a failure of
    // the adapter's own, and the run is none the worse for it.
    let unsafe_press = Press::changing_the_world();
    let replayed = branch(
        &parent_root,
        &dir.path().join("unsafe"),
        &afresh,
        unsafe_press.clone(),
        None,
    );
    assert_eq!(unsafe_press.calls(), 0);
    assert!(kept(&replayed, "made").is_empty());
    let told = kept(&replayed, "not_made");
    assert_eq!(told.len(), 1);
    assert_eq!(told[0]["kind"], json!(NOT_AVAILABLE_ON_BRANCH));
    assert_eq!(replayed.run_status(&run), Some(RunStatus::Succeeded));
    let (dispatched, completed) = sources(&replayed);
    assert_eq!(dispatched, [EffectSource::NotAvailable]);
    assert_eq!(completed, [EffectSource::NotAvailable]);
    let not_available = replayed.log().unwrap().into_iter().any(|record| {
        matches!(
            record,
            RuntimeRecordV1::EffectCompleted {
                outcome: EffectOutcome::Failed { code, .. },
                ..
            } if code == NOT_AVAILABLE_ON_BRANCH
        )
    });
    assert!(not_available);
    let meter = replayed.meter("maker").unwrap();
    assert_eq!((meter.effect_dispatches, meter.unavailable_calls), (1, 1));

    // Unless the host supplied a stand-in for that adapter: then the
    // stand-in is called, and the registered adapter still is not.
    let (unsafe_press, stand_in) = (Press::changing_the_world(), Press::changing_the_world());
    let replayed = branch(
        &parent_root,
        &dir.path().join("stand-in"),
        &afresh,
        unsafe_press.clone(),
        Some(stand_in.clone()),
    );
    assert_eq!((unsafe_press.calls(), stand_in.calls()), (0, 1));
    assert_eq!(sources(&replayed).1, [EffectSource::StandIn]);
    assert_eq!(kept(&replayed, "made").len(), 1);
    assert_eq!(replayed.meter("maker").unwrap().stand_in_calls, 1);

    // A stand-in is used in place of a safe adapter too.
    let (safe, stand_in) = (Press::safe(), Press::changing_the_world());
    branch(
        &parent_root,
        &dir.path().join("stand-in-for-safe"),
        &afresh,
        safe.clone(),
        Some(stand_in.clone()),
    );
    assert_eq!((safe.calls(), stand_in.calls()), (0, 1));
}

#[test]
fn reuse_comes_first_and_only_a_call_not_seen_before_goes_further() {
    let dir = tempfile::tempdir().unwrap();
    let parent_root = dir.path().join("parent");
    let press = Press::changing_the_world();
    let (parent, run) = recorded(
        &parent_root,
        press.clone(),
        json!({"item": "card", "times": 2}),
    );
    assert_eq!(press.calls(), 2);

    // With a stand-in on hand, calls the recording completed are still
    // reused: the stand-in is not asked.
    let stand_in = Press::changing_the_world();
    branch(
        &parent_root,
        &dir.path().join("same"),
        &BranchPlan::new("no change", [run.clone()]),
        press.clone(),
        Some(stand_in.clone()),
    );
    assert_eq!((press.calls(), stand_in.calls()), (2, 0));

    // The change under test: version 2 of the maker, which presses one
    // sheet more. Its first two calls are the recorded two. The third was
    // never made before, and the press may change the world, so it is
    // not made now.
    let components = workshop();
    let newer = Changeset::between(&bench(&components, "1"), &bench(&components, "2"));
    let plan = BranchPlan::new("maker 2", [run.clone()]).with_changeset(newer);
    let replayed = branch(
        &parent_root,
        &dir.path().join("newer"),
        &plan,
        press.clone(),
        None,
    );
    assert_eq!(press.calls(), 2);
    let (_, mut completed) = sources(&replayed);
    completed.sort_by_key(|source| format!("{source:?}"));
    assert_eq!(
        completed,
        [
            EffectSource::NotAvailable,
            EffectSource::Reused,
            EffectSource::Reused
        ]
    );
    // The replay stopped following at the maker's first activation, which
    // asked for three sheets where the recording has two. From there the
    // order is the scheduler's, so the two reused sheets may arrive
    // either way round. They are the same two sheets.
    assert_eq!(serials(&replayed), serials(&parent));
    assert_eq!(kept(&replayed, "not_made").len(), 1);
    // It took the step all the same: three dispatches against two.
    assert_eq!(
        replayed.run_steps(&run).unwrap().steps,
        parent.run_steps(&run).unwrap().steps + 2
    );

    // With a stand-in, that third call goes to it.
    let stand_in = Press::changing_the_world();
    let replayed = branch(
        &parent_root,
        &dir.path().join("newer-with-stand-in"),
        &plan,
        press.clone(),
        Some(stand_in.clone()),
    );
    assert_eq!((press.calls(), stand_in.calls()), (2, 1));
    assert_eq!(kept(&replayed, "made").len(), 3);
    let meter = replayed.meter("maker").unwrap();
    assert_eq!((meter.reused_calls, meter.stand_in_calls), (2, 1));
    // Ink: two reused sheets at 7 each, and the stand-in's own 7.
    assert_eq!(meter.counters["ink"], 21);
    assert_eq!(meter.reused_counters["ink"], 14);
}

#[test]
fn a_recorded_failure_is_reused_as_the_failure_it_was() {
    let dir = tempfile::tempdir().unwrap();
    let parent_root = dir.path().join("parent");
    let press = Press::failing();
    let (parent, run) = recorded(&parent_root, press.clone(), json!({"item": "card"}));
    assert_eq!(press.calls(), 1);
    let failure = kept(&parent, "not_made");
    assert!(failure[0]["error"]
        .as_str()
        .unwrap()
        .contains("out of paper"));
    assert_eq!(failure[0].get("kind"), None);

    let replayed = branch(
        &parent_root,
        &dir.path().join("branch"),
        &BranchPlan::new("no change", [run]),
        press.clone(),
        None,
    );
    assert_eq!(press.calls(), 1);
    assert_eq!(kept(&replayed, "not_made"), failure);
    assert_eq!(sources(&replayed).1, [EffectSource::Reused]);
    // A call that fails has often spent something too.
    assert_eq!(replayed.meter("maker").unwrap().reused_counters["ink"], 3);
}

#[test]
fn a_branch_opened_as_any_store_still_never_makes_a_call_that_may_change_the_world() {
    let dir = tempfile::tempdir().unwrap();
    let (parent_root, branch_root) = (dir.path().join("parent"), dir.path().join("branch"));
    let (_parent, run) = recorded(
        &parent_root,
        Press::changing_the_world(),
        json!({"item": "card"}),
    );
    branch(
        &parent_root,
        &branch_root,
        &BranchPlan::new("no change", [run]),
        Press::changing_the_world(),
        None,
    )
    .shutdown();

    // Not through the branch's own way in: recovered like any store, with
    // no recording to reuse from and no stand-ins.
    let press = Press::changing_the_world();
    let recovered = Kernel::recover(
        &KernelConfig::new(&branch_root),
        workshop(),
        presses(press.clone()),
    )
    .unwrap();
    recovered
        .send("maker", "order", json!({"item": "poster"}))
        .unwrap();
    assert!(recovered.wait_idle(PATIENCE));
    assert_eq!(press.calls(), 0);
    let told = kept(&recovered, "not_made");
    assert_eq!(told.last().unwrap()["kind"], json!(NOT_AVAILABLE_ON_BRANCH));
    recovered.shutdown();

    // A safe adapter is called there, as it would be on the branch.
    let safe = Press::safe();
    let recovered = Kernel::recover(
        &KernelConfig::new(&branch_root),
        workshop(),
        presses(safe.clone()),
    )
    .unwrap();
    recovered
        .send("maker", "order", json!({"item": "poster"}))
        .unwrap();
    assert!(recovered.wait_idle(PATIENCE));
    assert_eq!(safe.calls(), 1);
}
