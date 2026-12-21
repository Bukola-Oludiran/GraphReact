//! The code judge: it runs a task's checker on an answer, in a
//! container, and scores the run as the host.
//!
//! The answer is code a model wrote. It is never run on this machine
//! directly. It runs in a container with no network, a file system it
//! cannot write to, no privileges, not as root, and with limits on its
//! time, its memory, its processors and its processes. With no
//! container runtime the judge refuses, and nothing is run.
//!
//! The judge never pulls an image. One that is not on this machine is
//! an error that names it.
//!
//! A checker passes by leaving with status nought, having printed the
//! run's marker. The judge makes a marker afresh for each check and
//! gives it to the checker as the one line of its standard input, which
//! is then closed. It is nowhere else: not in the checker's
//! environment, where anything the checker starts could read it back
//! out of `/proc`, nor among its arguments, nor in a file. The checker
//! prints it on a line of its own after its last test. So an answer
//! that ends the checker early with status nought has not passed: it
//! could not have printed a marker it was never told.
//!
//! What a checker owes in its turn: to read that line before it runs
//! anything of the answer's, and to hand what it runs neither its own
//! standard input nor the marker.
//!
//! A checker may also print named measures: if the last line it prints,
//! the marker aside, is a JSON object, each number or true/false in it
//! is a measure of that name.

use std::collections::BTreeMap;
use std::io::Write as _;
use std::path::Path;
use std::process::{Command, Output, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use graphreact_kernel::{Kernel, ScoreError};
use graphreact_persistence::{Measure, RunId, Score, ScoreSubject};
use sha2::{Digest, Sha256};

use crate::outcome::Outcome;
use crate::task::{Limits, Task};

/// The label the judge scores under. It carries the judge's version: a
/// change to how the judge judges is a change to this.
pub const JUDGE_LABEL: &str = "code-judge/3";

/// Measure: the model gave an answer that could be read.
pub const USABLE: &str = "usable";
/// Measure: the checker left with status nought, having printed the
/// run's marker, in time and in memory.
pub const PASSED: &str = "passed";
/// Measure: the checker was still running at its limit, and was killed.
pub const TIMED_OUT: &str = "timed_out";
/// Measure: the checker was killed for the memory it used.
pub const OUT_OF_MEMORY: &str = "out_of_memory";

/// The measures the judge always gives. A checker cannot give one of
/// these names.
pub const OWN_MEASURES: [&str; 4] = [USABLE, PASSED, TIMED_OUT, OUT_OF_MEMORY];

/// Where the checker's files are inside its container.
pub const CHECKER_DIR: &str = "/checker";
/// Where the answer is inside the container: one file, as the model
/// gave it.
pub const ANSWER_FILE: &str = "/answer/answer";

/// The label every container the judge starts carries.
pub const CONTAINER_LABEL: &str = "grx-lab=judge";

/// What Docker says, capitals aside, of a container that is not there.
const NO_SUCH_CONTAINER: &str = "no such container";

/// How long after asking for a checker to be started the judge first
/// looks whether it has been, and how long between looks after that.
const FIRST_LOOK: Duration = Duration::from_millis(500);
const NEXT_LOOK: Duration = Duration::from_millis(250);

/// The most of a checker's output that is kept.
const MOST_OUTPUT: usize = 64 * 1024;

#[derive(Debug, thiserror::Error)]
pub enum JudgeError {
    #[error(
        "there is no container runtime to run a checker in: {0}. Model-written code is not run on this machine directly"
    )]
    NoRuntime(String),
    #[error("the image `{0}` is not on this machine, and the judge does not pull images")]
    ImageMissing(String),
    #[error("docker could not {what}: {said}")]
    Docker { what: String, said: String },
    #[error("could not put the answer where the checker can read it: {0}")]
    Answer(std::io::Error),
    #[error(transparent)]
    Score(#[from] ScoreError),
}

/// What a checker made of an answer.
///
/// Four facts of how it ended, each of which can hold without the
/// others, and so four true/falses.
#[derive(Debug, Clone, PartialEq)]
#[allow(clippy::struct_excessive_bools)]
pub struct Verdict {
    /// The checker left with status nought, having printed the run's
    /// marker, in time and in memory.
    pub passed: bool,
    /// The checker printed the run's marker, which it does after its
    /// last test.
    pub reached_the_end: bool,
    /// It was still running at its limit, and was killed.
    pub timed_out: bool,
    /// It was killed for the memory it used.
    pub out_of_memory: bool,
    /// The status it left with.
    pub exit_code: i64,
    /// The measures the checker named, on the last line it printed
    /// that is not the marker.
    pub named: BTreeMap<String, Measure>,
    /// The end of what it printed.
    pub stdout: String,
    /// The end of what it said on standard error.
    pub stderr: String,
}

/// The code judge.
#[derive(Debug, Clone)]
pub struct CodeJudge {
    docker: String,
}

impl Default for CodeJudge {
    fn default() -> Self {
        Self::new()
    }
}

/// A container the judge started, removed when this is dropped.
struct Container<'a> {
    judge: &'a CodeJudge,
    id: String,
}

impl Drop for Container<'_> {
    fn drop(&mut self) {
        let _ = self.judge.docker(&["rm", "-f", &self.id]);
    }
}

/// The arguments of the `docker create` that makes a checker's
/// container.
///
/// Everything that keeps the answer in is here: no network, a file
/// system that cannot be written to but for a small `/tmp` that nothing
/// can be run from, no capabilities and none to be gained, a user that
/// is not root, and the limits. The image is never pulled.
///
/// Its standard input is kept open, for the marker. The marker itself
/// is no part of this: nothing the container is made with holds it.
#[must_use]
pub fn create_args(
    image: &str,
    task: &Task,
    checker_dir: &Path,
    answer_dir: &Path,
    name: &str,
) -> Vec<String> {
    let Limits {
        memory_mb,
        cpus,
        pids,
        ..
    } = task.limits;
    let mut args: Vec<String> = [
        "create",
        "--interactive",
        "--pull",
        "never",
        "--name",
        name,
        "--label",
        CONTAINER_LABEL,
        "--network",
        "none",
        "--read-only",
        "--tmpfs",
        "/tmp:rw,noexec,nosuid,size=16m",
        "--cap-drop",
        "ALL",
        "--security-opt",
        "no-new-privileges",
        "--user",
        "65534:65534",
        "--workdir",
        "/tmp",
        "--env",
        "HOME=/tmp",
        "--log-opt",
        "max-size=1m",
        "--log-opt",
        "max-file=1",
    ]
    .iter()
    .map(|arg| (*arg).to_owned())
    .collect();
    args.extend([
        "--memory".to_owned(),
        format!("{memory_mb}m"),
        // The same again for memory and swap together: no swap.
        "--memory-swap".to_owned(),
        format!("{memory_mb}m"),
        "--cpus".to_owned(),
        format!("{cpus}"),
        "--pids-limit".to_owned(),
        format!("{pids}"),
        "--mount".to_owned(),
        format!(
            "type=bind,source={},target={CHECKER_DIR},readonly",
            checker_dir.display()
        ),
        "--mount".to_owned(),
        format!(
            "type=bind,source={},target=/answer,readonly",
            answer_dir.display()
        ),
        image.to_owned(),
    ]);
    args.extend(task.run.iter().cloned());
    args
}

/// A marker for one check: thirty-two hex digits that nothing could
/// have known before now.
fn fresh_marker() -> String {
    use std::hash::{BuildHasher, Hasher};
    static COUNT: AtomicU64 = AtomicU64::new(0);
    let mut hash = Sha256::new();
    // Each of these is keyed afresh from the system's own randomness.
    for _ in 0..2 {
        let random = std::collections::hash_map::RandomState::new();
        hash.update(random.build_hasher().finish().to_be_bytes());
    }
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_nanos());
    hash.update(now.to_be_bytes());
    hash.update(std::process::id().to_be_bytes());
    hash.update(COUNT.fetch_add(1, Ordering::SeqCst).to_be_bytes());
    hash.finalize()
        .iter()
        .take(16)
        .fold(String::new(), |mut hex, byte| {
            use std::fmt::Write as _;
            let _ = write!(hex, "{byte:02x}");
            hex
        })
}

/// What the judge writes to a checker's standard input: the marker, and
/// the end of the line.
#[must_use]
pub fn marker_line(marker: &str) -> String {
    format!("{marker}\n")
}

/// Whether a checker printed the marker: on a line of its own, among
/// what it printed. A marker that is empty was never printed.
#[must_use]
pub fn printed_marker(stdout: &str, marker: &str) -> bool {
    !marker.is_empty() && stdout.lines().any(|line| line.trim_end() == marker)
}

/// The measures a checker named: the last line it printed that is not
/// the marker, if that is a JSON object, less anything that is not a
/// finite number or a true/false, and less the judge's own names.
#[must_use]
pub fn named_measures(stdout: &str, marker: &str) -> BTreeMap<String, Measure> {
    let Some(last) = stdout
        .lines()
        .rev()
        .find(|line| !line.trim().is_empty() && line.trim_end() != marker)
    else {
        return BTreeMap::new();
    };
    let Ok(serde_json::Value::Object(object)) = serde_json::from_str(last.trim()) else {
        return BTreeMap::new();
    };
    object
        .into_iter()
        .filter(|(name, _)| !OWN_MEASURES.contains(&name.as_str()))
        .filter_map(|(name, value)| match value {
            serde_json::Value::Bool(yes) => Some((name, Measure::YesNo(yes))),
            serde_json::Value::Number(number) => number
                .as_f64()
                .filter(|number| number.is_finite())
                .map(|number| (name, Measure::Number(number))),
            _ => None,
        })
        .collect()
}

/// The measures of one run: the judge's four, and the checker's own.
///
/// An answer that could not be read, and a call that failed, were never
/// put to a checker: they are not usable and did not pass.
#[must_use]
pub fn measures(outcome: &Outcome, verdict: Option<&Verdict>) -> BTreeMap<String, Measure> {
    let mut measures = verdict
        .map(|verdict| verdict.named.clone())
        .unwrap_or_default();
    let said = |of: fn(&Verdict) -> bool| Measure::YesNo(verdict.is_some_and(of));
    measures.insert(USABLE.to_owned(), Measure::YesNo(outcome.is_usable()));
    measures.insert(PASSED.to_owned(), said(|verdict| verdict.passed));
    measures.insert(TIMED_OUT.to_owned(), said(|verdict| verdict.timed_out));
    measures.insert(
        OUT_OF_MEMORY.to_owned(),
        said(|verdict| verdict.out_of_memory),
    );
    measures
}

/// Copy a directory and everything under it.
fn copy_dir(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let target = to.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_dir(&entry.path(), &target)?;
        } else {
            std::fs::copy(entry.path(), &target)?;
        }
    }
    Ok(())
}

/// Let anyone read a directory and everything under it, and go into its
/// directories: the container's user is not this machine's.
pub(crate) fn open_to_read(dir: &Path) -> std::io::Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o755))?;
        for entry in std::fs::read_dir(dir)? {
            let entry = entry?;
            if entry.file_type()?.is_dir() {
                open_to_read(&entry.path())?;
            } else {
                std::fs::set_permissions(entry.path(), std::fs::Permissions::from_mode(0o644))?;
            }
        }
    }
    #[cfg(not(unix))]
    let _ = dir;
    Ok(())
}

/// A time as a container runtime writes it, `2026-12-01T17:20:01.123456789Z`,
/// in seconds since 1970. `None` for anything else, and for the time
/// that stands for "never".
fn seconds_of(time: &str) -> Option<f64> {
    let (date, clock) = time.strip_suffix('Z')?.split_once('T')?;
    let mut date = date.split('-').map(str::parse::<i64>);
    let (year, month, day) = (date.next()?.ok()?, date.next()?.ok()?, date.next()?.ok()?);
    let mut clock = clock.split(':');
    let hours: f64 = clock.next()?.parse().ok()?;
    let minutes: f64 = clock.next()?.parse().ok()?;
    let seconds: f64 = clock.next()?.parse().ok()?;
    if year < 1970 || !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }
    // Days since 1970-01-01, by the usual reckoning from the civil date.
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let of_era = year.rem_euclid(400);
    let of_year = (153 * (month + if month > 2 { -3 } else { 9 }) + 2) / 5 + day - 1;
    let days = era * 146_097 + of_era * 365 + of_era / 4 - of_era / 100 + of_year - 719_468;
    #[allow(clippy::cast_precision_loss)]
    Some(days as f64 * 86_400.0 + hours * 3_600.0 + minutes * 60.0 + seconds)
}

fn tail(bytes: &[u8]) -> String {
    let from = bytes.len().saturating_sub(MOST_OUTPUT);
    String::from_utf8_lossy(&bytes[from..]).into_owned()
}

impl CodeJudge {
    /// A judge that runs containers with `docker`.
    #[must_use]
    pub fn new() -> Self {
        Self {
            docker: "docker".to_owned(),
        }
    }

    /// A judge that runs containers with the program at `docker`.
    #[must_use]
    pub fn with_docker(docker: impl Into<String>) -> Self {
        Self {
            docker: docker.into(),
        }
    }

    fn docker(&self, args: &[&str]) -> Result<Output, JudgeError> {
        Command::new(&self.docker)
            .args(args)
            .stdin(Stdio::null())
            .output()
            .map_err(|error| {
                JudgeError::NoRuntime(format!("`{}` could not be run: {error}", self.docker))
            })
    }

    fn docker_ok(&self, what: &str, args: &[&str]) -> Result<Output, JudgeError> {
        let output = self.docker(args)?;
        if output.status.success() {
            Ok(output)
        } else {
            Err(JudgeError::Docker {
                what: what.to_owned(),
                said: String::from_utf8_lossy(&output.stderr).trim().to_owned(),
            })
        }
    }

    /// Whether there is a container runtime to judge with. Gives its
    /// version.
    pub fn ready(&self) -> Result<String, JudgeError> {
        let output = self.docker(&["version", "--format", "{{.Server.Version}}"])?;
        let version = String::from_utf8_lossy(&output.stdout).trim().to_owned();
        if output.status.success() && !version.is_empty() {
            Ok(version)
        } else {
            Err(JudgeError::NoRuntime(
                String::from_utf8_lossy(&output.stderr).trim().to_owned(),
            ))
        }
    }

    /// Whether `image` is on this machine. It is never pulled.
    pub fn has_image(&self, image: &str) -> Result<(), JudgeError> {
        self.ready()?;
        if self.docker(&["image", "inspect", image])?.status.success() {
            Ok(())
        } else {
            Err(JudgeError::ImageMissing(image.to_owned()))
        }
    }

    /// The digest of `image` on this machine, as the runtime gives it.
    pub fn image_id(&self, image: &str) -> Result<String, JudgeError> {
        self.has_image(image)?;
        let output = self.docker_ok(
            "read the image",
            &["image", "inspect", "--format", "{{.Id}}", image],
        )?;
        Ok(String::from_utf8_lossy(&output.stdout).trim().to_owned())
    }

    /// Whether the container has been started: the runtime gives it a
    /// time it started at.
    fn has_started(&self, container: &str) -> Result<bool, JudgeError> {
        let started = self.docker_ok(
            "read whether the checker has started",
            &["inspect", "--format", "{{.State.StartedAt}}", container],
        )?;
        Ok(seconds_of(String::from_utf8_lossy(&started.stdout).trim()).is_some())
    }

    /// Run `task`'s checker on `answer`, in a container of `image`.
    pub fn check(&self, image: &str, task: &Task, answer: &str) -> Result<Verdict, JudgeError> {
        static COUNT: AtomicU64 = AtomicU64::new(0);
        self.has_image(image)?;

        // The checker's files and the answer are put in a directory of
        // their own for this one check, outside wherever the task set is
        // kept, and the container is given that. Neither can be changed
        // from inside.
        let staged = tempfile::Builder::new()
            .prefix("grx-lab-check-")
            .tempdir()
            .map_err(JudgeError::Answer)?;
        let (checker_dir, answer_dir) =
            (staged.path().join("checker"), staged.path().join("answer"));
        copy_dir(&task.checker, &checker_dir).map_err(JudgeError::Answer)?;
        std::fs::create_dir_all(&answer_dir).map_err(JudgeError::Answer)?;
        std::fs::write(answer_dir.join("answer"), answer).map_err(JudgeError::Answer)?;
        open_to_read(staged.path()).map_err(JudgeError::Answer)?;

        let name = format!(
            "grx-judge-{}-{}",
            std::process::id(),
            COUNT.fetch_add(1, Ordering::SeqCst)
        );
        let args = create_args(image, task, &checker_dir, &answer_dir, &name);
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        let made = self.docker_ok("make the checker's container", &args)?;
        let container = Container {
            judge: self,
            id: String::from_utf8_lossy(&made.stdout).trim().to_owned(),
        };

        // A marker for this check and no other. The checker prints it
        // after its last test, and without it there is no pass. It is
        // given as the one line of the checker's standard input, which
        // is then closed: the container is started with this process
        // attached to it for that, and for nothing else. What the
        // checker prints is read afterwards, from the runtime's record.
        let marker = fresh_marker();
        let mut running = Command::new(&self.docker)
            .args(["start", "--attach", "--interactive", &container.id])
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|error| JudgeError::NoRuntime(error.to_string()))?;
        if let Some(mut stdin) = running.stdin.take() {
            // If nothing is there to take it, how the container ended
            // says so below.
            let _ = stdin.write_all(marker_line(&marker).as_bytes());
        }

        // Wait for it to end, and kill it if it is still going at its
        // limit. This clock only decides when to kill, and it starts
        // when the container is seen to have started, not when the
        // runtime was asked to start it. Whether the checker ran past
        // its limit is read afterwards from the container's own times.
        // So a runtime that is slow to answer can neither have a quick
        // checker killed before its time nor make it look slow.
        let limit = Duration::from_millis(task.limits.time_ms);
        let mut deadline = None;
        let mut look_at = Instant::now() + FIRST_LOOK;
        loop {
            match running.try_wait() {
                Ok(Some(_)) => break,
                Ok(None) => {}
                Err(error) => return Err(JudgeError::NoRuntime(error.to_string())),
            }
            let now = Instant::now();
            match deadline {
                Some(deadline) if now >= deadline => {
                    self.docker(&["kill", &container.id])?;
                    let _ = running.wait();
                    break;
                }
                None if now >= look_at => {
                    if self.has_started(&container.id)? {
                        deadline = Some(Instant::now() + limit);
                    } else {
                        look_at = Instant::now() + NEXT_LOOK;
                    }
                }
                _ => {}
            }
            std::thread::sleep(Duration::from_millis(20));
        }

        let state = self.docker_ok(
            "read how the checker ended",
            &[
                "inspect",
                "--format",
                "{{.State.OOMKilled}} {{.State.ExitCode}} {{.State.StartedAt}} {{.State.FinishedAt}} {{.State.Error}}",
                &container.id,
            ],
        )?;
        let state = String::from_utf8_lossy(&state.stdout);
        let mut state = state.splitn(5, ' ');
        let out_of_memory = state.next() == Some("true");
        let exit_code = state
            .next()
            .and_then(|code| code.parse().ok())
            .unwrap_or(-1);
        let Some(started) = state.next().and_then(seconds_of) else {
            // It never ran: there was nothing to start, or the runtime
            // could not start it. That is no verdict on the answer.
            let _ = state.next();
            return Err(JudgeError::Docker {
                what: "start the checker".to_owned(),
                said: state.next().unwrap_or_default().trim().to_owned(),
            });
        };
        let ran_for = state
            .next()
            .and_then(seconds_of)
            .and_then(|finished| Duration::try_from_secs_f64(finished - started).ok());
        // It timed out if it was still running when its limit had
        // passed. If when it finished cannot be read, it is taken at
        // its word only if it left of its own accord with a status.
        let timed_out = ran_for.map_or(exit_code == 137, |ran_for| ran_for >= limit);
        let logs = self.docker_ok("read what the checker printed", &["logs", &container.id])?;
        let stdout = tail(&logs.stdout);
        let reached_the_end = printed_marker(&stdout, &marker);

        Ok(Verdict {
            passed: exit_code == 0 && reached_the_end && !timed_out && !out_of_memory,
            reached_the_end,
            timed_out,
            out_of_memory,
            exit_code,
            named: named_measures(&stdout, &marker),
            stdout,
            stderr: tail(&logs.stderr),
        })
    }

    /// Judge the outcome of `run` and record the score, as the host.
    ///
    /// An answer is put to the task's checker. An answer that could not
    /// be read, and a call that failed, are scored without one.
    pub fn score(
        &self,
        kernel: &Kernel,
        run: &RunId,
        image: &str,
        task: &Task,
        outcome: &Outcome,
    ) -> Result<(Score, Option<Verdict>), JudgeError> {
        let verdict = match outcome {
            Outcome::Answer { text } => Some(self.check(image, task, text)?),
            Outcome::Unusable { .. } | Outcome::NoAnswer { .. } => None,
        };
        let score = kernel.score(
            ScoreSubject::Run(run.clone()),
            JUDGE_LABEL,
            measures(outcome, verdict.as_ref()),
        )?;
        Ok((score, verdict))
    }

    /// The containers of the judge's that are on this machine, running
    /// or not. There are none once every check has returned.
    ///
    /// A container is on this machine where the runtime lists it and
    /// will also show it. One that it lists and then says is not there
    /// is not counted: no one can stop it, read it or remove it, and
    /// nothing of it runs. Docker was seen to list such a one, for as
    /// long as it was looked at, after the machine restarted under a
    /// check. Any other failure to show a listed container is an error
    /// and no answer.
    pub fn containers(&self) -> Result<Vec<String>, JudgeError> {
        let output = self.docker_ok(
            "list the judge's containers",
            &[
                "ps",
                "--all",
                "--quiet",
                "--filter",
                &format!("label={CONTAINER_LABEL}"),
            ],
        )?;
        let mut there = Vec::new();
        for id in String::from_utf8_lossy(&output.stdout).lines() {
            if self.is_there(id)? {
                there.push(id.to_owned());
            }
        }
        Ok(there)
    }

    /// Whether the runtime will show a container it has listed.
    fn is_there(&self, id: &str) -> Result<bool, JudgeError> {
        let shown = self.docker(&["container", "inspect", "--format", "{{.Id}}", id])?;
        if shown.status.success() {
            return Ok(true);
        }
        let said = String::from_utf8_lossy(&shown.stderr).trim().to_owned();
        if said.to_lowercase().contains(NO_SUCH_CONTAINER) {
            Ok(false)
        } else {
            Err(JudgeError::Docker {
                what: format!("show the judge's container `{id}`"),
                said,
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;
    use crate::solver::Why;

    fn task() -> Task {
        Task {
            name: "sums/add".into(),
            prompt: "Add.".into(),
            run: vec!["python3".into(), "/checker/check.py".into()],
            limits: Limits {
                time_ms: 2_000,
                memory_mb: 64,
                cpus: 0.5,
                pids: 8,
            },
            checker: PathBuf::from("/tasks/sums/add/checker"),
            digest: "sha256:0".into(),
        }
    }

    /// The value that follows a flag.
    fn after<'a>(args: &'a [String], flag: &str) -> Vec<&'a str> {
        args.windows(2)
            .filter(|pair| pair[0] == flag)
            .map(|pair| pair[1].as_str())
            .collect()
    }

    #[test]
    fn a_checker_is_made_with_no_network_no_privileges_and_its_limits() {
        let args = create_args(
            "python@sha256:abc",
            &task(),
            Path::new("/tmp/check-1/checker"),
            Path::new("/tmp/check-1/answer"),
            "grx-judge-1",
        );
        // It is made, not yet started, with its standard input open for
        // the marker. A home it can write to is all its environment:
        // the marker is no part of what a container is made with.
        assert_eq!(args[..2], ["create", "--interactive"]);
        assert_eq!(after(&args, "--env"), ["HOME=/tmp"]);
        assert!(!args.iter().any(|arg| arg == "--detach" || arg == "--tty"));
        assert_eq!(after(&args, "--network"), ["none"]);
        assert_eq!(after(&args, "--pull"), ["never"]);
        assert!(args.contains(&"--read-only".to_owned()));
        assert_eq!(after(&args, "--cap-drop"), ["ALL"]);
        assert_eq!(after(&args, "--security-opt"), ["no-new-privileges"]);
        assert_eq!(after(&args, "--user"), ["65534:65534"]);
        assert_eq!(after(&args, "--tmpfs"), ["/tmp:rw,noexec,nosuid,size=16m"]);
        // Its limits, and no swap beside its memory.
        assert_eq!(after(&args, "--memory"), ["64m"]);
        assert_eq!(after(&args, "--memory-swap"), ["64m"]);
        assert_eq!(after(&args, "--cpus"), ["0.5"]);
        assert_eq!(after(&args, "--pids-limit"), ["8"]);
        // The checker and the answer, neither to be written to.
        assert_eq!(
            after(&args, "--mount"),
            [
                "type=bind,source=/tmp/check-1/checker,target=/checker,readonly",
                "type=bind,source=/tmp/check-1/answer,target=/answer,readonly",
            ]
        );
        assert_eq!(after(&args, "--label"), [CONTAINER_LABEL]);
        // The image, and then the task's command, at the end.
        assert_eq!(
            args[args.len() - 3..],
            ["python@sha256:abc", "python3", "/checker/check.py"]
        );
        // Nothing gives it more: no privileged flag, no device, no
        // volume, no host network.
        for never in [
            "--privileged",
            "--device",
            "--volume",
            "-v",
            "--cap-add",
            "--net",
            "--publish",
        ] {
            assert!(!args.iter().any(|arg| arg == never), "{never}");
        }
    }

    #[test]
    fn a_checker_names_measures_on_the_last_line_it_prints() {
        let named = named_measures(
            "checking\nstill checking\n{\"cases\": 4, \"exact\": true, \"ratio\": 0.75}\n\n",
            "0123abcd",
        );
        assert_eq!(
            named,
            BTreeMap::from([
                ("cases".to_owned(), Measure::Number(4.0)),
                ("exact".to_owned(), Measure::YesNo(true)),
                ("ratio".to_owned(), Measure::Number(0.75)),
            ])
        );
    }

    #[test]
    fn what_is_not_a_measure_is_left_out_and_the_judges_names_cannot_be_taken() {
        // Not the last line, not an object, not JSON, nothing at all.
        for printed in ["{\"cases\": 4}\ndone", "[1, 2]", "passed", "", "\n\n"] {
            assert!(
                named_measures(printed, "0123abcd").is_empty(),
                "{printed:?}"
            );
        }
        // Text, lists and nulls are no measures. Nor is one of the
        // judge's own names, whatever the checker says of it.
        let named = named_measures(
            r#"{"passed": true, "usable": true, "timed_out": false, "out_of_memory": false, "note": "x", "list": [1], "none": null, "cases": 2}"#,
            "0123abcd",
        );
        assert_eq!(
            named,
            BTreeMap::from([("cases".to_owned(), Measure::Number(2.0))])
        );
    }

    #[test]
    fn the_marker_is_looked_for_on_a_line_of_its_own_and_is_no_measure() {
        let marker = "0123abcd";
        assert!(printed_marker("tests ran\n0123abcd\n", marker));
        // Wherever it stands, and whatever the line ends with.
        assert!(printed_marker("0123abcd\r\nmore\n", marker));
        // Part of a line is not the marker, and nor is another one.
        for printed in ["", "x0123abcd\n", "0123abcd x\n", "0123abc\n", "89ef\n"] {
            assert!(!printed_marker(printed, marker), "{printed:?}");
        }
        // A marker that is empty was never printed, whatever was.
        assert!(!printed_marker("\n\n", ""));
        // What the checker is given of it: the marker, and a line's end.
        assert_eq!(marker_line(marker), "0123abcd\n");
        // Measures are read from the last line that is not the marker,
        // whichever of the two the checker printed last.
        for printed in ["{\"cases\": 4}\n0123abcd\n", "0123abcd\n{\"cases\": 4}\n"] {
            assert_eq!(
                named_measures(printed, marker),
                BTreeMap::from([("cases".to_owned(), Measure::Number(4.0))]),
                "{printed:?}"
            );
        }
    }

    #[test]
    fn a_marker_is_made_afresh_each_time() {
        let markers: std::collections::BTreeSet<String> =
            (0..200).map(|_| fresh_marker()).collect();
        assert_eq!(markers.len(), 200);
        assert!(markers
            .iter()
            .all(|marker| marker.len() == 32 && marker.chars().all(|c| c.is_ascii_hexdigit())));
    }

    fn verdict(passed: bool) -> Verdict {
        Verdict {
            passed,
            reached_the_end: true,
            timed_out: false,
            out_of_memory: false,
            exit_code: i64::from(!passed),
            named: BTreeMap::from([("cases".to_owned(), Measure::Number(3.0))]),
            stdout: String::new(),
            stderr: String::new(),
        }
    }

    #[test]
    fn a_run_is_given_the_judges_four_measures_and_the_checkers_own() {
        let answer = Outcome::Answer { text: "x".into() };
        let passed = measures(&answer, Some(&verdict(true)));
        assert_eq!(passed[USABLE], Measure::YesNo(true));
        assert_eq!(passed[PASSED], Measure::YesNo(true));
        assert_eq!(passed[TIMED_OUT], Measure::YesNo(false));
        assert_eq!(passed[OUT_OF_MEMORY], Measure::YesNo(false));
        assert_eq!(passed["cases"], Measure::Number(3.0));
        assert_eq!(passed.len(), 5);
        assert_eq!(
            measures(&answer, Some(&verdict(false)))[PASSED],
            Measure::YesNo(false)
        );
        let slow = Verdict {
            timed_out: true,
            ..verdict(false)
        };
        assert_eq!(
            measures(&answer, Some(&slow))[TIMED_OUT],
            Measure::YesNo(true)
        );
        let big = Verdict {
            out_of_memory: true,
            ..verdict(false)
        };
        assert_eq!(
            measures(&answer, Some(&big))[OUT_OF_MEMORY],
            Measure::YesNo(true)
        );
    }

    #[test]
    fn an_answer_that_was_never_checked_is_not_usable_and_did_not_pass() {
        for outcome in [
            Outcome::Unusable {
                why: Why::NoBlock,
                reply: "no".into(),
                finish_reason: "stop".into(),
            },
            Outcome::NoAnswer {
                kind: "final_failure".into(),
                error: "400".into(),
            },
        ] {
            let given = measures(&outcome, None);
            assert_eq!(given.len(), 4);
            for name in OWN_MEASURES {
                assert_eq!(given[name], Measure::YesNo(false), "{name}");
            }
        }
    }

    #[test]
    fn a_runtimes_times_are_read_to_the_fraction_of_a_second() {
        assert_eq!(seconds_of("1970-01-01T00:00:00Z"), Some(0.0));
        assert_eq!(seconds_of("1970-01-02T00:00:01.5Z"), Some(86_401.5));
        // A leap day, and the day after it.
        let leap = seconds_of("2024-02-29T12:00:00Z").unwrap();
        assert_eq!(seconds_of("2024-03-01T12:00:00Z").unwrap() - leap, 86_400.0);
        assert_eq!(leap, 1_709_208_000.0);
        // How long a checker ran is the difference of two of them.
        let started = seconds_of("2026-12-01T17:20:01.250000000Z").unwrap();
        let finished = seconds_of("2026-12-01T17:20:03.750000000Z").unwrap();
        assert!((finished - started - 2.5).abs() < 1e-6);
        // What is not such a time, and the time that stands for never.
        for not_a_time in [
            "",
            "soon",
            "2026-12-01",
            "2026-13-01T00:00:00Z",
            "0001-01-01T00:00:00Z",
        ] {
            assert_eq!(seconds_of(not_a_time), None, "{not_a_time}");
        }
    }

    #[test]
    fn a_checkers_files_are_staged_whole_where_anyone_may_read_them() {
        let dir = tempfile::tempdir().unwrap();
        let from = dir.path().join("from");
        std::fs::create_dir_all(from.join("cases/deep")).unwrap();
        std::fs::write(from.join("check.py"), "print(1)").unwrap();
        std::fs::write(from.join("cases/deep/one.txt"), "1").unwrap();
        let to = dir.path().join("to/checker");
        copy_dir(&from, &to).unwrap();
        open_to_read(&dir.path().join("to")).unwrap();
        assert_eq!(
            std::fs::read_to_string(to.join("check.py")).unwrap(),
            "print(1)"
        );
        assert_eq!(
            std::fs::read_to_string(to.join("cases/deep/one.txt")).unwrap(),
            "1"
        );
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = |path: &Path| std::fs::metadata(path).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode(&to.join("cases/deep")), 0o755);
            assert_eq!(mode(&to.join("cases/deep/one.txt")), 0o644);
        }
    }

    #[test]
    fn with_no_container_runtime_the_judge_refuses() {
        let judge = CodeJudge::with_docker("/nonexistent/docker");
        assert!(matches!(judge.ready(), Err(JudgeError::NoRuntime(_))));
        let refused = judge
            .check("python@sha256:abc", &task(), "print(1)")
            .unwrap_err();
        assert!(matches!(refused, JudgeError::NoRuntime(_)), "{refused}");
        assert!(refused
            .to_string()
            .contains("not run on this machine directly"));
    }

    /// A stand-in for Docker that lists the containers named and shows
    /// each as the script's `case` for it says.
    #[cfg(unix)]
    fn docker_that_lists(dir: &Path, listed: &[&str], shows: &str) -> CodeJudge {
        use std::os::unix::fs::PermissionsExt;
        let script = dir.join("docker");
        let list = format!("echo {}", listed.join("; echo "));
        std::fs::write(
            &script,
            format!(
                "#!/bin/sh\nfor last; do :; done\ncase \"$1\" in\n  ps) {list};;\n  container) case \"$last\" in\n{shows}\n  esac;;\nesac\n"
            ),
        )
        .unwrap();
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
        CodeJudge::with_docker(script.to_str().unwrap())
    }

    #[cfg(unix)]
    #[test]
    fn a_container_the_runtime_lists_and_says_is_not_there_is_not_one_left_behind() {
        let dir = tempfile::tempdir().unwrap();
        // Three are listed. The first is shown. Of the second the
        // runtime says, as Docker does, that there is none such.
        let gone =
            "    bbb) echo 'Error response from daemon: No such container: bbb' >&2; exit 1;;";
        let judge = docker_that_lists(
            dir.path(),
            &["aaa", "bbb", "ccc"],
            &format!("    aaa) echo aaa;;\n{gone}\n    ccc) echo ccc;;"),
        );
        assert_eq!(judge.containers().unwrap(), ["aaa", "ccc"]);
        // With nothing listed but that one, nothing is left behind.
        let judge = docker_that_lists(dir.path(), &["bbb"], gone);
        assert!(judge.containers().unwrap().is_empty());
        // A container that cannot be shown for any other reason is not
        // taken for one that is gone: it is an error, which says which
        // container and what the runtime said.
        let judge = docker_that_lists(
            dir.path(),
            &["aaa", "ddd"],
            "    aaa) echo aaa;;\n    ddd) echo 'Error response from daemon: the daemon is not answering' >&2; exit 1;;",
        );
        let failed = judge.containers().unwrap_err();
        assert!(
            matches!(&failed, JudgeError::Docker { what, said }
                if what.contains("`ddd`") && said.contains("not answering")),
            "{failed}"
        );
    }
}
