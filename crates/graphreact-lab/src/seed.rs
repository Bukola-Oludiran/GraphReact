//! Seeds.
//!
//! A handler never chooses a seed. The host gives a store one number,
//! its repeat offset, and a seed is worked out from that and from the id
//! of the message the handler was given. So the same message under the
//! same offset always has the same seed, and another offset always gives
//! another.
//!
//! A [`Seed`] cannot be made from a number. The only way to one is
//! [`Seeds::seed_for`], which takes the message.

use graphreact_kernel::Incoming;
use graphreact_persistence::MessageId;
use sha2::{Digest, Sha256};

/// How many seeds there are, and the largest of them: 2^31 - 1.
///
/// Seeds run from 1 to this. Nought and the all-ones value are left out,
/// because some runtimes read one or the other as "choose a seed
/// yourself".
pub const SEEDS: u64 = (1 << 31) - 1;

/// The repeat offset the host set for a store, and so the way to every
/// seed in it.
///
/// The host gives the same offset every time it opens the same store.
/// Nothing in the store holds it: it is written into every request
/// beside the seed, and the runner keeps it in a file beside the store.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Seeds {
    offset: u64,
}

impl Seeds {
    #[must_use]
    pub const fn with_offset(offset: u64) -> Self {
        Self { offset }
    }

    #[must_use]
    pub const fn offset(&self) -> u64 {
        self.offset
    }

    /// The seed for whatever a handler asks for while handling `message`.
    #[must_use]
    pub fn seed_for(&self, message: &Incoming) -> Seed {
        self.seed_of(&message.id)
    }

    /// The seed that goes with a message id under this offset.
    ///
    /// `1 + ((h + offset) mod SEEDS)`, where `h` is the first eight
    /// bytes of the SHA-256 of the id. Two offsets less than [`SEEDS`]
    /// apart therefore never give one message the same seed.
    #[must_use]
    pub fn seed_of(&self, message: &MessageId) -> Seed {
        let hash = Sha256::digest(message.as_str().as_bytes());
        let mut first = [0_u8; 8];
        first.copy_from_slice(&hash[..8]);
        let base = u64::from_be_bytes(first) % SEEDS;
        let value = 1 + (base + self.offset % SEEDS) % SEEDS;
        Seed {
            value: u32::try_from(value).expect("a seed is at most 2^31 - 1"),
            offset: self.offset,
        }
    }
}

/// A seed, and the offset it was made under.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Seed {
    value: u32,
    offset: u64,
}

impl Seed {
    #[must_use]
    pub const fn value(&self) -> u32 {
        self.value
    }

    #[must_use]
    pub const fn offset(&self) -> u64 {
        self.offset
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(text: &str) -> MessageId {
        MessageId::derived("message", &[text])
    }

    #[test]
    fn the_same_message_under_the_same_offset_has_the_same_seed() {
        let message = id("one");
        assert_eq!(
            Seeds::with_offset(4).seed_of(&message),
            Seeds::with_offset(4).seed_of(&message)
        );
    }

    #[test]
    fn another_offset_always_gives_another_seed() {
        let message = id("one");
        let first = Seeds::with_offset(0).seed_of(&message).value();
        // Walk a stretch of offsets, and the two ends of the range.
        let mut seen = std::collections::BTreeSet::from([first]);
        for offset in (1..2_000).chain([SEEDS - 2, SEEDS - 1]) {
            let seed = Seeds::with_offset(offset).seed_of(&message).value();
            assert!(seen.insert(seed), "offset {offset} repeated a seed");
        }
        // The offsets come round again only after every seed has been
        // used once.
        assert_eq!(Seeds::with_offset(SEEDS).seed_of(&message).value(), first);
    }

    #[test]
    fn a_seed_is_never_nought_and_never_past_the_largest() {
        for text in ["a", "b", "c", "d", "e", "f", "g", "h"] {
            for offset in [0, 1, SEEDS - 1, SEEDS, u64::MAX] {
                let seed = Seeds::with_offset(offset).seed_of(&id(text)).value();
                assert!(seed >= 1 && u64::from(seed) <= SEEDS, "{seed}");
            }
        }
    }

    #[test]
    fn the_seed_is_the_one_the_rule_gives() {
        // Worked out apart from this code, by another program, from the
        // rule as the design states it. A change to the rule changes
        // every seed, and shows here.
        let message = MessageId::parse("00000000-0000-7000-8000-000000000001").unwrap();
        assert_eq!(
            Seeds::with_offset(0).seed_of(&message).value(),
            1_839_589_849
        );
        let seed = Seeds::with_offset(7).seed_of(&message);
        assert_eq!(seed.value(), 1_839_589_856);
        assert_eq!(seed.offset(), 7);
        // One message and the next do not share a seed.
        assert_ne!(
            Seeds::with_offset(7).seed_of(&id("one")).value(),
            Seeds::with_offset(7).seed_of(&id("two")).value()
        );
    }

    #[test]
    fn a_handler_is_given_the_seed_of_the_message_it_is_handling() {
        let incoming = Incoming {
            id: id("task"),
            run_id: graphreact_persistence::RunId::new(),
            from: "__ingress__".into(),
            message_type: "task".into(),
            payload: serde_json::Value::Null,
        };
        let seeds = Seeds::with_offset(3);
        assert_eq!(seeds.seed_for(&incoming), seeds.seed_of(&incoming.id));
    }
}
