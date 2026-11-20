//! Seats and queues: how much work a node has in hand, what waits for a
//! seat, and what a full node does with a message from outside.

mod support;

use graphreact_kernel::{Changeset, Kernel, KernelConfig, SendError, Submission};
use serde_json::json;
use support::{
    bench, bench_floor, desk_registry, eventually, names, noted, AnswerOnDrop, Desk, PATIENCE,
};

/// A bench whose reviewer has the given seats and queue limit. Drafts
/// are sent straight to the reviewer.
fn start(seats: u32, queue: u32) -> (tempfile::TempDir, Kernel, Desk, AnswerOnDrop) {
    let desk = Desk::default();
    let components = bench();
    let dir = tempfile::tempdir().unwrap();
    let kernel = Kernel::create(
        &KernelConfig::new(dir.path()),
        components.clone(),
        desk_registry(&desk),
        bench_floor(&components, (1, 100), (seats, queue)),
    )
    .unwrap();
    let guard = AnswerOnDrop(desk.clone());
    (dir, kernel, desk, guard)
}

fn draft(kernel: &Kernel, name: &str) -> Result<graphreact_persistence::RunId, SendError> {
    kernel.send("reviewer", "draft", json!({ "name": name }))
}

fn in_hand(kernel: &Kernel) -> usize {
    let mut seats = 0;
    kernel.wait_until(std::time::Duration::ZERO, |model| {
        seats = model.seats("reviewer").len();
        true
    });
    seats
}

fn queued(kernel: &Kernel) -> Vec<String> {
    let mut queue = Vec::new();
    kernel.wait_until(std::time::Duration::ZERO, |model| {
        queue = names(model.queue("reviewer").cloned());
        true
    });
    queue
}

/// The calls the desk has seen, sorted. Two drafts in hand at once have
/// their calls out at once, and either may reach the desk first.
fn asked_so_far(desk: &Desk) -> Vec<String> {
    let mut asked = desk.asked();
    asked.sort();
    asked
}

fn reviewed(kernel: &Kernel) -> Vec<String> {
    noted(kernel, "reviewer", "reviewed")
        .iter()
        .map(|name| name.as_str().unwrap_or_default().to_owned())
        .collect()
}

#[test]
fn a_node_never_has_more_in_hand_than_its_seats_and_the_rest_wait_oldest_first() {
    let (_dir, kernel, desk, _guard) = start(2, 100);
    for name in ["d1", "d2", "d3", "d4", "d5"] {
        draft(&kernel, name).unwrap();
    }
    // Two are in hand, each with its call at the desk. Three wait.
    assert!(desk.wait_asked("d1") && desk.wait_asked("d2"));
    assert!(eventually(|| in_hand(&kernel) == 2));
    assert_eq!(queued(&kernel), ["d3", "d4", "d5"]);
    assert_eq!(
        asked_so_far(&desk),
        ["d1", "d2"],
        "no third draft has been started"
    );

    // One finishes, and the oldest waiting takes its seat.
    desk.answer("d2");
    assert!(desk.wait_asked("d3"));
    assert_eq!(in_hand(&kernel), 2);
    assert_eq!(queued(&kernel), ["d4", "d5"]);
    assert_eq!(asked_so_far(&desk), ["d1", "d2", "d3"]);

    desk.answer("d1");
    assert!(desk.wait_asked("d4"));
    desk.answer("d3");
    assert!(desk.wait_asked("d5"));
    assert_eq!(queued(&kernel), Vec::<String>::new());
    desk.answer("d4");
    desk.answer("d5");
    assert!(kernel.wait_idle(PATIENCE));
    assert_eq!(in_hand(&kernel), 0);
    assert_eq!(reviewed(&kernel).len(), 5);
    // The desk never saw more than two drafts it had not yet answered.
    assert_eq!(asked_so_far(&desk), ["d1", "d2", "d3", "d4", "d5"]);
}

#[test]
fn with_one_seat_a_node_takes_no_other_work_until_its_item_is_finished() {
    let (_dir, kernel, desk, _guard) = start(1, 100);
    draft(&kernel, "d1").unwrap();
    draft(&kernel, "d2").unwrap();
    assert!(desk.wait_asked("d1"));
    // The reviewer is doing nothing: its handler returned long ago and
    // its call is out. It still does not start the second draft.
    assert!(eventually(|| !kernel.is_running("reviewer")));
    std::thread::sleep(std::time::Duration::from_millis(100));
    assert_eq!(desk.asked(), ["d1"]);
    assert_eq!(in_hand(&kernel), 1);
    assert_eq!(queued(&kernel), ["d2"]);

    desk.answer("d1");
    assert!(desk.wait_asked("d2"));
    assert_eq!(reviewed(&kernel), ["d1"]);
    desk.answer("d2");
    assert!(kernel.wait_idle(PATIENCE));
    assert_eq!(reviewed(&kernel), ["d1", "d2"]);
}

#[test]
fn the_log_says_when_each_message_arrived_got_a_seat_and_gave_it_up() {
    let (_dir, kernel, desk, _guard) = start(1, 100);
    let first = draft(&kernel, "d1").unwrap();
    let second = draft(&kernel, "d2").unwrap();
    assert!(desk.wait_asked("d1"));
    // Long enough for the stamps, which are in milliseconds, to differ.
    std::thread::sleep(std::time::Duration::from_millis(30));
    desk.answer("d1");
    assert!(desk.wait_asked("d2"));
    std::thread::sleep(std::time::Duration::from_millis(30));
    desk.answer("d2");
    assert!(kernel.wait_idle(PATIENCE));

    // Read back from the store alone, as a view would.
    let model = graphreact_kernel::read_model(_dir.path()).unwrap();
    let passage_of = |run| {
        let (id, _) = model
            .passages()
            .iter()
            .find(|(_, passage)| passage.run_id == run && passage.node == "reviewer")
            .unwrap();
        model.passage(id).unwrap().clone()
    };
    let (one, two) = (passage_of(first), passage_of(second));
    // The first took a seat the moment it arrived.
    assert_eq!(
        one.sent_at_ms, None,
        "it never had to wait to leave a sender"
    );
    assert_eq!(one.seated_at_ms, one.arrived_at_ms);
    let freed = one.freed_at_ms.unwrap();
    assert!(freed >= one.seated_at_ms.unwrap() + 30);
    // The second arrived at once and waited for the first to finish.
    assert!(two.arrived_at_ms.unwrap() < freed);
    assert_eq!(
        two.seated_at_ms,
        Some(freed),
        "it was seated by the record that freed the seat"
    );
    assert!(two.freed_at_ms.unwrap() >= freed + 30);
}

#[test]
fn a_message_from_outside_to_a_full_node_is_refused_and_nothing_is_written() {
    // One seat and room for two to wait.
    let (_dir, kernel, desk, _guard) = start(1, 2);
    for name in ["d1", "d2", "d3"] {
        draft(&kernel, name).unwrap();
    }
    assert!(desk.wait_asked("d1"));
    assert_eq!(queued(&kernel), ["d2", "d3"]);

    let records = kernel.log().unwrap().len();
    match draft(&kernel, "d4") {
        Err(SendError::Full(node)) => assert_eq!(node, "reviewer"),
        other => panic!("expected the send to be refused as full, got {other:?}"),
    }
    assert_eq!(
        kernel.log().unwrap().len(),
        records,
        "a refused send writes nothing"
    );
    assert_eq!(queued(&kernel), ["d2", "d3"]);

    // When the reviewer finishes one there is room again.
    desk.answer("d1");
    assert!(desk.wait_asked("d2"));
    draft(&kernel, "d4").unwrap();
    assert_eq!(queued(&kernel), ["d3", "d4"]);
    desk.answer_everyone();
    assert!(kernel.wait_idle(PATIENCE));
    assert_eq!(reviewed(&kernel), ["d1", "d2", "d3", "d4"]);
}

#[test]
fn a_full_node_still_gets_the_results_of_its_own_effects() {
    // One seat, room for one to wait: with d1 in hand and d2 queued the
    // reviewer is full.
    let (_dir, kernel, desk, _guard) = start(1, 1);
    draft(&kernel, "d1").unwrap();
    draft(&kernel, "d2").unwrap();
    assert!(desk.wait_asked("d1"));
    assert!(matches!(draft(&kernel, "d3"), Err(SendError::Full(_))));

    // The result of d1's call needs neither a seat nor a place in the
    // queue. It is handled, the seat is freed, and d2 takes it.
    desk.answer("d1");
    assert!(desk.wait_asked("d2"));
    assert_eq!(reviewed(&kernel), ["d1"]);
    desk.answer("d2");
    assert!(kernel.wait_idle(PATIENCE));
}

#[test]
fn a_queue_with_no_room_takes_mail_only_when_a_seat_is_free() {
    let (_dir, kernel, desk, _guard) = start(1, 0);
    draft(&kernel, "d1").unwrap();
    assert!(desk.wait_asked("d1"));
    assert!(matches!(draft(&kernel, "d2"), Err(SendError::Full(_))));
    desk.answer("d1");
    assert!(kernel.wait_idle(PATIENCE));
    draft(&kernel, "d2").unwrap();
    assert!(desk.wait_asked("d2"));
}

#[test]
fn more_seats_take_in_what_was_queued_and_fewer_put_nothing_out() {
    let (_dir, kernel, desk, _guard) = start(1, 100);
    for name in ["d1", "d2", "d3", "d4"] {
        draft(&kernel, name).unwrap();
    }
    assert!(desk.wait_asked("d1"));
    assert_eq!(queued(&kernel), ["d2", "d3", "d4"]);

    let door = kernel.door();
    let set = |seats| {
        door.submit(Submission::new(
            Changeset::new().set_capacity("reviewer", seats),
            "test",
            "resize",
        ))
        .unwrap();
    };
    // Two more seats: the two oldest waiting are taken in by the change.
    set(3);
    assert!(desk.wait_asked("d2") && desk.wait_asked("d3"));
    assert_eq!(in_hand(&kernel), 3);
    assert_eq!(queued(&kernel), ["d4"]);

    // Back to one seat with three in hand: nothing is put out, and
    // nothing new is taken in until fewer than one is in hand.
    set(1);
    assert_eq!(in_hand(&kernel), 3);
    desk.answer("d1");
    assert!(eventually(|| in_hand(&kernel) == 2));
    desk.answer("d2");
    assert!(eventually(|| in_hand(&kernel) == 1));
    assert_eq!(
        queued(&kernel),
        ["d4"],
        "still waiting: the one seat is taken"
    );
    assert_eq!(asked_so_far(&desk), ["d1", "d2", "d3"]);
    desk.answer("d3");
    assert!(desk.wait_asked("d4"));
    desk.answer("d4");
    assert!(kernel.wait_idle(PATIENCE));
    assert_eq!(reviewed(&kernel).len(), 4);
}
