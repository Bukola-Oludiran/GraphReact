use std::fmt::Write as _;
use std::fs::{File, OpenOptions};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use fs2::FileExt;
use sha2::{Digest, Sha256};

use crate::{
    ArtifactId, ArtifactMetadata, BoxFuture, CommitReceipt, DeploymentBundle, DeploymentDigest,
    DeploymentId, LeaseGrant, PersistenceEngine, PersistenceError, PersistenceStatus,
    RuntimeRecordV1, RuntimeSnapshotV1, MAX_ARTIFACT_BYTES, MAX_RECORD_BYTES,
};

const MAGIC: [u8; 8] = *b"GRXLOG01";
const HEADER_BYTES: usize = 8 + 2 + 32 + 8 + 8 + 4 + 32;

/// Where a store keeps the segments of its log that it still appends to
/// or may need to read on start-up.
const SEGMENTS_DIR: &str = "segments";
/// Where segments are moved to when they are archived.
const ARCHIVE_DIR: &str = "archive";
const SEGMENT_EXTENSION: &str = "grxlog";
/// The one file that held the whole log before log format 8.
const SINGLE_LOG_FILE: &str = "runtime.grxlog";

/// The name of the segment whose first record has this sequence. The
/// name sorts as the sequence does.
#[must_use]
pub fn segment_file_name(first_sequence: u64) -> String {
    format!("{first_sequence:020}.{SEGMENT_EXTENSION}")
}

/// One segment of a store's log: a file of whole frames, named by the
/// sequence of its first record.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SegmentFile {
    pub first_sequence: u64,
    pub path: PathBuf,
    /// Whether it was found in the archive, not among the live segments.
    pub archived: bool,
}

/// A verified frame decoded from a local durable log segment.
#[derive(Debug, Clone, PartialEq)]
pub struct DecodedLocalFrame {
    pub fencing_token: u64,
    pub sequence: u64,
    pub record: RuntimeRecordV1,
    pub consumed_bytes: usize,
}

struct DecodedFrameHeader {
    fencing_token: u64,
    sequence: u64,
    payload_len: usize,
    checksum: [u8; 32],
}

/// Decode and verify the first framed record in `bytes`.
///
/// Trailing bytes are left unconsumed so fuzzers and offline tooling can walk
/// concatenated segment data using [`DecodedLocalFrame::consumed_bytes`].
pub fn decode_local_frame(
    bytes: &[u8],
    expected_digest: DeploymentDigest,
    expected_fencing_token: u64,
    expected_sequence: u64,
) -> crate::Result<DecodedLocalFrame> {
    if bytes.len() < HEADER_BYTES {
        return Err(PersistenceError::Codec("torn durable frame header".into()));
    }
    let header = decode_frame_header(
        &bytes[..HEADER_BYTES],
        expected_digest,
        expected_fencing_token,
        expected_sequence,
    )?;
    let frame_len =
        HEADER_BYTES
            .checked_add(header.payload_len)
            .ok_or(PersistenceError::RecordTooLarge {
                actual: usize::MAX,
                cap: MAX_RECORD_BYTES,
            })?;
    if bytes.len() < frame_len {
        return Err(PersistenceError::Codec("torn durable frame payload".into()));
    }
    let record = decode_frame_payload(&header, &bytes[HEADER_BYTES..frame_len])?;
    Ok(DecodedLocalFrame {
        fencing_token: header.fencing_token,
        sequence: header.sequence,
        record,
        consumed_bytes: frame_len,
    })
}

fn decode_frame_header(
    header: &[u8],
    expected_digest: DeploymentDigest,
    expected_fencing_token: u64,
    expected_sequence: u64,
) -> crate::Result<DecodedFrameHeader> {
    if header[..8] != MAGIC {
        return Err(PersistenceError::InvalidMagic {
            sequence: expected_sequence,
        });
    }
    let version = u16::from_be_bytes([header[8], header[9]]);
    if version != crate::FORMAT_VERSION {
        return Err(PersistenceError::UnsupportedVersion {
            found: version,
            supported: crate::FORMAT_VERSION,
        });
    }
    let digest = DeploymentDigest(header[10..42].try_into().expect("digest width"));
    if digest != expected_digest {
        return Err(PersistenceError::DeploymentDigestMismatch);
    }
    let fencing_token = u64::from_be_bytes(header[42..50].try_into().expect("fence width"));
    if fencing_token != expected_fencing_token {
        return Err(PersistenceError::StaleFence {
            expected: expected_fencing_token,
            found: fencing_token,
        });
    }
    let sequence = u64::from_be_bytes(header[50..58].try_into().expect("sequence width"));
    if sequence != expected_sequence {
        return Err(PersistenceError::SequenceMismatch {
            expected: expected_sequence,
            found: sequence,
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
    Ok(DecodedFrameHeader {
        fencing_token,
        sequence,
        payload_len,
        checksum: header[62..94].try_into().expect("checksum width"),
    })
}

fn decode_frame_payload(
    header: &DecodedFrameHeader,
    payload: &[u8],
) -> crate::Result<RuntimeRecordV1> {
    let actual: [u8; 32] = Sha256::digest(payload).into();
    if header.checksum != actual {
        return Err(PersistenceError::ChecksumMismatch {
            sequence: header.sequence,
        });
    }
    crate::decode_runtime_record(payload)
}

#[derive(Debug, Clone)]
pub struct LocalConfig {
    pub root: PathBuf,
    pub deployment_id: DeploymentId,
    pub deployment_digest: DeploymentDigest,
    pub fencing_token: u64,
    pub artifact_limit_bytes: u64,
    /// How large a segment of the log may grow before the next commit
    /// begins a new one. A commit is never split across two.
    pub segment_target_bytes: u64,
    /// Where this store's archived segments are, if they are not in the
    /// `archive` directory of the store itself. Archiving always moves
    /// segments into that directory; whoever moves it away afterwards
    /// says here where it went.
    pub archive: Option<PathBuf>,
}

impl LocalConfig {
    #[must_use]
    pub fn new(
        root: impl Into<PathBuf>,
        deployment_id: DeploymentId,
        deployment_digest: DeploymentDigest,
    ) -> Self {
        Self {
            root: root.into(),
            deployment_id,
            deployment_digest,
            fencing_token: 1,
            artifact_limit_bytes: MAX_ARTIFACT_BYTES,
            segment_target_bytes: crate::SEGMENT_TARGET_BYTES,
            archive: None,
        }
    }

    /// Begin a new segment once the current one has reached this size.
    #[must_use]
    pub fn with_segment_target(mut self, bytes: u64) -> Self {
        self.segment_target_bytes = bytes.max(1);
        self
    }

    /// Say where archived segments of this store were taken to, if they
    /// are not all in the store's own archive directory. Both places are
    /// then read.
    #[must_use]
    pub fn with_archive(mut self, dir: impl Into<PathBuf>) -> Self {
        self.archive = Some(dir.into());
        self
    }

    fn segments_dir(&self) -> PathBuf {
        self.root.join(SEGMENTS_DIR)
    }

    /// Discover deployment identity from the immutable bundle in an existing
    /// local persistence directory. Offline tooling uses this so operators do
    /// not need to copy digests out of log headers by hand.
    pub fn discover(root: impl Into<PathBuf>) -> crate::Result<Self> {
        let root = root.into();
        refuse_single_file_log(&root)?;
        let bundles_dir = root.join("bundles");
        let entries = std::fs::read_dir(&bundles_dir)
            .map_err(|error| PersistenceError::io(&bundles_dir, error))?;
        let mut bundle_paths = Vec::new();
        for entry in entries {
            let entry = entry.map_err(|error| PersistenceError::io(&bundles_dir, error))?;
            let path = entry.path();
            if path.extension().is_some_and(|value| value == "grxbundle") {
                bundle_paths.push(path);
            }
        }
        let path = bundle_paths.first().ok_or_else(|| {
            PersistenceError::Configuration(format!(
                "no immutable deployment bundle found in {}",
                bundles_dir.display()
            ))
        })?;
        // A store with a lineage holds one bundle per structure version. Its
        // identity is the first bundle, whose digest every log frame carries.
        let identity_path;
        let path = if bundle_paths.len() == 1 {
            path
        } else {
            let digest = first_frame_digest(&root)?.ok_or_else(|| {
                PersistenceError::Configuration(format!(
                    "multiple deployment bundles found in {} and the log is empty, so the \
                     store's identity cannot be told apart",
                    bundles_dir.display()
                ))
            })?;
            identity_path = bundles_dir.join(format!("{}.grxbundle", digest.hex()));
            &identity_path
        };
        let bytes = std::fs::read(path).map_err(|error| PersistenceError::io(path, error))?;
        let bundle: DeploymentBundle = postcard::from_bytes(&bytes)
            .map_err(|error| PersistenceError::Codec(error.to_string()))?;
        if !bundle.verify_digest()
            || path.file_stem().and_then(std::ffi::OsStr::to_str)
                != Some(bundle.digest.hex().as_str())
        {
            return Err(PersistenceError::DeploymentDigestMismatch);
        }
        Ok(Self::new(root, bundle.deployment_id, bundle.digest))
    }
}

pub struct LocalPersistence {
    cfg: LocalConfig,
    _lock: File,
    state: Mutex<LocalState>,
}

struct LocalState {
    /// The last segment, open for appending.
    log: File,
    log_path: PathBuf,
    /// How many bytes that segment holds.
    segment_bytes: u64,
    next_sequence: u64,
    durable_bytes: u64,
    snapshot_sequence: Option<u64>,
    artifact_count: u64,
    lease: Option<LeaseGrant>,
}

impl std::fmt::Debug for LocalPersistence {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LocalPersistence")
            .field("root", &self.cfg.root)
            .field("deployment_id", &self.cfg.deployment_id)
            .finish_non_exhaustive()
    }
}

impl LocalPersistence {
    pub fn open(cfg: LocalConfig) -> crate::Result<Self> {
        std::fs::create_dir_all(cfg.root.join("snapshots"))
            .map_err(|e| PersistenceError::io(&cfg.root, e))?;
        std::fs::create_dir_all(cfg.root.join("artifacts"))
            .map_err(|e| PersistenceError::io(&cfg.root, e))?;
        std::fs::create_dir_all(cfg.root.join("bundles"))
            .map_err(|e| PersistenceError::io(&cfg.root, e))?;

        let lock_path = cfg.root.join("writer.lock");
        let lock = OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(&lock_path)
            .map_err(|e| PersistenceError::io(&lock_path, e))?;
        lock.try_lock_exclusive()
            .map_err(|_| PersistenceError::Locked(lock_path))?;

        refuse_single_file_log(&cfg.root)?;
        let segments_dir = cfg.segments_dir();
        std::fs::create_dir_all(&segments_dir)
            .map_err(|e| PersistenceError::io(&segments_dir, e))?;
        let live = list_dir_segments(&segments_dir, false)?;
        // Every live segment is read through on opening, so that a
        // record that is wrong is found here and not later. Only the
        // last may end in a record cut short, and that is cut off.
        let mut expected = live.first().map_or(0, |segment| segment.first_sequence);
        let mut durable_bytes = 0_u64;
        let mut segment_bytes = 0_u64;
        for (index, segment) in live.iter().enumerate() {
            if segment.first_sequence != expected {
                return Err(PersistenceError::MissingRecords {
                    from: expected,
                    before: segment.first_sequence,
                });
            }
            let bytes =
                std::fs::read(&segment.path).map_err(|e| PersistenceError::io(&segment.path, e))?;
            let walk = walk_frames(&bytes, cfg.deployment_digest, cfg.fencing_token, expected)?;
            if walk.valid_len < bytes.len() {
                if index + 1 != live.len() {
                    return Err(PersistenceError::Codec(format!(
                        "segment {} ends in a record cut short, and it is not the last segment",
                        segment.path.display()
                    )));
                }
                let file = OpenOptions::new()
                    .write(true)
                    .open(&segment.path)
                    .map_err(|e| PersistenceError::io(&segment.path, e))?;
                file.set_len(walk.valid_len as u64)
                    .map_err(|e| PersistenceError::io(&segment.path, e))?;
                file.sync_data()
                    .map_err(|e| PersistenceError::io(&segment.path, e))?;
            }
            expected = walk.next_sequence;
            segment_bytes = walk.valid_len as u64;
            durable_bytes += segment_bytes;
        }
        let log_path = match live.last() {
            Some(last) => last.path.clone(),
            None => {
                // A new store. One whose live segments are all gone while
                // its archive is not cannot say where its log had got to.
                // With no live segment, whatever is listed is archived.
                if !list_segments(&cfg)?.is_empty() {
                    return Err(PersistenceError::Configuration(format!(
                        "{} has archived segments and no live one; the last segment of a log is never archived",
                        cfg.root.display()
                    )));
                }
                segments_dir.join(segment_file_name(0))
            }
        };
        let log = OpenOptions::new()
            .create(true)
            .read(true)
            .append(true)
            .open(&log_path)
            .map_err(|e| PersistenceError::io(&log_path, e))?;
        sync_dir(&segments_dir)?;
        let snapshot_sequence = read_snapshot_pointer(&cfg.root)?.map(|(seq, _)| seq);
        let artifact_count = std::fs::read_dir(cfg.root.join("artifacts"))
            .map(|it| it.filter_map(std::result::Result::ok).count() as u64)
            .unwrap_or(0);
        Ok(Self {
            cfg,
            _lock: lock,
            state: Mutex::new(LocalState {
                log,
                log_path,
                segment_bytes,
                next_sequence: expected,
                durable_bytes,
                snapshot_sequence,
                artifact_count,
                lease: None,
            }),
        })
    }

    /// Move into the store's archive every live segment whose records all
    /// come before `before_sequence`. The last segment, which is the one
    /// being appended to, is never moved. Returns what was moved.
    ///
    /// Nothing is deleted. A segment is moved by a rename, so it is
    /// whole in one place or the other at every moment. Whoever calls
    /// this must first be sure the store can start without the records
    /// it moves: that is the caller's business, not this method's.
    pub fn archive_segments(&self, before_sequence: u64) -> crate::Result<Vec<SegmentFile>> {
        // Held so that a commit does not begin a new segment meanwhile.
        let _state = self.state.lock().expect("local persistence lock poisoned");
        let segments_dir = self.cfg.segments_dir();
        let live = list_dir_segments(&segments_dir, false)?;
        let archive = self.cfg.root.join(ARCHIVE_DIR);
        let mut moved = Vec::new();
        for pair in live.windows(2) {
            let (segment, next) = (&pair[0], &pair[1]);
            if next.first_sequence > before_sequence {
                break;
            }
            std::fs::create_dir_all(&archive).map_err(|e| PersistenceError::io(&archive, e))?;
            let target = archive.join(segment_file_name(segment.first_sequence));
            std::fs::rename(&segment.path, &target)
                .map_err(|e| PersistenceError::io(&segment.path, e))?;
            moved.push(SegmentFile {
                first_sequence: segment.first_sequence,
                path: target,
                archived: true,
            });
        }
        if !moved.is_empty() {
            sync_dir(&archive)?;
            sync_dir(&segments_dir)?;
        }
        Ok(moved)
    }

    /// The segments of this store's log that can be found, oldest first:
    /// those in its archive, where that is, and its live ones.
    pub fn segments(&self) -> crate::Result<Vec<SegmentFile>> {
        list_segments(&self.cfg)
    }

    fn status_locked(&self, state: &LocalState) -> PersistenceStatus {
        PersistenceStatus {
            deployment_id: self.cfg.deployment_id.clone(),
            deployment_digest: self.cfg.deployment_digest,
            fencing_token: self.cfg.fencing_token,
            head_sequence: state.next_sequence.checked_sub(1),
            snapshot_sequence: state.snapshot_sequence,
            durable_bytes: state.durable_bytes,
            artifact_count: state.artifact_count,
            lease_owner: state.lease.as_ref().map(|g| g.replica_id.clone()),
        }
    }
}

impl PersistenceEngine for LocalPersistence {
    fn deployment_id(&self) -> &DeploymentId {
        &self.cfg.deployment_id
    }

    fn deployment_digest(&self) -> DeploymentDigest {
        self.cfg.deployment_digest
    }

    fn commit<'a>(
        &'a self,
        fencing_token: u64,
        records: &'a [RuntimeRecordV1],
    ) -> BoxFuture<'a, CommitReceipt> {
        Box::pin(async move {
            if fencing_token != self.cfg.fencing_token {
                return Err(PersistenceError::StaleFence {
                    expected: self.cfg.fencing_token,
                    found: fencing_token,
                });
            }
            let mut state = self.state.lock().expect("local persistence lock poisoned");
            // A segment that has reached its size is closed, and this
            // commit begins the next. One commit is never split across
            // two segments.
            if state.segment_bytes >= self.cfg.segment_target_bytes && !records.is_empty() {
                let segments_dir = self.cfg.segments_dir();
                let path = segments_dir.join(segment_file_name(state.next_sequence));
                let next = OpenOptions::new()
                    .create_new(true)
                    .read(true)
                    .append(true)
                    .open(&path)
                    .map_err(|e| PersistenceError::io(&path, e))?;
                sync_dir(&segments_dir)?;
                state.log = next;
                state.log_path = path;
                state.segment_bytes = 0;
            }
            let first = state.next_sequence;
            let mut bytes_written = 0_u64;
            for record in records {
                let payload = postcard::to_stdvec(record)
                    .map_err(|e| PersistenceError::Codec(e.to_string()))?;
                if payload.len() > MAX_RECORD_BYTES {
                    return Err(PersistenceError::RecordTooLarge {
                        actual: payload.len(),
                        cap: MAX_RECORD_BYTES,
                    });
                }
                let sequence = state.next_sequence;
                let frame = encode_local_frame(
                    self.cfg.deployment_digest,
                    fencing_token,
                    sequence,
                    &payload,
                )?;
                let written = state.log.write_all(&frame);
                written.map_err(|e| PersistenceError::io(&state.log_path, e))?;
                state.next_sequence += 1;
                bytes_written += frame.len() as u64;
            }
            let synced = state.log.sync_data();
            synced.map_err(|e| PersistenceError::io(&state.log_path, e))?;
            state.segment_bytes += bytes_written;
            state.durable_bytes += bytes_written;
            Ok(CommitReceipt {
                first_sequence: first,
                last_sequence: state.next_sequence.saturating_sub(1),
                fencing_token,
                durable_bytes: bytes_written,
            })
        })
    }

    fn replay(&self, from_sequence: u64) -> BoxFuture<'_, Vec<RuntimeRecordV1>> {
        Box::pin(async move {
            let read = read_segments(&self.cfg, from_sequence)?;
            if read.first_sequence > from_sequence {
                return Err(PersistenceError::MissingRecords {
                    from: from_sequence,
                    before: read.first_sequence,
                });
            }
            let skip = usize::try_from(from_sequence - read.first_sequence).unwrap_or(usize::MAX);
            Ok(read.records.into_iter().skip(skip).collect())
        })
    }

    fn write_snapshot<'a>(
        &'a self,
        fencing_token: u64,
        snapshot: &'a RuntimeSnapshotV1,
    ) -> BoxFuture<'a, [u8; 32]> {
        Box::pin(async move {
            if fencing_token != self.cfg.fencing_token {
                return Err(PersistenceError::StaleFence {
                    expected: self.cfg.fencing_token,
                    found: fencing_token,
                });
            }
            if snapshot.deployment_digest != self.cfg.deployment_digest {
                return Err(PersistenceError::DeploymentDigestMismatch);
            }
            let bytes = postcard::to_stdvec(snapshot)
                .map_err(|e| PersistenceError::Codec(e.to_string()))?;
            let digest: [u8; 32] = Sha256::digest(&bytes).into();
            let name = format!("{}-{}.grxsnap", snapshot.through_sequence, hex(&digest));
            let final_path = self.cfg.root.join("snapshots").join(&name);
            atomic_write(&final_path, &bytes)?;
            let pointer = format!("{}\n{}\n", snapshot.through_sequence, name);
            atomic_write(&self.cfg.root.join("snapshot.current"), pointer.as_bytes())?;
            let mut state = self.state.lock().expect("local persistence lock poisoned");
            state.snapshot_sequence = Some(snapshot.through_sequence);
            Ok(digest)
        })
    }

    fn read_snapshot(&self) -> BoxFuture<'_, Option<RuntimeSnapshotV1>> {
        Box::pin(async move {
            let Some((_seq, name)) = read_snapshot_pointer(&self.cfg.root)? else {
                return Ok(None);
            };
            let path = self.cfg.root.join("snapshots").join(name);
            let bytes = std::fs::read(&path).map_err(|e| PersistenceError::io(&path, e))?;
            let snapshot = crate::decode_runtime_snapshot(&bytes)?;
            if snapshot.deployment_digest != self.cfg.deployment_digest {
                return Err(PersistenceError::DeploymentDigestMismatch);
            }
            Ok(Some(snapshot))
        })
    }

    fn put_bundle<'a>(&'a self, bundle: &'a DeploymentBundle) -> BoxFuture<'a, ()> {
        Box::pin(async move {
            // The configured digest is the store's identity. Further bundles
            // form its lineage and need only belong to the same deployment
            // and be internally consistent.
            if bundle.deployment_id != self.cfg.deployment_id || !bundle.verify_digest() {
                return Err(PersistenceError::DeploymentDigestMismatch);
            }
            let bytes =
                postcard::to_stdvec(bundle).map_err(|e| PersistenceError::Codec(e.to_string()))?;
            let path = self
                .cfg
                .root
                .join("bundles")
                .join(format!("{}.grxbundle", bundle.digest.hex()));
            atomic_write(&path, &bytes)
        })
    }

    fn read_bundle(&self) -> BoxFuture<'_, Option<DeploymentBundle>> {
        self.read_bundle_by_digest(self.cfg.deployment_digest)
    }

    fn read_bundle_by_digest(
        &self,
        digest: DeploymentDigest,
    ) -> BoxFuture<'_, Option<DeploymentBundle>> {
        Box::pin(async move {
            let path = self
                .cfg
                .root
                .join("bundles")
                .join(format!("{}.grxbundle", digest.hex()));
            if !path.exists() {
                return Ok(None);
            }
            let bytes = std::fs::read(&path).map_err(|e| PersistenceError::io(&path, e))?;
            let bundle: DeploymentBundle =
                postcard::from_bytes(&bytes).map_err(|e| PersistenceError::Codec(e.to_string()))?;
            if bundle.digest != digest
                || bundle.deployment_id != self.cfg.deployment_id
                || !bundle.verify_digest()
            {
                return Err(PersistenceError::DeploymentDigestMismatch);
            }
            Ok(Some(bundle))
        })
    }

    fn bundle_digests(&self) -> BoxFuture<'_, Vec<DeploymentDigest>> {
        Box::pin(async move {
            let dir = self.cfg.root.join("bundles");
            let mut digests = Vec::new();
            for entry in std::fs::read_dir(&dir).map_err(|e| PersistenceError::io(&dir, e))? {
                let path = entry.map_err(|e| PersistenceError::io(&dir, e))?.path();
                if path.extension().is_some_and(|value| value == "grxbundle") {
                    if let Some(digest) = path
                        .file_stem()
                        .and_then(std::ffi::OsStr::to_str)
                        .and_then(parse_digest_hex)
                    {
                        digests.push(digest);
                    }
                }
            }
            Ok(digests)
        })
    }

    fn put_artifact<'a>(
        &'a self,
        metadata: &'a ArtifactMetadata,
        bytes: &'a [u8],
    ) -> BoxFuture<'a, ()> {
        Box::pin(async move {
            if bytes.len() as u64 > self.cfg.artifact_limit_bytes {
                return Err(PersistenceError::ArtifactTooLarge {
                    actual: bytes.len(),
                    cap: usize::try_from(self.cfg.artifact_limit_bytes).unwrap_or(usize::MAX),
                });
            }
            let digest: [u8; 32] = Sha256::digest(bytes).into();
            if digest != metadata.sha256 || metadata.size != bytes.len() as u64 {
                return Err(PersistenceError::ArtifactDigestMismatch);
            }
            let blob_path = self.cfg.root.join("artifacts").join(hex(&digest));
            if !blob_path.exists() {
                atomic_write(&blob_path, bytes)?;
            }
            let meta_path = self
                .cfg
                .root
                .join("artifacts")
                .join(format!("{}.meta", metadata.id));
            let encoded = postcard::to_stdvec(metadata)
                .map_err(|e| PersistenceError::Codec(e.to_string()))?;
            atomic_write(&meta_path, &encoded)?;
            let mut state = self.state.lock().expect("local persistence lock poisoned");
            state.artifact_count += 1;
            Ok(())
        })
    }

    fn read_artifact<'a>(&'a self, id: &'a ArtifactId) -> BoxFuture<'a, Option<Vec<u8>>> {
        Box::pin(async move {
            let meta_path = self.cfg.root.join("artifacts").join(format!("{id}.meta"));
            if !meta_path.exists() {
                return Ok(None);
            }
            let meta_bytes =
                std::fs::read(&meta_path).map_err(|e| PersistenceError::io(&meta_path, e))?;
            let metadata: ArtifactMetadata = postcard::from_bytes(&meta_bytes)
                .map_err(|e| PersistenceError::Codec(e.to_string()))?;
            let blob_path = self.cfg.root.join("artifacts").join(hex(&metadata.sha256));
            let bytes =
                std::fs::read(&blob_path).map_err(|e| PersistenceError::io(&blob_path, e))?;
            let digest: [u8; 32] = Sha256::digest(&bytes).into();
            if digest != metadata.sha256 {
                return Err(PersistenceError::ArtifactDigestMismatch);
            }
            Ok(Some(bytes))
        })
    }

    fn acquire_lease<'a>(
        &'a self,
        replica_id: &'a str,
        duration: Duration,
    ) -> BoxFuture<'a, LeaseGrant> {
        Box::pin(async move {
            let mut state = self.state.lock().expect("local persistence lock poisoned");
            let now = unix_ms();
            if let Some(current) = state.lease.as_ref() {
                if current.expires_at_unix_ms > now && current.replica_id != replica_id {
                    return Err(PersistenceError::LeaseNotOwned(replica_id.to_string()));
                }
            }
            let grant = LeaseGrant {
                deployment_id: self.cfg.deployment_id.clone(),
                replica_id: replica_id.to_string(),
                fencing_token: self.cfg.fencing_token,
                expires_at_unix_ms: now.saturating_add(duration_ms(duration)),
            };
            state.lease = Some(grant.clone());
            Ok(grant)
        })
    }

    fn renew_lease<'a>(
        &'a self,
        grant: &'a LeaseGrant,
        duration: Duration,
    ) -> BoxFuture<'a, LeaseGrant> {
        Box::pin(async move {
            let mut state = self.state.lock().expect("local persistence lock poisoned");
            let Some(current) = state.lease.as_ref() else {
                return Err(PersistenceError::LeaseNotOwned(grant.replica_id.clone()));
            };
            if current.replica_id != grant.replica_id
                || current.fencing_token != grant.fencing_token
            {
                return Err(PersistenceError::LeaseNotOwned(grant.replica_id.clone()));
            }
            let renewed = LeaseGrant {
                expires_at_unix_ms: unix_ms().saturating_add(duration_ms(duration)),
                ..grant.clone()
            };
            state.lease = Some(renewed.clone());
            Ok(renewed)
        })
    }

    fn release_lease<'a>(&'a self, grant: &'a LeaseGrant) -> BoxFuture<'a, ()> {
        Box::pin(async move {
            let mut state = self.state.lock().expect("local persistence lock poisoned");
            if state.lease.as_ref().is_some_and(|current| {
                current.replica_id == grant.replica_id
                    && current.fencing_token == grant.fencing_token
            }) {
                state.lease = None;
                Ok(())
            } else {
                Err(PersistenceError::LeaseNotOwned(grant.replica_id.clone()))
            }
        })
    }

    fn status(&self) -> BoxFuture<'_, PersistenceStatus> {
        Box::pin(async move {
            let state = self.state.lock().expect("local persistence lock poisoned");
            Ok(self.status_locked(&state))
        })
    }

    fn verify(&self) -> BoxFuture<'_, PersistenceStatus> {
        Box::pin(async move {
            // Every segment that can be found, archived ones included.
            read_segments(&self.cfg, 0)?;
            if let Some(snapshot) = self.read_snapshot().await? {
                if snapshot.deployment_digest != self.cfg.deployment_digest {
                    return Err(PersistenceError::DeploymentDigestMismatch);
                }
            }
            let state = self.state.lock().expect("local persistence lock poisoned");
            Ok(self.status_locked(&state))
        })
    }
}

/// A store opened for reading only.
///
/// Nothing is opened for writing, no lock is taken, nothing is created,
/// and a torn tail is left as it is: reading stops at the last whole
/// record. So a store can be read while a writer has it open, and reading
/// never changes a byte of it.
#[derive(Debug, Clone)]
pub struct StoreReader {
    cfg: LocalConfig,
}

/// A store's log as read by a [`StoreReader`]: whole records in order,
/// and the bytes they were read from.
#[derive(Debug, Clone, PartialEq)]
pub struct ReadLog {
    /// The sequence of the first record read. Nought when the log was
    /// read from its beginning. More when the segments before it are
    /// archived somewhere the reader was not told of, or were not asked
    /// for.
    pub first_sequence: u64,
    pub records: Vec<RuntimeRecordV1>,
    bytes: Vec<u8>,
    /// Where each record's frame ends in `bytes`.
    ends: Vec<usize>,
}

impl ReadLog {
    /// The log's first `records` records exactly as the segments hold
    /// them, one frame after another. Where one segment ends and the
    /// next begins is no part of it. `None` if the log has fewer, or was
    /// not read from its beginning.
    #[must_use]
    pub fn prefix_bytes(&self, records: usize) -> Option<&[u8]> {
        if self.first_sequence != 0 {
            return None;
        }
        match records {
            0 => Some(&[]),
            count => self.ends.get(count - 1).map(|end| &self.bytes[..*end]),
        }
    }

    /// The checksum of the record at this place among those read, as
    /// its frame holds it: the hash of the record's encoded bytes. It
    /// tells one record from another that has the same sequence in
    /// another telling of the log.
    #[must_use]
    pub fn record_checksum(&self, index: usize) -> Option<[u8; 32]> {
        let end = *self.ends.get(index)?;
        let start = match index {
            0 => 0,
            index => self.ends[index - 1],
        };
        let frame = &self.bytes[start..end];
        frame.get(62..HEADER_BYTES)?.try_into().ok()
    }

    /// The sequence the next record to be written will have, as far as
    /// this reading goes: one past the last record read.
    #[must_use]
    pub fn next_sequence(&self) -> u64 {
        self.first_sequence + self.records.len() as u64
    }
}

impl StoreReader {
    /// Find the store at `root`. Fails if there is none.
    pub fn open(root: impl Into<PathBuf>) -> crate::Result<Self> {
        let root = root.into();
        refuse_single_file_log(&root)?;
        Ok(Self {
            cfg: LocalConfig::discover(root)?,
        })
    }

    /// Say where archived segments of this store were taken to, if they
    /// are not all in the store's own `archive` directory. Both places
    /// are then read.
    #[must_use]
    pub fn with_archive(mut self, dir: impl Into<PathBuf>) -> Self {
        self.cfg.archive = Some(dir.into());
        self
    }

    #[must_use]
    pub fn root(&self) -> &Path {
        &self.cfg.root
    }

    #[must_use]
    pub fn deployment_id(&self) -> &DeploymentId {
        &self.cfg.deployment_id
    }

    /// The store's identity: the digest of its first bundle.
    #[must_use]
    pub fn deployment_digest(&self) -> DeploymentDigest {
        self.cfg.deployment_digest
    }

    /// Every whole record that can be found, in order: from the archive,
    /// where that is, and from the live segments. A store with no
    /// segment has an empty log. A record that is whole but wrong, by
    /// checksum, digest or sequence, is an error; a last record that is
    /// cut short is not read.
    ///
    /// If the earliest segments are not to be found, what there is is
    /// read, and [`ReadLog::first_sequence`] says where it begins.
    pub fn read_log(&self) -> crate::Result<ReadLog> {
        read_segments(&self.cfg, 0)
    }

    /// The records from `sequence` on, reading only the segments that
    /// hold them. An error if any of them cannot be found.
    pub fn read_log_from(&self, sequence: u64) -> crate::Result<ReadLog> {
        let mut read = read_segments(&self.cfg, sequence)?;
        if read.first_sequence > sequence {
            return Err(PersistenceError::MissingRecords {
                from: sequence,
                before: read.first_sequence,
            });
        }
        if read.next_sequence() < sequence {
            return Err(PersistenceError::MissingRecords {
                from: read.next_sequence(),
                before: sequence,
            });
        }
        let skip = usize::try_from(sequence - read.first_sequence).unwrap_or(usize::MAX);
        let cut = match skip {
            0 => 0,
            count => read.ends[count - 1],
        };
        read.records.drain(..skip);
        read.ends.drain(..skip);
        for end in &mut read.ends {
            *end -= cut;
        }
        read.bytes.drain(..cut);
        read.first_sequence = sequence;
        Ok(read)
    }

    /// The segments of the log that can be found, oldest first: those in
    /// the archive, where that is, and the live ones.
    pub fn segments(&self) -> crate::Result<Vec<SegmentFile>> {
        list_segments(&self.cfg)
    }

    /// Read any bundle in the store's lineage by digest.
    pub fn read_bundle(&self, digest: DeploymentDigest) -> crate::Result<Option<DeploymentBundle>> {
        let path = self
            .cfg
            .root
            .join("bundles")
            .join(format!("{}.grxbundle", digest.hex()));
        let bytes = match std::fs::read(&path) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(PersistenceError::io(&path, error)),
        };
        let bundle: DeploymentBundle =
            postcard::from_bytes(&bytes).map_err(|e| PersistenceError::Codec(e.to_string()))?;
        if bundle.digest != digest
            || bundle.deployment_id != self.cfg.deployment_id
            || !bundle.verify_digest()
        {
            return Err(PersistenceError::DeploymentDigestMismatch);
        }
        Ok(Some(bundle))
    }

    /// Whether the store has a snapshot.
    pub fn has_snapshot(&self) -> crate::Result<bool> {
        Ok(read_snapshot_pointer(&self.cfg.root)?.is_some())
    }
}

/// The whole frames at the start of some bytes.
struct Walk {
    records: Vec<RuntimeRecordV1>,
    /// Where each record's frame ends.
    ends: Vec<usize>,
    /// The sequence the next frame would have.
    next_sequence: u64,
    /// How many of the bytes are whole frames. Less than their length
    /// if they end in a frame cut short.
    valid_len: usize,
}

/// Read frames from the start of `bytes` for as long as they are whole.
/// A frame that is whole but wrong is an error. One that is cut short
/// ends the walk.
fn walk_frames(
    bytes: &[u8],
    expected_digest: DeploymentDigest,
    expected_fencing_token: u64,
    first_sequence: u64,
) -> crate::Result<Walk> {
    let mut walk = Walk {
        records: Vec::new(),
        ends: Vec::new(),
        next_sequence: first_sequence,
        valid_len: 0,
    };
    while bytes.len() - walk.valid_len >= HEADER_BYTES {
        let offset = walk.valid_len;
        let header = decode_frame_header(
            &bytes[offset..offset + HEADER_BYTES],
            expected_digest,
            expected_fencing_token,
            walk.next_sequence,
        )?;
        let payload_start = offset + HEADER_BYTES;
        let Some(frame_end) = payload_start
            .checked_add(header.payload_len)
            .filter(|end| *end <= bytes.len())
        else {
            break;
        };
        walk.records.push(decode_frame_payload(
            &header,
            &bytes[payload_start..frame_end],
        )?);
        walk.ends.push(frame_end);
        walk.valid_len = frame_end;
        walk.next_sequence += 1;
    }
    Ok(walk)
}

/// The segment files in one directory, oldest first. A directory that is
/// not there holds none. Anything not named as a segment is passed over.
fn list_dir_segments(dir: &Path, archived: bool) -> crate::Result<Vec<SegmentFile>> {
    let entries = match std::fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(PersistenceError::io(dir, error)),
    };
    let mut segments = Vec::new();
    for entry in entries {
        let path = entry.map_err(|e| PersistenceError::io(dir, e))?.path();
        let named = path.extension().is_some_and(|ext| ext == SEGMENT_EXTENSION);
        let first_sequence = path
            .file_stem()
            .and_then(std::ffi::OsStr::to_str)
            .filter(|stem| stem.len() == 20 && stem.bytes().all(|byte| byte.is_ascii_digit()))
            .and_then(|stem| stem.parse::<u64>().ok());
        if let (true, Some(first_sequence)) = (named, first_sequence) {
            segments.push(SegmentFile {
                first_sequence,
                path,
                archived,
            });
        }
    }
    segments.sort_by_key(|segment| segment.first_sequence);
    Ok(segments)
}

/// Every segment of a store's log that can be found, oldest first: the
/// archived ones and the live ones.
///
/// Archived segments are looked for in the store's own archive
/// directory, which is where archiving puts them, and in the place the
/// store was told of, if it was told of one. A store whose host took its
/// archive away goes on archiving into its own directory, so it can
/// have segments in both. A segment found in more than one place is
/// taken once: from among the live ones first, and then from the
/// store's own archive.
fn list_segments(cfg: &LocalConfig) -> crate::Result<Vec<SegmentFile>> {
    let mut segments = list_dir_segments(&cfg.segments_dir(), false)?;
    let own = cfg.root.join(ARCHIVE_DIR);
    let mut places = vec![own.clone()];
    places.extend(cfg.archive.iter().filter(|told| **told != own).cloned());
    for place in places {
        for archived in list_dir_segments(&place, true)? {
            if !segments
                .iter()
                .any(|segment| segment.first_sequence == archived.first_sequence)
            {
                segments.push(archived);
            }
        }
    }
    segments.sort_by_key(|segment| segment.first_sequence);
    Ok(segments)
}

/// Read a store's log from the segment that holds `from_sequence`, or
/// from the earliest there is if that is later. Nothing is opened for
/// writing and nothing is changed.
///
/// A segment may be moved to the archive while this reads. It is then
/// not where the listing said, and the listing is taken again.
fn read_segments(cfg: &LocalConfig, from_sequence: u64) -> crate::Result<ReadLog> {
    refuse_single_file_log(&cfg.root)?;
    let mut moved_away = None;
    for _ in 0..4 {
        match read_listed_segments(cfg, from_sequence) {
            Ok(Ok(read)) => return Ok(read),
            Ok(Err(path)) => moved_away = Some(path),
            Err(error) => return Err(error),
        }
    }
    let path = moved_away.unwrap_or_else(|| cfg.segments_dir());
    Err(PersistenceError::io(
        &path,
        std::io::Error::new(
            std::io::ErrorKind::NotFound,
            "a segment kept moving while the log was read",
        ),
    ))
}

/// One attempt at [`read_segments`]. The inner error is a segment that
/// was listed and then was not there.
fn read_listed_segments(
    cfg: &LocalConfig,
    from_sequence: u64,
) -> crate::Result<std::result::Result<ReadLog, PathBuf>> {
    let segments = list_segments(cfg)?;
    let start = segments
        .iter()
        .rposition(|segment| segment.first_sequence <= from_sequence)
        .unwrap_or(0);
    let first_sequence = segments
        .get(start)
        .map_or(0, |segment| segment.first_sequence);
    let mut read = ReadLog {
        first_sequence,
        records: Vec::new(),
        bytes: Vec::new(),
        ends: Vec::new(),
    };
    let mut expected = first_sequence;
    for (index, segment) in segments.iter().enumerate().skip(start) {
        if segment.first_sequence != expected {
            return Err(PersistenceError::MissingRecords {
                from: expected,
                before: segment.first_sequence,
            });
        }
        let bytes = match std::fs::read(&segment.path) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                return Ok(Err(segment.path.clone()));
            }
            Err(error) => return Err(PersistenceError::io(&segment.path, error)),
        };
        let walk = walk_frames(&bytes, cfg.deployment_digest, cfg.fencing_token, expected)?;
        // Only the last segment is being written to, so only it may end
        // in a record cut short.
        if walk.valid_len < bytes.len() && index + 1 != segments.len() {
            return Err(PersistenceError::Codec(format!(
                "segment {} ends in a record cut short, and it is not the last segment",
                segment.path.display()
            )));
        }
        let base = read.bytes.len();
        read.bytes.extend_from_slice(&bytes[..walk.valid_len]);
        read.ends.extend(walk.ends.iter().map(|end| base + end));
        read.records.extend(walk.records);
        expected = walk.next_sequence;
    }
    Ok(Ok(read))
}

/// A store written before log format 8 keeps its whole log in one file.
/// This code does not read that: the store has to be migrated, by copy.
fn refuse_single_file_log(root: &Path) -> crate::Result<()> {
    let path = root.join(SINGLE_LOG_FILE);
    let mut file = match File::open(&path) {
        Ok(file) => file,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(PersistenceError::io(&path, error)),
    };
    let mut start = [0_u8; 10];
    let found = match file.read_exact(&mut start) {
        Ok(()) if start[..8] == MAGIC => u16::from_be_bytes([start[8], start[9]]),
        // An empty log, or one that is not a log. It was laid out the
        // old way, whatever it holds.
        _ => crate::FORMAT_VERSION - 1,
    };
    Err(PersistenceError::NeedsMigration {
        root: root.to_owned(),
        found,
        supported: crate::FORMAT_VERSION,
    })
}

fn sync_dir(dir: &Path) -> crate::Result<()> {
    let handle = File::open(dir).map_err(|e| PersistenceError::io(dir, e))?;
    handle.sync_all().map_err(|e| PersistenceError::io(dir, e))
}

/// Encode one local durable-log frame using the production checksum and size
/// rules. Exposed for offline tooling and decoder fuzz corpus construction.
pub fn encode_local_frame(
    digest: DeploymentDigest,
    fence: u64,
    sequence: u64,
    payload: &[u8],
) -> crate::Result<Vec<u8>> {
    if payload.len() > MAX_RECORD_BYTES {
        return Err(PersistenceError::RecordTooLarge {
            actual: payload.len(),
            cap: MAX_RECORD_BYTES,
        });
    }
    let checksum: [u8; 32] = Sha256::digest(payload).into();
    let mut out = Vec::with_capacity(HEADER_BYTES + payload.len());
    out.extend_from_slice(&MAGIC);
    out.extend_from_slice(&crate::FORMAT_VERSION.to_be_bytes());
    out.extend_from_slice(&digest.0);
    out.extend_from_slice(&fence.to_be_bytes());
    out.extend_from_slice(&sequence.to_be_bytes());
    let payload_len = u32::try_from(payload.len()).expect("record cap fits u32");
    out.extend_from_slice(&payload_len.to_be_bytes());
    out.extend_from_slice(&checksum);
    out.extend_from_slice(payload);
    Ok(out)
}

/// Write a file so that it is either wholly there or not there at all:
/// the bytes go to a file of another name beside it, which is synced and
/// then renamed into place.
pub fn write_file_atomically(path: &Path, bytes: &[u8]) -> crate::Result<()> {
    atomic_write(path, bytes)
}

fn atomic_write(path: &Path, bytes: &[u8]) -> crate::Result<()> {
    let tmp = path.with_extension(format!("tmp-{}", uuid::Uuid::now_v7()));
    let mut file = OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(&tmp)
        .map_err(|e| PersistenceError::io(&tmp, e))?;
    file.write_all(bytes)
        .map_err(|e| PersistenceError::io(&tmp, e))?;
    file.sync_all().map_err(|e| PersistenceError::io(&tmp, e))?;
    std::fs::rename(&tmp, path).map_err(|e| PersistenceError::io(path, e))?;
    if let Some(parent) = path.parent() {
        let dir = File::open(parent).map_err(|e| PersistenceError::io(parent, e))?;
        dir.sync_all()
            .map_err(|e| PersistenceError::io(parent, e))?;
    }
    Ok(())
}

fn read_snapshot_pointer(root: &Path) -> crate::Result<Option<(u64, String)>> {
    let path = root.join("snapshot.current");
    if !path.exists() {
        return Ok(None);
    }
    let text = std::fs::read_to_string(&path).map_err(|e| PersistenceError::io(&path, e))?;
    let mut lines = text.lines();
    let seq = lines
        .next()
        .ok_or_else(|| PersistenceError::SnapshotPointer("missing sequence".into()))?
        .parse::<u64>()
        .map_err(|_| PersistenceError::SnapshotPointer("invalid sequence".into()))?;
    let name = lines
        .next()
        .filter(|name| !name.contains('/') && !name.contains(".."))
        .ok_or_else(|| PersistenceError::SnapshotPointer("invalid snapshot name".into()))?;
    Ok(Some((seq, name.to_string())))
}

/// The digest in the header of a frame of the store's log, or `None` if
/// the log has no frame to be found. Every frame carries the same one.
fn first_frame_digest(root: &Path) -> crate::Result<Option<DeploymentDigest>> {
    refuse_single_file_log(root)?;
    let mut segments = list_dir_segments(&root.join(SEGMENTS_DIR), false)?;
    segments.extend(list_dir_segments(&root.join(ARCHIVE_DIR), true)?);
    for segment in segments {
        let mut file = match File::open(&segment.path) {
            Ok(file) => file,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
            Err(error) => return Err(PersistenceError::io(&segment.path, error)),
        };
        let mut header = [0_u8; 42];
        match file.read_exact(&mut header) {
            Ok(()) => {}
            Err(error) if error.kind() == std::io::ErrorKind::UnexpectedEof => continue,
            Err(error) => return Err(PersistenceError::io(&segment.path, error)),
        }
        if header[..8] != MAGIC {
            return Err(PersistenceError::InvalidMagic {
                sequence: segment.first_sequence,
            });
        }
        return Ok(Some(DeploymentDigest(
            header[10..42].try_into().expect("digest width"),
        )));
    }
    Ok(None)
}

fn parse_digest_hex(value: &str) -> Option<DeploymentDigest> {
    if value.len() != 64 || !value.is_ascii() {
        return None;
    }
    let mut out = [0_u8; 32];
    for (index, byte) in out.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&value[index * 2..index * 2 + 2], 16).ok()?;
    }
    Some(DeploymentDigest(out))
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold(
        String::with_capacity(bytes.len() * 2),
        |mut output, byte| {
            let _ = write!(output, "{byte:02x}");
            output
        },
    )
}

fn unix_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| u64::try_from(duration.as_millis()).unwrap_or(u64::MAX))
        .unwrap_or(0)
}

fn duration_ms(duration: Duration) -> u64 {
    u64::try_from(duration.as_millis()).unwrap_or(u64::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{AttemptId, RunId, RunStatus};

    fn test_config(root: &Path) -> LocalConfig {
        LocalConfig::new(
            root,
            DeploymentId::new(),
            DeploymentDigest::of(b"test-deployment"),
        )
    }

    /// The store's first segment, which in these tests is its only one.
    fn first_segment(root: &Path) -> PathBuf {
        root.join(SEGMENTS_DIR).join(segment_file_name(0))
    }

    fn record() -> RuntimeRecordV1 {
        RuntimeRecordV1::AttemptStarted {
            run_id: RunId::new(),
            attempt_id: AttemptId::new(),
            number: 1,
            started_at_ms: 7,
        }
    }

    #[tokio::test]
    async fn commit_reopen_and_replay() {
        let dir = tempfile::tempdir().unwrap();
        let cfg = test_config(dir.path());
        {
            let store = LocalPersistence::open(cfg.clone()).unwrap();
            let receipt = store.commit(1, &[record(), record()]).await.unwrap();
            assert_eq!(receipt.first_sequence, 0);
            assert_eq!(receipt.last_sequence, 1);
        }
        let store = LocalPersistence::open(cfg).unwrap();
        assert_eq!(store.replay(0).await.unwrap().len(), 2);
        assert_eq!(store.status().await.unwrap().head_sequence, Some(1));
    }

    #[tokio::test]
    async fn config_discovers_identity_from_verified_bundle() {
        let dir = tempfile::tempdir().unwrap();
        let deployment_id = DeploymentId::new();
        let bundle = DeploymentBundle::new(
            deployment_id.clone(),
            serde_json::json!({"format_version": 1}),
            b"deployment".to_vec(),
        );
        let cfg = LocalConfig::new(dir.path(), deployment_id.clone(), bundle.digest);
        {
            let store = LocalPersistence::open(cfg).unwrap();
            store.put_bundle(&bundle).await.unwrap();
        }

        let discovered = LocalConfig::discover(dir.path()).unwrap();
        assert_eq!(discovered.deployment_id, deployment_id);
        assert_eq!(discovered.deployment_digest, bundle.digest);
    }

    #[tokio::test]
    async fn store_keeps_a_lineage_of_bundles_and_still_discovers_its_identity() {
        let dir = tempfile::tempdir().unwrap();
        let deployment_id = DeploymentId::new();
        let first = DeploymentBundle::new(
            deployment_id.clone(),
            serde_json::json!({"version": 1}),
            b"first".to_vec(),
        );
        let second = DeploymentBundle::new(
            deployment_id.clone(),
            serde_json::json!({"version": 2}),
            b"second".to_vec(),
        );
        let cfg = LocalConfig::new(dir.path(), deployment_id.clone(), first.digest);
        {
            let store = LocalPersistence::open(cfg).unwrap();
            store.put_bundle(&first).await.unwrap();
            store.put_bundle(&second).await.unwrap();
            // The same content twice is one bundle, not two.
            store.put_bundle(&first).await.unwrap();

            assert_eq!(store.read_bundle().await.unwrap().unwrap(), first);
            assert_eq!(
                store
                    .read_bundle_by_digest(second.digest)
                    .await
                    .unwrap()
                    .unwrap(),
                second
            );
            assert!(store
                .read_bundle_by_digest(DeploymentDigest::of(b"absent"))
                .await
                .unwrap()
                .is_none());
            let mut digests = store.bundle_digests().await.unwrap();
            digests.sort_by_key(|digest| digest.0);
            let mut expected = vec![first.digest, second.digest];
            expected.sort_by_key(|digest| digest.0);
            assert_eq!(digests, expected);

            // With two bundles and no log, identity is ambiguous.
            assert!(matches!(
                LocalConfig::discover(dir.path()),
                Err(PersistenceError::Configuration(_))
            ));
            store.commit(1, &[record()]).await.unwrap();
        }
        // Once a frame exists, its header names the identity bundle.
        let discovered = LocalConfig::discover(dir.path()).unwrap();
        assert_eq!(discovered.deployment_id, deployment_id);
        assert_eq!(discovered.deployment_digest, first.digest);
    }

    #[tokio::test]
    async fn bundle_from_another_deployment_or_with_a_bad_digest_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        let cfg = test_config(dir.path());
        let deployment_id = cfg.deployment_id.clone();
        let store = LocalPersistence::open(cfg).unwrap();
        let foreign =
            DeploymentBundle::new(DeploymentId::new(), serde_json::json!({}), b"x".to_vec());
        assert!(matches!(
            store.put_bundle(&foreign).await,
            Err(PersistenceError::DeploymentDigestMismatch)
        ));
        let mut tampered =
            DeploymentBundle::new(deployment_id, serde_json::json!({}), b"x".to_vec());
        tampered.payload = b"y".to_vec();
        assert!(matches!(
            store.put_bundle(&tampered).await,
            Err(PersistenceError::DeploymentDigestMismatch)
        ));
    }

    #[tokio::test]
    async fn format_3_records_round_trip() {
        let dir = tempfile::tempdir().unwrap();
        let store = LocalPersistence::open(test_config(dir.path())).unwrap();
        let records = vec![
            RuntimeRecordV1::structure_changed(crate::StructureChange {
                version: 2,
                digest_before: DeploymentDigest::of(b"before"),
                digest_after: DeploymentDigest::of(b"after"),
                changeset: serde_json::json!([{"op": "add_node", "id": "reviewer"}]),
                inverse: serde_json::json!([{"op": "remove_node", "id": "reviewer"}]),
                author: "test".into(),
                reason: "round trip".into(),
                reverts: None,
                dead_lettered: vec![crate::MessageId::new()],
                committed_at_ms: 7,
                requested_by: crate::Party::Node("builder".into()),
                cause: Some(crate::ChangeCause {
                    request_id: crate::ChangeRequestId::new(),
                    run_id: crate::RunId::new(),
                    input_message_id: crate::MessageId::new(),
                }),
                charges: vec![crate::BudgetEntry {
                    account: crate::Party::Node("builder".into()),
                    delta: -3,
                    node: "reviewer".into(),
                    kind: crate::BudgetEntryKind::NodeCreated,
                }],
                edge_grounds: vec![crate::EdgeGround {
                    source: "reviewer".into(),
                    target: "shipper".into(),
                    kind: "handoff".into(),
                    end: crate::EdgeEnd::Target,
                    ground: crate::ConsentGround::Rule,
                }],
                outcome_message: None,
                replaced_state: vec![crate::ReplacedState {
                    node_id: "reviewer".into(),
                    state: serde_json::json!({"seen": 3, "notes": ["a", "b"]}),
                }],
            }),
            RuntimeRecordV1::MessageDeadLettered {
                message_id: crate::MessageId::new(),
                run_id: crate::RunId::new(),
                node_id: "reviewer".into(),
                reason: "handler failed".into(),
                resulting_status: crate::RunStatus::Failed,
                dead_lettered_at_ms: 8,
                cause: crate::DeadLetterCause::HandlerFailed,
                suspends_node: false,
            },
            RuntimeRecordV1::ChangeRefused {
                request_id: crate::ChangeRequestId::new(),
                node_id: "builder".into(),
                run_id: crate::RunId::new(),
                input_message_id: crate::MessageId::new(),
                kind: crate::RefusalKind::CannotPay,
                detail: "short by 2".into(),
                outcome_message: None,
                refused_at_ms: 9,
            },
            RuntimeRecordV1::RunStopped {
                run_id: crate::RunId::new(),
                cap: 20,
                steps: 20,
                dead_lettered: vec![crate::MessageId::new()],
                stopped_at_ms: 10,
            },
            RuntimeRecordV1::EffectCompleted {
                effect_id: crate::EffectId::new(),
                outcome: crate::EffectOutcome::Failed {
                    code: "adapter_error".into(),
                    message: "no".into(),
                },
                result_message: None,
                completed_at_ms: 11,
                counters: std::collections::BTreeMap::from([("tokens".to_owned(), 42_u64)]),
                source: crate::EffectSource::Called,
            },
        ];
        store.commit(1, &records).await.unwrap();
        assert_eq!(store.replay(0).await.unwrap(), records);
    }

    #[tokio::test]
    async fn torn_tail_is_repaired_on_open() {
        let dir = tempfile::tempdir().unwrap();
        let cfg = test_config(dir.path());
        {
            let store = LocalPersistence::open(cfg.clone()).unwrap();
            store.commit(1, &[record()]).await.unwrap();
        }
        let path = first_segment(dir.path());
        OpenOptions::new()
            .append(true)
            .open(&path)
            .unwrap()
            .write_all(b"GRX")
            .unwrap();
        let store = LocalPersistence::open(cfg).unwrap();
        assert_eq!(store.replay(0).await.unwrap().len(), 1);
    }

    #[tokio::test]
    async fn checksum_corruption_fails_closed() {
        let dir = tempfile::tempdir().unwrap();
        let cfg = test_config(dir.path());
        {
            let store = LocalPersistence::open(cfg.clone()).unwrap();
            store.commit(1, &[record()]).await.unwrap();
        }
        let path = first_segment(dir.path());
        let mut bytes = std::fs::read(&path).unwrap();
        *bytes.last_mut().unwrap() ^= 0xff;
        std::fs::write(&path, bytes).unwrap();
        assert!(matches!(
            LocalPersistence::open(cfg),
            Err(PersistenceError::ChecksumMismatch { .. })
        ));
    }

    #[tokio::test]
    async fn fencing_token_corruption_fails_closed() {
        let dir = tempfile::tempdir().unwrap();
        let cfg = test_config(dir.path());
        {
            let store = LocalPersistence::open(cfg.clone()).unwrap();
            store.commit(1, &[record()]).await.unwrap();
        }
        let path = first_segment(dir.path());
        let mut bytes = std::fs::read(&path).unwrap();
        bytes[49] = 2;
        std::fs::write(&path, bytes).unwrap();
        assert!(matches!(
            LocalPersistence::open(cfg),
            Err(PersistenceError::StaleFence {
                expected: 1,
                found: 2,
            })
        ));
    }

    #[tokio::test]
    async fn snapshot_round_trip() {
        let dir = tempfile::tempdir().unwrap();
        let cfg = test_config(dir.path());
        let store = LocalPersistence::open(cfg.clone()).unwrap();
        let snapshot = RuntimeSnapshotV1 {
            deployment_id: cfg.deployment_id,
            deployment_digest: cfg.deployment_digest,
            through_sequence: 0,
            graph: serde_json::json!({}),
            manifests: serde_json::json!({}),
            durable_state: vec![],
            inbox: vec![],
            postponed: vec![],
            supervision: serde_json::json!({}),
            timers: vec![],
            effects: vec![],
            artifacts: vec![],
            runs: serde_json::json!({"status": RunStatus::Running}),
        };
        store.write_snapshot(1, &snapshot).await.unwrap();
        assert_eq!(store.read_snapshot().await.unwrap(), Some(snapshot));
    }

    #[tokio::test]
    async fn artifact_is_content_verified() {
        let dir = tempfile::tempdir().unwrap();
        let cfg = test_config(dir.path());
        let store = LocalPersistence::open(cfg).unwrap();
        let bytes = b"evidence";
        let metadata = ArtifactMetadata {
            id: ArtifactId::new(),
            run_id: RunId::new(),
            logical_name: "evidence.txt".into(),
            media_type: "text/plain".into(),
            size: bytes.len() as u64,
            sha256: Sha256::digest(bytes).into(),
            created_at_ms: 1,
        };
        store.put_artifact(&metadata, bytes).await.unwrap();
        assert_eq!(
            store.read_artifact(&metadata.id).await.unwrap().unwrap(),
            bytes
        );
    }

    /// Every directory and every file under `root`, with each file's
    /// bytes: enough to tell whether anything at all was changed.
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

    async fn store_with_three_records(root: &Path) -> (DeploymentBundle, Vec<RuntimeRecordV1>) {
        let deployment_id = DeploymentId::new();
        let bundle = DeploymentBundle::new(
            deployment_id.clone(),
            serde_json::json!({"format_version": 1}),
            b"deployment".to_vec(),
        );
        let records = vec![record(), record(), record()];
        let store =
            LocalPersistence::open(LocalConfig::new(root, deployment_id, bundle.digest)).unwrap();
        store.put_bundle(&bundle).await.unwrap();
        store.commit(1, &records).await.unwrap();
        (bundle, records)
    }

    #[tokio::test]
    async fn reading_a_store_changes_nothing_and_stops_at_a_torn_tail() {
        let dir = tempfile::tempdir().unwrap();
        let (bundle, records) = store_with_three_records(dir.path()).await;

        // Leave the store as a crash might, and take away what a writer
        // would put back on opening it: a record cut short at the end of
        // the log, no lock file, no snapshot directory.
        let log_path = first_segment(dir.path());
        let whole = std::fs::read(&log_path).unwrap();
        let torn =
            encode_local_frame(bundle.digest, 1, 3, b"a record that was never finished").unwrap();
        let mut log = OpenOptions::new().append(true).open(&log_path).unwrap();
        log.write_all(&torn[..torn.len() - 5]).unwrap();
        drop(log);
        std::fs::remove_file(dir.path().join("writer.lock")).unwrap();
        std::fs::remove_dir(dir.path().join("snapshots")).unwrap();
        let before = everything_in(dir.path());

        let reader = StoreReader::open(dir.path()).unwrap();
        assert_eq!(reader.deployment_digest(), bundle.digest);
        let read = reader.read_log().unwrap();
        assert_eq!(read.records, records);
        assert_eq!(
            reader.read_bundle(bundle.digest).unwrap(),
            Some(bundle.clone())
        );
        assert_eq!(
            reader
                .read_bundle(DeploymentDigest::of(b"another"))
                .unwrap(),
            None
        );
        assert!(!reader.has_snapshot().unwrap());
        assert_eq!(
            everything_in(dir.path()),
            before,
            "reading changed the store"
        );

        // The first records, byte for byte as the file holds them.
        assert_eq!(read.prefix_bytes(3), Some(whole.as_slice()));
        assert_eq!(read.prefix_bytes(0), Some(&[][..]));
        let two = read.prefix_bytes(2).unwrap();
        assert!(whole.starts_with(two) && two.len() < whole.len());
        assert_eq!(read.prefix_bytes(4), None);

        // A writer opening the same store does change it: it cuts the
        // torn record off and puts the lock and the directory back.
        drop(LocalPersistence::open(LocalConfig::discover(dir.path()).unwrap()).unwrap());
        assert_ne!(everything_in(dir.path()), before);
        assert_eq!(std::fs::read(&log_path).unwrap(), whole);
    }

    #[tokio::test]
    async fn a_store_can_be_read_while_a_writer_has_it_open() {
        let dir = tempfile::tempdir().unwrap();
        let (_, mut records) = store_with_three_records(dir.path()).await;
        let writer = LocalPersistence::open(LocalConfig::discover(dir.path()).unwrap()).unwrap();
        // A second writer is locked out. A reader is not.
        assert!(matches!(
            LocalPersistence::open(LocalConfig::discover(dir.path()).unwrap()),
            Err(PersistenceError::Locked(_))
        ));
        let reader = StoreReader::open(dir.path()).unwrap();
        assert_eq!(reader.read_log().unwrap().records, records);

        let more = record();
        writer.commit(1, std::slice::from_ref(&more)).await.unwrap();
        records.push(more);
        assert_eq!(reader.read_log().unwrap().records, records);
        assert_eq!(writer.replay(0).await.unwrap(), records);
    }

    #[tokio::test]
    async fn a_whole_record_that_is_wrong_is_an_error_not_the_end_of_the_log() {
        let dir = tempfile::tempdir().unwrap();
        store_with_three_records(dir.path()).await;
        let log_path = first_segment(dir.path());
        let mut bytes = std::fs::read(&log_path).unwrap();
        // Spoil one byte of the second record's payload.
        let reader = StoreReader::open(dir.path()).unwrap();
        let second_ends = reader.read_log().unwrap().prefix_bytes(2).unwrap().len();
        bytes[second_ends - 1] ^= 0xff;
        std::fs::write(&log_path, &bytes).unwrap();
        assert!(matches!(
            reader.read_log(),
            Err(PersistenceError::ChecksumMismatch { sequence: 1 })
        ));
    }
    /// How many bytes one framed test record takes.
    fn frame_bytes() -> u64 {
        let payload = postcard::to_stdvec(&record()).unwrap();
        (HEADER_BYTES + payload.len()) as u64
    }

    /// A store whose segments each hold `per_segment` commits of one
    /// record, with `commits` made in all.
    async fn store_in_segments(
        root: &Path,
        per_segment: u64,
        commits: usize,
    ) -> (LocalPersistence, Vec<RuntimeRecordV1>) {
        let cfg = test_config(root).with_segment_target(per_segment * frame_bytes());
        let store = LocalPersistence::open(cfg).unwrap();
        let mut records = Vec::new();
        for _ in 0..commits {
            let next = record();
            store.commit(1, std::slice::from_ref(&next)).await.unwrap();
            records.push(next);
        }
        (store, records)
    }

    fn firsts(segments: &[SegmentFile]) -> Vec<(u64, bool)> {
        segments
            .iter()
            .map(|segment| (segment.first_sequence, segment.archived))
            .collect()
    }

    #[tokio::test]
    async fn the_log_is_laid_out_in_segments_named_by_their_first_record() {
        let dir = tempfile::tempdir().unwrap();
        // Three records to a segment, and seven written.
        let (store, records) = store_in_segments(dir.path(), 3, 7).await;
        assert_eq!(
            firsts(&store.segments().unwrap()),
            [(0, false), (3, false), (6, false)]
        );
        let names: Vec<String> = store
            .segments()
            .unwrap()
            .iter()
            .map(|segment| {
                segment
                    .path
                    .strip_prefix(dir.path())
                    .unwrap()
                    .to_string_lossy()
                    .into_owned()
            })
            .collect();
        assert_eq!(
            names,
            [
                "segments/00000000000000000000.grxlog",
                "segments/00000000000000000003.grxlog",
                "segments/00000000000000000006.grxlog"
            ]
        );
        // Read back, it is one log.
        assert_eq!(store.replay(0).await.unwrap(), records);
        assert_eq!(store.replay(5).await.unwrap(), records[5..]);
        assert_eq!(store.replay(7).await.unwrap(), Vec::new());
        let cfg = store.cfg.clone();
        drop(store);

        // Opened again, it goes on where it left off: the last segment
        // has room for two more.
        let store = LocalPersistence::open(cfg).unwrap();
        let receipt = store.commit(1, &[record(), record()]).await.unwrap();
        assert_eq!((receipt.first_sequence, receipt.last_sequence), (7, 8));
        assert_eq!(firsts(&store.segments().unwrap()).len(), 3);
        store.commit(1, &[record()]).await.unwrap();
        assert_eq!(
            firsts(&store.segments().unwrap()),
            [(0, false), (3, false), (6, false), (9, false)]
        );
        assert_eq!(store.status().await.unwrap().head_sequence, Some(9));
        assert_eq!(
            store.status().await.unwrap().durable_bytes,
            10 * frame_bytes()
        );
    }

    #[tokio::test]
    async fn one_commit_is_never_split_across_two_segments() {
        let dir = tempfile::tempdir().unwrap();
        let cfg = test_config(dir.path()).with_segment_target(2 * frame_bytes());
        let store = LocalPersistence::open(cfg).unwrap();
        // Five records in one commit go into one segment, though it is
        // then past its size. The next commit begins the next.
        store
            .commit(1, &[record(), record(), record(), record(), record()])
            .await
            .unwrap();
        assert_eq!(firsts(&store.segments().unwrap()), [(0, false)]);
        store.commit(1, &[record()]).await.unwrap();
        assert_eq!(firsts(&store.segments().unwrap()), [(0, false), (5, false)]);
        // A commit of nothing begins nothing.
        store.commit(1, &[record()]).await.unwrap();
        store.commit(1, &[]).await.unwrap();
        assert_eq!(firsts(&store.segments().unwrap()).len(), 2);
    }

    #[tokio::test]
    async fn a_reader_reads_across_segments_and_gives_the_first_records_as_one_run_of_bytes() {
        let dir = tempfile::tempdir().unwrap();
        let deployment_id = DeploymentId::new();
        let bundle =
            DeploymentBundle::new(deployment_id.clone(), serde_json::json!({}), b"x".to_vec());
        let cfg = LocalConfig::new(dir.path(), deployment_id, bundle.digest)
            .with_segment_target(2 * frame_bytes());
        let store = LocalPersistence::open(cfg).unwrap();
        store.put_bundle(&bundle).await.unwrap();
        let mut records = Vec::new();
        for _ in 0..5 {
            let next = record();
            store.commit(1, std::slice::from_ref(&next)).await.unwrap();
            records.push(next);
        }
        let reader = StoreReader::open(dir.path()).unwrap();
        let read = reader.read_log().unwrap();
        assert_eq!((read.first_sequence, read.next_sequence()), (0, 5));
        assert_eq!(read.records, records);
        // The first three records are the first segment whole and half
        // of the second: where a segment ends is no part of the bytes.
        let segments = reader.segments().unwrap();
        let mut expected = std::fs::read(&segments[0].path).unwrap();
        let second = std::fs::read(&segments[1].path).unwrap();
        expected.extend_from_slice(&second[..second.len() / 2]);
        assert_eq!(read.prefix_bytes(3), Some(expected.as_slice()));

        // From a later record on, only what is asked for is read.
        let tail = reader.read_log_from(3).unwrap();
        assert_eq!((tail.first_sequence, tail.next_sequence()), (3, 5));
        assert_eq!(tail.records, records[3..]);
        assert_eq!(tail.prefix_bytes(1), None, "it does not begin the log");
        let none = reader.read_log_from(5).unwrap();
        assert_eq!((none.first_sequence, none.records.len()), (5, 0));
        // Past the end of the log there is nothing to read from.
        assert!(matches!(
            reader.read_log_from(6),
            Err(PersistenceError::MissingRecords { from: 5, before: 6 })
        ));
    }

    #[tokio::test]
    async fn archived_segments_are_moved_not_deleted_and_the_store_goes_on() {
        let dir = tempfile::tempdir().unwrap();
        let (store, mut records) = store_in_segments(dir.path(), 2, 7).await;
        assert_eq!(firsts(&store.segments().unwrap()).len(), 4);
        // Records 0 to 4 may go. That is the first two segments whole;
        // the third holds record 5, and stays.
        let moved = store.archive_segments(5).unwrap();
        assert_eq!(firsts(&moved), [(0, true), (2, true)]);
        assert!(moved
            .iter()
            .all(|segment| segment.path.starts_with(dir.path().join("archive"))));
        assert_eq!(
            firsts(&store.segments().unwrap()),
            [(0, true), (2, true), (4, false), (6, false)]
        );
        // Asked again, there is nothing more to move. And the last
        // segment is never moved, whatever is asked.
        assert_eq!(store.archive_segments(5).unwrap(), Vec::new());
        assert_eq!(
            firsts(&store.archive_segments(u64::MAX).unwrap()),
            [(4, true)]
        );
        assert_eq!(
            firsts(&store.segments().unwrap()),
            [(0, true), (2, true), (4, true), (6, false)]
        );

        // With the archive where it was put, the whole log still reads.
        assert_eq!(store.replay(0).await.unwrap(), records);
        // A segment that is in both places, as a host that copies and
        // then deletes may leave one for a moment, is read once.
        std::fs::copy(
            dir.path().join(ARCHIVE_DIR).join(segment_file_name(4)),
            dir.path().join(SEGMENTS_DIR).join(segment_file_name(4)),
        )
        .unwrap();
        assert_eq!(
            firsts(&store.segments().unwrap()),
            [(0, true), (2, true), (4, false), (6, false)]
        );
        assert_eq!(store.replay(0).await.unwrap(), records);
        std::fs::remove_file(dir.path().join(SEGMENTS_DIR).join(segment_file_name(4))).unwrap();
        let more = record();
        store.commit(1, std::slice::from_ref(&more)).await.unwrap();
        records.push(more);
        let cfg = store.cfg.clone();
        drop(store);
        let store = LocalPersistence::open(cfg.clone()).unwrap();
        assert_eq!(store.replay(0).await.unwrap(), records);
        assert_eq!(store.status().await.unwrap().head_sequence, Some(7));
        drop(store);

        // The archive is moved away. The store still opens and appends,
        // and reads what it has: from record 6.
        let elsewhere = tempfile::tempdir().unwrap();
        let away = elsewhere.path().join("old-segments");
        std::fs::rename(dir.path().join("archive"), &away).unwrap();
        let store = LocalPersistence::open(cfg.clone()).unwrap();
        assert_eq!(store.replay(6).await.unwrap(), records[6..]);
        assert!(matches!(
            store.replay(0).await,
            Err(PersistenceError::MissingRecords { from: 0, before: 6 })
        ));
        let more = record();
        store.commit(1, std::slice::from_ref(&more)).await.unwrap();
        records.push(more);
        drop(store);

        // Told where the archive went, a writer and a reader both read
        // the whole log again.
        let told = cfg.with_archive(&away);
        let store = LocalPersistence::open(told.clone()).unwrap();
        assert_eq!(store.replay(0).await.unwrap(), records);
        store.verify().await.unwrap();

        // Archiving again puts segments in the store's own archive, not
        // in the place it was told of. The log is then in three places,
        // and all of it is found, each segment once.
        for _ in 0..4 {
            let more = record();
            store.commit(1, std::slice::from_ref(&more)).await.unwrap();
            records.push(more);
        }
        let moved = store.archive_segments(10).unwrap();
        assert_eq!(firsts(&moved), [(6, true), (8, true)]);
        assert!(moved
            .iter()
            .all(|segment| segment.path.starts_with(dir.path().join("archive"))));
        assert_eq!(
            firsts(&store.segments().unwrap()),
            [
                (0, true),
                (2, true),
                (4, true),
                (6, true),
                (8, true),
                (10, false),
                (12, false)
            ]
        );
        assert_eq!(store.replay(0).await.unwrap(), records);
        // A segment the host copied to the other place and has not yet
        // taken out of the store is in both, and is read once.
        std::fs::copy(&moved[0].path, away.join(segment_file_name(6))).unwrap();
        assert_eq!(store.segments().unwrap().len(), 7);
        assert_eq!(store.replay(0).await.unwrap(), records);
        // A writer not told finds what the store itself holds.
        let untold = LocalConfig {
            archive: None,
            ..told.clone()
        };
        assert_eq!(
            firsts(&list_segments(&untold).unwrap()),
            [(6, true), (8, true), (10, false), (12, false)]
        );
        drop(store);
        // A writer cannot open a store that has archived segments, in
        // either place, and no live one.
        std::fs::remove_dir_all(dir.path().join(SEGMENTS_DIR)).unwrap();
        std::fs::remove_dir_all(dir.path().join(ARCHIVE_DIR)).unwrap();
        assert!(matches!(
            LocalPersistence::open(told),
            Err(PersistenceError::Configuration(detail)) if detail.contains("no live one")
        ));
    }

    #[tokio::test]
    async fn a_reader_says_where_the_log_it_could_find_begins() {
        let dir = tempfile::tempdir().unwrap();
        let deployment_id = DeploymentId::new();
        let bundle =
            DeploymentBundle::new(deployment_id.clone(), serde_json::json!({}), b"x".to_vec());
        let cfg = LocalConfig::new(dir.path(), deployment_id, bundle.digest)
            .with_segment_target(2 * frame_bytes());
        let store = LocalPersistence::open(cfg).unwrap();
        store.put_bundle(&bundle).await.unwrap();
        let mut records = Vec::new();
        for _ in 0..6 {
            let next = record();
            store.commit(1, std::slice::from_ref(&next)).await.unwrap();
            records.push(next);
        }
        store.archive_segments(4).unwrap();
        drop(store);
        let elsewhere = tempfile::tempdir().unwrap();
        let away = elsewhere.path().join("archive");
        std::fs::rename(dir.path().join("archive"), &away).unwrap();

        // Not told of the archive, a reader reads from the first record
        // it can find and says which that is.
        let reader = StoreReader::open(dir.path()).unwrap();
        let read = reader.read_log().unwrap();
        assert_eq!(read.first_sequence, 4);
        assert_eq!(read.records, records[4..]);
        assert_eq!(read.prefix_bytes(0), None);
        assert!(matches!(
            reader.read_log_from(1),
            Err(PersistenceError::MissingRecords { from: 1, before: 4 })
        ));
        // Told of it, it reads everything.
        let reader = reader.with_archive(&away);
        let read = reader.read_log().unwrap();
        assert_eq!((read.first_sequence, read.records.len()), (0, 6));
        assert_eq!(read.records, records);
        assert_eq!(reader.read_log_from(1).unwrap().records, records[1..]);

        // A segment missing from the middle is a hole in the log, and
        // is said to be one.
        std::fs::remove_file(away.join(segment_file_name(2))).unwrap();
        assert!(matches!(
            reader.read_log(),
            Err(PersistenceError::MissingRecords { from: 2, before: 4 })
        ));
        // What is after the hole can still be read.
        assert_eq!(reader.read_log_from(4).unwrap().records, records[4..]);
    }

    #[tokio::test]
    async fn only_the_last_segment_may_end_in_a_record_cut_short() {
        let dir = tempfile::tempdir().unwrap();
        let (store, records) = store_in_segments(dir.path(), 2, 5).await;
        let cfg = store.cfg.clone();
        let segments = store.segments().unwrap();
        drop(store);
        let tear = |path: &Path| {
            OpenOptions::new()
                .append(true)
                .open(path)
                .unwrap()
                .write_all(b"GRXLOG01 and then")
                .unwrap();
        };
        // The last: cut off on opening, and nothing is lost.
        tear(&segments[2].path);
        let store = LocalPersistence::open(cfg.clone()).unwrap();
        assert_eq!(store.replay(0).await.unwrap(), records);
        drop(store);
        // One that is not the last: the log cannot be trusted. A reading
        // says so, and takes nothing after the torn record for the log.
        let store = LocalPersistence::open(cfg.clone()).unwrap();
        tear(&segments[0].path);
        assert!(matches!(
            store.replay(0).await,
            Err(PersistenceError::Codec(detail)) if detail.contains("not the last segment")
        ));
        // What comes after that segment can still be read.
        assert_eq!(store.replay(2).await.unwrap(), records[2..]);
        drop(store);
        // And a writer will not open it.
        assert!(matches!(
            LocalPersistence::open(cfg),
            Err(PersistenceError::Codec(detail)) if detail.contains("not the last segment")
        ));
    }

    #[tokio::test]
    async fn a_store_in_the_old_layout_is_refused_and_told_to_migrate() {
        let dir = tempfile::tempdir().unwrap();
        let deployment_id = DeploymentId::new();
        let bundle =
            DeploymentBundle::new(deployment_id.clone(), serde_json::json!({}), b"x".to_vec());
        std::fs::create_dir_all(dir.path().join("bundles")).unwrap();
        std::fs::write(
            dir.path()
                .join("bundles")
                .join(format!("{}.grxbundle", bundle.digest.hex())),
            postcard::to_stdvec(&bundle).unwrap(),
        )
        .unwrap();
        // One log file, whose first frame says format 7.
        let mut frame = encode_local_frame(bundle.digest, 1, 0, b"anything").unwrap();
        frame[8..10].copy_from_slice(&7_u16.to_be_bytes());
        std::fs::write(dir.path().join(SINGLE_LOG_FILE), &frame).unwrap();
        let before = everything_in(dir.path());

        let refused = |error: PersistenceError| {
            assert!(
                matches!(
                    &error,
                    PersistenceError::NeedsMigration { found: 7, supported, .. }
                        if *supported == crate::FORMAT_VERSION
                ),
                "{error}"
            );
            assert!(error.to_string().contains("migrate it by copy"));
        };
        refused(StoreReader::open(dir.path()).unwrap_err());
        refused(LocalConfig::discover(dir.path()).map(|_| ()).unwrap_err());
        // A reader changed nothing. A writer is refused too, having
        // made only the directories and the lock file it always makes.
        assert_eq!(everything_in(dir.path()), before);
        let cfg = LocalConfig::new(dir.path(), deployment_id, bundle.digest);
        refused(LocalPersistence::open(cfg).map(|_| ()).unwrap_err());
        assert!(!dir.path().join(SEGMENTS_DIR).exists());
        assert_eq!(
            std::fs::read(dir.path().join(SINGLE_LOG_FILE)).unwrap(),
            frame
        );
    }
}
