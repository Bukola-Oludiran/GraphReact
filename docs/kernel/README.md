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

## Decided, not built

Made on 19 November, after the slice, in three rounds the same day. This text is the current state and replaces the earlier ones. Nothing in this section is in the code, and none of it is to be built until Bukola says so.

### Authority

- A node has authority over itself and over everything it funded, directly or further down.
- The host has authority over everything and is unlimited.
- Nodes never hold a door handle. A node's request is an output of its activation, and the kernel submits it. The public handle, `Kernel::door()`, is the host.

### Structure budget (enforced)

- A unit is a node alive at once. Removing a node returns its unit and its unspent budget to its funder.
- A node is paid for by its funder: one unit plus the node's starting budget. For a new node the funder is the requester. For a restored node it is the funder recorded for it, and the change is refused if that funder cannot pay.
- A budget is stated when the node is created and is fixed for now.
- The first structure may declare a funder per node. The host funds the top. Each node declares its starting budget.
- A node may be removed by anything with authority over it. The default is a cascade: the nodes it funded go too. The cascade is expanded when the change is planned, and listed in the plan. The removal may instead hand the funded nodes to the removed node's funder, with their budgets, at no new charge.
- A fifth operation, change funder, moves a node to a new funder and keeps its mail and state. Hand-over uses it.
- The funder is part of the structure and of its digest, and so is the starting budget. Balances are not; they are derived from the log.
- The payer is set by the kernel, never by the request. The author stays a free-text label.
- The charge sits inside the change record.

### Meter (recorded, never enforced)

- Activations and effect calls per node.
- An adapter may return optional named counters, tokens for example. They are stored with the effect result and not interpreted.
- An effect invoked twice across a crash counts as two.
- Failed activations are counted separately.
- A reused node id starts a fresh meter.

### Per-run cap (enforced)

- A step is one committed activation or one effect dispatch, repeats included. So a failed activation is not a step and a change request is not a step, and an effect dispatched again after a crash is a second step: a crash can use up part of a run's cap.
- A run has one count of steps. It replaces the hop limit.
- The kernel has a default cap, which the host can override per outside message. The default value is not chosen yet.
- A run is stopped when it would take a step past its cap. A stopped run commits nothing further. Its waiting mail is dead-lettered. Activations in progress are discarded and their input dead-lettered. Effects in flight are cancelled where the adapter supports it, and late results are dead-lettered.
- A run ends when nothing of it is outstanding, or when it is stopped. A stopped run ends in a distinct "stopped at cap" status.
- The cap does not bound two things. An effect that never returns takes no steps, so a run waiting on one never reaches the cap. Work that leaves and comes back in from outside, such as an adapter that sends a message into the kernel, starts a new run with a fresh count. The cap bounds a run, not the system.

Because nothing commits past the cap, activations that run at the same moment cannot overshoot it; the ones that would are discarded.

There are no token budgets, no rates and no per-node caps on work. This narrows target.md: requirement R14 and the Budgets part describe limits on tokens, time and context, per node and per group. Spend is now metered but not capped, and the only enforced limits are on node count and on steps per run.

Until the per-run cap is built, the kernel keeps its hop limit of 64 (`DEFAULT_HOP_LIMIT`).

### Edges (no budget)

- An edge lists the message types it carries. An emit is checked against that list. An edge's kind is a label only.
- Add an edge: each end needs either the requester's authority over it or its own consent.
- Remove an edge: authority over either end suffices. Each end has that over itself.
- Consent is per message type, per end. A contract says, for each type it accepts and for each type it emits, one of three: accept by rule, optionally naming the component at the other end; ask me; or refuse. The default is refuse.
- Consent is per component. No operation changes a contract.
- "Accept by rule" is checked by the kernel with no messages.
- "Ask me" is a live handshake. The proposal is an output of the proposer's activation. It reaches the far end as a message. The acceptance is an output of that node's activation. The door commits when it has both. Only nodes that chose "ask me" can be sent a proposal.
- The declared part, accept by rule and refuse, is built first. Until the handshake exists an "ask me" entry cannot be satisfied, so a request that depends on one is refused.
- Reverting a removal is an add and needs the same authority or consent.
- Every edge change goes through `ChangeDoor::submit` and must pass validation.

What follows from these:

- An edge that carries several types needs consent for each of them, at each end the requester has no authority over.
- Changing what an existing edge carries is a remove and an add. An edge holds no mail and no state, so nothing is lost.
- A first structure is closed to its own nodes unless its contracts open it: a node has authority only over what it funded, and every contract refuses by default.
- The builder can do the reviewer walkthrough itself if the shipper's contract accepts `draft` by rule. The builder funds the reviewer, so it has authority over three of the four ends involved, and the shipper's rule covers the fourth. Without that rule only the host can.

#### Against `graphreact-core`

The decision is closer to core's channel policies than to its edge acceptance hooks, so both are compared. In core the hook names mislead: `use_accept_edge` is called by the node that wants the edge, and `use_edge_accept_handler` installs a yes-or-no predicate on the node at the other end. A channel policy is an entry in a node's manifest that lists the types it accepts from one named sender, or from any.

How this was checked: the six CLI tests for the hooks pass (silence means yes, a predicate can veto, an edge is created between nodes that declare no message types). A throwaway test confirmed that spawn connects a child to a node whose predicate refuses the same request made directly. The six core tests for channel policies pass (accept lists per sender, a wildcard, and overriding the node's general list). The edge `filter` attribute, the compose path and the unenforced `emits` list are from reading only.

| | `graphreact-core` | This decision |
| --- | --- | --- |
| Silence | Means yes. A node that installed no predicate gets the edge, and its code is never asked. | Means no. "Accept by rule" gives the old behaviour back for the types where it is chosen. |
| A declared answer | A channel policy lists the types accepted from a sender. It is checked at every delivery, and has no say in whether an edge is made. | A contract entry per type and per end. It is checked once, when the edge is added. |
| Naming the other side | By node id, or a wildcard. | By component, or anyone. |
| An answer in code | The predicate: yes to one source and no to another, on the spot, with no messages. | "Ask me", a handshake across two activations. |
| Asking without doing | The predicate answers "would you accept?" for the CLI's Tier 3 graph queries. | The declared part can be read from contracts with no messages. An "ask me" answer is unknown until asked. |
| What an edge carries | Whatever the target accepts. An edge can have a `filter` attribute that lists types, but an edge made by `use_accept_edge` has none. | Exactly the types it lists. |
| Whose policy, and for how long | Each node's own, installed afresh every time its body renders. It can change from one render to the next. | The component's, in the contract, in the structure and its digest. Nothing changes it. |
| Direction | Edges are undirected. Only receiving is checked: the scheduler never consults the types a node says it emits. | Directed. Consent is given separately for the types a node accepts and the types it emits, and an emit is checked. |
| Authority | None stated. Compose connects children to their parent. Spawn connects a child to any existing node without asking it. | Over itself and what it funded. Each end of a new edge needs the requester's authority or that end's consent. |
| Removing an edge | A node cannot. | Anything with authority over either end. |
| Refusal | Silent. Nothing is recorded and the asker is not told. | `ChangeRefused`, for a node's request. |
| Validation | None. An edge is added between two nodes that could exchange nothing. | Each listed type must be emitted by the source and accepted by the target. |
| Record | None. The graph changes in memory. | The request in its activation's commit; the edge as a `StructureChanged` version. |
| When it applies | Between rounds, when the whole scheduler is idle. | Through the door: the touched nodes are held, nothing else, with a timeout. |
| Asking twice | A silent no-op. | Rejected by validation as an existing edge. |

### Validation

- "A required input has a source" stays a hard rule. A change that would leave a required type with no incoming edge that carries it from a node that emits it is refused.
- "An emitted type has a recipient" becomes a warning in the plan. The change may commit. At run time the send is blocked and recorded in the activation's commit, like any blocked emit.
- A warning is a function of the structure, so it needs no record of its own.

The hard rule still limits removal. A source cannot drop the last edge that feeds a type its target requires, and a node cannot be removed, by itself or by anyone, while another node requires something only it supplies.

### Refusals

- `ChangeRefused` is written when a node's request is refused, and never for the host. A change the host submits and the door rejects writes nothing, as today.

### One format version

Every log format change these decisions need goes into one step, together with the node change request field: `FORMAT_VERSION` 3, with `CLUSTER_BLOCK_VERSION` 3 beside it. Names are provisional.

| Change | Kind | Needed for |
| --- | --- | --- |
| `ActivationCommit.change_requests`: the changes a node asks for, including a new node's budget and how a removal treats funded nodes | New field | Node change requests; the structure budget; edges by authority or by rule |
| `ActivationCommit.edge_responses`: accept or decline, naming the proposal answered | New field | The "ask me" handshake. Reserved now so that building it later needs no second version |
| `StructureChange.requested_by`: the node or the host, set by the kernel | New field | Authority, and the payer |
| `StructureChange.cause`: the input message of the activation that asked | New field | Tying a change to the work that caused it |
| `StructureChange.charges`: who paid what, and what was returned to whom | New field | The charge sits inside the change record |
| `StructureChange.edge_grounds`: for each end of each added edge, authority, rule, or the acceptance that allowed it | New field | A record of on what basis a change was legal |
| `ChangeRefused`: which node asked, for what, and why not | New record | Refusals of a node's request |
| `EffectCompleted.counters`: named counts from the adapter | New field | The meter |
| `MessageDeadLettered.cause`: a typed cause in place of free text alone | New field | Counting failed activations separately |
| `RunStopped`: the run, its cap, its step count, and the ids of the mail dead-lettered, which include the input of any activation discarded | New record | The per-run cap. The stop has to be one record |
| `RunStatus::StoppedAtCap` | New variant | The distinct status |
| `RunStarted`: the outside message together with the run's step cap, in place of `MessageEnqueued` for outside mail | New record | The per-message override. Recovery cannot know a run's cap unless the log says it |
| A further `EffectDispatched` each time an effect is invoked again after a crash | No new encoding; a record that is not written today | Counting repeats, in the meter and as steps |

Two things change beside the log and belong in the same step.

- The kernel's structure bundle goes from format 1 to 2. A node gains a funder and a starting budget. An edge gains the list of types it carries. A contract gains consent per type and per end. All of these are in the digest.
- The changeset operations stored as JSON inside `StructureChange` gain the fifth operation, change funder, and the cascade is listed there in full.

`DurableMessage.ttl` stays, because other crates share the type; the kernel stops using it. `MessageEnqueued` stays for mail the kernel itself originates, such as a proposal to an "ask me" node.

### What building this changes in the kernel

None of this is done. It is what the decisions above mean for the code as it stands.

1. An edge gains its list of types, and `recipients` and `check_emit_to` check it. Building a structure from `.grx` needs a source for that list, for the funder and for the starting budget.
2. `EmitWithoutRecipient` moves from an error to a plan warning, at creation too. Several tests that expect a rejection change.
3. `plan` expands a cascade over funded nodes, orders additions funder first, and gains the fifth operation. `Changeset::between` uses it when only a node's funder differs.
4. A `Submission` carries a requester that only the kernel can set to a node. `Kernel::door()` is the host.
5. `Kernel::send` takes a step cap, and outside mail is recorded with it.
6. Recovery writes a dispatch record for each repeat invocation. The acceptance test's count of dispatch records goes from three to four.
7. A failed activation gets a typed cause.
8. The model counts steps, stops a run, and ends it at the stop. A commit for a stopped run is discarded before it is written.
9. The kernel calls `DurableEffectAdapter::cancel`, which it never does today.
10. `DurableEffectAdapter::execute` returns counters with its result.
11. The hop limit goes.

### Still open

- **Counters from a call that failed.** `execute` returns counters only alongside a success. A failed model call has usually spent tokens too.
- **Who may revert the removal of a node.** Who pays is decided: the recorded funder. Who may ask is not. A node's own request always funds from itself, so as things stand only the host can restore a node under another funder.
- **Change funder and balances.** A hand-over is free. What the change-funder operation costs when it runs the other way is not stated. If it is free too, reverting a hand-over removal restores the removed node at full charge to its funder while the handed nodes return to it for nothing: the restored node ends with more than it had and its funder with less. Nothing is created, but the revert does not restore balances.
- **An effect result after the stop.** A stopped run commits nothing further, and a late result is dead-lettered. Whether a completion record is still written for it. Without one the adapter's counters for that call never reach the meter.
- **To confirm: the first structure must be affordable.** Read from "a node is paid for by its funder" and "the host funds the top": a node that funds others in the first structure pays for them out of its declared starting budget, and a first structure in which it cannot is refused.
- **To confirm: `ChangeRefused` covers every reason.** No authority, consent refused, cannot pay, failed validation, a door timeout, and a run stopped before the request was submitted.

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
- Author of a change: it stays a free-text label, and the payer is set by the kernel. Whether the label becomes the identity behind the bearer token is open.
- Policy for nodes that submit changesets. Growth is bounded by the structure budget, and who may add or remove a node or an edge is decided; see "Decided, not built", which ends with what is still open. Beyond that: policy rules such as "nothing ships without passing a review".
- How a node learns whether its change was committed or refused. The request itself is to be recorded in the node's `ActivationCommit`, and a refusal in a record of its own; what reaches the node is not decided.
- Log growth: snapshots and trimming, without losing old fork points. The slice replays from the start of the log.
- What a run is once work is split and joined (the task id in target.md).
