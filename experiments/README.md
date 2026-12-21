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

`slice-2` holds the plans of slice 2's real runs, each in a directory of its own. **Run A was made on 3 December with the code at edbafea: `a-replay`, `a-scratch` and their comparison `a-compared`, each with its `out`. The two solo runs were made the same day with the code at 2eec6ab: `solo-1`, `solo-2` and `solo-compared`. They agree on all 331 tasks, so `solo-1` is Qwen3.5 2B's solo baseline. `solo-smol-phi` and its two comparisons were made that day at 2c5755b. Run B was made that day too, every plan named `b-` below, each with its `out`: Qwen3.5 2B's at c1cf41d, and SmolLM3-3B's and Phi-4-mini's at db100ec. What they show is in `docs/lab/README.md`, under "Run B". On 4 December: `solo-smol-phi-2` and its two comparisons at 1d6253e; the thirteen judgings again, named `-judged-stripped` and `-judged-loosely`, at 4787800, with no model called, but for `b-plan-smol-judged-stripped`, which was made again at c2caea2 so that its manifest names its code; and every plan named `c-`, at 4787800, each with its `out`. What those show is in `docs/lab/README.md`, under "After run B" and "On recorded answers". And later that day, at cb59535, with no model called: the three judgings named `-judged-in-words`, `c-three-gate-stripped`, and the comparisons `c-compared-select-in-words` and `c-compared-stripped`, each with its `out`. What those show is under "The last ruling of 4 December". The coding experiments ended there, by Bukola's word, and "Runs A to C: a short summary, with every limit" gathers them. The thinking arm, `think-qwen` and `think-smol`, was left in no run.** Each asks as `stage-2-screening` did, over the 331 tasks of `humaneval-plus` and `mbpp-plus`, and `crates/graphreact-lab/tests/plans.rs` holds each to what Bukola ruled.

| Plan | What it is |
| --- | --- |
| `a-replay` | Run A. Reviewer A added to `stage-2-screening`'s store of Qwen3.5 2B, by replay |
| `a-scratch` | Run A. The same solver and reviewer, from scratch |
| `a-compared` | Run A's comparison, with no model called: solo as recorded, `a-replay` and `a-scratch`. The pair of the last two says on how many of the 331 tasks they agree, and names each that differs |
| `solo-1`, `solo-2` | Qwen3.5 2B alone, from scratch, twice, as `stage-2-screening` ran it. Told on 3 December, to find why run A's from-scratch half wrote eight other drafts. Where the two agree, `solo-1` is Qwen3.5 2B's solo baseline from then on |
| `solo-compared` | Their comparison, with no model called: solo as stage 2 recorded it, `solo-1`, `solo-2` and `a-scratch` |
| `solo-smol-phi` | SmolLM3-3B and then Phi-4-mini, each alone, from scratch, once: `solo-1` with its name and its models changed. Told on 3 December, after the two solo runs. It is those two models' solo baseline |
| `solo-compared-smol`, `solo-compared-phi` | Its comparison with stage 2's record under the stricter tests, one for each of the two, with no model called |
| `b-reviewer-a-qwen`, `b-reviewer-b-qwen`, `b-gate-qwen` | Run B, for Qwen3.5 2B. Reviewer A, reviewer B and the gate, each added to `solo-1`'s store by replay |
| `b-reviewer-a`, `b-reviewer-b`, `b-gate` | Run B, for SmolLM3-3B and Phi-4-mini. The same three, each added to `solo-smol-phi`'s two stores by replay |
| `b-plan-qwen`, `b-plan-smol`, `b-plan-phi` | Run B. Plan-then-code from scratch, under 1,536 tokens |
| `b-compared-qwen`, `b-compared-smol`, `b-compared-phi` | Run B's comparisons, one for each model: solo, plan-then-code, reviewer A, reviewer B and the gate, each two set against each other |
| `think-qwen`, `think-smol` | The thinking arm, at 3,072 tokens and `medium`, on the hundred tasks of `subset-100.json`. In neither run |
| `solo-smol-phi-2` | SmolLM3-3B and then Phi-4-mini alone a second time: `solo-smol-phi` under another name. Told on 4 December, to see whether each repeats itself |
| `solo-compared-smol-2`, `solo-compared-phi-2` | Its comparison with the first run, one for each of the two, with no model called |
| `solo-1-judged-stripped`, `solo-smol-phi-judged-stripped`, `b-plan-qwen-judged-stripped`, `b-plan-smol-judged-stripped`, `b-plan-phi-judged-stripped`, `b-reviewer-a-qwen-judged-stripped`, `b-reviewer-a-judged-stripped`, `b-reviewer-b-qwen-judged-stripped`, `b-reviewer-b-judged-stripped`, `b-gate-qwen-judged-stripped`, `b-gate-judged-stripped` | Run B's fifteen arms judged again, each under its own sets, with the tests a model appended after its function taken out. No model called. An answer the rule leaves as it was keeps its verdict |
| `b-reviewer-b-qwen-judged-loosely`, `b-reviewer-b-judged-loosely` | Reviewer B's arms judged again with its unreadable reviews read by the looser rule, and the revisions that recovers judged. No model called |
| `c-three-gate` | The recorded solo answers of Qwen3.5 2B, SmolLM3-3B and Phi-4-mini handed to a selecting gate. No model called: the gate's checks and the judge's are all it makes |
| `c-three-select-qwen`, `c-three-select-smol`, `c-three-select-phi` | The same three recorded answers shown to a selector, once with each of the three models selecting. Its choice is read loosely. The selector is the only model asked |
| `c-phi-reviews-qwen`, `c-phi-reviews-smol` | Reviewer B with Phi-4-mini reviewing, added by replay to the solo store of Qwen3.5 2B and of SmolLM3-3B. The drafting model is asked nothing |
| `c-compared` | A comparison, with no model called: Phi-4-mini alone, Phi-4-mini with the gate, the selecting gate, the two arms Phi-4-mini reviews, and the ceiling, which passes a task where any of the three models alone passed it |
| `c-compared-select` | A comparison, with no model called: Phi-4-mini alone, Phi-4-mini with the gate, and the three selecting arms |
| `c-three-select-qwen-judged-in-words`, `c-three-select-smol-judged-in-words`, `c-three-select-phi-judged-in-words` | Each selector's store judged again with a choice given in words read by rule `choice-in-words/1`, and the answer so named put to the judge. No model called. A task whose choice the run read keeps its verdict |
| `c-compared-select-in-words` | A comparison, with no model called: Phi-4-mini alone, Phi-4-mini with the gate, and the three selecting arms with worded choices read |
| `c-three-gate-stripped` | `c-three-gate` again, with each recorded answer handed in without the tests its model appended, by rule `appended/1`. No model called |
| `c-compared-stripped` | A comparison, with no model called: Phi-4-mini alone and with the gate, each judged without appended tests, the selecting gate on stripped answers, and the ceiling so judged |

**Every plan here that had not been run by 3 December names the version of Ollama it is to be run under, 0.40.19, as each model's `runtime_version`.** The runner asks the server before a store's work, and makes no call under another version, or for a plan that names none. Run A's two plans name none and stand as run.

For SmolLM3-3B and Phi-4-mini solo was at first not to be run again, and was to be `stage-2-under-plus`. By the ruling of 3 December that followed the two solo runs it is `solo-smol-phi`, and `stage-2-under-plus` is what that run is set against. Its `results.json` was written once more on 3 December, so that each task's line holds the digest of its answer. No answer was put to a checker for it, and `checks.jsonl` is byte for byte as it was.

A plan that adds nodes is run from its own directory, and finds the recorded stores beside its own:

    cargo run -p graphreact-lab --bin grx-lab -- run experiments/slice-2/a-replay/plan.json experiments/slice-2/a-replay/out

`slice-2/prompts.json` is no experiment. It holds every role's prompt as proposed: the solver's, which is stage 2's, and those of the solver told to plan, the solver's second try, reviewer A, reviewer B and the selector. A test pins each by its version. The solver's and reviewer A's have been put to a real model. Reviewer B's first instruction is as Bukola ruled it on 3 December. The plans hold the same words, and a test holds them to this file.

`slice-2/subset-100.json` is the fixed hundred: of the 331 tasks, those whose names have the smallest SHA-256.

`needles` holds the swarm of Needles: Needle 3 of Cactus Compute, asked for calls of tools in a container with no network. An experiment of calls is a directory of the same kind as a run. Beside its results it leaves `replies.md`: thirty raw replies drawn by the plan's seed, which are read by hand before any count is reported.

    cargo run -p graphreact-lab --bin grx-lab -- calls experiments/needles/<name>/plan.json experiments/needles/<name>/out

| Plan | What it is | Run with the code at |
| --- | --- | --- |
| `level-1` | No experiment. The 300 tasks of level 1, set `level-1/2`, as `grx-lab level1` writes them, with the three requests kept aside for level 3 and the thirty tasks that were read by hand | |
| `b-mobile-actions` | Run B. Needle 3 on the 961 evaluation rows of Mobile Actions, each tool's properties in the row's own order. The rows are not in the repository: see "Downloads" in `docs/lab/README.md` | 8ef55ce |
| `f-needle3` | Run F. Needle 3 on the 300 tasks of level 1 under seven lists of tools, with the list of five made again | 8ef55ce |
| `f-needle3-compared` | F's comparison, with no model called: the seven lists pair by pair. Two of the pairs were named before the run | 8ef55ce |
| `b-mobile-actions-alphabet` | B again: the same 961 rows, with each tool's properties in the alphabet's order of their names. Arm `rows-alphabet` | efcaf5a |
| `b-compared` | The comparison of B and B again, with no model called. Its one pair was named before B again was run | efcaf5a |
| `g-router` | Run 1 of the team of Needles, on Bukola's word of 7 December. Needle 3 asked once for each of the 300 tasks, shown the seven router tools and nothing else. Judged by `right-route/1`: right by domain, right by service, and right by either | 38f5801 |
| `g-router-scored` | No run. The first plan of `grx-lab team-credit`, which reads run F and `g-router` and writes `out/team-credit.json` under rule `team-credit/1`: the router's score, and what two numbers alone predict of the team. It was written before run 2, so what predicts cannot have read what it predicts | the file names no commit. It was made by the program built at 312c131 |
| `g-specialists` | Run 2. The 301 cells of the specialists' table that no record held: each of the 60 requests that no tool serves at the five specialists run F did not show it to, and the one task that accepts a phone tool at the phone specialist. Six arms, `at-home` to `at-clock` | 4ce3f49 |
| `g-team` | Run 3. The team: a dispatcher, the router, six specialists. A reply is taken from the records of `g-router`, `g-specialists` and `f-needle3` where the request is the same to the byte, and asked for where it is not: 386 taken and 36 asked. One task is open at a time. A first attempt, from 4ce3f49, stood still and left nothing here: its store is kept at `~/graphreact-lab/stores/needles-g-team-stalled-2026-12-07` | 2aad307 |
| `g-credit` | No run. The second plan of `grx-lab team-credit`: the first, with the table and the team read too. It writes `out/team-credit.json`: the structures, the team against one Needle with all 60, the two games, each specialist's worth behind three routers, the blame table, and success and blame for the seven nodes that ask | the file names no commit. It was made by the program built at 2aad307 |
| `g-what-if` | No run. The third plan of `grx-lab team-credit`, and `g-credit`'s plan to the byte: the same records, read under rule `team-credit/2`. It writes `out/team-credit.json`: all that `g-credit`'s file says, to the same figures, and two parts more. The first is two teams that were not run: a team whose router is one Needle with all 60, and the real router with perfect specialists, each set against one Needle with all 60 and against the real team, task by task, with its blame table. The second is what each structure costs in calls, in time and in prefix tokens a task | the file names no commit. It was made by the program built at 7f6cf05, and made again at 4cc3446 with no byte changed |

`g-router` and `g-specialists` are experiments of calls. The team and its credit have commands of their own. `team-foresee` asks no model: it says how many requests a run of the team would take from a record and how many it would ask. `team` is a real run, and is started only on Bukola's word. `team-credit` asks no model.

    cargo run -p graphreact-lab --bin grx-lab -- team-foresee experiments/needles/g-team/plan.json experiments/needles/g-team/out
    cargo run -p graphreact-lab --bin grx-lab -- team experiments/needles/g-team/plan.json experiments/needles/g-team/out
    cargo run -p graphreact-lab --bin grx-lab -- team-credit experiments/needles/g-credit/plan.json experiments/needles/g-credit/out
    cargo run -p graphreact-lab --bin grx-lab -- team-credit experiments/needles/g-what-if/plan.json experiments/needles/g-what-if/out

`credit` holds the credit line of 6 December: how much of what run C's structure passes is owed to each of its four nodes. **No model is called by anything here.** Each of the fourteen plans is `slice-2/c-three-gate-stripped` word for word but for its name, the stores it leaves out, and for seven the kind of its structure. A test holds that.

| Plan | What it is | Run with the code at |
| --- | --- | --- |
| `gate-q`, `gate-s`, `gate-p`, `gate-qs`, `gate-qp`, `gate-sp`, `gate-qsp` | The selecting gate on the recorded stripped answers of a set of the three families. The letters say which are handed in: `q` Qwen3.5 2B, `s` SmolLM3-3B, `p` Phi-4-mini. A family that is not named has its store marked `left_out`: it keeps its place and hands in nothing. `gate-qsp` is run C made again | 76fce68 |
| `first-q`, `first-s`, `first-p`, `first-qs`, `first-qp`, `first-sp`, `first-qsp` | The same seven with the gate left out: a node takes the first answer in the gate's order and checks nothing | 76fce68 |
| `shares` | No run. The plan of `grx-lab credit`, which reads the fourteen results and writes `out/credit.json`: the passes of each structure, what is lost when a node is left out, the Shapley values with their working, the fitted weights, and success and blame task by task | 76fce68 |
| `shares-2` | No run. The first plan word for word, with three other stores named to read checks from: the gate that was added to each family's own store on 3 December, in `slice-2/b-gate-qwen` and `slice-2/b-gate`. It writes `out/credit.json` under rule `credit/2`: everything the first says, and with it each structure replayed under every order of its families, the difference between two families' Shapley values, and a second fit. The first file is kept as it was | 7e80747 |
| `checks-pqs` | A run in containers, with no model asked, made on Bukola's word of 7 December: the 29 gate checks that no record held. It is `gate-qsp` word for word but for its name, the order it names the families in, and its tasks, which are the 29. Named Phi-4-mini, Qwen3.5 2B, SmolLM3-3B, each of those tasks shows first the answer whose check was missing | 532d41e |
| `shares-3` | No run. The second plan word for word, with the store of `checks-pqs` named beside the three. It writes `out/credit.json` under rule `credit/3`: everything the second says, with each figure under every order as one number, and each order of two families or more set against its first family alone, task by task, with an interval. The first two files are kept as they were | 94f0952 |

    cargo run -p graphreact-lab --bin grx-lab -- credit experiments/credit/shares/plan.json experiments/credit/shares/out
    cargo run -p graphreact-lab --bin grx-lab -- credit experiments/credit/shares-2/plan.json experiments/credit/shares-2/out
    cargo run -p graphreact-lab --bin grx-lab -- credit experiments/credit/shares-3/plan.json experiments/credit/shares-3/out
