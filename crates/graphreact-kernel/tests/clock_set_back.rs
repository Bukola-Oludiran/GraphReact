//! What a schedule does when the machine's clock is set forward and
//! then back.
//!
//! A test cannot set the machine's clock, so this one shifts the
//! kernel's reading of it. The shift is for every kernel in the process,
//! which is why this test has a file, and so a process, to itself.

mod support;

use std::time::Duration;

use graphreact_kernel::{
    skew_clock_for_tests, ActivationCtx, Components, Contract, HandlerError, Incoming, Kernel,
    KernelConfig, ScheduleSpec, Structure,
};
use graphreact_persistence::{EffectAdapterRegistry, RuntimeRecordV1};
use serde_json::json;
use support::{eventually, note, PATIENCE};

/// Puts the clock right again, whatever becomes of the test.
struct ClockPutRight;

impl Drop for ClockPutRight {
    fn drop(&mut self) {
        skew_clock_for_tests(0);
    }
}

/// Each firing's slot, how many slots it stands for, and its stamp.
fn firings(kernel: &Kernel) -> Vec<(u64, u64, u64)> {
    kernel
        .log()
        .unwrap()
        .into_iter()
        .filter_map(|record| match record {
            RuntimeRecordV1::ScheduleFired {
                message,
                slot,
                covers,
                ..
            } => Some((slot, covers, message.created_at_ms)),
            _ => None,
        })
        .collect()
}

#[test]
fn a_clock_set_forward_fires_a_schedule_early_and_one_set_back_holds_it_up_with_no_slot_twice() {
    let components = Components::new().with(
        "Ticker",
        Contract::new().accepts_external(["tick"]),
        |ctx: &mut ActivationCtx<'_>, message: &Incoming| -> Result<(), HandlerError> {
            note(ctx, "ticks", message.payload.clone());
            Ok(())
        },
    );
    let structure =
        Structure::new().with_node(components.node("ticker", "Ticker").unwrap().with_schedule(
            "beat",
            ScheduleSpec::every(Duration::from_secs(1), "tick", json!({})),
        ));
    let dir = tempfile::tempdir().unwrap();
    let kernel = Kernel::create(
        &KernelConfig::new(dir.path()),
        components,
        EffectAdapterRegistry::default(),
        structure,
    )
    .unwrap();
    let _put_right = ClockPutRight;
    // Two slots fire by the true time.
    assert!(eventually(|| firings(&kernel).len() >= 2));
    let before = firings(&kernel);
    let (last_slot, _, _) = *before.last().unwrap();

    // The clock is set five seconds forward. The slots it jumped over
    // are due at once, and one firing stands for all of them.
    skew_clock_for_tests(5_000);
    assert!(eventually(|| firings(&kernel).len() > before.len()));
    let (early_slot, early_covers, early_stamp) = firings(&kernel)[before.len()];
    assert!(
        early_slot >= last_slot + 5,
        "slot {early_slot} after slot {last_slot}"
    );
    assert_eq!(early_covers, early_slot - last_slot);

    // The clock is set back to the true time: five seconds back. By it,
    // the next slot is seconds away again. Three slots' worth of true
    // time pass, and nothing fires.
    skew_clock_for_tests(0);
    std::thread::sleep(Duration::from_millis(300));
    let held_up = firings(&kernel);
    std::thread::sleep(Duration::from_millis(3_000));
    assert_eq!(firings(&kernel), held_up);
    // A record written now carries an earlier time than the last
    // firing, and the store's own idea of the time does not go back.
    kernel
        .send("ticker", "tick", json!({ "by": "hand" }))
        .unwrap();
    let by_hand = kernel
        .log()
        .unwrap()
        .into_iter()
        .rev()
        .find_map(|record| match record {
            RuntimeRecordV1::RunStarted { message, .. } => Some(message.created_at_ms),
            _ => None,
        })
        .unwrap();
    assert!(by_hand < early_stamp);
    assert!(kernel.wait_until(PATIENCE, |model| model.now_ms() >= early_stamp));
    assert_eq!(firings(&kernel), held_up);

    // It fires again when the clock reaches the next slot: that slot,
    // standing for itself alone. No slot has fired twice.
    assert!(eventually(|| firings(&kernel).len() > held_up.len()));
    let all = firings(&kernel);
    let (next_slot, next_covers, _) = all[held_up.len()];
    let (held_slot, _, _) = *held_up.last().unwrap();
    assert_eq!((next_slot, next_covers), (held_slot + 1, 1));
    assert!(all.windows(2).all(|pair| pair[0].0 < pair[1].0));
    assert_eq!(kernel.fault(), None);
}
