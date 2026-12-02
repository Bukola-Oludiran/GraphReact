//! `grx-lab run <plan.json> <out-dir> [--stores <dir>]`: carry out an
//! experiment, or carry on with one that was begun.
//!
//! The plan is a JSON file: see `graphreact_lab::Plan`. The experiment's
//! `results.json`, `manifest.json` and `setup.json` are written to the
//! directory. Its stores are kept elsewhere, outside any folder iCloud
//! can sync: in the directory `--stores` names, or, without one, in
//! `~/graphreact-lab/stores/<the plan's name>`. Run again with the same
//! directories, it sends nothing that was sent before and judges
//! nothing that was judged.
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

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use graphreact_lab::{Plan, RejudgePlan, Rejudger, Runner};

const USAGE: &str = "usage: grx-lab run <plan.json> <out-dir> [--stores <dir>]\n       grx-lab rejudge <plan.json> <out-dir> [--stores <dir>]";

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

fn run(plan: &str, out: &str, stores: Option<&str>) -> Result<(), String> {
    let plan = Plan::load(Path::new(plan)).map_err(|error| error.to_string())?;
    let stores = match stores {
        Some(dir) => PathBuf::from(dir),
        None => default_stores(&plan.name)?,
    };
    println!("stores:   {}", stores.display());
    let report = Runner::new(plan, out)
        .with_stores(stores)
        .run()
        .map_err(|error| error.to_string())?;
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

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (command, plan, out, stores) = match args.as_slice() {
        [command, plan, out] => (command, plan, out, None),
        [command, plan, out, flag, stores] if flag == "--stores" => {
            (command, plan, out, Some(stores.as_str()))
        }
        _ => {
            eprintln!("{USAGE}");
            return ExitCode::from(2);
        }
    };
    let done = match command.as_str() {
        "run" => run(plan, out, stores),
        "rejudge" => rejudge(plan, out, stores),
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
