//! `grx-lab run <plan.json> <out-dir> [--stores <dir>] [--recorded <dir>]`:
//! carry out an experiment, or carry on with one that was begun.
//!
//! The plan is a JSON file: see `graphreact_lab::Plan`. The experiment's
//! `results.json`, `manifest.json` and `setup.json` are written to the
//! directory. Its stores are kept elsewhere, outside any folder iCloud
//! can sync: in the directory `--stores` names, or, without one, in
//! `~/graphreact-lab/stores/<the plan's name>`. Run again with the same
//! directories, it sends nothing that was sent before and judges
//! nothing that was judged.
//!
//! Where the plan adds nodes to the recorded stores of another
//! experiment, those are looked for in `<dir>/<that experiment's name>`
//! for the directory `--recorded` names, or, without one, beside this
//! experiment's own stores. They are only read.
//!
//! `grx-lab rejudge <plan.json> <out-dir> [--stores <dir>]`: put the
//! answers an experiment's stores hold to another set's checkers.
//!
//! The plan is a JSON file: see `graphreact_lab::RejudgePlan`. The
//! stores are those of the experiment it names: in the directory
//! `--stores` names, or, without one, in
//! `~/graphreact-lab/stores/<that experiment's name>`. They are only
//! read, and no model is called. `results.json`, `manifest.json`,
//! `setup.json` and `checks.jsonl` are written to the directory. Run
//! again, it checks nothing that was checked.
//!
//! `grx-lab compare <plan.json> <out-dir>`: set arms against each other
//! over the same tasks.
//!
//! The plan is a JSON file: see `graphreact_lab::ComparePlan`. Each arm
//! is read from a results file, of a run or of a judging again. No
//! store is opened, no model is called and no checker is run.
//! `comparison.json` is written to the directory, and the same results
//! and plan give the same bytes.
//!
//! `grx-lab level1 <seed> <out-dir>`: make the level 1 tasks of the
//! simulated world from a seed.
//!
//! `tasks.jsonl`, `set.json` and `thirty.md` are written to the
//! directory: the 300 tasks, what the set is, and thirty of the tasks
//! written out to be checked by hand. The same seed gives the same
//! bytes. No model is called.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use graphreact_lab::{compare, level1, ComparePlan, Plan, RejudgePlan, Rejudger, Runner};

const USAGE: &str = "usage: grx-lab run <plan.json> <out-dir> [--stores <dir>] [--recorded <dir>]\n       grx-lab rejudge <plan.json> <out-dir> [--stores <dir>]\n       grx-lab compare <plan.json> <out-dir>\n       grx-lab level1 <seed> <out-dir>";

/// Where an experiment's stores are kept when the host names no place:
/// under the home directory, in a folder of the lab's own, by the
/// experiment's name.
fn default_stores(experiment: &str) -> Result<PathBuf, String> {
    let home = std::env::var_os("HOME")
        .ok_or("there is no HOME to keep the stores under; name a place with --stores")?;
    let name: String = experiment
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '.' || c == '-' {
                c
            } else {
                '-'
            }
        })
        .collect();
    Ok(Path::new(&home)
        .join("graphreact-lab")
        .join("stores")
        .join(name))
}

fn run(plan: &str, out: &str, stores: Option<&str>, recorded: Option<&str>) -> Result<(), String> {
    let plan = Plan::load(Path::new(plan)).map_err(|error| error.to_string())?;
    let stores = match stores {
        Some(dir) => PathBuf::from(dir),
        None => default_stores(&plan.name)?,
    };
    println!("stores:   {}", stores.display());
    let mut runner = Runner::new(plan, out).with_stores(stores);
    if let Some(dir) = recorded {
        runner = runner.with_recorded(dir);
    }
    let report = runner.run().map_err(|error| error.to_string())?;
    println!(
        "sent {} tasks and judged {} runs, over {} stores",
        report.sent,
        report.judged,
        report.stores.len()
    );
    println!("results:  {}", report.results.display());
    println!("manifest: {}", report.manifest.display());
    Ok(())
}

fn rejudge(plan: &str, out: &str, stores: Option<&str>) -> Result<(), String> {
    let plan = RejudgePlan::load(Path::new(plan)).map_err(|error| error.to_string())?;
    let stores = match stores {
        Some(dir) => PathBuf::from(dir),
        None => default_stores(&plan.of)?,
    };
    println!("stores read: {}", stores.display());
    let report = Rejudger::new(plan, out, stores)
        .run()
        .map_err(|error| error.to_string())?;
    println!(
        "put {} answers to a checker, over {} stores, and called no model",
        report.checked,
        report.stores.len()
    );
    println!("results:  {}", report.results.display());
    println!("manifest: {}", report.manifest.display());
    Ok(())
}

fn compared(plan: &str, out: &str) -> Result<(), String> {
    let plan = ComparePlan::load(Path::new(plan)).map_err(|error| error.to_string())?;
    let report = compare(&plan, Path::new(out)).map_err(|error| error.to_string())?;
    println!(
        "set {} pairs of arms against each other, and called no model",
        report.pairs
    );
    println!("comparison: {}", report.comparison.display());
    Ok(())
}

fn level_one(seed: &str, out: &str) -> Result<(), String> {
    let seed: u64 = seed
        .parse()
        .map_err(|_| format!("`{seed}` is not a seed: a whole number"))?;
    let tasks = level1::write(seed, Path::new(out)).map_err(|error| error.to_string())?;
    println!(
        "made {} tasks from seed {seed}, and called no model",
        tasks.len()
    );
    for file in [level1::TASKS_FILE, level1::SET_FILE, level1::THIRTY_FILE] {
        println!("{}", Path::new(out).join(file).display());
    }
    Ok(())
}

/// What a command was given beyond its plan and its directory: the
/// directory after each flag it takes. `None` for a flag it does not
/// take, a flag given twice, or a flag with no directory after it.
fn flags<'a>(given: &'a [String], taken: &[&str]) -> Option<Vec<Option<&'a str>>> {
    let mut found = vec![None; taken.len()];
    let mut rest = given.iter();
    while let Some(flag) = rest.next() {
        let at = taken.iter().position(|taken| taken == flag)?;
        if found[at].is_some() {
            return None;
        }
        found[at] = Some(rest.next()?.as_str());
    }
    Some(found)
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [command, plan, out, given @ ..] = args.as_slice() else {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    };
    let done = match (command.as_str(), given) {
        ("run", given) => match flags(given, &["--stores", "--recorded"]).as_deref() {
            Some([stores, recorded]) => run(plan, out, *stores, *recorded),
            _ => {
                eprintln!("{USAGE}");
                return ExitCode::from(2);
            }
        },
        ("rejudge", given) => match flags(given, &["--stores"]).as_deref() {
            Some([stores]) => rejudge(plan, out, *stores),
            _ => {
                eprintln!("{USAGE}");
                return ExitCode::from(2);
            }
        },
        ("compare", []) => compared(plan, out),
        ("level1", []) => level_one(plan, out),
        ("compare" | "level1", _) => {
            eprintln!("{USAGE}");
            return ExitCode::from(2);
        }
        _ => {
            eprintln!("grx-lab: there is no `{command}`\n{USAGE}");
            return ExitCode::from(2);
        }
    };
    match done {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("grx-lab: {error}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::flags;

    fn given(words: &[&str]) -> Vec<String> {
        words.iter().map(|word| (*word).to_owned()).collect()
    }

    #[test]
    fn a_flag_is_followed_by_its_directory_and_may_be_given_once() {
        let taken = ["--stores", "--recorded"];
        assert_eq!(flags(&given(&[]), &taken), Some(vec![None, None]));
        assert_eq!(
            flags(&given(&["--recorded", "r", "--stores", "s"]), &taken),
            Some(vec![Some("s"), Some("r")])
        );
        assert_eq!(
            flags(&given(&["--stores", "s"]), &taken),
            Some(vec![Some("s"), None])
        );
        // A flag the command does not take, one with nothing after it,
        // one given twice, and a word that is no flag.
        assert_eq!(flags(&given(&["--recorded", "r"]), &["--stores"]), None);
        assert_eq!(flags(&given(&["--stores"]), &taken), None);
        assert_eq!(
            flags(&given(&["--stores", "a", "--stores", "b"]), &taken),
            None
        );
        assert_eq!(flags(&given(&["somewhere"]), &taken), None);
    }
}
