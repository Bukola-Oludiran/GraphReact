//! The views: how a store's flow stands, by node and by run, read from
//! the store alone.

mod support;

use std::time::Duration;

use graphreact_kernel::{flow_view, Kernel, KernelConfig, Standing};
use graphreact_persistence::RunId;
use serde_json::json;
use support::{
    bench, bench_floor, desk_registry, eventually, everything_in, AnswerOnDrop, Desk, PATIENCE,
};

#[test]
fn the_views_match_a_staged_situation_and_leave_the_store_as_it_was() {
    let desk = Desk::default();
    let components = bench();
    let dir = tempfile::tempdir().unwrap();
    // The reviewer has two seats and room for one to wait. The builder
    // has one seat and room for five.
    let kernel = Kernel::create(
        &KernelConfig::new(dir.path()),
        components.clone(),
        desk_registry(&desk),
        bench_floor(&components, (1, 5), (2, 1)),
    )
    .unwrap();
    let _guard = AnswerOnDrop(desk.clone());
    let runs: Vec<RunId> = ["d1", "d2", "d3", "d4", "d5", "d6"]
        .iter()
        .map(|name| {
            kernel
                .send("builder", "brief", json!({ "name": name }))
                .unwrap()
        })
        .collect();
    // d1 and d2 are in the reviewer's hands and d3 in its queue. d4 is
    // waiting to leave the builder, which keeps its seat for it, and the
    // last two briefs are queued at the builder.
    assert!(desk.wait_asked("d1") && desk.wait_asked("d2"));
    assert!(eventually(|| {
        let mut waiting = 0;
        kernel.wait_until(Duration::ZERO, |model| {
            waiting = model.waiting_sends().count();
            true
        });
        waiting == 1 && !kernel.is_running("builder") && !kernel.is_running("reviewer")
    }));

    // The view is taken from the directory, with the kernel running.
    let before = everything_in(dir.path());
    let view = flow_view(dir.path()).unwrap();
    assert_eq!(
        everything_in(dir.path()),
        before,
        "the store is byte for byte as it was"
    );

    // By node.
    let reviewer = &view.nodes["reviewer"];
    assert_eq!((reviewer.seats_in_use, reviewer.capacity), (2, 2));
    assert_eq!((reviewer.queue_depth, reviewer.queue_limit), (1, 1));
    assert_eq!(reviewer.sends_waiting, 0);
    assert_eq!(reviewer.held, 0);
    assert_eq!(reviewer.seated, 2);
    let builder = &view.nodes["builder"];
    assert_eq!((builder.seats_in_use, builder.capacity), (1, 1));
    assert_eq!((builder.queue_depth, builder.queue_limit), (2, 5));
    assert_eq!(builder.sends_waiting, 1, "its draft d4 has not got in");
    // Four briefs have had the builder's seat, one after another.
    assert_eq!(builder.seated, 4);

    // By run: where each run's unfinished message is, and since when.
    let standing = |run: &RunId| {
        let messages = &view.runs[run];
        messages
            .iter()
            .map(|message| (message.at.as_str(), message.to.as_str(), message.standing))
            .collect::<Vec<_>>()
    };
    // The first two drafts are in the reviewer's hands. Their briefs are
    // finished with.
    assert_eq!(
        standing(&runs[0]),
        [("reviewer", "reviewer", Standing::InHand)]
    );
    assert_eq!(
        standing(&runs[1]),
        [("reviewer", "reviewer", Standing::InHand)]
    );
    assert_eq!(
        standing(&runs[2]),
        [("reviewer", "reviewer", Standing::Queued)]
    );
    // The fourth run has two: its brief, still in the builder's hand,
    // and its draft, waiting to be sent from the builder to the reviewer.
    assert_eq!(
        standing(&runs[3]),
        [
            ("builder", "builder", Standing::InHand),
            ("builder", "reviewer", Standing::WaitingToBeSent)
        ]
    );
    assert_eq!(
        standing(&runs[4]),
        [("builder", "builder", Standing::Queued)]
    );
    assert_eq!(
        standing(&runs[5]),
        [("builder", "builder", Standing::Queued)]
    );
    for messages in view.runs.values() {
        for message in messages {
            assert!(message.since_ms > 0 && message.since_ms <= view.as_of_ms);
        }
    }

    // Let it all through, slowly enough for the waits to be seen.
    std::thread::sleep(Duration::from_millis(40));
    desk.answer_everyone();
    assert!(kernel.wait_idle(PATIENCE));
    let before = everything_in(dir.path());
    let done = flow_view(dir.path()).unwrap();
    assert_eq!(everything_in(dir.path()), before);
    assert!(
        done.runs.is_empty(),
        "nothing is queued, in hand or waiting"
    );
    let reviewer = &done.nodes["reviewer"];
    assert_eq!((reviewer.seats_in_use, reviewer.queue_depth), (0, 0));
    assert_eq!(reviewer.seated, 6);
    // d3 waited in the queue while the test slept; d1 and d2 did not
    // wait at all. So the longest wait is at least the sleep, and the
    // average is less than the longest.
    let (average, longest) = (
        reviewer.average_wait_ms.unwrap(),
        reviewer.longest_wait_ms.unwrap(),
    );
    assert!(longest >= 40, "longest wait {longest} ms");
    assert!(
        average < longest,
        "average {average} ms, longest {longest} ms"
    );
    assert_eq!(done.nodes["builder"].sends_waiting, 0);
}

#[test]
fn a_view_shows_a_seat_that_is_held() {
    use graphreact_kernel::{
        ActivationCtx, Components, Contract, HandlerError, Incoming, Structure,
    };
    use graphreact_persistence::EffectAdapterRegistry;
    let components = Components::new().with(
        "Keeper",
        Contract::new().accepts_external(["part"]),
        |ctx: &mut ActivationCtx<'_>, _: &Incoming| -> Result<(), HandlerError> {
            ctx.hold();
            Ok(())
        },
    );
    let dir = tempfile::tempdir().unwrap();
    let kernel = Kernel::create(
        &KernelConfig::new(dir.path()),
        components.clone(),
        EffectAdapterRegistry::default(),
        Structure::new().with_node(
            components
                .node("keeper", "Keeper")
                .unwrap()
                .with_capacity(2),
        ),
    )
    .unwrap();
    let run = kernel.send("keeper", "part", json!({})).unwrap();
    assert!(kernel.wait_idle(PATIENCE));
    let view = flow_view(dir.path()).unwrap();
    assert_eq!(view.nodes["keeper"].seats_in_use, 1);
    assert_eq!(view.nodes["keeper"].held, 1);
    assert_eq!(view.runs[&run].len(), 1);
    assert!(view.runs[&run][0].held);
    assert_eq!(view.runs[&run][0].standing, Standing::InHand);
}
