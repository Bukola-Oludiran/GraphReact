//! `grx-lab run <plan.json> <out-dir>`: carry out an experiment, or carry
//! on with one that was begun.
//!
//! The plan is a JSON file: see `graphreact_lab::Plan`. Everything the
//! experiment makes is under the directory: its stores, `results.json`
//! and `manifest.json`. Run again on the same directory, it sends nothing
//! that was sent before and judges nothing that was judged.

use std::path::Path;
use std::process::ExitCode;

use graphreact_lab::{Plan, Runner};

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [command, plan, out] = args.as_slice() else {
        eprintln!("usage: grx-lab run <plan.json> <out-dir>");
        return ExitCode::from(2);
    };
    if command != "run" {
        eprintln!("grx-lab: there is no `{command}`; usage: grx-lab run <plan.json> <out-dir>");
        return ExitCode::from(2);
    }
    match Plan::load(Path::new(plan)).and_then(|plan| Runner::new(plan, out).run()) {
        Ok(report) => {
            println!(
                "sent {} tasks and judged {} runs, over {} stores",
                report.sent,
                report.judged,
                report.stores.len()
            );
            println!("results:  {}", report.results.display());
            println!("manifest: {}", report.manifest.display());
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("grx-lab: {error}");
            ExitCode::FAILURE
        }
    }
}
