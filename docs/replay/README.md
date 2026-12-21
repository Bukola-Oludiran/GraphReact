# Inspect the Needle 3 experiment

[Download the offline replay](GraphReact-Replay.zip?raw=true), extract it and open `GraphReact-Replay.html`. From a clone, open [index.html](index.html) directly. The viewer contains the recorded data and does not contact a model or control any device.

1. Start at task **036**. The single agent calls the vacuum. The router sends the request to Phone, where the specialist selects airplane mode.
2. Choose **Next** to see task **243**. No tool can close a window. The team makes no call. The single agent closes the blinds.
3. Choose **Next** again for task **029**. The team closes the bedroom blinds. The solo agent opens them.
4. Open **Compare teams**. Switch between requests with and without a suitable tool. Clear **Show calculated alternatives** to compare just the recorded configurations.

Task numbers use the one-based order in [the task file](../../experiments/needles/level-1/tasks.jsonl). The navigation starts with six examples before the other requests. Search by task number, words or tool name. The details panel shows the original task ID.

## What was measured

The [solo run](../../experiments/needles/f-needle3/out/results.json) used the `tools-60` configuration. The [team](../../experiments/needles/g-team/out/results.json) used one router with seven choices and six specialist roles. Each specialist saw ten tools. The router could also decline to choose a specialist. All roles used Needle 3.

The [world judge](../../crates/graphreact-lab/src/worldjudge.rs) checked the effects of tool calls in a simulated world. It credited a missing call on an unsupported request. That includes refusals, withheld calls and silence. For three indirect requests, the [task set](../../experiments/needles/level-1/set.json) accepts an alternative action.

| Outcome | Tasks |
| --- | ---: |
| Both passed | 58 |
| Only the solo agent passed | 111 |
| Only the team passed | 46 |
| Neither passed | 85 |

The team consumed 422 model calls when counting reused replies. The [team plan](../../experiments/needles/g-team/plan.json) identifies the earlier runs. Model call counts describe the work represented by the decisions. Many replies came from the recorded stores. Engine times came from runs under different loads. They cannot establish a speed advantage.

## What was calculated

- **Ideal specialists (128 passes).** Keep the original routing decisions. Assume a specialist succeeds on requests in its own domain and makes no call for unsupported requests. A wrong handoff can still fail.
- **Solo agent as router (190 passes).** Use the domain of the solo agent’s selected tool to choose a specialist. Read that specialist’s recorded answer. If there is no usable route, make no call. This calculation represents 543 calls. Seventeen lack cost records.

Neither alternative is a new model run. These results apply to this task set and the recorded policy. They are not a general ranking of single agents and teams.

## Reproduce the numbers

From the repository root, run the following commands. Use a new output folder for the first command.

```sh
cargo run --locked -p graphreact-lab --bin grx-lab -- team-credit \
  experiments/needles/g-what-if/plan.json target/needle-replay
cargo test --locked -p graphreact-lab --test team_plans
python3 docs/replay/build.py --check
```

The Rust command writes `target/needle-replay/team-credit.json`. Compare `structures`, `teams_that_were_not_run` and `cost` with the [saved report](../../experiments/needles/g-what-if/out/team-credit.json). Paths in `read` vary with the checkout. The test compares the report with the recorded inputs. These steps require neither private stores nor model weights.

The Python check verifies the input hashes, joins all 300 task IDs and checks each score by task category. It also verifies that the download and the embedded data match the source. Run `python3 docs/replay/build.py` after updating the records or editing the page. The animated README preview is a capture of selected tasks and the comparison view.
