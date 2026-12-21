//! Reading what came of a task out of a log.
//!
//! An outcome is a message a node emitted and a collector took. The host
//! reads outcomes from the log: nothing of them is kept anywhere else.

use std::collections::BTreeSet;

use graphreact_persistence::{MessageId, RunId, RuntimeRecordV1};
use serde_json::Value;

use crate::solver::{Why, ANSWER, NO_ANSWER, OUTCOMES, UNUSABLE};

/// What came of putting a task to a model.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// The reply held one block of code, and this is it.
    Answer { text: String },
    /// The model replied, and the reply cannot be read as an answer.
    Unusable {
        why: Why,
        reply: String,
        finish_reason: String,
    },
    /// The call failed for good. `kind` is the kernel's word for how:
    /// `final_failure` for a failure the adapter said was final,
    /// `adapter_error` for one that ran out of attempts.
    NoAnswer { kind: String, error: String },
}

impl Outcome {
    /// The message type this outcome is sent as.
    #[must_use]
    pub fn message_type(&self) -> &'static str {
        match self {
            Self::Answer { .. } => ANSWER,
            Self::Unusable { .. } => UNUSABLE,
            Self::NoAnswer { .. } => NO_ANSWER,
        }
    }

    /// Whether the model gave an answer that can be used.
    #[must_use]
    pub fn is_usable(&self) -> bool {
        matches!(self, Self::Answer { .. })
    }

    /// Read an outcome from a message of one of the three types. `None`
    /// for any other type, and for a payload that is not as the solver
    /// writes it.
    #[must_use]
    pub fn from_message(message_type: &str, payload: &Value) -> Option<Self> {
        let text = |name: &str| payload.get(name).and_then(Value::as_str).map(str::to_owned);
        match message_type {
            ANSWER => Some(Self::Answer {
                text: text("text")?,
            }),
            UNUSABLE => Some(Self::Unusable {
                why: serde_json::from_value(payload.get("why")?.clone()).ok()?,
                reply: text("reply")?,
                finish_reason: text("finish_reason")?,
            }),
            NO_ANSWER => Some(Self::NoAnswer {
                kind: text("kind")?,
                error: text("error")?,
            }),
            _ => None,
        }
    }
}

/// An outcome, and where it is in the log.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Recorded {
    /// The node that emitted it.
    pub from: String,
    /// The collector that took it.
    pub to: String,
    pub message: MessageId,
    pub outcome: Outcome,
}

/// The outcomes of `run` in a log, in the order they were emitted.
///
/// Only an outcome that a node has taken counts: one still on its way
/// when the log was read is not there yet.
#[must_use]
pub fn outcomes_of(records: &[RuntimeRecordV1], run: &RunId) -> Vec<Recorded> {
    let taken: BTreeSet<&MessageId> = records
        .iter()
        .filter_map(|record| match record {
            RuntimeRecordV1::ActivationCommitted(commit) if commit.run_id == *run => {
                Some(&commit.input_message_id)
            }
            _ => None,
        })
        .collect();
    // A message is taken by a commit of its own run, so what the run's
    // commits took is the run's and no other's.
    records
        .iter()
        .filter_map(|record| match record {
            RuntimeRecordV1::ActivationCommitted(commit) => Some(commit),
            _ => None,
        })
        .flat_map(|commit| &commit.emitted_messages)
        .filter(|message| OUTCOMES.contains(&message.message_type.as_str()))
        .filter(|message| taken.contains(&message.id))
        .filter_map(|message| {
            Some(Recorded {
                from: message.from.clone(),
                to: message.to.clone(),
                message: message.id.clone(),
                outcome: Outcome::from_message(&message.message_type, &message.payload)?,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn each_of_the_three_outcomes_is_read_from_its_message() {
        assert_eq!(
            Outcome::from_message(ANSWER, &json!({"text": "x = 1\n"})),
            Some(Outcome::Answer {
                text: "x = 1\n".into()
            })
        );
        let unusable = Outcome::from_message(
            UNUSABLE,
            &json!({"why": "several_blocks", "reply": "a", "finish_reason": "stop"}),
        )
        .unwrap();
        assert_eq!(
            unusable,
            Outcome::Unusable {
                why: Why::SeveralBlocks,
                reply: "a".into(),
                finish_reason: "stop".into()
            }
        );
        assert!(!unusable.is_usable());
        assert_eq!(unusable.message_type(), UNUSABLE);
        assert_eq!(
            Outcome::from_message(NO_ANSWER, &json!({"kind": "final_failure", "error": "400"})),
            Some(Outcome::NoAnswer {
                kind: "final_failure".into(),
                error: "400".into()
            })
        );
    }

    #[test]
    fn what_is_not_an_outcome_is_not_read_as_one() {
        assert_eq!(Outcome::from_message("task", &json!({"text": "x"})), None);
        assert_eq!(Outcome::from_message(ANSWER, &json!({"code": "x"})), None);
        assert_eq!(
            Outcome::from_message(
                UNUSABLE,
                &json!({"why": "bored", "reply": "", "finish_reason": ""})
            ),
            None
        );
    }
}
