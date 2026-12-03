# Experiments

Each directory is one experiment: its `plan.json`, and under `out/` what running it made: `results.json`, `manifest.json` and `setup.json`.

    cargo run -p graphreact-lab --bin grx-lab -- run experiments/<name>/plan.json experiments/<name>/out

A judging again is a directory of the same kind: its `plan.json`, and under `out/` its `results.json`, `manifest.json`, `setup.json` and `checks.jsonl`, a line for each check made. It reads another experiment's stores and calls no model.

    cargo run -p graphreact-lab --bin grx-lab -- rejudge experiments/<name>/plan.json experiments/<name>/out

A comparison is a directory too: its `plan.json`, and under `out/` its `comparison.json`. It reads results files, of runs or of judgings again, and opens no store, calls no model and runs no checker.

    cargo run -p graphreact-lab --bin grx-lab -- compare experiments/<name>/plan.json experiments/<name>/out

An experiment that adds nodes to the recorded stores of another reads those stores and writes none of them. It looks for them beside its own, or under `--recorded <dir>`.

An experiment's stores are its record. They are kept on the machine that ran it, outside this repository and outside any folder iCloud can sync: in `~/graphreact-lab/stores/<the plan's name>`, or wherever `--stores <dir>` says. The manifest says where.

Run again with the same directories, it carries on from where it stopped, sends nothing that was sent before, and writes the same `results.json` and `manifest.json` once everything is finished.

A run with a real model is started only on Bukola's word. See `docs/lab/README.md`.

| Experiment | What it was | Run with the code at |
| --- | --- | --- |
| `stage-1-smoke` | Qwen3.5 2B on the first ten tasks of HumanEval, then the same ten made afresh. No request said whether to think, and every answer was cut off | d7dd87f. Its plan is that code's: it states neither how much to think nor a context, and the runner as it now stands refuses it |
| `stage-1-again` | The same, with thinking off and the context stated, for all six models | see its `manifest.json` |
| `stage-2-screening` | The screening: each of the six models alone on all 164 tasks of HumanEval and the 200 of the MBPP sample, once, under stage 1 again's settings | see its `manifest.json` |
| `stage-2-under-plus` | A judging again, with no model called: the answers in `stage-2-screening`'s stores put to the checkers of `humaneval-plus` and `mbpp-plus`, which are the same tasks under EvalPlus's tests | see its `manifest.json`. Its `results.json` was written again by the code at 4d9570a, with each answer's tokens and the digest of the task it was judged as, and nothing checked again |
| `stage-2-under-plus-compared` | A comparison, with no model called: the six models' answers of `stage-2-under-plus` set against each other pair by pair, over the 331 tasks | 4d9570a |

`slice-2/prompts.json` is no experiment. It holds every role's prompt as proposed for a real run: the solver's, which is stage 2's, and those of the solver told to plan, the solver's second try, the reviewer and the selector. A test pins each by its version. None has been put to a real model.
