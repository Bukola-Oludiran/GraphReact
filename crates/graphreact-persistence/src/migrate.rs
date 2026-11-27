//! Migrating a local store from the log format before this one, by copy.
//!
//! A store is never changed in place. The store in the old format is
//! read, and a new store in the present format is written somewhere
//! else. The old one is left exactly as it was, so a migration that
//! fails or is cut short has lost nothing: it is run again.
//!
//! The new store is built beside its place under another name and moved
//! there by one rename once everything in it is on disk. Its place holds
//! nothing, or a whole store, at every moment.
//!
//! The migration is the same for the same input. Two stores that held
//! the same records come out holding the same bytes. That is what lets a
//! store and its branches be migrated one at a time and still fit: a
//! branch begins with a copy of its parent's first records, and the two
//! copies come out alike.
//!
//! # From 7 to 8
//!
//! - The log was one file, `runtime.grxlog`. It becomes segments under
//!   `segments`, each named by the sequence of its first record.
//! - Every frame says format 8 where it said 7.
//! - A `StructureChange` gained a last field, the state the change
//!   replaced. No change before format 8 replaced any, so it is empty.
//!   Every other kind of record is encoded as it was.
//! - A branch's origin record holds a hash of the records the branch
//!   copied from its parent, as bytes. Those bytes are different now,
//!   so the hash is made again over the migrated records.
//! - Bundles, artifacts and the old runtime's snapshots are copied as
//!   they are. The lock file is not copied.
//!
//! There is no migration from a format before 7.

use std::fs::File;
use std::io::Write as _;
use std::path::{Path, PathBuf};

use serde::Deserialize;
use sha2::{Digest, Sha256};

use crate::{
    encode_local_frame, segment_file_name, BudgetEntry, ChangeCause, DeploymentDigest,
    DurableMessage, EdgeGround, MessageId, Party, PersistenceError, RuntimeRecordV1,
    StructureChange, FORMAT_VERSION, MAX_RECORD_BYTES, SEGMENT_TARGET_BYTES,
};

/// The format this module migrates from.
pub const MIGRATES_FROM: u16 = 7;

const MAGIC: [u8; 8] = *b"GRXLOG01";
const HEADER_BYTES: usize = 8 + 2 + 32 + 8 + 8 + 4 + 32;
const OLD_LOG_FILE: &str = "runtime.grxlog";
/// Where `StructureChanged` stands in the list of record kinds. A
/// record's kind is written first, as its place in the list.
const STRUCTURE_CHANGED: u8 = 12;

/// What a migration did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MigrationReport {
    pub from_format: u16,
    pub to_format: u16,
    /// How many records the new store holds: every whole record of the
    /// old one.
    pub records: u64,
    /// How many of them were encoded anew because their kind changed.
    pub records_changed: u64,
    /// How many origin records had their hash made again.
    pub origins_rehashed: u64,
    pub segments: usize,
    pub bundles: usize,
    /// Bytes at the end of the old log that were not a whole record,
    /// and so were not carried over: what a crash left.
    pub torn_bytes: u64,
}

/// How to lay the new store out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MigrationOptions {
    /// How large a segment may grow before the next record begins a new
    /// one.
    pub segment_target_bytes: u64,
}

impl Default for MigrationOptions {
    fn default() -> Self {
        Self {
            segment_target_bytes: SEGMENT_TARGET_BYTES,
        }
    }
}

/// The log format of the store at `root`, read from the store itself:
/// from the frames of its log if it has any, and from how it is laid
/// out if it has none. `None` if nothing there says.
pub fn store_format(root: &Path) -> crate::Result<Option<u16>> {
    let old = root.join(OLD_LOG_FILE);
    if old.exists() {
        let bytes = std::fs::read(&old).map_err(|e| PersistenceError::io(&old, e))?;
        if bytes.len() >= 10 && bytes[..8] == MAGIC {
            return Ok(Some(u16::from_be_bytes([bytes[8], bytes[9]])));
        }
        // One log file with no frame in it: laid out the old way.
        return Ok(Some(MIGRATES_FROM));
    }
    if root.join("segments").is_dir() {
        return Ok(Some(FORMAT_VERSION));
    }
    Ok(None)
}

/// A `StructureChange` as log format 7 encoded it: every field of the
/// present one but the last. Kept as it was, for reading old logs.
#[derive(Deserialize)]
struct StructureChangeV7 {
    version: u64,
    digest_before: DeploymentDigest,
    digest_after: DeploymentDigest,
    #[serde(with = "json_bytes")]
    changeset: serde_json::Value,
    #[serde(with = "json_bytes")]
    inverse: serde_json::Value,
    author: String,
    reason: String,
    reverts: Option<u64>,
    dead_lettered: Vec<MessageId>,
    committed_at_ms: u64,
    requested_by: Party,
    cause: Option<ChangeCause>,
    charges: Vec<BudgetEntry>,
    edge_grounds: Vec<EdgeGround>,
    outcome_message: Option<DurableMessage>,
}

/// JSON carried in a record as bytes, as the records module carries it.
mod json_bytes {
    use serde::{Deserialize, Deserializer};

    pub fn deserialize<'de, D>(deserializer: D) -> Result<serde_json::Value, D::Error>
    where
        D: Deserializer<'de>,
    {
        let bytes = Vec::<u8>::deserialize(deserializer)?;
        serde_json::from_slice(&bytes).map_err(serde::de::Error::custom)
    }
}

impl From<StructureChangeV7> for StructureChange {
    fn from(old: StructureChangeV7) -> Self {
        Self {
            version: old.version,
            digest_before: old.digest_before,
            digest_after: old.digest_after,
            changeset: old.changeset,
            inverse: old.inverse,
            author: old.author,
            reason: old.reason,
            reverts: old.reverts,
            dead_lettered: old.dead_lettered,
            committed_at_ms: old.committed_at_ms,
            requested_by: old.requested_by,
            cause: old.cause,
            charges: old.charges,
            edge_grounds: old.edge_grounds,
            outcome_message: old.outcome_message,
            // No change before format 8 replaced a node's state.
            replaced_state: Vec::new(),
        }
    }
}

/// Read one record as log format 7 encoded it. `changed` is set if its
/// kind is encoded differently now.
fn decode_record_v7(payload: &[u8]) -> crate::Result<(RuntimeRecordV1, bool)> {
    let codec = |error: postcard::Error| PersistenceError::Codec(error.to_string());
    if payload.first() == Some(&STRUCTURE_CHANGED) {
        let old: StructureChangeV7 = postcard::from_bytes(&payload[1..]).map_err(codec)?;
        return Ok((RuntimeRecordV1::structure_changed(old.into()), true));
    }
    Ok((postcard::from_bytes(payload).map_err(codec)?, false))
}

/// One whole frame of an old log.
struct OldFrame<'a> {
    digest: DeploymentDigest,
    fence: u64,
    sequence: u64,
    payload: &'a [u8],
}

/// Walk the whole frames of a log in format 7. Returns the frames and
/// how many bytes they take; anything after that is a frame cut short.
fn old_frames(bytes: &[u8]) -> crate::Result<(Vec<OldFrame<'_>>, usize)> {
    let mut frames = Vec::new();
    let mut offset = 0_usize;
    while bytes.len() - offset >= HEADER_BYTES {
        let header = &bytes[offset..offset + HEADER_BYTES];
        let sequence = frames.len() as u64;
        if header[..8] != MAGIC {
            return Err(PersistenceError::InvalidMagic { sequence });
        }
        let version = u16::from_be_bytes([header[8], header[9]]);
        if version != MIGRATES_FROM {
            return Err(PersistenceError::UnsupportedVersion {
                found: version,
                supported: MIGRATES_FROM,
            });
        }
        let digest = DeploymentDigest(header[10..42].try_into().expect("digest width"));
        let fence = u64::from_be_bytes(header[42..50].try_into().expect("fence width"));
        let found = u64::from_be_bytes(header[50..58].try_into().expect("sequence width"));
        if found != sequence {
            return Err(PersistenceError::SequenceMismatch {
                expected: sequence,
                found,
            });
        }
        let payload_len =
            u32::from_be_bytes(header[58..62].try_into().expect("payload width")) as usize;
        if payload_len > MAX_RECORD_BYTES {
            return Err(PersistenceError::RecordTooLarge {
                actual: payload_len,
                cap: MAX_RECORD_BYTES,
            });
        }
        let start = offset + HEADER_BYTES;
        let Some(end) = start
            .checked_add(payload_len)
            .filter(|end| *end <= bytes.len())
        else {
            break;
        };
        let payload = &bytes[start..end];
        let checksum: [u8; 32] = Sha256::digest(payload).into();
        if checksum != header[62..94] {
            return Err(PersistenceError::ChecksumMismatch { sequence });
        }
        if frames
            .first()
            .is_some_and(|first: &OldFrame<'_>| first.digest != digest || first.fence != fence)
        {
            return Err(PersistenceError::DeploymentDigestMismatch);
        }
        frames.push(OldFrame {
            digest,
            fence,
            sequence,
            payload,
        });
        offset = end;
    }
    Ok((frames, offset))
}

fn io_at(path: &Path) -> impl FnOnce(std::io::Error) -> PersistenceError + '_ {
    move |error| PersistenceError::io(path, error)
}

fn sync_dir(dir: &Path) -> crate::Result<()> {
    File::open(dir)
        .and_then(|handle| handle.sync_all())
        .map_err(io_at(dir))
}

fn write_synced(path: &Path, bytes: &[u8]) -> crate::Result<()> {
    let mut file = File::create(path).map_err(io_at(path))?;
    file.write_all(bytes).map_err(io_at(path))?;
    file.sync_all().map_err(io_at(path))
}

/// Copy a directory's files as they are, and say how many. A directory
/// that is not there is copied as nothing at all.
fn copy_files(from: &Path, to: &Path) -> crate::Result<usize> {
    let entries = match std::fs::read_dir(from) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(0),
        Err(error) => return Err(PersistenceError::io(from, error)),
    };
    std::fs::create_dir_all(to).map_err(io_at(to))?;
    // In name order, so that the same store is always copied the same way.
    let mut paths: Vec<PathBuf> = entries
        .map(|entry| entry.map(|entry| entry.path()))
        .collect::<std::io::Result<_>>()
        .map_err(io_at(from))?;
    paths.sort();
    let mut copied = 0;
    for path in paths {
        if !path.is_file() {
            continue;
        }
        let Some(name) = path.file_name() else {
            continue;
        };
        let bytes = std::fs::read(&path).map_err(io_at(&path))?;
        write_synced(&to.join(name), &bytes)?;
        copied += 1;
    }
    sync_dir(to)?;
    Ok(copied)
}

/// Migrate the store at `from`, in log format 7, to a new store at `to`
/// in the present format. See the module documentation.
///
/// `from` is only read. `to` must not exist, or be an empty directory.
pub fn migrate_store(from: &Path, to: &Path) -> crate::Result<MigrationReport> {
    migrate_store_with(from, to, MigrationOptions::default())
}

/// [`migrate_store`], saying how the new store is to be laid out.
pub fn migrate_store_with(
    from: &Path,
    to: &Path,
    options: MigrationOptions,
) -> crate::Result<MigrationReport> {
    let configuration = |detail: String| PersistenceError::Configuration(detail);
    if to.exists() && to.read_dir().map_err(io_at(to))?.next().is_some() {
        return Err(configuration(format!(
            "{} already holds something; a store is migrated by copy to a place of its own",
            to.display()
        )));
    }
    match store_format(from)? {
        Some(MIGRATES_FROM) => {}
        Some(FORMAT_VERSION) => {
            return Err(configuration(format!(
                "{} is already in log format {FORMAT_VERSION}; there is nothing to migrate",
                from.display()
            )));
        }
        Some(found) => {
            return Err(PersistenceError::UnsupportedVersion {
                found,
                supported: MIGRATES_FROM,
            });
        }
        None => {
            return Err(configuration(format!(
                "{} holds no store that can be told: it has neither a log nor segments",
                from.display()
            )));
        }
    }

    let name = to
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("store");
    let building = to.with_file_name(format!(".{name}.migrating-{}", uuid::Uuid::now_v7()));
    let report = build(from, &building, options);
    let report = match report {
        Ok(report) => report,
        Err(error) => {
            let _ = std::fs::remove_dir_all(&building);
            return Err(error);
        }
    };
    if to.exists() {
        std::fs::remove_dir(to).map_err(io_at(to))?;
    }
    std::fs::rename(&building, to).map_err(io_at(to))?;
    if let Some(beside) = to.parent().filter(|path| !path.as_os_str().is_empty()) {
        // Make the move itself durable, where the platform allows it.
        let _ = sync_dir(beside);
    }
    Ok(report)
}

/// Write the new store, whole, at `building`.
fn build(
    from: &Path,
    building: &Path,
    options: MigrationOptions,
) -> crate::Result<MigrationReport> {
    std::fs::create_dir_all(building).map_err(io_at(building))?;
    let bundles = copy_files(&from.join("bundles"), &building.join("bundles"))?;
    copy_files(&from.join("artifacts"), &building.join("artifacts"))?;
    copy_files(&from.join("snapshots"), &building.join("snapshots"))?;
    let pointer = from.join("snapshot.current");
    if pointer.is_file() {
        let bytes = std::fs::read(&pointer).map_err(io_at(&pointer))?;
        write_synced(&building.join("snapshot.current"), &bytes)?;
    }

    let old_log = from.join(OLD_LOG_FILE);
    let bytes = std::fs::read(&old_log).map_err(io_at(&old_log))?;
    let (frames, whole) = old_frames(&bytes)?;
    let mut report = MigrationReport {
        from_format: MIGRATES_FROM,
        to_format: FORMAT_VERSION,
        records: frames.len() as u64,
        records_changed: 0,
        origins_rehashed: 0,
        segments: 0,
        bundles,
        torn_bytes: (bytes.len() - whole) as u64,
    };

    let segments = building.join("segments");
    std::fs::create_dir_all(&segments).map_err(io_at(&segments))?;
    // The hash of every migrated frame so far: what a branch's origin
    // record holds of the records before it.
    let mut so_far = Sha256::new();
    let mut segment: Vec<u8> = Vec::new();
    let mut segment_first = 0_u64;
    let close = |segment: &mut Vec<u8>, first: u64, report: &mut MigrationReport| {
        let path = segments.join(segment_file_name(first));
        report.segments += 1;
        let written = write_synced(&path, segment);
        segment.clear();
        written
    };
    for frame in &frames {
        let (mut record, changed) = decode_record_v7(frame.payload)?;
        report.records_changed += u64::from(changed);
        if let RuntimeRecordV1::BranchStarted(origin) = &mut record {
            // A branch holds its parent's first records and then this
            // one, so the records it copied are the ones before it.
            if origin.position != frame.sequence {
                return Err(PersistenceError::Codec(format!(
                    "the origin record at sequence {} says the branch copied {} records",
                    frame.sequence, origin.position
                )));
            }
            origin.prefix_sha256 = so_far.clone().finalize().into();
            report.origins_rehashed += 1;
        }
        let payload =
            postcard::to_stdvec(&record).map_err(|e| PersistenceError::Codec(e.to_string()))?;
        let framed = encode_local_frame(frame.digest, frame.fence, frame.sequence, &payload)?;
        so_far.update(&framed);
        // As a writer does: a segment that has reached its size is
        // closed, and the next record begins another.
        if segment.len() as u64 >= options.segment_target_bytes.max(1) {
            close(&mut segment, segment_first, &mut report)?;
            segment_first = frame.sequence;
        }
        segment.extend_from_slice(&framed);
    }
    // A store always has a last segment, though it may be empty.
    close(&mut segment, segment_first, &mut report)?;
    sync_dir(&segments)?;
    sync_dir(building)?;
    Ok(report)
}

/// Migrate several stores, each from its place to a new one: a store
/// and its branches. If any fails, the new stores this call had made
/// are taken away again, and the old ones are as they were.
pub fn migrate_together(stores: &[(PathBuf, PathBuf)]) -> crate::Result<Vec<MigrationReport>> {
    let mut reports = Vec::with_capacity(stores.len());
    for (index, (from, to)) in stores.iter().enumerate() {
        match migrate_store(from, to) {
            Ok(report) => reports.push(report),
            Err(error) => {
                for (_, made) in &stores[..index] {
                    let _ = std::fs::remove_dir_all(made);
                }
                return Err(error);
            }
        }
    }
    Ok(reports)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        AttemptId, BranchOrigin, BranchSettings, DeploymentBundle, DeploymentId, LocalConfig,
        LocalPersistence, PersistenceEngine, RunId, StoreReader,
    };
    use serde::Serialize;

    /// A change record as format 7 wrote it: the present one's fields
    /// but the last, in the same order.
    #[derive(Serialize)]
    struct ChangeAsWritten {
        version: u64,
        digest_before: DeploymentDigest,
        digest_after: DeploymentDigest,
        changeset: Vec<u8>,
        inverse: Vec<u8>,
        author: String,
        reason: String,
        reverts: Option<u64>,
        dead_lettered: Vec<MessageId>,
        committed_at_ms: u64,
        requested_by: Party,
        cause: Option<ChangeCause>,
        charges: Vec<BudgetEntry>,
        edge_grounds: Vec<EdgeGround>,
        outcome_message: Option<DurableMessage>,
    }

    fn change_v7(digest: DeploymentDigest, version: u64) -> Vec<u8> {
        let mut payload = vec![STRUCTURE_CHANGED];
        payload.extend(
            postcard::to_stdvec(&ChangeAsWritten {
                version,
                digest_before: digest,
                digest_after: digest,
                changeset: br#"[{"op":"remove_node","id":"old"}]"#.to_vec(),
                inverse: b"[]".to_vec(),
                author: "host".into(),
                reason: "then".into(),
                reverts: None,
                dead_lettered: vec![MessageId::new()],
                committed_at_ms: 7,
                requested_by: Party::Host,
                cause: None,
                charges: Vec::new(),
                edge_grounds: Vec::new(),
                outcome_message: None,
            })
            .unwrap(),
        );
        payload
    }

    fn attempt() -> RuntimeRecordV1 {
        RuntimeRecordV1::AttemptStarted {
            run_id: RunId::new(),
            attempt_id: AttemptId::new(),
            number: 1,
            started_at_ms: 7,
        }
    }

    /// A frame as format 7 wrote it.
    fn frame_v7(digest: DeploymentDigest, sequence: u64, payload: &[u8]) -> Vec<u8> {
        let mut frame = encode_local_frame(digest, 1, sequence, payload).unwrap();
        frame[8..10].copy_from_slice(&MIGRATES_FROM.to_be_bytes());
        frame
    }

    /// A store laid out as format 7 laid one out, holding these payloads.
    fn old_store(root: &Path, payloads: &[Vec<u8>]) -> (DeploymentBundle, Vec<u8>) {
        let bundle = DeploymentBundle::new(
            DeploymentId::new(),
            serde_json::json!({"format_version": 6}),
            b"structure".to_vec(),
        );
        std::fs::create_dir_all(root.join("bundles")).unwrap();
        std::fs::create_dir_all(root.join("snapshots")).unwrap();
        std::fs::create_dir_all(root.join("artifacts")).unwrap();
        std::fs::write(root.join("writer.lock"), b"").unwrap();
        std::fs::write(
            root.join("bundles")
                .join(format!("{}.grxbundle", bundle.digest.hex())),
            postcard::to_stdvec(&bundle).unwrap(),
        )
        .unwrap();
        let mut log = Vec::new();
        for (sequence, payload) in payloads.iter().enumerate() {
            log.extend(frame_v7(bundle.digest, sequence as u64, payload));
        }
        std::fs::write(root.join(OLD_LOG_FILE), &log).unwrap();
        (bundle, log)
    }

    fn everything_in(root: &Path) -> std::collections::BTreeMap<PathBuf, Option<Vec<u8>>> {
        fn walk(dir: &Path, found: &mut std::collections::BTreeMap<PathBuf, Option<Vec<u8>>>) {
            for entry in std::fs::read_dir(dir).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    found.insert(path.clone(), None);
                    walk(&path, found);
                } else {
                    let bytes = std::fs::read(&path).unwrap();
                    found.insert(path, Some(bytes));
                }
            }
        }
        let mut found = std::collections::BTreeMap::new();
        walk(root, &mut found);
        found
    }

    fn payload(record: &RuntimeRecordV1) -> Vec<u8> {
        postcard::to_stdvec(record).unwrap()
    }

    #[tokio::test]
    async fn a_store_is_migrated_by_copy_and_the_old_one_is_left_as_it_was() {
        let dir = tempfile::tempdir().unwrap();
        let (old, new) = (dir.path().join("old"), dir.path().join("new"));
        let records = [attempt(), attempt(), attempt()];
        let mut payloads: Vec<Vec<u8>> = records.iter().map(payload).collect();
        let digest = DeploymentDigest::of(b"x");
        payloads.insert(1, change_v7(digest, 2));
        let (bundle, _) = old_store(&old, &payloads);
        let before = everything_in(&old);
        assert_eq!(store_format(&old).unwrap(), Some(7));

        let report = migrate_store(&old, &new).unwrap();
        assert_eq!((report.from_format, report.to_format), (7, FORMAT_VERSION));
        assert_eq!((report.records, report.records_changed), (4, 1));
        assert_eq!((report.segments, report.bundles), (1, 1));
        assert_eq!((report.origins_rehashed, report.torn_bytes), (0, 0));
        // The old store is as it was, byte for byte.
        assert_eq!(everything_in(&old), before);
        assert_eq!(store_format(&new).unwrap(), Some(FORMAT_VERSION));
        // The new one has no lock file: nobody has opened it.
        assert!(!new.join("writer.lock").exists());

        // The new store opens, and holds the same records.
        let reader = StoreReader::open(&new).unwrap();
        assert_eq!(reader.deployment_digest(), bundle.digest);
        assert_eq!(reader.read_bundle(bundle.digest).unwrap(), Some(bundle));
        let read = reader.read_log().unwrap().records;
        assert_eq!(read.len(), 4);
        assert_eq!(
            [&read[0], &read[2], &read[3]],
            [&records[0], &records[1], &records[2]]
        );
        let RuntimeRecordV1::StructureChanged(change) = &read[1] else {
            panic!("the second record is the change");
        };
        assert_eq!((change.version, change.author.as_str()), (2, "host"));
        assert_eq!(
            change.changeset,
            serde_json::json!([{"op": "remove_node", "id": "old"}])
        );
        assert_eq!(change.dead_lettered.len(), 1);
        assert_eq!(change.replaced_state, Vec::new());
        // And a writer goes on from it.
        let store = LocalPersistence::open(LocalConfig::discover(&new).unwrap()).unwrap();
        let receipt = store.commit(1, &[attempt()]).await.unwrap();
        assert_eq!(receipt.first_sequence, 4);
        assert_eq!(store.replay(0).await.unwrap().len(), 5);
    }

    #[test]
    fn the_same_store_migrates_to_the_same_bytes_however_it_is_cut_into_segments() {
        let dir = tempfile::tempdir().unwrap();
        let old = dir.path().join("old");
        let payloads: Vec<Vec<u8>> = (0..7).map(|_| payload(&attempt())).collect();
        old_store(&old, &payloads);
        let whole = |root: &Path| {
            let read = StoreReader::open(root).unwrap().read_log().unwrap();
            read.prefix_bytes(7).unwrap().to_vec()
        };
        let (one, two, small) = (
            dir.path().join("one"),
            dir.path().join("two"),
            dir.path().join("small"),
        );
        migrate_store(&old, &one).unwrap();
        migrate_store(&old, &two).unwrap();
        assert_eq!(
            everything_in(&one).values().collect::<Vec<_>>(),
            everything_in(&two).values().collect::<Vec<_>>()
        );
        // Cut into segments of two records each, the frames are the same
        // frames.
        let frame = (HEADER_BYTES + payloads[0].len()) as u64;
        let report = migrate_store_with(
            &old,
            &small,
            MigrationOptions {
                segment_target_bytes: 2 * frame,
            },
        )
        .unwrap();
        assert_eq!(report.segments, 4);
        assert_eq!(whole(&small), whole(&one));
        let firsts: Vec<u64> = StoreReader::open(&small)
            .unwrap()
            .segments()
            .unwrap()
            .iter()
            .map(|segment| segment.first_sequence)
            .collect();
        assert_eq!(firsts, [0, 2, 4, 6]);
    }

    #[test]
    fn a_branchs_origin_is_hashed_again_over_the_migrated_records_it_copied() {
        let dir = tempfile::tempdir().unwrap();
        let parent_records = [attempt(), attempt(), attempt(), attempt()];
        let parent_payloads: Vec<Vec<u8>> = parent_records.iter().map(payload).collect();
        let (parent_bundle, parent_log) = old_store(&dir.path().join("parent"), &parent_payloads);

        // A branch taken after the parent's second record: those two
        // records, and then where it came from, with the hash of those
        // two as the old log holds them.
        let two_frames = parent_log.len() / 2;
        let origin = BranchOrigin {
            parent: parent_bundle.deployment_id.clone(),
            position: 2,
            prefix_sha256: Sha256::digest(&parent_log[..two_frames]).into(),
            changeset: serde_json::json!([]),
            changeset_digest: DeploymentDigest::of(b"[]"),
            label: "test".into(),
            settings: BranchSettings {
                reuse: true,
                follow: true,
                wait_ms: 1,
            },
            chosen: vec![RunId::new()],
            dropped_messages: Vec::new(),
            dropped_effects: Vec::new(),
            dropped_requests: Vec::new(),
            created_at_ms: 9,
        };
        let branch_root = dir.path().join("branch");
        std::fs::create_dir_all(branch_root.join("bundles")).unwrap();
        let mut branch_log = parent_log[..two_frames].to_vec();
        branch_log.extend(frame_v7(
            parent_bundle.digest,
            2,
            &payload(&RuntimeRecordV1::branch_started(origin.clone())),
        ));
        std::fs::write(branch_root.join(OLD_LOG_FILE), &branch_log).unwrap();
        let own = DeploymentBundle {
            deployment_id: DeploymentId::new(),
            ..parent_bundle.clone()
        };
        std::fs::write(
            branch_root
                .join("bundles")
                .join(format!("{}.grxbundle", own.digest.hex())),
            postcard::to_stdvec(&own).unwrap(),
        )
        .unwrap();

        let stores = [
            (dir.path().join("parent"), dir.path().join("parent-8")),
            (branch_root, dir.path().join("branch-8")),
        ];
        let reports = migrate_together(&stores).unwrap();
        assert_eq!(
            (reports[0].origins_rehashed, reports[1].origins_rehashed),
            (0, 1)
        );

        // The migrated branch begins with the migrated parent's first
        // two records, byte for byte, and its origin record holds the
        // hash of exactly those.
        let parent = StoreReader::open(&stores[0].1).unwrap().read_log().unwrap();
        let branch = StoreReader::open(&stores[1].1).unwrap().read_log().unwrap();
        let copied = parent.prefix_bytes(2).unwrap();
        assert_eq!(branch.prefix_bytes(2), Some(copied));
        let RuntimeRecordV1::BranchStarted(migrated) = &branch.records[2] else {
            panic!("the third record is the origin");
        };
        assert_eq!(
            migrated.prefix_sha256,
            <[u8; 32]>::from(Sha256::digest(copied))
        );
        assert_ne!(migrated.prefix_sha256, origin.prefix_sha256);
        // An origin record that is not where it says the branch began
        // is no origin record of this log, and nothing is made of it.
        let misplaced = dir.path().join("misplaced");
        std::fs::create_dir_all(misplaced.join("bundles")).unwrap();
        let mut log = parent_log.clone();
        log.extend(frame_v7(
            parent_bundle.digest,
            4,
            &payload(&RuntimeRecordV1::branch_started(origin.clone())),
        ));
        std::fs::write(misplaced.join(OLD_LOG_FILE), &log).unwrap();
        assert!(matches!(
            migrate_store(&misplaced, &dir.path().join("misplaced-8")),
            Err(PersistenceError::Codec(detail)) if detail.contains("says the branch copied 2 records")
        ));
        assert!(!dir.path().join("misplaced-8").exists());

        // Nothing else in it changed.
        assert_eq!(
            **migrated,
            BranchOrigin {
                prefix_sha256: migrated.prefix_sha256,
                ..origin
            }
        );
    }

    #[test]
    fn a_migration_that_cannot_be_made_makes_nothing_and_says_why() {
        let dir = tempfile::tempdir().unwrap();
        let old = dir.path().join("old");
        let (bundle, log) = old_store(&old, &[payload(&attempt()), payload(&attempt())]);
        let leftovers = || {
            std::fs::read_dir(dir.path())
                .unwrap()
                .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
                .filter(|name| name != "old")
                .collect::<Vec<_>>()
        };

        // Somewhere that already holds something.
        let taken = dir.path().join("taken");
        std::fs::create_dir_all(&taken).unwrap();
        std::fs::write(taken.join("note"), b"mine").unwrap();
        assert!(matches!(
            migrate_store(&old, &taken),
            Err(PersistenceError::Configuration(detail)) if detail.contains("already holds something")
        ));
        std::fs::remove_dir_all(&taken).unwrap();

        // A record that is whole and wrong. Nothing is left behind.
        let mut spoiled = log.clone();
        let last = spoiled.len() / 2 - 1;
        spoiled[last] ^= 0xff;
        std::fs::write(old.join(OLD_LOG_FILE), &spoiled).unwrap();
        assert!(matches!(
            migrate_store(&old, &dir.path().join("new")),
            Err(PersistenceError::ChecksumMismatch { sequence: 0 })
        ));
        assert_eq!(leftovers(), Vec::<String>::new());

        // A log in a format before 7: there is no migration for it.
        let mut older = log.clone();
        older[8..10].copy_from_slice(&6_u16.to_be_bytes());
        std::fs::write(old.join(OLD_LOG_FILE), &older).unwrap();
        assert!(matches!(
            migrate_store(&old, &dir.path().join("new")),
            Err(PersistenceError::UnsupportedVersion {
                found: 6,
                supported: 7
            })
        ));

        // Nor for a log of which only a later record says so.
        let mut mixed = log.clone();
        let second = log.len() / 2;
        mixed[second + 8..second + 10].copy_from_slice(&6_u16.to_be_bytes());
        std::fs::write(old.join(OLD_LOG_FILE), &mixed).unwrap();
        assert!(matches!(
            migrate_store(&old, &dir.path().join("new")),
            Err(PersistenceError::UnsupportedVersion {
                found: 6,
                supported: 7
            })
        ));
        assert_eq!(leftovers(), Vec::<String>::new());

        // A record cut short at the end is what a crash leaves. It is
        // not carried over, and the report says how much was not.
        let mut torn = log.clone();
        torn.extend(&frame_v7(bundle.digest, 2, &payload(&attempt()))[..40]);
        std::fs::write(old.join(OLD_LOG_FILE), &torn).unwrap();
        let report = migrate_store(&old, &dir.path().join("new")).unwrap();
        assert_eq!((report.records, report.torn_bytes), (2, 40));

        // A store that is already in the present format.
        assert!(matches!(
            migrate_store(&dir.path().join("new"), &dir.path().join("again")),
            Err(PersistenceError::Configuration(detail)) if detail.contains("nothing to migrate")
        ));
        // And a place that holds no store.
        std::fs::create_dir_all(dir.path().join("empty")).unwrap();
        assert!(matches!(
            migrate_store(&dir.path().join("empty"), &dir.path().join("again")),
            Err(PersistenceError::Configuration(_))
        ));
        assert_eq!(store_format(&dir.path().join("empty")).unwrap(), None);
    }

    #[test]
    fn stores_migrated_together_are_all_made_or_none_is() {
        let dir = tempfile::tempdir().unwrap();
        old_store(&dir.path().join("a"), &[payload(&attempt())]);
        // The second is not a store.
        std::fs::create_dir_all(dir.path().join("b")).unwrap();
        let stores = [
            (dir.path().join("a"), dir.path().join("a-8")),
            (dir.path().join("b"), dir.path().join("b-8")),
        ];
        assert!(migrate_together(&stores).is_err());
        assert!(!dir.path().join("a-8").exists());
        assert!(!dir.path().join("b-8").exists());
    }
}
