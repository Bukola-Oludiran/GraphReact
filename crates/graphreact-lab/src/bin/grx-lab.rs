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
//! `grx-lab credit <plan.json> <out-dir>`: work out how much of what a
//! structure passes is owed to each of its nodes.
//!
//! The plan is a JSON file: see `graphreact_lab::credit::CreditPlan`.
//! It names the results of a structure for every set of its families,
//! with the node that takes an answer and with the first answer taken
//! in its place. It may name other stores whose gate made the taker's
//! check, to read what that check made of the same answers. They are
//! only read, with the manifest beside each: no store is opened, no
//! model is called and no checker is run. `credit.json` is written to
//! the directory, and the same results give the same file.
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
//! `tasks.jsonl`, `set.json`, `thirty.md` and
//! `kept-aside-for-level-3.jsonl` are written to the directory: the 300
//! tasks, what the set is, thirty of the tasks written out to be checked
//! by hand, and the tasks the seed drew that were taken out. The same
//! seed gives the same bytes. No model is called.
//!
//! `grx-lab calls <plan.json> <out-dir> [--stores <dir>]`: carry out an
//! experiment of calls, or carry on with one that was begun.
//!
//! The plan is a JSON file: see `graphreact_lab::calls::CallsPlan`. It
//! names who is asked, the tasks and the arms. Each arm has a store of
//! its own, kept as a run's stores are. `results.json`, `manifest.json`,
//! `setup.json` and `replies.md` are written to the directory: the last
//! is thirty raw replies drawn by the plan's seed, to be read by hand
//! before any count is reported. **This calls the model the plan
//! names.**
//!
//! `grx-lab team <plan.json> <out-dir> [--stores <dir>]`: carry out a
//! team of Needles on a set of the world's tasks, or carry on with a
//! run that was begun.
//!
//! The plan is a JSON file: see `graphreact_lab::teamrun::TeamPlan`. It
//! names who is asked, the tasks, and the stores whose recorded replies
//! are taken in place of a call where the request is the same to the
//! byte. The team has one store, kept as a run's stores are.
//! `results.json`, `manifest.json`, `setup.json` and `replies.md` are
//! written to the directory. **This calls the model the plan names**,
//! for every request no record holds.
//!
//! `grx-lab team-foresee <plan.json> <out-dir>`: say what a run of the
//! team would ask of the model, by the records its plan names. The
//! set, the plan's two files of the model and the records are read.
//! Nothing is made, nothing is sent and no model is called.
//! `foreseen.json` is written to the directory: how many requests are
//! on record, and each request that is on none.
//!
//! `grx-lab team-credit <plan.json> <out-dir>`: score a team's router
//! and work out the credit and the blame of its nodes.
//!
//! The plan is a JSON file: see
//! `graphreact_lab::teamcredit::TeamCreditPlan`. It names the results
//! of one Needle with every tool, of each task with its own domain's
//! tools, of the router asked alone, and, where they are made, of the
//! specialists' table and of the team. They are only read: no store is
//! opened and no model is called. `team-credit.json` is written to the
//! directory, and the same results give the same file.
//!
//! `grx-lab needle-ask <plan.json> <words> [<tool> ... | --tools-file
//! <file>]`: one request made by hand to the model a plan of calls
//! names, in a container as a run makes them, with the world's tools
//! named or a file that holds a list of tools. What was asked and what
//! came back are printed. Nothing is recorded and nothing is counted. A
//! request whose words are a task's of the plan's own set is refused: a
//! request by hand keeps off a set's own rows. **This calls the model
//! the plan names.**

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use graphreact_lab::calls::{CallsPlan, CallsRunner};
use graphreact_lab::credit::{credit, CreditPlan};
use graphreact_lab::teamcredit::{team_credit, TeamCreditPlan};
use graphreact_lab::teamrun::{TeamPlan, TeamRunner, FORESEEN};
use graphreact_lab::{
    compare, level1, tool_list, ComparePlan, Plan, RejudgePlan, Rejudger, Runner, ASK, FACTS,
};
use graphreact_persistence::{DurableEffectAdapter, EffectId};

const USAGE: &str = "usage: grx-lab run <plan.json> <out-dir> [--stores <dir>] [--recorded <dir>]\n       grx-lab rejudge <plan.json> <out-dir> [--stores <dir>]\n       grx-lab compare <plan.json> <out-dir>\n       grx-lab credit <plan.json> <out-dir>\n       grx-lab level1 <seed> <out-dir>\n       grx-lab calls <plan.json> <out-dir> [--stores <dir>]\n       grx-lab team <plan.json> <out-dir> [--stores <dir>]\n       grx-lab team-foresee <plan.json> <out-dir>\n       grx-lab team-credit <plan.json> <out-dir>\n       grx-lab needle-ask <plan.json> <words> [<tool> ... | --tools-file <file>]";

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

fn credited(plan: &str, out: &str) -> Result<(), String> {
    let plan = CreditPlan::load(Path::new(plan)).map_err(|error| error.to_string())?;
    let report = credit(&plan, Path::new(out)).map_err(|error| error.to_string())?;
    println!(
        "read {} structures of {} tasks each, and called no model",
        report.structures, report.tasks
    );
    println!("credit: {}", report.credit.display());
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
    for file in [
        level1::TASKS_FILE,
        level1::SET_FILE,
        level1::THIRTY_FILE,
        level1::ASIDE_FILE,
    ] {
        println!("{}", Path::new(out).join(file).display());
    }
    Ok(())
}

fn plan_dir(plan: &str) -> PathBuf {
    Path::new(plan)
        .parent()
        .map_or_else(|| PathBuf::from("."), Path::to_owned)
}

fn calls(plan_path: &str, out: &str, stores: Option<&str>) -> Result<(), String> {
    let plan = CallsPlan::load(Path::new(plan_path)).map_err(|error| error.to_string())?;
    let stores = match stores {
        Some(dir) => PathBuf::from(dir),
        None => default_stores(&plan.name)?,
    };
    println!("stores:   {}", stores.display());
    let report = CallsRunner::new(plan, plan_dir(plan_path), out, stores)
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
    println!("replies:  {}", report.replies.display());
    Ok(())
}

fn team(plan_path: &str, out: &str, stores: Option<&str>) -> Result<(), String> {
    let plan = TeamPlan::load(Path::new(plan_path)).map_err(|error| error.to_string())?;
    let stores = match stores {
        Some(dir) => PathBuf::from(dir),
        None => default_stores(&plan.name)?,
    };
    println!("stores:   {}", stores.display());
    let report = TeamRunner::new(plan, plan_dir(plan_path), out, stores)
        .run()
        .map_err(|error| error.to_string())?;
    println!(
        "foreseen: {} requests on record and {} to ask",
        report.foreseen.requests_on_record,
        report.foreseen.to_ask.len()
    );
    println!(
        "sent {} tasks and judged {} runs; of {} requests the nodes made, {} were answered from a record and {} were asked of the model",
        report.sent,
        report.judged,
        report.requests,
        report.taken_from_a_record,
        report.requests - report.taken_from_a_record
    );
    println!("results:  {}", report.results.display());
    println!("manifest: {}", report.manifest.display());
    println!("replies:  {}", report.replies.display());
    Ok(())
}

fn team_foreseen(plan_path: &str, out: &str) -> Result<(), String> {
    let plan = TeamPlan::load(Path::new(plan_path)).map_err(|error| error.to_string())?;
    let most = plan.asks_at_most;
    // No store is opened: the runner is given no place of its own.
    let foreseen = TeamRunner::new(plan, plan_dir(plan_path), out, out)
        .foresee()
        .map_err(|error| error.to_string())?;
    println!(
        "of {} tasks: {} requests are on record, {} are on none and would be asked of the model, and the route of {} tasks is not known; no model was called",
        foreseen.tasks,
        foreseen.requests_on_record,
        foreseen.to_ask.len(),
        foreseen.tasks_whose_route_is_not_known
    );
    match most {
        Some(most) => println!(
            "the plan lets the model be asked {most} at the most: the run would be {}",
            if foreseen.at_most() > most {
                "refused"
            } else {
                "made"
            }
        ),
        None => println!("the plan states no limit on what the model is asked"),
    }
    std::fs::create_dir_all(out).map_err(|error| format!("{out}: {error}"))?;
    let path = Path::new(out).join(FORESEEN);
    let said = serde_json::to_string_pretty(&foreseen).map_err(|error| error.to_string())?;
    std::fs::write(&path, said + "\n").map_err(|error| format!("{}: {error}", path.display()))?;
    println!("foreseen: {}", path.display());
    Ok(())
}

fn team_credited(plan: &str, out: &str) -> Result<(), String> {
    let plan = TeamCreditPlan::load(Path::new(plan)).map_err(|error| error.to_string())?;
    let report = team_credit(&plan, Path::new(out)).map_err(|error| error.to_string())?;
    println!(
        "read {} tasks, {} the specialists' table and {} the team, and called no model",
        report.tasks,
        if report.with_the_table {
            "with"
        } else {
            "without"
        },
        if report.with_the_team {
            "with"
        } else {
            "without"
        },
    );
    println!("credit: {}", report.credit.display());
    Ok(())
}

/// One request made by hand, through the adapter a run would use.
///
/// `first` is the words of the request, with the world's tools named
/// after it, or a file of tools after `--tools-file`. A task of the
/// plan's own set cannot be asked for by its name, and its words are
/// refused.
fn needle_ask(plan_path: &str, first: &str, rest: &[String]) -> Result<(), String> {
    let plan = CallsPlan::load(Path::new(plan_path)).map_err(|error| error.to_string())?;
    let runner = CallsRunner::new(plan, plan_dir(plan_path), ".", ".");
    let request = match (first, rest) {
        (words, _) if words.starts_with("--") => return Err(USAGE.to_owned()),
        (words, [flag, file]) if flag == "--tools-file" => {
            let tools =
                std::fs::read_to_string(file).map_err(|error| format!("{file}: {error}"))?;
            runner.asked_with(FACTS, tools.trim_end().to_owned(), words)
        }
        (words, tools) => {
            let listed = if tools.is_empty() {
                "[]".to_owned()
            } else {
                tool_list(tools).ok_or("one of the tools named is not a tool of the world")?
            };
            runner.asked_with(FACTS, listed, words)
        }
    }
    .map_err(|error| error.to_string())?;
    let (adapter, ..) = runner.adapter().map_err(|error| error.to_string())?;
    println!(
        "asked: {}",
        serde_json::to_string(&request).map_err(|error| error.to_string())?
    );
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|error| error.to_string())?;
    let report = runtime.block_on(adapter.execute(
        &EffectId::derived("by-hand", &[&request.words]),
        ASK,
        &request.to_input(),
    ));
    match &report.result {
        Ok(answer) => println!("reply: {answer}"),
        Err(error) => println!(
            "failed{}: {error}",
            if report.final_failure {
                " for good"
            } else {
                ""
            }
        ),
    }
    println!(
        "counted: {}",
        serde_json::to_string(&report.counters).map_err(|error| error.to_string())?
    );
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
        ("calls", given) => match flags(given, &["--stores"]).as_deref() {
            Some([stores]) => calls(plan, out, *stores),
            _ => {
                eprintln!("{USAGE}");
                return ExitCode::from(2);
            }
        },
        ("team", given) => match flags(given, &["--stores"]).as_deref() {
            Some([stores]) => team(plan, out, *stores),
            _ => {
                eprintln!("{USAGE}");
                return ExitCode::from(2);
            }
        },
        ("needle-ask", tools) => needle_ask(plan, out, tools),
        ("compare", []) => compared(plan, out),
        ("credit", []) => credited(plan, out),
        ("team-credit", []) => team_credited(plan, out),
        ("team-foresee", []) => team_foreseen(plan, out),
        ("level1", []) => level_one(plan, out),
        ("compare" | "credit" | "team-credit" | "team-foresee" | "level1", _) => {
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
    use super::{flags, needle_ask, USAGE};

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

    /// A request by hand keeps off a set's own rows: a task cannot be
    /// asked for by its name, and words that begin as a flag are no
    /// words. Nothing is asked of a model here: with the refusal broken
    /// the task's name is taken for a tool, which the world has not.
    #[test]
    fn a_task_of_the_set_cannot_be_asked_for_by_its_name() {
        let plan = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../experiments/needles/f-needle3/plan.json"
        );
        assert_eq!(
            needle_ask(plan, "--task", &given(&["level-1/turn_on_light/direct-1"])),
            Err(USAGE.to_owned())
        );
    }
}
