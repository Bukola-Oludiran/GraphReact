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

Made on 19 November, after the slice, and revised the same day; this text replaces the first version. Nothing in this section is in the code, and none of it is to be built until Bukola says so. Where a decision does not fit the code as built, or another decision, it is listed under "To settle before building".

### Authority

- A node has authority over itself and over everything it funded, directly or further down.
- The host has authority over everything and is unlimited.

### Structure budget (enforced)

- A unit is a node alive at once. Removing a node returns its unit and its unspent budget to its funder.
- The host funds the first structure's nodes. Each declares its starting budget.
- A node asking for a new node states the new node's budget and pays one unit plus that amount from its own balance. A budget is fixed at creation for now.
- A node may be removed by anything with authority over it, or by the host. The default is a cascade: the nodes it funded go too. The removal may instead hand the funded nodes to the removed node's funder, with their budgets, at no new charge. Validation still applies.
- The funder is part of the structure and of its digest. Balances are not; they are derived from the log.
- A revert is charged like any change, to the original funder, and is refused if that funder cannot pay.
- The payer is set by the kernel: the node whose activation asked, or the host. The author stays a free-text label.
- The charge sits inside the change record. A refusal gets a new record kind.

### Meter (recorded, never enforced)

- Activations and effect calls per node.
- An adapter may return optional named counters, tokens for example. They are stored with the effect result and not interpreted.
- An effect invoked twice across a crash counts as two.
- Failed activations are counted separately.
- A reused node id starts a fresh meter.

### Per-run cap (enforced)

- One count of steps: activations plus effect calls. It replaces the hop limit.
- The kernel has a default, which the host can override per outside message. The default value is not chosen yet.
- On stop: waiting mail is dead-lettered. Activations in progress commit, but what they send is dead-lettered. Effects in flight are cancelled where the adapter supports it, and late results are dead-lettered. The run ends in a distinct "stopped at cap" status.
- The cap does not bound two things. An effect that never returns does no steps, so a run waiting on one never reaches the cap. Work that leaves and comes back in from outside, such as an adapter that sends a message into the kernel, starts a new run with a fresh count. The cap bounds a run, not the system.

There are no token budgets, no rates and no per-node caps on work. This narrows target.md: requirement R14 and the Budgets part describe limits on tokens, time and context, per node and per group. Spend is now metered but not capped, and the only enforced limits are on node count and on steps per run.

Until the per-run cap is built, the kernel keeps its hop limit of 64 (`DEFAULT_HOP_LIMIT`).

### Edges (no budget)

- Add by authority: a node with authority over both ends.
- Otherwise add by consent of the far end. Consent is given in the far end's contract, per edge kind, as one of three: accept by rule, ask me, or refuse. The default is refuse.
- "Accept by rule" is checked by the kernel with no messages.
- "Ask me" is a live handshake. The proposal is an output of the proposer's activation. It reaches the far end as a message. The acceptance is an output of that node's activation. The door commits when it has both. Only nodes that chose "ask me" can be sent a proposal.
- The declared part, accept by rule and refuse, is built first.
- Remove: either end, anything with authority over both ends, or the host.
- Reverting a removal is an add and needs the same authority or consent.
- Every edge change goes through `ChangeDoor::submit` and must pass validation.

With these defaults a first structure is closed to its own nodes. Every node in it is funded by the host, so no node has authority over another, and every contract refuses unless it says otherwise. A node can do the reviewer walkthrough only if the node at the other end of the new outside edge accepts that kind by rule: the shipper if the builder asks, the builder if the shipper asks. Otherwise only the host can. In both cases the asker is not itself an end of that edge; it acts for the reviewer it has just funded, which the rules do not yet cover (see "Between the decisions", point 2).

#### Against edge acceptance in `graphreact-core`

In core the names mislead: `use_accept_edge` is called by the node that wants the edge, and `use_edge_accept_handler` installs a yes-or-no predicate on the node at the other end. The comparison was read from those two hooks, `drain_pending_mutations` and `add_node_at_runtime`, and then checked. The six CLI tests for the hooks pass: silence means yes, a predicate can veto, and an edge is created between nodes that declare no message types. A throwaway test confirmed the spawn path, where a child is connected to a node whose predicate refuses the same request made directly. The compose path is from reading only.

| | `graphreact-core` | This decision |
| --- | --- | --- |
| Silence | Means yes. A node that installed no predicate gets the edge, and its code is never asked. | Means no. A node can declare "accept by rule" for a kind, which gives the old behaviour back where it is chosen. |
| A conditional answer | The predicate is code. It can say yes to one source and no to another, on the spot, with no messages. | "Accept by rule" is one fixed entry per edge kind. Anything conditional is "ask me", a handshake across two activations. |
| Asking without doing | The same predicate answers "would you accept?" for the CLI's Tier 3 graph queries. | The declared part can be read from contracts with no messages. An "ask me" node's answer is unknown until it is asked. |
| What the policy is keyed on | Source id and message type. The edge path passes an empty message type. | Edge kind. In the kernel as built a kind does not limit what an edge carries; see "To settle before building". |
| Whose policy, and for how long | Each node installs its own, afresh every time its body renders. It is in memory and can change from one render to the next. | The contract's, so one per component as the kernel stands, and part of the structure and its digest. It changes only by a structural change. |
| Direction | Edges are undirected. The predicate guards "an incoming edge". | Directed. The far end may be the source or the target, and the policy does not say which it covers. |
| Authority | None stated. Compose connects children to their parent. Spawn connects a child to any existing node without asking it. | Over itself and what it funded. A node can wire itself and its children freely, as compose did. Wiring a child to an outside node needs that node's consent. |
| Removing an edge | A node cannot. | Either end, anything with authority over both, or the host. |
| Refusal | Silent. Nothing is recorded and the asker is not told. | A refused request is recorded; which refusals is not yet stated. |
| Validation | None. An edge is added between two nodes that could exchange nothing. | The edge must be able to carry something, and the structure must still validate. |
| Record | None. The graph changes in memory. | The request in its activation's commit; the edge as a `StructureChanged` version. |
| When it applies | Between rounds, when the whole scheduler is idle. | Through the door: the touched nodes are held, nothing else, with a timeout. |
| Asking twice | A silent no-op. | Rejected by validation as an existing edge. |

### One format version

Every log format change these decisions need goes into one step, together with the node change request field: `FORMAT_VERSION` 3, with `CLUSTER_BLOCK_VERSION` 3 beside it. Names are provisional, and some shapes depend on points still to settle.

| Change | Kind | Needed for |
| --- | --- | --- |
| `ActivationCommit.change_requests`: the changes a node asks for, including a new node's budget and how a removal treats funded nodes | New field | Node change requests; the structure budget; edges by authority or by rule |
| `ActivationCommit.edge_responses`: accept or decline, naming the proposal answered | New field | The "ask me" handshake. Reserved now so that building it later needs no second version |
| `StructureChange.requested_by`: the node or the host, set by the kernel | New field | Authority, and the payer |
| `StructureChange.cause`: the input message of the activation that asked | New field | Tying a change to the work that caused it |
| `StructureChange.charges`: who paid what, and what was returned to whom | New field | The charge sits inside the change record |
| `StructureChange.edge_grounds`: for each added edge, authority, rule, or the acceptance that allowed it | New field | A record of on what basis a change was legal |
| `ChangeRefused`: who asked, for what, and why not | New record | A refusal gets a new record kind |
| `EffectCompleted.counters`: named counts from the adapter | New field | The meter |
| `MessageDeadLettered.cause`: a typed cause in place of free text alone | New field | Counting failed activations separately; dead letters from a stopped run |
| `RunStopped`: the run, its cap, its step count, and the ids of the mail dead-lettered | New record | The per-run cap. The stop has to be one record |
| `RunStatus::StoppedAtCap` | New variant | The distinct status |
| `RunStarted`: the outside message together with the run's step cap, in place of `MessageEnqueued` for outside mail | New record | The per-message override. Recovery cannot know a run's cap unless the log says it |
| A second `EffectDispatched` when an effect is invoked again after a crash | No new encoding; a record that is not written today | "Twice across a crash counts as two" |

Three things change beside the log and belong in the same step.

- The kernel's structure bundle goes from format 1 to 2: `NodeSpec` gains a funder and a starting budget, and `Contract` gains consent per edge kind. All three are in the digest.
- The changeset operations stored as JSON inside `StructureChange` gain what cascade and handover need: removing funded nodes with their funder, and moving a node to a new funder without removing it.
- Three interfaces change without touching the log: `DurableEffectAdapter::execute` returns counters with its result, `Kernel::send` takes a step cap, and a `Submission` carries who is asking.

`DurableMessage.ttl` stays, because other crates share the type; the kernel stops using it. `MessageEnqueued` stays for mail the kernel itself originates, such as a proposal to an "ask me" node.

### To settle before building

Against the code as built:

1. **A kind does not limit what an edge carries.** Consent is per edge kind. In the kernel an edge carries every type its source emits and its target accepts, whatever its kind, and the asker chooses the kind. A node that accepts `handoff` by rule and refuses every other kind has in effect accepted everything. Either a kind has to restrict the types that travel on it, or consent has to be keyed on message type, as the old predicate was.
2. **Validation overrides the right to remove.** Validation refuses any change that leaves an emitted type with no recipient or a required input with no source. So "either end may remove an edge" and "anything with authority may remove a node" both fail whenever that edge or node is the other side's last source or last recipient. One of the two has to give way.
3. **Cascade and handover have no operations.** The changeset has four operations, and removing a node cascades to its edges only. Moving a node to a new funder can be expressed today only as remove and add, which dead-letters its mail and drops its state.
4. **A contract belongs to a component.** The door rejects a node whose contract differs from its component's, so consent would be one policy for every node of a component. No operation changes a contract, so a node could not change its answer without being removed and added.
5. **A second invocation leaves no trace.** After a crash the kernel calls an interrupted effect again without writing a second dispatch record, and the acceptance test asserts exactly that. The dispatch record is also written before the call, so a count taken from the log is of attempts, which can exceed the calls actually made.
6. **A failed activation is not typed.** It is a dead-letter record told apart from other dead letters only by the text of its reason.
7. **A stopped run breaks two rules.** A commit's emitted messages are delivered by virtue of the commit, in the decisions above and in `Model::apply`; a commit that lands after the stop must not deliver. And a run ends when nothing of it is undelivered or unfinished; a stopped run ends at the stop with activations and effects still out. Both rules need an exception, and the status needs an order of precedence against failed and indeterminate.
8. **The cap has nowhere to live.** `Kernel::send` takes no options and the record for an outside message has no field for a cap.
9. **The door does not know who is calling.** A submission carries no requester, and anyone holding a door handle can submit anything. Under these decisions that handle is the host's authority, unlimited. A rejected change also writes nothing today, and tests assert it; a refusal record changes that for whichever callers it covers.
10. **The starting budget must be in the structure.** Version 1 has no change record, so a first node's starting budget can only come from the structure, which puts it in the digest beside the funder. Building a structure from `.grx` has no source for either yet.

Between the decisions:

1. **Who pays for a revert.** The payer is the node whose activation asked, or the host. A revert is charged to the original funder. A host revert therefore spends a node's budget without that node asking, and nothing says whether a node may revert a removal that some other node paid for.
2. **Authority over one end.** A node with authority over one end of an edge, without being that end, can remove the whole node but not the one edge. For adding, "consent of the far end" assumes the asker is the near end; a funder wiring its child to an outside node, and an asker with authority over neither end, are not covered.
3. **Handover has no inverse.** Handing funded nodes to the funder is free. Reverting that removal adds the removed node back at full charge, while the handed nodes are still alive under the funder. Nothing says who funds them afterwards, and the balances do not return to what they were.
4. **A new node and "ask me".** Validation needs a new node that emits or requires anything to be wired when it arrives, in the same change. An "ask me" edge for it would have to be agreed before the node exists, and "the door commits when it has both" describes one edge, not a change that needs several answers. Building the declared part first avoids this for now.

### Not yet stated

- Which refusals get the new record: only a request that cannot be paid for, or also no authority, consent refused, failed validation and a door timeout. And whether the host's refused changes are recorded too.
- Whether consent covers a node becoming the source of an edge as well as the target.
- What counts as a step: a failed activation, a second invocation after a crash, a change request. If a second invocation counts, a crash can push a run over its cap.
- When a step is counted. Counting at commit lets activations that run at the same moment overshoot the cap, so a step has to be claimed when it starts.
- Whether an adapter can report counters for a call that failed.
- Who may revert the removal of a node.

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
- Policy for nodes that submit changesets. Growth is bounded by the structure budget, and who may add or remove a node or an edge is decided; see "Decided, not built", which also lists what does not yet fit. Still open beyond that: policy rules such as "nothing ships without passing a review".
- How a node learns whether its change was committed or refused. The request itself is to be recorded in the node's `ActivationCommit`, and a refusal in a record of its own; what reaches the node is not decided.
- Log growth: snapshots and trimming, without losing old fork points. The slice replays from the start of the log.
- What a run is once work is split and joined (the task id in target.md).
