# Comparison: the target against GraphReact today

19 November 2026. Exported from the design doc, then checked against the code the same day; see README.md in this folder for status and for decisions made since.

GraphReact already contains the target's record types and log, attached to an older runtime that the target would replace. Of the twelve parts in target.md, two can be kept, three extended, three replaced and four built new. The first draft was read from the local checkout without running anything. Rows marked **Checked** were corrected after reading the cited code closely and running the tests.

## One runtime with a durable boundary

The first draft called this "two runtimes sharing one scheduler". **Checked:** it is one reactive runtime with a durable commit boundary inside message delivery.

|  | Reactive path | Durable path |
| --- | --- | --- |
| Model | A node's code re-runs when something changes, like a React component | The same body and the same handlers; one message's handlers are wrapped in a buffer and committed as one activation |
| State | `use_state`, `use_memo`, signals: in memory only | `use_durable_state`: written to a log. Setting it also marks the node dirty, so the body re-renders |
| Side effects | `use_effect`: runs on mount and on change | `use_durable_effect`: an intent recorded with a replay rule, result returned as a message |
| Timers and files | Ad hoc | `use_durable_timer`, `use_durable_artifact` |
| Survives a crash | No | State and inbox, by snapshot and replay of the log. Structure is not recovered; the host rebuilds the graph from code |
| Size | Most of `graphreact-core` (16,730 lines including tests; 10,730 of source) | `graphreact-persistence` and `graphreact-durable-runtime` (6,219 lines together) |

A message takes the durable path when it carries a run id and an attempt id and a committer is installed (`scheduler/delivery.rs`, `is_durable_activation`). Every other message takes the reactive path.

**Checked:** the durable hooks cannot be lifted out. A node's handlers and durable state cells exist only because its body was rendered, the hooks are `Rc` closures on a thread-local context, and the scheduler is `!Send`. What carries over from the durable half is the record types and the log, not the hooks.

## Part by part

Two parts are already there, three need extending, three need replacing and four do not exist.

| Target part | What GraphReact has today | Verdict | What it takes |
| --- | --- | --- | --- |
| The log | A sequenced record log with runs, messages, activation commits, effects, timers, artifacts and snapshots. **Checked:** every message and commit record requires a run id and an attempt id. A commit of several records is not atomic: frames are written, then synced once, and tail repair drops only the torn frame, so a prefix can survive a crash. | Extend | Add structural-change records. Decide what a run is for mail that is not part of a durable run. Keep anything that must be atomic inside one record. |
| Structure model | An undirected multigraph with free-form attributes. Nodes have a manifest of message types they accept and emit. The `.grx` IR has edge source, target and attributes; its two edge kinds say where an edge came from (nesting, or an `<edge>` tag), not what it means. The runtime keeps the attributes and drops the direction. One digest covers structure and code together. | Replace | Directed, typed edges. Node kind, capacity and budget. A structure digest separate from the code digest. The manifests carry over as contracts. |
| Change door | None. Structure changes through direct calls, through hot reload, or through a queue of pending spawn and unmount requests from nodes. | New | Build it. The pending-request queue shows where node requests already wait for a safe moment. **Checked:** the diff module produces a reload classification, not a changeset; see "By crate". |
| Regional pause | None. The safe point is a moment when every queue in the whole scheduler is empty. | Replace | Comes with the scheduler. |
| Scheduler | One thread, one shared message queue, a dirty set ordered by height, processed in rounds. State is held in `Rc<RefCell>`, which cannot cross threads. | Replace | Per-node mailboxes, a run queue and a worker pool. |
| Activation | `ActivationCommit`: one input message, state writes, emitted messages, timers, effect intents, artifacts and resulting status, committed as one record. **Checked:** it has no node id (the node is the input message's target) and no place for blocked emits or change requests. State writes are a diff of every node's durable state before and after. | Keep | Make it the only way a node runs. Add blocked emits. |
| Effects | `EffectIntent` with an adapter, a key and a replay rule of idempotent or non-replayable; outcomes include indeterminate; the result is delivered as a message. **Checked:** the key only rejects duplicates inside one activation; the idempotency key an adapter sees is the effect id. Dispatch is serial: `dispatch_pending_effects` awaits each adapter in turn and rescans the snapshot and log on every call, so one slow adapter delays every other effect. The result message is sent as `direct: true` from `__effect__`. | Keep the records, replace the dispatcher | Dispatch effects concurrently. Give results a system route instead of the direct flag. Add two replay rules for forks: reuse the recorded result, and stub. |
| Fork | None. Snapshots and recovery exist. | New | Build on snapshot plus log prefix. |
| Causality | Durable messages carry run, attempt and correlation ids; an activation names its input message and what it emitted. **Checked:** a missing correlation id is replaced by a fresh random one per message, and every effect result gets a new one, so the field does not link cause to effect today. | Extend | Add a task id and records for splitting and joining. Ordinary messages carry none of this today. |
| Gates | None. There is no notion of capacity. | New | Build it. |
| Budgets | None beyond a hop limit on messages | New | Build it. |
| Scoreboard and views | The observer: node list, supervisor tree, metrics, recent messages, a WebSocket event stream; graph analytics in two other crates | Extend | Add outcome records and views of tasks, queues and versions. |

The record types in the two "keep" rows are the heart of the target. An activation committed as one record and an effect recorded as an intent are the hardest ideas to get right, and the records for them are already written.

## By crate

About a third of the Rust code clearly carries over, a small part is clearly replaced, and nearly half is in crates not read closely enough to judge. Line counts are Rust source and tests per crate, 151,752 in total.

| Crate | Lines | Fate | Why |
| --- | --- | --- | --- |
| `graphreact-persistence` | 3,255 | Keep and extend | The log, records, bundles. Has no dependency on `graphreact-core`. **Checked:** it assumes exactly one bundle digest throughout: in every frame header, in snapshots, in `put_bundle` and `read_bundle`, in `LocalConfig::discover`, and in the `PersistenceEngine` trait. |
| `graphreact-durable-runtime` | 2,964 | Keep the adapter trait and registry, replace the rest | **Checked:** it depends on `graphreact-core`; every entry point takes a `Scheduler`. `DurableEffectAdapter` and `EffectAdapterRegistry` are free of core and are `Send + Sync`. |
| `graphreact-grx-parser` | 8,119 | Keep | The IR. **Checked:** an edge already has a source, a target and free attributes, so direction and a `kind` attribute need no new syntax. Node kind and capacity can also start as attributes. |
| `graphreact-hotreload` | 3,588 | Repoint or retire | **Checked:** it depends on `graphreact-core` and on JS and Python parsers. `diff.rs` classifies a reload for the reactive runtime (compatible means hook state survives). An added node carries no props or parent and a removed edge carries no attributes, so it cannot supply a changeset or an inverse. Diffing two structures directly is smaller. |
| `graphreact-observer` | 26,129 | Keep and extend | The API, telemetry and event stream. Needs new routes and views, and the rate-limiter fix. |
| `graphreact-algorithms`, `graphreact-graspologic`, `graphreact-linalg` | 9,501 | Keep | Graph analytics apply to structure and to message flow. They use only the graph type from core. |
| `graphreact-core` | 16,730 | Retire | The scheduler files, about 4,200 lines, are replaced, along with the graph model. Manifests carry over as an idea. The hooks, durable ones included, do not. |
| `graphreact-cli` | 50,212 | Unknown | Holds the JS, Python and Go runtimes. **Checked:** reactive hook names (state, effect, memo, reducer, callback) appear in 10 of its files and durable ones in 4. `pyruntime.rs`, `jsruntime.rs` and `goruntime.rs`, about 30,000 lines, use the whole hook surface. |
| The six `graphreact-engine-*` crates | 7,356 | Probably unaffected | **Checked:** none of them depends on `graphreact-core`. Three mention hook names in their host contracts only. |
| `graphreact-dist` | 13,689 | Unknown | Clustering is built around the current scheduler, and the target leaves multi-host out at first. |
| `codegen-go`, `lsp`, `napi`, `secrets`, `wasm` | 10,209 | Not examined | `napi` and `wasm` depend on core. |

The CLI and `graphreact-dist` hold 63,901 lines, 42% of the total. The language runtimes in the CLI are the largest uncertainty in this comparison: node bodies in JS, Python and Go are written in the reactive style, and moving them to activations is a large piece of work that this document does not size.

### What still depends on the reactive runtime

| Where | What it uses |
| --- | --- |
| `graphreact-cli`: `pyruntime.rs`, `jsruntime.rs`, `goruntime.rs` | The whole hook surface, `register_node`, `process_batch`, `CommunicationGraph` |
| `graphreact-cli`: `commands.rs`, `mixedruntime.rs`, `watch_mode.rs`, `hotreload_adapter.rs`, `sources.rs` | `process_batch` and its async form, `replace_definition`, `use_source` |
| `graphreact-cli`: `durable_host.rs` | The durable hooks, through core's hook context |
| `graphreact-engine-cpython`, `-go`, `-jsc` | Hook names in host contracts; no core dependency |
| `graphreact-hotreload` | Orchestrator, safe point, rollback |
| `graphreact-dist`, `graphreact-observer`, `graphreact-napi` | `Scheduler`, `SchedulerHandle`, `process_batch`, telemetry types |
| `graphreact-durable-runtime` | `Scheduler` in every entry point; its tests use `use_message` and the durable hooks |
| `graphreact-algorithms`, `graphreact-graspologic` | `CommunicationGraph` only |

## Known issues found while reading

| Where | Issue |
| --- | --- |
| `graphreact-observer/src/management_api.rs`, line 1336 | The rate limiter passes 50 to tower_governor's `per_second`, which means one token per 50 seconds with a burst of 100, not 50 per second. The doc comment on `RateLimitConfig::for_tests` says as much. |
| `EmitOptions::direct` | Documented as bypassing edge checks and delivering to any node by id, with only the target's accepted message types checked. Edges are therefore not enforced. |
| `EmitOptions::to` | **Checked by reading, not by test:** the targets are never compared with the sender's neighbours, and when no edge exists delivery falls back to the target's own accept list. A node can reach any other by id without `direct`. |
| Messages from `__external__`, `__source__`, `__system__` | Skip the accept check entirely (`scheduler/delivery.rs`, "legacy bypass"). |
| `scheduler/registry.rs` `add_node_at_runtime` | Renders the node before returning (it calls `process_batch`), so a batch of adds is not all-or-nothing. An edge to a peer that does not exist is skipped silently. |
| `scheduler/registry.rs` `remove_node_at_runtime` | Does not walk `composed_children`. A missing id returns OK. |
| `graphreact-hotreload` orchestrator | Applies code swaps with rollback; applies edge adds and removes without rollback and drops their attributes and kind. **Checked:** removed nodes are unmounted; added nodes, and the re-mount half of a rename, are skipped with an error. |
| `graphreact-persistence` | A store accepts exactly one deployment digest, enforced in the log frame header and everywhere a bundle or snapshot is read or written. `graphreact-durable-runtime/src/deployment.rs` is only the last check. |
| `graphreact-durable-runtime` snapshot | Writes `manifests`, `supervision` and `runs` as empty objects. `recover` does not restore the graph. |
| Blocked deliveries | Reported to the telemetry sink, not written to the log. |

## The thinnest slice

The smallest thing that would show the target working is a new kernel crate, running in one process.

| In the slice | Left out |
| --- | --- |
| The existing log, extended with structural-change records | Fork |
| Durable activations as the only way a node runs | Gates, capacity and budgets |
| A mailbox per node and a worker pool | Scores and new views |
| Directed, typed edges with no direct bypass | JS, Python and Go node bodies: Rust only at first |
| The change door: plan, validate, commit, revert | Clustering, timers, artifacts, snapshots |

One test would prove it, taken from the reviewer walkthrough. While a builder is mid-activation and other nodes keep working, a reviewer is added between it and the shipper as one version. A slow node does not hold up the others. The change is reverted as a further version. The process is killed and comes back on the right version without redoing finished effects.

## Decisions

Settled on 19 November. README.md lists the detailed decisions for the slice.

- **Is the durable half the foundation from here on?** Its records and log are. Its hooks and dispatcher are not.
- **What happens to the reactive runtime?** Retire it. PCBPnR, usd-scene-tool and Foundry are not a consideration.
- **New kernel beside the old core, or convert in place?** A new crate that does not depend on the old core.
- **Rust-only node bodies for the slice?** Yes, as one handler per node.

One check is still outstanding. The target is close to a durable execution engine with a graph on top, and the prior-art table in target.md is from memory. LangGraph, Temporal, Restate and Shepherd each need a proper look.
