//! How the model, and a snapshot of it, grow with the work a store has
//! seen.
//!
//! Nothing is trimmed: the model keeps something for every run and for
//! every message the log has held, so a snapshot is as big as everything
//! that ever happened. This test measures how big that is, so that the
//! cost is known: bytes of the model in memory, and bytes of a snapshot
//! on disk, for each run and for each message. It prints what it finds,
//! and fails if the cost stops being a steady amount for each or grows
//! past a generous bound.
//!
//! Run it with `--nocapture` to see the figures.

// The one piece of unsafe code in the crate's tests: an allocator that
// counts. Memory in use cannot be measured from inside a process any
// other way.
#![allow(unsafe_code)]

mod support;

use std::alloc::{GlobalAlloc, Layout, System};
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};

use graphreact_kernel::{
    list_snapshots, read_model, write_snapshot, ActivationCtx, Components, Contract, EdgeSpec,
    HandlerError, Incoming, Kernel, KernelConfig, Structure,
};
use graphreact_persistence::{EffectAdapterRegistry, RunStatus, StoreReader};
use serde_json::json;
use support::PATIENCE;

/// The system's allocator, counting the bytes that are in use.
struct Counting;

static IN_USE: AtomicUsize = AtomicUsize::new(0);

// SAFETY: every call is handed on to the system's allocator unchanged.
// The count is kept beside it and decides nothing.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let pointer = unsafe { System.alloc(layout) };
        if !pointer.is_null() {
            IN_USE.fetch_add(layout.size(), Ordering::Relaxed);
        }
        pointer
    }

    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        unsafe { System.dealloc(pointer, layout) };
        IN_USE.fetch_sub(layout.size(), Ordering::Relaxed);
    }

    unsafe fn realloc(&self, pointer: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        let moved = unsafe { System.realloc(pointer, layout, new_size) };
        if !moved.is_null() {
            IN_USE.fetch_sub(layout.size(), Ordering::Relaxed);
            IN_USE.fetch_add(new_size, Ordering::Relaxed);
        }
        moved
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

/// Four relays in a line. A message from outside says how many hops it
/// has left, and each relay passes it on with one fewer. So a run of
/// `hops` hops is `hops + 1` messages, each handled once, and nothing
/// else: no state, no effect, no score.
fn relays() -> Components {
    Components::new().with(
        "Relay",
        Contract::new()
            .accepts_external(["go"])
            .accepts(["go"])
            .emits(["go"]),
        |ctx: &mut ActivationCtx<'_>, message: &Incoming| -> Result<(), HandlerError> {
            let hops = message.payload["hops"].as_u64().unwrap_or(0);
            if hops > 0 {
                ctx.emit("go", json!({ "hops": hops - 1 }))?;
            }
            Ok(())
        },
    )
}

fn line() -> Structure {
    let components = relays();
    let mut structure = Structure::new();
    for id in ["a", "b", "c", "d"] {
        structure = structure.with_node(components.node(id, "Relay").unwrap());
    }
    for (from, to) in [("a", "b"), ("b", "c"), ("c", "d")] {
        structure = structure.with_edge(EdgeSpec::new(from, to, "next").carrying(["go"]));
    }
    structure
}

/// What a store costs at one moment.
#[derive(Debug, Clone, Copy)]
struct Size {
    /// Bytes of the model in memory, read from the store.
    model_in_memory: usize,
    /// Bytes of a snapshot of it on disk.
    snapshot_file: u64,
    /// Bytes of the log's segments.
    log: u64,
    records: u64,
}

fn measure(root: &Path) -> Size {
    // A snapshot of the store as it stands. Then the store is read,
    // and the model weighed: the bytes in use while it is held, less
    // the bytes in use once it is let go.
    let taken = write_snapshot(root).unwrap();
    let model = read_model(root).unwrap();
    let held = IN_USE.load(Ordering::Relaxed);
    drop(model);
    let let_go = IN_USE.load(Ordering::Relaxed);
    let reader = StoreReader::open(root).unwrap();
    let log = reader
        .segments()
        .unwrap()
        .iter()
        .map(|segment| std::fs::metadata(&segment.path).unwrap().len())
        .sum();
    Size {
        model_in_memory: held.saturating_sub(let_go),
        snapshot_file: taken.file_bytes,
        log,
        records: taken.position,
    }
}

/// Run `runs` runs of `hops` hops each, and wait for each to end.
fn work(kernel: &Kernel, runs: usize, hops: u64) {
    for _ in 0..runs {
        let run = kernel.send("a", "go", json!({ "hops": hops })).unwrap();
        assert!(kernel.wait_until(PATIENCE, |model| {
            model.run_status(&run) == Some(RunStatus::Succeeded)
        }));
    }
}

/// What each run of a given number of hops adds, measured twice over:
/// from none to `step` runs, and from `step` to twice that.
fn growth_per_run(hops: u64, step: usize) -> [(f64, f64, f64, f64); 2] {
    let dir = tempfile::tempdir().unwrap();
    let kernel = Kernel::create(
        &KernelConfig::new(dir.path()),
        relays(),
        EffectAdapterRegistry::default(),
        line(),
    )
    .unwrap();
    let mut sizes = vec![measure(dir.path())];
    for _ in 0..2 {
        work(&kernel, step, hops);
        sizes.push(measure(dir.path()));
    }
    kernel.shutdown();
    assert_eq!(list_snapshots(dir.path()).unwrap().len(), 3);
    #[allow(clippy::cast_precision_loss)]
    let per_run = |from: Size, to: Size| {
        let runs = step as f64;
        (
            (to.model_in_memory as f64 - from.model_in_memory as f64) / runs,
            (to.snapshot_file as f64 - from.snapshot_file as f64) / runs,
            (to.log as f64 - from.log as f64) / runs,
            (to.records as f64 - from.records as f64) / runs,
        )
    };
    [per_run(sizes[0], sizes[1]), per_run(sizes[1], sizes[2])]
}

#[test]
fn the_model_and_a_snapshot_of_it_grow_by_a_steady_amount_for_each_run_and_each_message() {
    const STEP: usize = 150;
    // Runs of one message, and runs of four.
    let short = growth_per_run(0, STEP);
    let long = growth_per_run(3, STEP);

    // What a run costs is steady: the second hundred and fifty cost what
    // the first did, to within a tenth.
    let steady = |first: f64, second: f64, what: &str| {
        assert!(
            first > 0.0 && (second - first).abs() <= first * 0.10,
            "{what}: {first:.0} bytes a run at first, then {second:.0}"
        );
    };
    for (name, measured) in [("a run of one message", short), ("a run of four", long)] {
        steady(
            measured[0].0,
            measured[1].0,
            &format!("the model, for {name}"),
        );
        steady(
            measured[0].1,
            measured[1].1,
            &format!("a snapshot, for {name}"),
        );
        steady(
            measured[0].2,
            measured[1].2,
            &format!("the log, for {name}"),
        );
    }
    // A run of one message is two records, and one of four is five.
    assert!((short[1].3 - 2.0).abs() < 0.01 && (long[1].3 - 5.0).abs() < 0.01);

    // A run of four messages is a run of one and three messages more.
    // So the difference, in thirds, is what a message costs, and what is
    // left of the short run is what a run costs with no message in it.
    let (short, long) = (short[1], long[1]);
    let per_message = |short: f64, long: f64| (long - short) / 3.0;
    let model_per_message = per_message(short.0, long.0);
    let snapshot_per_message = per_message(short.1, long.1);
    let log_per_message = per_message(short.2, long.2);
    let model_per_run = short.0 - model_per_message;
    let snapshot_per_run = short.1 - snapshot_per_message;
    let log_per_run = short.2 - log_per_message;
    eprintln!("what a store keeps for ever, in bytes:");
    eprintln!("                      for each run   for each message");
    eprintln!("  model, in memory    {model_per_run:>12.0}   {model_per_message:>16.0}");
    eprintln!("  snapshot, on disk   {snapshot_per_run:>12.0}   {snapshot_per_message:>16.0}");
    eprintln!("  log, on disk        {log_per_run:>12.0}   {log_per_message:>16.0}");
    eprintln!(
        "  a run of one message: {:.0} in memory, {:.0} in a snapshot, {:.0} in the log",
        short.0, short.1, short.2
    );
    eprintln!(
        "  a run of four:        {:.0} in memory, {:.0} in a snapshot, {:.0} in the log",
        long.0, long.1, long.2
    );

    // Each is something, and none is past a generous bound: the test
    // fails if what is kept for a run or a message grows several times
    // over, and so if the figures in the design notes go out of date.
    for (what, bytes, at_most) in [
        ("the model for each run", model_per_run, 2_000.0),
        ("the model for each message", model_per_message, 2_000.0),
        ("a snapshot for each run", snapshot_per_run, 1_000.0),
        ("a snapshot for each message", snapshot_per_message, 1_000.0),
    ] {
        assert!(
            bytes > 0.0 && bytes < at_most,
            "{what}: {bytes:.0} bytes, expected more than none and under {at_most:.0}"
        );
    }
    // A snapshot is smaller than the log it stands in for, for these
    // runs, and it is not a small fraction of it: it grows as the log
    // does.
    assert!(short.1 < short.2 && long.1 < long.2);
    assert!(long.1 > long.2 / 20.0);
}
