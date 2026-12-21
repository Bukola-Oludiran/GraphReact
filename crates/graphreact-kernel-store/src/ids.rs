use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use uuid::Uuid;

/// A UUID worked out from a kind and the ids of what caused it.
///
/// Each part is hashed with its length, so `["ab", "c"]` and `["a", "bc"]`
/// differ. The result is marked as version 8, the version set aside for
/// ids made by a scheme of one's own.
fn derived_uuid(kind: &str, parts: &[&str]) -> Uuid {
    let mut hasher = Sha256::new();
    hasher.update(b"graphreact/derived-id/1");
    for part in std::iter::once(kind).chain(parts.iter().copied()) {
        hasher.update((part.len() as u64).to_be_bytes());
        hasher.update(part.as_bytes());
    }
    let digest = hasher.finalize();
    let mut bytes = [0_u8; 16];
    bytes.copy_from_slice(&digest[..16]);
    bytes[6] = (bytes[6] & 0x0f) | 0x80;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    Uuid::from_bytes(bytes)
}

macro_rules! durable_id {
    ($name:ident) => {
        #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
        #[serde(transparent)]
        pub struct $name(String);

        impl $name {
            #[must_use]
            pub fn new() -> Self {
                Self(Uuid::now_v7().to_string())
            }

            /// An id worked out from what caused it, so that the same
            /// cause gives the same id wherever and whenever it happens.
            /// `kind` keeps ids made for different purposes apart.
            #[must_use]
            pub fn derived(kind: &str, parts: &[&str]) -> Self {
                Self(derived_uuid(kind, parts).to_string())
            }

            pub fn parse(value: impl Into<String>) -> Result<Self, uuid::Error> {
                let value = value.into();
                Uuid::parse_str(&value)?;
                Ok(Self(value))
            }

            #[must_use]
            pub fn as_str(&self) -> &str {
                &self.0
            }
        }

        impl Default for $name {
            fn default() -> Self {
                Self::new()
            }
        }

        impl std::fmt::Display for $name {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str(&self.0)
            }
        }
    };
}

durable_id!(DeploymentId);
durable_id!(RunId);
durable_id!(AttemptId);
durable_id!(MessageId);
durable_id!(EffectId);
durable_id!(TimerId);
durable_id!(ArtifactId);
durable_id!(CorrelationId);
durable_id!(ChangeRequestId);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_are_uuid_v7_and_round_trip() {
        let id = RunId::new();
        let parsed = Uuid::parse_str(id.as_str()).unwrap();
        assert_eq!(parsed.get_version_num(), 7);
        assert_eq!(RunId::parse(id.to_string()).unwrap(), id);
    }

    #[test]
    fn a_derived_id_depends_only_on_its_kind_and_what_caused_it() {
        let cause = MessageId::new();
        let first = MessageId::derived("message", &[cause.as_str(), "0"]);
        assert_eq!(first, MessageId::derived("message", &[cause.as_str(), "0"]));
        assert_ne!(first, MessageId::derived("message", &[cause.as_str(), "1"]));
        assert_ne!(first, MessageId::derived("result", &[cause.as_str(), "0"]));
        assert_ne!(
            first,
            MessageId::derived("message", &[MessageId::new().as_str(), "0"])
        );
        // Where one part ends and the next begins is part of the id.
        assert_ne!(
            MessageId::derived("k", &["ab", "c"]),
            MessageId::derived("k", &["a", "bc"])
        );
        // It is a well-formed id, and it says it was not made from a clock.
        let parsed = Uuid::parse_str(first.as_str()).unwrap();
        assert_eq!(parsed.get_version_num(), 8);
        assert_eq!(MessageId::parse(first.to_string()).unwrap(), first);
    }
}
