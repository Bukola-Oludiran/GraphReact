# Runtime and research branches

The default branch is `master`. The application runtime and the research kernel share a Rust workspace. Each has its own execution model.

| If you want to… | Start with | Storage |
| --- | --- | --- |
| Run Python, JavaScript or Go nodes from a graph | [CLI](../crates/graphreact-cli/) and [core](../crates/graphreact-core/) | [Runtime persistence](../crates/graphreact-persistence/) · format 1 |
| Change a graph during execution, replay a log or branch a run | [Kernel](../crates/graphreact-kernel/) and [kernel tests](../crates/graphreact-kernel/tests/) | [Kernel store](../crates/graphreact-kernel-store/) · format 8, local only |
| Run paired comparisons or inspect saved answers | [Lab](../crates/graphreact-lab/) and [replay guide](replay/README.md) | The lab uses the kernel store. The offline viewer reads a copy of the results. |

## What came together

The branches form one chain. The table lists the last commit of each stage as reviewed for integration.

| Stage | Last commit | Contribution |
| --- | --- | --- |
| `kernel/slice-1` | `4e5d2227` | Typed connections, mailboxes, graph changes and recovery |
| `kernel/slice-2` | `0723118f` | Authority, consent, resource budgets and run limits |
| `kernel/slice-3` | `22c9caf7` | Scoring, replay and branching |
| `kernel/slice-4` | `f65dd430` | Queue limits, backpressure and deadlines |
| `kernel/slice-5` | `25b9d8f6` | Timers and schedules |
| `kernel/slice-6` | `f70a0758` | Failure handling, retries and suspension |
| `kernel/slice-7` | `6218af7f` | Snapshots, archives, version changes and migration |
| `lab/slice-1` | `266daf54` | Model adapters, tasks, scoring and recorded runs |
| `lab/slice-2` | `0c9fc70a` | Agent structures, comparisons and credit assignment |
| `lab/needles-1` | `b25ad592` | Tool selection, routing experiments, specialist replies and cost comparisons |

The final lab tip contains every preceding stage. The README refresh was already on `master`. The integration keeps the original branch history, the experiment fixtures, and the [pinned Pi source and catalogue](../vendor/README.md) used for container builds. Reading the replay does not run Pi or start a container.

## Why there are two stores

On the research branch, the persistence crate evolved from format 1 to format 8. Its only migration reads research format 7. Replacing the application store would leave existing format-1 deployments without a migration.

The integrated workspace keeps the original application persistence and durable runtime. The kernel and lab use a separate local crate named `graphreact-kernel-store`. Their Cargo manifests alias it as `graphreact-persistence` so existing research imports still work. The cluster implementation stays with the application runtime.

Keep the directories separate, including for tests. The [migration code](../crates/graphreact-kernel-store/src/migrate.rs) copies a format-7 research store to a new location. It cannot convert application deployments. The historical notes use the old crate name.

## Verify locally

From the repository root, inspect the dependents of each store and run the local suites.

```sh
cargo tree --locked -i graphreact-kernel-store --depth 1
cargo tree --locked -i graphreact-persistence --depth 1
cargo test --locked -p graphreact-core -p graphreact-persistence -p graphreact-durable-runtime
cargo test --locked -p graphreact-kernel-store -p graphreact-kernel
cargo test --locked -p graphreact-lab --lib --bins \
  --test acceptance --test adapter --test outcomes --test compare \
  --test credit --test credit_plans --test needle_plans --test plans \
  --test team_credit --test team_plans
python3 docs/replay/build.py --check
```

The lab command uses fixtures and temporary loopback servers. It does not call a live model. Additional lab suites use Docker and prebuilt images. Check the prerequisites at the top of each [integration test](../crates/graphreact-lab/tests/) before running the full workspace. The cluster test needs PostgreSQL and an S3-compatible service.

The [lab notebook](lab/README.md) also discusses experiments with changing organisations. The Needle results compare fixed configurations. They do not establish that a team which changes its own structure performs better.
