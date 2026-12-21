//! Whether two stores wrote the same records.
//!
//! The kernel compares a replay with its recording record by record,
//! setting aside clock stamps and how each call was settled. The lab's
//! adapters report times as counters, and a counter is part of a record.
//! Two calls that are the same in every way still take different times.
//! So the lab's comparison sets one thing more aside: every counter
//! whose name ends in `_ms`.
//!
//! The kernel's own check is as it was, and reports a difference at the
//! first call a replay makes afresh.

use graphreact_kernel::normalised;
use graphreact_persistence::RuntimeRecordV1;

/// How the name of a counter that holds a time ends.
pub const TIME_SUFFIX: &str = "_ms";

/// A record with everything set aside that two faithful runs of the same
/// work may differ in: what the kernel sets aside, and the counters that
/// hold times.
#[must_use]
pub fn but_for_time(record: &RuntimeRecordV1) -> RuntimeRecordV1 {
    let mut record = normalised(record);
    match &mut record {
        RuntimeRecordV1::EffectCompleted { counters, .. }
        | RuntimeRecordV1::EffectAttemptFailed { counters, .. }
        | RuntimeRecordV1::EffectReturnedLate { counters, .. } => {
            counters.retain(|name, _| !name.ends_with(TIME_SUFFIX));
        }
        _ => {}
    }
    record
}

/// Where two logs first differ, times apart: the place, and what each
/// has there. `None` if they are the same.
#[must_use]
pub fn first_difference(
    one: &[RuntimeRecordV1],
    other: &[RuntimeRecordV1],
) -> Option<(usize, Option<RuntimeRecordV1>, Option<RuntimeRecordV1>)> {
    let longest = one.len().max(other.len());
    (0..longest).find_map(|at| {
        let (left, right) = (
            one.get(at).map(but_for_time),
            other.get(at).map(but_for_time),
        );
        (left != right).then_some((at, left, right))
    })
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use graphreact_persistence::{EffectId, EffectOutcome, EffectSource};
    use serde_json::json;

    use super::*;

    fn completed(counters: &[(&str, u64)], at: u64, answer: &str) -> RuntimeRecordV1 {
        RuntimeRecordV1::EffectCompleted {
            effect_id: EffectId::derived("effect", &["one"]),
            outcome: EffectOutcome::Succeeded(json!({ "content": answer })),
            result_message: None,
            completed_at_ms: at,
            counters: counters
                .iter()
                .map(|(name, count)| ((*name).to_owned(), *count))
                .collect::<BTreeMap<_, _>>(),
            source: EffectSource::Called,
        }
    }

    #[test]
    fn two_calls_that_took_different_times_are_the_same_record() {
        let fast = completed(
            &[("prompt_tokens", 9), ("wall_ms", 12), ("queued_ms", 0)],
            100,
            "hi",
        );
        let slow = completed(
            &[("prompt_tokens", 9), ("wall_ms", 950), ("queued_ms", 40)],
            900,
            "hi",
        );
        assert_ne!(normalised(&fast), normalised(&slow));
        assert_eq!(but_for_time(&fast), but_for_time(&slow));
        assert_eq!(first_difference(&[fast], &[slow]), None);
    }

    #[test]
    fn a_count_that_is_not_a_time_still_tells_two_records_apart() {
        let nine = completed(&[("prompt_tokens", 9), ("wall_ms", 12)], 100, "hi");
        let ten = completed(&[("prompt_tokens", 10), ("wall_ms", 12)], 100, "hi");
        assert_ne!(but_for_time(&nine), but_for_time(&ten));
        let other = completed(&[("prompt_tokens", 9), ("wall_ms", 12)], 100, "ho");
        assert_ne!(but_for_time(&nine), but_for_time(&other));
    }

    #[test]
    fn the_first_difference_says_where_and_a_longer_log_differs_at_its_tail() {
        let a = completed(&[("prompt_tokens", 9)], 1, "a");
        let b = completed(&[("prompt_tokens", 9)], 1, "b");
        let found = first_difference(&[a.clone(), a.clone()], &[a.clone(), b.clone()]).unwrap();
        assert_eq!(found.0, 1);
        assert_eq!(found.2, Some(but_for_time(&b)));
        let tail = first_difference(std::slice::from_ref(&a), &[a.clone(), b]).unwrap();
        assert_eq!((tail.0, tail.1.is_none()), (1, true));
    }
}
