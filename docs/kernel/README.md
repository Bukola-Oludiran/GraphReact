# Kernel design notes

Design for a durable, actor-style kernel for GraphReact, written on 19 November 2026.

The first draft came from reading the code, not running it. It was then checked against the code on the same day: the tests for `graphreact-core`, `graphreact-persistence`, `graphreact-durable-runtime`, `graphreact-hotreload` and `graphreact-grx-parser` were run (all pass, clippy and fmt clean, with the uncommitted scheduler split in place), and the claims below were corrected where the code disagreed. Corrections are marked "Checked" in comparison.md.

## Reading order

1. `pictures.md`: three diagrams of the scheduler, one activation, and a structural change.
2. `target.md`: requirements, principles, the twelve parts, walkthroughs, costs.
3. `comparison.md`: the target against the current crates, known issues, and the thinnest slice.

## Where things stand

| Question | Answer | Source |
| --- | --- | --- |
| Foundation | The durable log and records, with a new actor scheduler | Bukola, 19 Nov |
| PCBPnR, usd-scene-tool, Foundry | Not a consideration for this work; `graphreact-core`, `graphreact-persistence` and `graphreact-durable-runtime` may change or break | Bukola, 19 Nov |
| Reactive runtime | To be retired, not ported | Bukola, 19 Nov |
| Where the kernel lives | A new crate, `graphreact-kernel`, that does not depend on `graphreact-core` | Bukola, 19 Nov |
| Node bodies in the slice | Rust only | Bukola, 19 Nov |
| Authoring style | One handler per node, `fn(ctx, msg) -> Result`, with state, emit and effect on `ctx`. No body render. The existing durable hooks cannot be reused (see comparison.md) | Bukola, 19 Nov |
| Credit assignment | Deferred | Bukola, 19 Nov |
| Prior-art check (LangGraph, Temporal, Restate, Shepherd) | Not done | |

The working tree had an uncommitted scheduler split when this was written: `crates/graphreact-core/src/runtime/scheduler.rs` deleted and `scheduler/` untracked, on `master` at 435d5ef. It is a pure move (same set of functions). The kernel work does not touch it. Ask before touching or committing it.

## Decisions for the slice

Made on 19 November. Each one answers something the first draft left open or got wrong.

**Records**

- New record kinds are appended to `RuntimeRecordV1` as new variants: `StructureChanged` and `MessageDeadLettered`.
- `ActivationCommit` gains one field, `blocked_emits`. That changes the encoding of an existing record, so the log format version goes from 1 to 2 and a version 1 log is refused on open with `UnsupportedVersion`.
- A commit of several records is not atomic on this log: a crash can keep a prefix. So anything that must happen together is one record.

**How a message becomes durable**

- A message a node emits is durable, and will be delivered, because it is listed in that node's `ActivationCommit`. No second record follows. Recovery re-creates the delivery from the commit.
- A message from outside is durable by one `MessageEnqueued` record.
- An effect's result is durable by the `EffectCompleted` record that carries it.
- A message leaves a mailbox by the `ActivationCommit` that names it as input, or by a dead-letter record.

**Runs**

- One run per message that enters from outside, with one attempt. The run id doubles as the correlation id on every message in the run.
- A run ends at the record that leaves it with no undelivered message and no unfinished effect. That record is an `ActivationCommit` (its `resulting_status` is then terminal), a `MessageDeadLettered`, an `EffectCompleted` with no result message, or a `StructureChanged` that dead-letters the run's last mail.
- The run ends `Succeeded` unless something in it was dead-lettered (`Failed`) or an effect ended indeterminate (`Indeterminate`).
- Run status is derived by folding the log; no separate status record is written.

**Edges and blocked emits**

- A message travels only along a directed edge from a node that declares it emits the type to a node that declares it accepts the type. There is no direct option.
- Edges are checked when a node emits, against the structure version its activation started under. Mail already queued when an edge is removed is still delivered.
- A blocked emit returns an error to the handler and is recorded in `blocked_emits` inside that activation's `ActivationCommit`.
- Two system routes exist without an edge: mail from outside, to a type the node lists in `accepts_external`; and effect results, to a type the node lists in `accepts`.

**The change door**

- One call, `ChangeDoor::submit`, for every caller. The host uses it now; a node's change will go through the same call later. `revert` builds the stored inverse and goes through `submit`.
- A node will not call the door from inside its handler. A change that touches the node itself would wait on the very activation that is asking for it, until the timeout. A node will list its change request as an output of its activation, and the kernel will submit it through the same call once that activation has committed. Decided 19 November; not built in the slice.
- The door holds the mailboxes of the nodes a change touches, waits for their current activation to finish, appends one `StructureChanged` record, and releases them. The wait has a timeout; on timeout nothing is written and the holds are released.
- A structure version is a number plus a digest. The first structure is version 1 and has no change record; its digest is the store's identity.
- Operations in the slice: add node, remove node, add edge, remove edge. Changing props, code or edge attributes is left out.

**Removed nodes**

- Mail waiting in a removed node's mailbox is dead-lettered inside the `StructureChanged` record, by message id. The bodies are already in the log.
- An effect result that arrives for a node that no longer exists is dead-lettered on arrival. The door does not wait for effects.
- A removed node's state is dropped. Re-adding the id starts empty.

**Failure**

- A handler that returns an error or panics commits nothing. Its input is dead-lettered with a `MessageDeadLettered` record. There are no restart strategies in the slice.
- "Finished effect" means `EffectCompleted` is in the log. An idempotent effect interrupted before that is called again after recovery with the same effect id.

**The store**

- The frame header keeps the first structure's digest as the store's identity. Later structures are stored as further bundles under their own digests, and each change record names the digest before and after.

**Left out of the slice**

Fork, gates, capacity, budgets, scoring, timers, artifacts, snapshots, supervision, node-submitted changes, policy rules, JS/Python/Go bodies, clustering.

## What was built

The slice is in `crates/graphreact-kernel`, on branch `kernel/slice-1`. It does not depend on `graphreact-core`.

| Part | Where | Tests |
| --- | --- | --- |
| Structure model, validation, digest, build from `.grx` | `src/structure.rs` | unit tests in the file |
| Changesets, plan, inverse, diff of two structures | `src/changeset.rs` | unit tests in the file |
| Everything the kernel knows, as a fold over the log | `src/model.rs` | unit tests in the file |
| What a handler sees: state, emit, effect | `src/activation.rs` | `tests/scheduler.rs` |
| Mailboxes, worker pool, effects, recovery | `src/kernel.rs` | `tests/scheduler.rs`, `tests/recovery.rs` |
| The change door and the regional pause | `src/door.rs` | `tests/door.rs` |
| The acceptance test, with a real process kill | | `tests/acceptance.rs` |

A node's contract has four lists: `accepts`, `emits`, `accepts_external`, and `requires`, the accepted types that must have a source. A change is rejected if an edge could carry nothing, if an emitted type would have no legal recipient, or if a required type would have no source.

Known limits of the slice, beyond what is listed as left out:

- One lock guards the model and the scheduling flags, and every record is synced to disk under it. Handlers and adapters run outside it, so a slow node or a slow effect delays nobody else, but total throughput is bounded by the disk sync.
- Structure is flat: no parent and child nodes.
- `ClusterPersistence` does not keep a lineage. It still accepts only the first bundle.
- The fuzz targets under `fuzz/` were not rebuilt against the changed records.
- Nothing in the CLI, observer or `graphreact-dist` uses the kernel yet.

## Kick-off prompt

```
We're building a thin slice of a new durable, actor-style kernel for GraphReact,
as a new crate beside the existing core. The design is in docs/kernel/
(README.md, pictures.md, target.md, comparison.md). Read those first, then read
the code they cite and tell me anywhere the docs are wrong. They were written
from reading the code, not running it.

Scope of the slice (one process, Rust node bodies only):
- New crate `graphreact-kernel`. Nothing downstream depends on graphreact-core
  any more, so you may change or break it where that helps. The reactive
  runtime (use_state, use_effect, re-rendering bodies) is to be retired, not
  preserved; don't port it. List what in the CLI and engine crates still
  depends on it so we can plan the removal.
- Reuse: graphreact-persistence (RuntimeRecordV1, ActivationCommit,
  EffectIntent, DeploymentBundle), graphreact-durable-runtime
  (DurableEffectAdapter, EffectAdapterRegistry), graphreact-grx-parser
  (GrxIr, IrEdge), and graphreact-hotreload's diff.rs.
- Build: a mailbox per node and a worker pool, one activation at a time per
  node; durable activations as the only way a node runs; directed, typed edges
  with no direct-message bypass; a change door (plan, validate, commit, revert)
  that writes one structural-change record to the log; a store that keeps a
  lineage of bundles instead of exactly one digest.
- Leave out: fork, gates, capacity, budgets, scoring, JS/Python/Go node
  bodies, clustering.

Acceptance test: while a builder node is mid-activation and other nodes keep
working, add a reviewer between builder and shipper as one new version. A slow
node must not block the others. Revert the change as a further version. Kill
the process and recover on the right version without re-running finished
effects.

How to work:
1. Start with a written plan and a list of open questions. Wait for my
   go-ahead before writing code.
2. Work on a new branch. The scheduler split under
   graphreact-core/src/runtime/scheduler/ is uncommitted; ask before touching
   or committing it.
3. Small commits with tests at each step. Keep cargo test, clippy and fmt clean
   for the crates you touch.
4. Ask me before deciding anything README.md marks as assumed.
```

Two items in that prompt were changed on review: the adapter trait and registry moved from `graphreact-durable-runtime` into `graphreact-persistence`, so the kernel does not link `graphreact-core`; and the kernel diffs two structures itself instead of reusing `diff.rs`, whose output is a reload classification, not a changeset.

## Open questions

Still open after the slice decisions:

- Supervision: where a new node sits in the supervision tree, and what removing a supervisor does. The slice has no supervision.
- Author of a change: the slice takes free text. Whether it becomes the identity behind the bearer token is open.
- Policy for nodes that submit changesets: what stops runaway growth, and what needs approval.
- Two details of node-submitted changes, now that they are to be activation outputs: where the request is recorded, so that a crash between the activation's commit and the submission does not lose it; and how the node learns whether its change was committed or rejected.
- Log growth: snapshots and trimming, without losing old fork points. The slice replays from the start of the log.
- What a run is once work is split and joined (the task id in target.md).
