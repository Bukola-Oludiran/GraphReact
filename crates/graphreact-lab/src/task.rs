//! Tasks, loaded from files.
//!
//! A task is a prompt plus a checker. A set of tasks is a directory:
//!
//! ```text
//! <set>/set.json              {"image": "python@sha256:..."}
//! <set>/<task>/prompt.md      the task's text, as it is put to a model
//! <set>/<task>/task.json      {"run": ["python3", "/checker/check.py"]}
//! <set>/<task>/checker/       the checker's files
//! ```
//!
//! `task.json` may also say `"time_ms"`, `"memory_mb"`, `"cpus"` and
//! `"pids"`, where a task needs other limits than the judge's own.
//!
//! The set names the image its checkers run in, pinned by digest, so
//! that a set means the same thing wherever it is run.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// The limits a checker runs under.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Limits {
    /// How long the checker may run, from when its container has
    /// started.
    pub time_ms: u64,
    /// The most memory it may use. It has no swap beside it.
    pub memory_mb: u64,
    /// How many processors it may use.
    pub cpus: f64,
    /// How many processes it may have at once.
    pub pids: u32,
}

impl Default for Limits {
    /// Ten seconds, 256 MB, one processor, 64 processes.
    fn default() -> Self {
        Self {
            time_ms: 10_000,
            memory_mb: 256,
            cpus: 1.0,
            pids: 64,
        }
    }
}

/// What `task.json` holds.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
struct TaskFile {
    run: Vec<String>,
    time_ms: Option<u64>,
    memory_mb: Option<u64>,
    cpus: Option<f64>,
    pids: Option<u32>,
}

/// What `set.json` holds.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
struct SetFile {
    image: String,
}

/// One task: a prompt, and a checker for an answer to it.
#[derive(Debug, Clone, PartialEq)]
pub struct Task {
    /// Its set and its own name: `sums/add`.
    pub name: String,
    /// The task's text.
    pub prompt: String,
    /// The command that runs the checker, inside its container.
    pub run: Vec<String>,
    pub limits: Limits,
    /// Where the checker's files are on this machine.
    pub checker: PathBuf,
    /// A SHA-256 over everything the task is: its prompt, its
    /// `task.json`, and every file of its checker with its path.
    pub digest: String,
}

/// A set of tasks, and the image its checkers run in.
#[derive(Debug, Clone, PartialEq)]
pub struct TaskSet {
    pub name: String,
    /// The image, pinned by digest: `name@sha256:...`.
    pub image: String,
    /// The tasks, in the order of their names.
    pub tasks: Vec<Task>,
}

#[derive(Debug, thiserror::Error)]
pub enum TaskError {
    #[error("could not read `{}`: {source}", path.display())]
    Read {
        path: PathBuf,
        source: std::io::Error,
    },
    #[error("`{}` is not as it should be: {why}", path.display())]
    Malformed { path: PathBuf, why: String },
    #[error(
        "set `{set}` names the image `{image}`, which is not pinned by digest; write it as `name@sha256:...`"
    )]
    ImageNotPinned { set: String, image: String },
    #[error("task `{task}` has no command to run its checker")]
    NoCommand { task: String },
    #[error("task `{task}` has no checker: `{}` is not a directory", path.display())]
    NoChecker { task: String, path: PathBuf },
    #[error("set `{set}` holds no task")]
    Empty { set: String },
    #[error("`{}` has no name", path.display())]
    NoName { path: PathBuf },
}

fn read(path: &Path) -> Result<Vec<u8>, TaskError> {
    std::fs::read(path).map_err(|source| TaskError::Read {
        path: path.to_owned(),
        source,
    })
}

fn read_json<T: serde::de::DeserializeOwned>(path: &Path) -> Result<T, TaskError> {
    serde_json::from_slice(&read(path)?).map_err(|error| TaskError::Malformed {
        path: path.to_owned(),
        why: error.to_string(),
    })
}

fn entries(dir: &Path) -> Result<Vec<PathBuf>, TaskError> {
    let read = |source| TaskError::Read {
        path: dir.to_owned(),
        source,
    };
    let mut paths = std::fs::read_dir(dir)
        .map_err(read)?
        .map(|entry| entry.map(|entry| entry.path()))
        .collect::<Result<Vec<_>, _>>()
        .map_err(read)?;
    paths.sort();
    Ok(paths)
}

fn name_of(path: &Path) -> Result<String, TaskError> {
    path.file_name()
        .and_then(|name| name.to_str())
        .map(str::to_owned)
        .ok_or_else(|| TaskError::NoName {
            path: path.to_owned(),
        })
}

/// Every file under `dir`, with its path from `dir`, in the order of
/// the paths.
fn files_under(dir: &Path) -> Result<BTreeMap<String, Vec<u8>>, TaskError> {
    let mut files = BTreeMap::new();
    let mut waiting = vec![dir.to_owned()];
    while let Some(next) = waiting.pop() {
        for path in entries(&next)? {
            if path.is_dir() {
                waiting.push(path);
            } else {
                let relative = path
                    .strip_prefix(dir)
                    .expect("a file under the directory")
                    .components()
                    .map(|part| part.as_os_str().to_string_lossy())
                    .collect::<Vec<_>>()
                    .join("/");
                files.insert(relative, read(&path)?);
            }
        }
    }
    Ok(files)
}

/// A digest of everything under a directory: every file, with its path
/// from the directory. Two directories that hold the same files under
/// the same names have the same digest.
pub fn dir_digest(dir: &Path) -> Result<String, TaskError> {
    let mut hash = Sha256::new();
    for (path, bytes) in files_under(dir)? {
        hash.update(u64::try_from(path.len()).unwrap_or(u64::MAX).to_be_bytes());
        hash.update(path.as_bytes());
        hash.update(u64::try_from(bytes.len()).unwrap_or(u64::MAX).to_be_bytes());
        hash.update(&bytes);
    }
    Ok(hash
        .finalize()
        .iter()
        .fold(String::from("sha256:"), |mut hex, byte| {
            use std::fmt::Write as _;
            let _ = write!(hex, "{byte:02x}");
            hex
        }))
}

impl Task {
    /// Load the task in `dir`, of the set called `set`.
    pub fn load(set: &str, dir: &Path) -> Result<Self, TaskError> {
        let name = format!("{set}/{}", name_of(dir)?);
        let prompt_path = dir.join("prompt.md");
        let prompt = String::from_utf8(read(&prompt_path)?).map_err(|_| TaskError::Malformed {
            path: prompt_path.clone(),
            why: "it is not UTF-8".into(),
        })?;
        let file_path = dir.join("task.json");
        let file: TaskFile = read_json(&file_path)?;
        if file.run.is_empty() {
            return Err(TaskError::NoCommand { task: name });
        }
        let checker = dir.join("checker");
        if !checker.is_dir() {
            return Err(TaskError::NoChecker {
                task: name,
                path: checker,
            });
        }
        let defaults = Limits::default();
        let limits = Limits {
            time_ms: file.time_ms.unwrap_or(defaults.time_ms),
            memory_mb: file.memory_mb.unwrap_or(defaults.memory_mb),
            cpus: file.cpus.unwrap_or(defaults.cpus),
            pids: file.pids.unwrap_or(defaults.pids),
        };

        // Each part goes in with its name and its length, so that no two
        // tasks made of different files hash alike.
        let mut hash = Sha256::new();
        let mut put = |name: &str, bytes: &[u8]| {
            hash.update(u64::try_from(name.len()).unwrap_or(u64::MAX).to_be_bytes());
            hash.update(name.as_bytes());
            hash.update(u64::try_from(bytes.len()).unwrap_or(u64::MAX).to_be_bytes());
            hash.update(bytes);
        };
        put("prompt.md", prompt.as_bytes());
        put("task.json", &read(&file_path)?);
        for (path, bytes) in files_under(&checker)? {
            put(&format!("checker/{path}"), &bytes);
        }
        let digest = hash
            .finalize()
            .iter()
            .fold(String::from("sha256:"), |mut hex, byte| {
                use std::fmt::Write as _;
                let _ = write!(hex, "{byte:02x}");
                hex
            });

        Ok(Self {
            name,
            prompt,
            run: file.run,
            limits,
            checker,
            digest,
        })
    }
}

impl TaskSet {
    /// Load the set in `dir`: its `set.json`, and a task from each
    /// directory beside it.
    pub fn load(dir: &Path) -> Result<Self, TaskError> {
        let name = name_of(dir)?;
        let SetFile { image } = read_json(&dir.join("set.json"))?;
        let pinned = image
            .split_once("@sha256:")
            .is_some_and(|(repository, digest)| {
                !repository.is_empty()
                    && digest.len() == 64
                    && digest.bytes().all(|byte| byte.is_ascii_hexdigit())
            });
        if !pinned {
            return Err(TaskError::ImageNotPinned { set: name, image });
        }
        let tasks = entries(dir)?
            .into_iter()
            .filter(|path| path.is_dir())
            .map(|path| Task::load(&name, &path))
            .collect::<Result<Vec<_>, _>>()?;
        if tasks.is_empty() {
            return Err(TaskError::Empty { set: name });
        }
        Ok(Self { name, image, tasks })
    }

    /// The task of this name, if the set has it.
    #[must_use]
    pub fn task(&self, name: &str) -> Option<&Task> {
        self.tasks.iter().find(|task| task.name == name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const IMAGE: &str =
        "python@sha256:c5ba3deef00c7758561a0f03c26f44f10589263d40e732b8748e0d1f38f6dd89";

    fn write(path: &Path, text: &str) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    fn a_set(root: &Path) -> PathBuf {
        let set = root.join("sums");
        write(&set.join("set.json"), &format!(r#"{{"image": "{IMAGE}"}}"#));
        write(&set.join("add/prompt.md"), "Add two numbers.\n");
        write(
            &set.join("add/task.json"),
            r#"{"run": ["python3", "/checker/check.py"]}"#,
        );
        write(&set.join("add/checker/check.py"), "print('add')\n");
        write(&set.join("sub/prompt.md"), "Subtract two numbers.\n");
        write(
            &set.join("sub/task.json"),
            r#"{"run": ["python3", "/checker/check.py"], "time_ms": 2000, "memory_mb": 64, "cpus": 0.5, "pids": 8}"#,
        );
        write(&set.join("sub/checker/check.py"), "print('sub')\n");
        write(&set.join("sub/checker/cases/one.txt"), "3 2 1\n");
        set
    }

    #[test]
    fn a_set_is_loaded_with_its_image_and_its_tasks_in_the_order_of_their_names() {
        let dir = tempfile::tempdir().unwrap();
        let set = TaskSet::load(&a_set(dir.path())).unwrap();
        assert_eq!(set.name, "sums");
        assert_eq!(set.image, IMAGE);
        let names: Vec<&str> = set.tasks.iter().map(|task| task.name.as_str()).collect();
        assert_eq!(names, ["sums/add", "sums/sub"]);
        let add = set.task("sums/add").unwrap();
        assert_eq!(add.prompt, "Add two numbers.\n");
        assert_eq!(add.run, ["python3", "/checker/check.py"]);
        assert_eq!(add.limits, Limits::default());
        assert!(add.checker.ends_with("sums/add/checker"));
        assert!(set.task("sums/mul").is_none());
    }

    #[test]
    fn the_judges_own_limits_are_ten_seconds_256_mb_one_processor_and_64_processes() {
        assert_eq!(
            Limits::default(),
            Limits {
                time_ms: 10_000,
                memory_mb: 256,
                cpus: 1.0,
                pids: 64
            }
        );
    }

    #[test]
    fn a_task_may_say_its_own_limits() {
        let dir = tempfile::tempdir().unwrap();
        let set = TaskSet::load(&a_set(dir.path())).unwrap();
        assert_eq!(
            set.task("sums/sub").unwrap().limits,
            Limits {
                time_ms: 2_000,
                memory_mb: 64,
                cpus: 0.5,
                pids: 8
            }
        );
    }

    #[test]
    fn a_tasks_digest_changes_with_any_of_its_files_and_with_nothing_else() {
        let dir = tempfile::tempdir().unwrap();
        let root = a_set(dir.path());
        let digest = |task: &str| {
            TaskSet::load(&root)
                .unwrap()
                .task(task)
                .unwrap()
                .digest
                .clone()
        };
        let (add, sub) = (digest("sums/add"), digest("sums/sub"));
        assert!(add.starts_with("sha256:") && add.len() == 7 + 64);
        assert_ne!(add, sub);
        // Loaded again, the same.
        assert_eq!(digest("sums/add"), add);
        // The prompt, the task file, a checker file and a new checker file
        // each change it.
        write(&root.join("add/prompt.md"), "Add two numbers!\n");
        let prompt_changed = digest("sums/add");
        assert_ne!(prompt_changed, add);
        write(
            &root.join("add/task.json"),
            r#"{"run": ["python3", "/checker/check.py"], "time_ms": 1}"#,
        );
        let file_changed = digest("sums/add");
        assert_ne!(file_changed, prompt_changed);
        write(&root.join("add/checker/check.py"), "print('add!')\n");
        let checker_changed = digest("sums/add");
        assert_ne!(checker_changed, file_changed);
        write(&root.join("add/checker/more.txt"), "");
        assert_ne!(digest("sums/add"), checker_changed);
        // A file moved to another name is another task.
        std::fs::rename(
            root.join("sub/checker/cases/one.txt"),
            root.join("sub/checker/one.txt"),
        )
        .unwrap();
        assert_ne!(digest("sums/sub"), sub);
    }

    #[test]
    fn a_set_whose_image_is_not_pinned_by_digest_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        let root = a_set(dir.path());
        for image in [
            "python:3.12-alpine",
            "python@sha256:abc",
            "@sha256:c5ba3deef00c7758561a0f03c26f44f10589263d40e732b8748e0d1f38f6dd89",
        ] {
            write(
                &root.join("set.json"),
                &format!(r#"{{"image": "{image}"}}"#),
            );
            assert!(
                matches!(TaskSet::load(&root), Err(TaskError::ImageNotPinned { .. })),
                "{image}"
            );
        }
    }

    #[test]
    fn a_task_that_is_missing_a_part_is_refused_and_the_error_says_which() {
        let dir = tempfile::tempdir().unwrap();
        let root = a_set(dir.path());
        std::fs::remove_file(root.join("add/prompt.md")).unwrap();
        assert!(
            matches!(TaskSet::load(&root), Err(TaskError::Read { path, .. }) if path.ends_with("add/prompt.md"))
        );
        write(&root.join("add/prompt.md"), "Add.\n");

        write(&root.join("add/task.json"), r#"{"run": []}"#);
        assert!(
            matches!(TaskSet::load(&root), Err(TaskError::NoCommand { task }) if task == "sums/add")
        );

        write(
            &root.join("add/task.json"),
            r#"{"run": ["x"], "network": true}"#,
        );
        assert!(matches!(
            TaskSet::load(&root),
            Err(TaskError::Malformed { .. })
        ));
        write(&root.join("add/task.json"), r#"{"run": ["x"]}"#);

        std::fs::remove_dir_all(root.join("add/checker")).unwrap();
        assert!(
            matches!(TaskSet::load(&root), Err(TaskError::NoChecker { task, .. }) if task == "sums/add")
        );
    }

    #[test]
    fn a_set_with_no_task_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("none");
        write(
            &root.join("set.json"),
            &format!(r#"{{"image": "{IMAGE}"}}"#),
        );
        assert!(matches!(TaskSet::load(&root), Err(TaskError::Empty { set }) if set == "none"));
    }
}
