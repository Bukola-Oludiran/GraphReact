//! Durable execution substrate for GraphReact.
//!
//! The crate deliberately owns storage records and recovery semantics, but
//! does not depend on `graphreact-core`. Core integrates through the stable
//! types and [`PersistenceEngine`] trait exported here.

mod adapter;
mod cluster;
mod codec;
mod engine;
mod error;
mod ids;
mod local;
mod migrate;
mod records;

pub use adapter::{
    AdapterFuture, DurableEffectAdapter, EffectAdapterError, EffectAdapterRegistry, EffectReport,
    ReportFuture,
};
pub use cluster::{ClusterConfig, ClusterPersistence};
pub use codec::{decode_runtime_record, decode_runtime_snapshot};
pub use engine::{BoxFuture, CommitReceipt, LeaseGrant, PersistenceEngine, PersistenceStatus};
pub use error::{PersistenceError, Result};
pub use ids::{
    ArtifactId, AttemptId, ChangeRequestId, CorrelationId, DeploymentId, EffectId, MessageId,
    RunId, TimerId,
};
pub use local::{
    decode_local_frame, encode_local_frame, segment_file_name, write_file_atomically,
    DecodedLocalFrame, LocalConfig, LocalPersistence, ReadLog, SegmentFile, StoreReader,
};
pub use migrate::{
    migrate_store, migrate_store_with, migrate_together, store_format, MigrationOptions,
    MigrationReport, MIGRATES_FROM,
};
pub use records::{
    canonical_json_bytes, ActivationCommit, ActivationFlow, ArtifactMetadata, BlockedEmit,
    BranchOrigin, BranchSettings, BudgetEntry, BudgetEntryKind, ChangeCause, ChangeRequest,
    ConsentGround, DeadLetterCause, DeploymentBundle, DeploymentDigest, DurableMessage,
    DurableStateWrite, EdgeEnd, EdgeGround, EdgeResponse, EffectIntent, EffectOutcome,
    EffectSource, FullAsk, Judge, Measure, NodeControl, Party, RefusalKind, RefusedScore,
    ReplacedState, ReplayInterruption, ReplayPolicy, RunStatus, RuntimeRecordV1, RuntimeSnapshotV1,
    Score, ScoreRefusal, ScoreSubject, StructureChange, TimerIntent, UndeliveredSend, WhenFull,
    FINAL_FAILURE, FORMAT_VERSION, HOLD_EXPIRED, MAX_ARTIFACT_BYTES, MAX_RECORD_BYTES,
    NODE_SUSPENDED, NOT_AVAILABLE_ON_BRANCH, SEGMENT_TARGET_BYTES, SEND_UNDELIVERED,
    SNAPSHOT_ACTIVATION_INTERVAL, TIMED_OUT,
};
