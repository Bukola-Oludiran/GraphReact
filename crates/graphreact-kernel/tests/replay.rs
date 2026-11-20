//! Replaying a recorded run: ids that follow from their cause, the mode
//! that follows the recorded order, and the reproduction check.
mod support;

use std::sync::Arc;

use graphreact_kernel::{Kernel, KernelConfig};
use graphreact_persistence::{EffectId, MessageId, RuntimeRecordV1};
use serde_json::json;
use support::{registry, shop, shop_floor, Gate, RecordingAdapter, PATIENCE};

fn open_gate() -> Gate {
    let gate = Gate::default();
    gate.open();
    gate
}

fn shop_kernel(dir: &std::path::Path) -> Kernel {
    let components = shop(open_gate(), open_gate());
    Kernel::create(
        &KernelConfig::new(dir),
        components.clone(),
        registry(Arc::new(RecordingAdapter::default())),
        shop_floor(&components),
    )
    .unwrap()
}

#[test]
fn the_ids_of_what_an_activation_makes_follow_from_its_input() {
    let dir = tempfile::tempdir().unwrap();
    let kernel = shop_kernel(dir.path());
    kernel.send("builder", "brief", json!({"n": 1})).unwrap();
    assert!(kernel.wait_idle(PATIENCE));
    let log = kernel.log().unwrap();

    let RuntimeRecordV1::RunStarted { message: brief, .. } = &log[0] else {
        panic!("the log starts with the outside message");
    };
    // The effect the builder asked for while handling the brief.
    let effect = log
        .iter()
        .find_map(|record| match record {
            RuntimeRecordV1::ActivationCommitted(commit) if commit.input_message_id == brief.id => {
                commit
                    .effect_intents
                    .first()
                    .map(|intent| intent.id.clone())
            }
            _ => None,
        })
        .unwrap();
    assert_eq!(
        effect,
        EffectId::derived("effect", &[brief.id.as_str(), "0"])
    );

    // Its result, and the draft the builder sent on handling the result.
    let result = log
        .iter()
        .find_map(|record| match record {
            RuntimeRecordV1::EffectCompleted { result_message, .. } => {
                result_message.as_ref().map(|message| message.id.clone())
            }
            _ => None,
        })
        .unwrap();
    assert_eq!(result, MessageId::derived("result", &[effect.as_str()]));
    let draft = log
        .iter()
        .find_map(|record| match record {
            RuntimeRecordV1::ActivationCommitted(commit) if commit.input_message_id == result => {
                commit
                    .emitted_messages
                    .first()
                    .map(|message| message.id.clone())
            }
            _ => None,
        })
        .unwrap();
    assert_eq!(
        draft,
        MessageId::derived("message", &[result.as_str(), "0"])
    );
}
