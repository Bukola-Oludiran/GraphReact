//! Snapshots: the kernel's whole model at a place in the log, in a file
//! beside the log.
//!
//! A snapshot is taken by reading. Whoever takes one holds no lock and
//! opens nothing of the store for writing: the log is read through a
//! [`StoreReader`], folded, and the result written as one new file under
//! the store's `snapshots` directory. The file is written under another
//! name, synced and renamed, so it is whole or not there. Nothing else in
//! the store is touched. A kernel may be running on the store meanwhile,
//! and is not held up.
//!
//! Start-up loads the newest snapshot that can be used and applies the
//! records after it. A snapshot can be used if its file is whole, by its
//! checksum; it is of this store; this code reads it; the log still holds
//! the record it was taken after, and that record is the same one; and
//! every record after it can be found. A snapshot that cannot be used is
//! passed over for the next newest, and with none the log is read from
//! its beginning.
//!
//! This is a file kind of the kernel's own. The old runtime's snapshot,
//! with its pointer file, is another thing, and the kernel still refuses
//! a store that has one of those.

use std::path::{Path, PathBuf};

use graphreact_persistence::{
    write_file_atomically, DeploymentDigest, PersistenceError, StoreReader, FORMAT_VERSION,
};
use sha2::{Digest, Sha256};

use crate::kernel::{genesis_of, KernelError};
use crate::model::Model;
use crate::structure::Structure;

/// The version of the snapshot file itself: its header, and how the
/// model is laid out inside it. A snapshot of a version this code has no
/// way to read is passed over, not read.
///
/// The rule from version 1 on, as for the log's format: a change to
/// this version ships with a converter from the version before, so that
/// a snapshot of that version is converted and used, not passed over. A
/// store whose archive has been taken away has nothing else to start
/// from. The converter is tested on the stored sample of a store, which
/// holds a snapshot of the version before: a kernel must still start on
/// a copy of the sample from that snapshot. See `tests/sample_store.rs`.
pub const SNAPSHOT_VERSION: u16 = 1;

const MAGIC: [u8; 8] = *b"GRXKSNP1";
/// Magic, snapshot version, log format, the store's digest, position,
/// the checksum of the last record folded, payload length, and a
/// checksum of everything else in the file: all of the header before it,
/// and the model.
const HEADER_BYTES: usize = 8 + 2 + 2 + 32 + 8 + 32 + 8 + 32;
/// Where the file's checksum begins in the header.
const CHECKSUM_AT: usize = HEADER_BYTES - 32;

/// The checksum of a snapshot file: of its header up to the checksum,
/// and of the model. A byte changed anywhere in the file changes it.
fn checksum_of(header: &[u8], payload: &[u8]) -> [u8; 32] {
    let mut hasher = Sha256::new();
    hasher.update(&header[..CHECKSUM_AT]);
    hasher.update(payload);
    hasher.finalize().into()
}
const SNAPSHOT_DIR: &str = "snapshots";
const EXTENSION: &str = "grxksnap";

/// Where a store is, and where archived segments of it were taken to if
/// they are not all in the store's own `archive` directory. Both places
/// are read: a store whose host took its archive away goes on archiving
/// into its own directory.
///
/// Anything that names a path names a store whose archive is where
/// archiving put it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StorePlace {
    pub root: PathBuf,
    pub archive: Option<PathBuf>,
}

impl StorePlace {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self {
            root: root.into(),
            archive: None,
        }
    }

    /// Say where archived segments of the store were taken to, if the
    /// host moved them away from the store.
    #[must_use]
    pub fn with_archive(mut self, dir: impl Into<PathBuf>) -> Self {
        self.archive = Some(dir.into());
        self
    }

    /// A reader on the store. It opens nothing for writing.
    pub(crate) fn reader(&self) -> Result<StoreReader, PersistenceError> {
        let reader = StoreReader::open(&self.root)?;
        Ok(match &self.archive {
            Some(archive) => reader.with_archive(archive),
            None => reader,
        })
    }
}

impl<P: AsRef<Path>> From<P> for StorePlace {
    fn from(root: P) -> Self {
        Self::new(root.as_ref())
    }
}

/// One snapshot file in a store.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SnapshotFile {
    /// How many records it holds: the sequence of the first record after
    /// it.
    pub position: u64,
    pub path: PathBuf,
}

/// What taking a snapshot did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SnapshotInfo {
    /// How many records the snapshot holds.
    pub position: u64,
    pub path: PathBuf,
    /// The size of the file.
    pub file_bytes: u64,
    /// The size of the model inside it.
    pub model_bytes: u64,
    /// The snapshot the reading began from, if it did not begin from the
    /// first record.
    pub began_from: Option<u64>,
    /// How many records were read and applied to get here.
    pub records_applied: u64,
}

/// A model read from a store, and how it was come by.
#[derive(Debug)]
pub struct Loaded {
    pub model: Model,
    /// How many records the model holds: the sequence the next will have.
    pub position: u64,
    /// The snapshot it began from, by position. `None` if the log was
    /// read from its beginning.
    pub began_from: Option<u64>,
    /// How many records were applied after that.
    pub records_applied: u64,
    /// Snapshots that could not be used, newest first, each with why.
    pub passed_over: Vec<(u64, String)>,
    /// The checksum of the last record the model holds. Noughts if it
    /// holds none.
    last_record: [u8; 32],
}

fn snapshot_name(position: u64) -> String {
    format!("kernel-{position:020}.{EXTENSION}")
}

/// The kernel's snapshots in a store, oldest first. A store with no
/// snapshot directory has none. Files of any other name are passed over:
/// the old runtime's snapshots, and files a writer was cut off in the
/// middle of.
pub fn list_snapshots(root: &Path) -> Result<Vec<SnapshotFile>, KernelError> {
    let dir = root.join(SNAPSHOT_DIR);
    let entries = match std::fs::read_dir(&dir) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => {
            return Err(PersistenceError::Io {
                path: dir,
                source: error,
            }
            .into())
        }
    };
    let mut found = Vec::new();
    for entry in entries {
        let path = entry
            .map_err(|source| PersistenceError::Io {
                path: dir.clone(),
                source,
            })?
            .path();
        let position = path
            .file_name()
            .and_then(std::ffi::OsStr::to_str)
            .and_then(|name| name.strip_prefix("kernel-"))
            .and_then(|name| name.strip_suffix(&format!(".{EXTENSION}")))
            .filter(|digits| digits.len() == 20 && digits.bytes().all(|byte| byte.is_ascii_digit()))
            .and_then(|digits| digits.parse::<u64>().ok());
        if let Some(position) = position {
            found.push(SnapshotFile { position, path });
        }
    }
    found.sort_by_key(|snapshot| snapshot.position);
    Ok(found)
}

/// The bytes of a snapshot file: the header, and the model.
fn frame(
    digest: DeploymentDigest,
    position: u64,
    last_record: [u8; 32],
    payload: &[u8],
) -> Vec<u8> {
    let mut out = Vec::with_capacity(HEADER_BYTES + payload.len());
    out.extend_from_slice(&MAGIC);
    out.extend_from_slice(&SNAPSHOT_VERSION.to_be_bytes());
    out.extend_from_slice(&FORMAT_VERSION.to_be_bytes());
    out.extend_from_slice(&digest.0);
    out.extend_from_slice(&position.to_be_bytes());
    out.extend_from_slice(&last_record);
    out.extend_from_slice(&(payload.len() as u64).to_be_bytes());
    let checksum = checksum_of(&out, payload);
    out.extend_from_slice(&checksum);
    out.extend_from_slice(payload);
    out
}

/// What a snapshot file holds, once it has been read and checked.
struct Read {
    position: u64,
    last_record: [u8; 32],
    model: Model,
}

/// Read a snapshot file and check it. Whatever is wrong with it, the
/// answer says what, and nothing here panics on a file cut short at any
/// length.
fn read_file(bytes: &[u8], digest: DeploymentDigest, named: u64) -> Result<Read, String> {
    if bytes.len() < HEADER_BYTES {
        return Err(format!(
            "the file is {} bytes, shorter than a snapshot's header",
            bytes.len()
        ));
    }
    let (header, payload) = bytes.split_at(HEADER_BYTES);
    if header[..8] != MAGIC {
        return Err("the file does not begin as a snapshot does".to_owned());
    }
    let word = |at: usize| u16::from_be_bytes([header[at], header[at + 1]]);
    let long = |at: usize| u64::from_be_bytes(header[at..at + 8].try_into().expect("eight bytes"));
    let version = word(8);
    if version != SNAPSHOT_VERSION {
        return Err(format!(
            "it is a snapshot of version {version}, and this code reads version {SNAPSHOT_VERSION}"
        ));
    }
    let format = word(10);
    if format != FORMAT_VERSION {
        return Err(format!(
            "it was taken of a log in format {format}, and this code reads format {FORMAT_VERSION}"
        ));
    }
    if header[12..44] != digest.0 {
        return Err("it is a snapshot of another store".to_owned());
    }
    let position = long(44);
    if position != named {
        return Err(format!(
            "its name says it holds {named} records and its header says {position}"
        ));
    }
    let last_record: [u8; 32] = header[52..84].try_into().expect("checksum width");
    let length = long(84);
    if payload.len() as u64 != length {
        return Err(format!(
            "the model in it is {} bytes where its header says {length}: the file is cut short",
            payload.len()
        ));
    }
    if header[CHECKSUM_AT..] != checksum_of(header, payload) {
        return Err("its checksum does not match what it holds".to_owned());
    }
    let model = Model::decode(payload)
        .map_err(|error| format!("the model in it cannot be read: {error}"))?;
    Ok(Read {
        position,
        last_record,
        model,
    })
}

/// Why a snapshot cannot be used to start from, or the model it gives
/// with the records after it applied.
fn load_from(
    reader: &StoreReader,
    snapshot: &SnapshotFile,
) -> Result<Result<Loaded, String>, KernelError> {
    let bytes = match std::fs::read(&snapshot.path) {
        Ok(bytes) => bytes,
        Err(error) => return Ok(Err(format!("the file cannot be read: {error}"))),
    };
    let read = match read_file(&bytes, reader.deployment_digest(), snapshot.position) {
        Ok(read) => read,
        Err(why) => return Ok(Err(why)),
    };
    // The record the snapshot was taken after has to be in the log still,
    // and be the same record: a log that lost its end in a crash and was
    // written on from there has other records at the same places.
    let from = read.position.saturating_sub(1);
    let log = match reader.read_log_from(from) {
        Ok(log) => log,
        // The log ends before the record it was taken after: the
        // snapshot read records that the disk then lost.
        Err(PersistenceError::MissingRecords { from, before }) if before < read.position => {
            return Ok(Err(format!(
                "the log holds {from} records now, and it was taken after record {before}"
            )));
        }
        Err(PersistenceError::MissingRecords { from, before }) => {
            return Ok(Err(format!(
                "records {from} up to {before} of the log, which come after it, cannot be found"
            )));
        }
        Err(error) => return Err(error.into()),
    };
    let skip = usize::from(read.position > 0);
    if read.position > 0 && log.record_checksum(0) != Some(read.last_record) {
        return Ok(Err(format!(
            "record {from} of the log is not the record it was taken after"
        )));
    }
    let mut model = read.model;
    for record in &log.records[skip..] {
        model.apply(record)?;
    }
    let applied = log.records.len() - skip;
    let last_record = log
        .record_checksum(log.records.len().wrapping_sub(1))
        .unwrap_or(read.last_record);
    Ok(Ok(Loaded {
        model,
        position: log.next_sequence(),
        began_from: Some(read.position),
        records_applied: applied as u64,
        passed_over: Vec::new(),
        last_record,
    }))
}

/// Read a store into a model: from the newest snapshot that can be used
/// and the records after it, or from the first record if there is none.
/// Nothing is written.
pub fn load(reader: &StoreReader) -> Result<Loaded, KernelError> {
    if reader.has_snapshot()? {
        return Err(KernelError::SnapshotUnsupported);
    }
    let mut passed_over = Vec::new();
    for snapshot in list_snapshots(reader.root())?.iter().rev() {
        match load_from(reader, snapshot)? {
            Ok(mut loaded) => {
                loaded.passed_over = passed_over;
                check_lineage(reader, &loaded.model)?;
                return Ok(loaded);
            }
            Err(why) => passed_over.push((snapshot.position, why)),
        }
    }
    let log = reader.read_log()?;
    if log.first_sequence != 0 {
        return Err(KernelError::LogIncomplete {
            first_available: log.first_sequence,
            passed_over,
        });
    }
    let mut model = Model::genesis(genesis_of(reader)?);
    for record in &log.records {
        model.apply(record)?;
    }
    check_lineage(reader, &model)?;
    Ok(Loaded {
        position: log.next_sequence(),
        began_from: None,
        records_applied: log.records.len() as u64,
        passed_over,
        last_record: log
            .record_checksum(log.records.len().wrapping_sub(1))
            .unwrap_or([0; 32]),
        model,
    })
}

/// The store must hold the structure its log arrives at.
fn check_lineage(reader: &StoreReader, model: &Model) -> Result<(), KernelError> {
    let stored = reader
        .read_bundle(model.digest())?
        .map(|bundle| Structure::from_bundle(&bundle))
        .transpose()?;
    if stored.as_ref() != Some(&**model.structure()) {
        return Err(KernelError::LineageBroken {
            version: model.version(),
        });
    }
    Ok(())
}

/// Take a snapshot of a store: read its log, and write the state it
/// comes to as one new file under the store's `snapshots` directory.
///
/// This takes no lock and writes nothing but that file, so it can be
/// done while a kernel runs on the store, by the same process or another,
/// and does not hold the kernel up. The snapshot is of the log as far as
/// it had been written when it was read.
///
/// The file is written under another name, synced and renamed into
/// place, so a snapshot is whole or it is not there. One that is cut off
/// leaves a file of another name behind, which nothing reads.
pub fn write_snapshot(store: impl Into<StorePlace>) -> Result<SnapshotInfo, KernelError> {
    let place: StorePlace = store.into();
    let reader = place.reader()?;
    let loaded = load(&reader)?;
    let payload = loaded.model.encode().map_err(KernelError::Snapshot)?;
    let bytes = frame(
        reader.deployment_digest(),
        loaded.position,
        loaded.last_record,
        &payload,
    );
    // A store has this directory from the first time a writer opens it.
    // One that was only ever copied may not.
    let dir = place.root.join(SNAPSHOT_DIR);
    std::fs::create_dir_all(&dir).map_err(|source| PersistenceError::Io {
        path: dir.clone(),
        source,
    })?;
    let path = dir.join(snapshot_name(loaded.position));
    write_file_atomically(&path, &bytes)?;
    Ok(SnapshotInfo {
        position: loaded.position,
        path,
        file_bytes: bytes.len() as u64,
        model_bytes: payload.len() as u64,
        began_from: loaded.began_from,
        records_applied: loaded.records_applied,
    })
}

/// The newest snapshot of a store that reads back whole and is of this
/// store, with the snapshots newer than it that do not. Used to decide
/// what may be archived: nothing a snapshot that cannot be read stands
/// in for.
pub(crate) fn newest_that_reads_back(
    reader: &StoreReader,
) -> Result<(Option<u64>, Vec<(u64, String)>), KernelError> {
    let mut passed_over = Vec::new();
    for snapshot in list_snapshots(reader.root())?.iter().rev() {
        match load_from(reader, snapshot)? {
            Ok(_) => return Ok((Some(snapshot.position), passed_over)),
            Err(why) => passed_over.push((snapshot.position, why)),
        }
    }
    Ok((None, passed_over))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::structure::fixtures::pipeline;

    #[test]
    fn a_snapshot_file_cut_short_at_any_length_or_spoiled_anywhere_is_refused_with_a_reason() {
        let digest = DeploymentDigest::of(b"store");
        let model = Model::genesis(pipeline());
        let payload = model.encode().unwrap();
        let whole = frame(digest, 7, [9; 32], &payload);
        let read = read_file(&whole, digest, 7).unwrap();
        assert_eq!((read.position, read.last_record), (7, [9; 32]));
        assert_eq!(read.model, model);

        // Cut short at every length, the header included.
        for length in 0..whole.len() {
            let why = read_file(&whole[..length], digest, 7).err();
            assert!(why.is_some(), "a file of {length} bytes was read");
        }
        // One byte spoiled, at every place.
        for at in 0..whole.len() {
            let mut spoiled = whole.clone();
            spoiled[at] ^= 0x01;
            assert!(
                read_file(&spoiled, digest, 7).is_err(),
                "a file spoiled at byte {at} was read"
            );
        }
        // Bytes added at the end.
        let mut longer = whole.clone();
        longer.push(0);
        assert!(read_file(&longer, digest, 7).is_err());

        // Of another store, or under a name that says another position.
        let other = read_file(&whole, DeploymentDigest::of(b"other"), 7)
            .err()
            .unwrap();
        assert!(other.contains("another store"), "{other}");
        let misnamed = read_file(&whole, digest, 8).err().unwrap();
        assert!(misnamed.contains("its name says"), "{misnamed}");
    }

    /// A snapshot file with some of its header written over, and its
    /// checksum made again: a whole file that says something else.
    fn resealed(mut file: Vec<u8>, at: usize, bytes: &[u8]) -> Vec<u8> {
        file[at..at + bytes.len()].copy_from_slice(bytes);
        let (header, payload) = file.split_at(HEADER_BYTES);
        let checksum = checksum_of(header, payload);
        file[CHECKSUM_AT..HEADER_BYTES].copy_from_slice(&checksum);
        file
    }

    #[test]
    fn a_whole_snapshot_of_another_version_or_log_format_is_refused_and_the_reason_says_which() {
        let digest = DeploymentDigest::of(b"store");
        let payload = Model::genesis(pipeline()).encode().unwrap();
        let whole = frame(digest, 7, [9; 32], &payload);
        // Resealing changes nothing by itself.
        assert!(read_file(&resealed(whole.clone(), 8, &[]), digest, 7).is_ok());

        // A snapshot some later code wrote, whole by its checksum. What
        // is in it may be laid out any way, so it is not read.
        let newer = resealed(whole.clone(), 8, &(SNAPSHOT_VERSION + 1).to_be_bytes());
        let why = read_file(&newer, digest, 7).err().unwrap();
        assert_eq!(
            why,
            format!(
                "it is a snapshot of version {}, and this code reads version {SNAPSHOT_VERSION}",
                SNAPSHOT_VERSION + 1
            )
        );
        // A snapshot taken of the log in the format before this one. A
        // store migrated by copy carries its old snapshots with it, and
        // they are passed over.
        let older = resealed(whole, 10, &(FORMAT_VERSION - 1).to_be_bytes());
        let why = read_file(&older, digest, 7).err().unwrap();
        assert_eq!(
            why,
            format!(
                "it was taken of a log in format {}, and this code reads format {FORMAT_VERSION}",
                FORMAT_VERSION - 1
            )
        );
    }

    #[test]
    fn only_files_named_as_the_kernel_names_its_snapshots_are_listed() {
        let dir = tempfile::tempdir().unwrap();
        // A store with no snapshot directory has none.
        assert_eq!(list_snapshots(dir.path()).unwrap(), Vec::new());
        let snapshots = dir.path().join(SNAPSHOT_DIR);
        std::fs::create_dir_all(&snapshots).unwrap();
        for name in [
            "kernel-00000000000000000012.grxksnap",
            "kernel-00000000000000000003.grxksnap",
            // Not twenty digits, not digits, another ending, another
            // beginning, and a file a writer was cut off in the middle of.
            "kernel-12.grxksnap",
            "kernel-0000000000000000001x.grxksnap",
            "kernel-00000000000000000013.grxsnap",
            "snapshot-00000000000000000014.grxksnap",
            "kernel-00000000000000000015.tmp-0192f3a1",
        ] {
            std::fs::write(snapshots.join(name), b"").unwrap();
        }
        let listed: Vec<u64> = list_snapshots(dir.path())
            .unwrap()
            .iter()
            .map(|snapshot| snapshot.position)
            .collect();
        assert_eq!(listed, [3, 12]);
    }

    #[test]
    fn a_store_place_is_a_path_unless_it_says_where_its_archive_went() {
        let place: StorePlace = "/somewhere/store".into();
        assert_eq!(place.root, PathBuf::from("/somewhere/store"));
        assert_eq!(place.archive, None);
        let place = StorePlace::from(Path::new("/s")).with_archive("/elsewhere");
        assert_eq!(place.archive, Some(PathBuf::from("/elsewhere")));
        assert_eq!(snapshot_name(12), "kernel-00000000000000000012.grxksnap");
    }
}
