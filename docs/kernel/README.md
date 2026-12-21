# Kernel design notes

> These notes describe the original research branches. See [the integration guide](../research-integration.md) for the current workspace, storage paths and verification commands.

Design for a durable, actor-style kernel for GraphReact, begun on 19 November 2026, and a record of what has been built from it.

The first draft came from reading the code, not running it. It was then checked against the code on the same day: the tests for `graphreact-core`, `graphreact-persistence`, `graphreact-durable-runtime`, `graphreact-hotreload` and `graphreact-grx-parser` were run (all pass, clippy and fmt clean, with the uncommitted scheduler split in place), and the claims were corrected where the code disagreed. Corrections are marked "Checked" in comparison.md.

## Reading order

1. `pictures.md`: three diagrams of the scheduler, one activation, and a structural change.
2. `target.md`: requirements, principles, the twelve parts, walkthroughs, costs.
3. `comparison.md`: the target against the current crates, known issues, and the thinnest slice.
4. This file: what is built, how it behaves, what is decided and not built, the design of judging and replay with its rulings, the design of capacity and flow with its rulings and what was settled while building it, the designs of time, failure and lasting for months with their rulings and what was settled while building each, and the limits.

## Where things stand

| Question | Answer | Source |
| --- | --- | --- |
| Foundation | The durable log and records, with a new actor scheduler | Bukola, 19 Nov |
| PCBPnR, usd-scene-tool, Foundry | Not a consideration for this work; `graphreact-core`, `graphreact-persistence` and `graphreact-durable-runtime` may change or break | Bukola, 19 Nov |
| Reactive runtime | To be retired, not ported | Bukola, 19 Nov |
| Where the kernel lives | A new crate, `graphreact-kernel`, that does not depend on `graphreact-core` | Bukola, 19 Nov |
| Node bodies | Rust only | Bukola, 19 Nov |
| Authoring style | One handler per node, `fn(ctx, msg) -> Result`, with state, emit, effect and change request on `ctx`. No body render. The existing durable hooks cannot be reused (see comparison.md) | Bukola, 19 Nov |
| Credit assignment | Deferred | Bukola, 19 Nov |
| Prior-art check (LangGraph, Temporal, Restate, Shepherd) | Not done | |

The working tree had an uncommitted scheduler split when this was written: `crates/graphreact-core/src/runtime/scheduler.rs` deleted and `scheduler/` untracked, on `master` at 435d5ef. It is a pure move (same set of functions). The kernel work does not touch it. Ask before touching or committing it.

## What is built

Seven slices, all in `crates/graphreact-kernel`. The first is on branch `kernel/slice-1`, the second on `kernel/slice-2`, the third on `kernel/slice-3`, the fourth on `kernel/slice-4`, the fifth on `kernel/slice-5`, the sixth on `kernel/slice-6` and the seventh on `kernel/slice-7`, each continuing from the one before. All seven were pushed to GitHub on 27 November, as branches of those names. None is merged into `master`, which has moved on there since the first slice was begun from it at 435d5ef.

| Part | Where | Tests |
| --- | --- | --- |
| Structure: nodes, contracts, typed edges, funders, budgets, consent, validation, warnings, digest | `src/structure.rs` | unit tests in the file |
| Changesets: five operations, cascade, hand-over, plan, inverse, charges | `src/changeset.rs` | unit tests in the file |
| Who may make a change: authority, or consent | `src/authority.rs` | unit tests in the file |
| Everything the kernel knows, as a fold over the log: structure, state, mail, effects, runs, balances, meters, pending requests | `src/model.rs` | unit tests in the file |
| What a handler sees: state, emit, effect, change request | `src/activation.rs` | `tests/scheduler.rs`, `tests/requests.rs` |
| Mailboxes, worker pool, effects, the per-run cap, recovery | `src/kernel.rs` | `tests/scheduler.rs`, `tests/recovery.rs`, `tests/meter.rs`, `tests/cap.rs` |
| The change door, the regional pause, stale requests, the guard against use from a handler | `src/door.rs` | `tests/door.rs`, `tests/budget.rs`, `tests/requests.rs`, `tests/stale.rs` |
| Slice 1 acceptance: a reviewer added mid-activation, reverted, the process killed and recovered | | `tests/acceptance.rs` |
| Slice 2 acceptance: tests A to F below | | `tests/acceptance_slice2.rs` |
| Component versions, judge components, and the rules for judges | `src/structure.rs`, `src/kernel.rs`, `src/door.rs` | `tests/judges.rs` |
| Scores, from a judge node and from the host, and what a subject ran under | `src/activation.rs`, `src/kernel.rs`, `src/model.rs` | `tests/scores.rs` |
| Recordings, following the recorded order, and the reproduction check | `src/replay.rs`, `src/kernel.rs` | `tests/replay.rs`, unit tests in `src/replay.rs` |
| Branches: making one, and opening a kernel on one | `src/branch.rs` | `tests/branch.rs`, `tests/branch_of_branch.rs` |
| Calls on a branch: reuse, stand-ins, safe calls, calls not made, and a crash part-way through one | `src/kernel.rs`, `src/replay.rs` | `tests/branch_calls.rs`, `tests/branch_crash.rs` |
| The comparison module | `src/compare.rs` | `tests/compare.rs` |
| Slice 3 acceptance: tests 1 to 8 under "Judging and replay" | | `tests/acceptance_slice3.rs` |
| A node's seats and queue limit, the two operations that set them, and who may | `src/structure.rs`, `src/changeset.rs`, `src/authority.rs` | unit tests in those files, `tests/budget.rs` |
| Seats, queues, and where every undelivered message is | `src/model/flow.rs`, `src/model.rs` | `tests/seats.rs`, unit tests in `src/model.rs` |
| Sends that wait, refuse-at-once, the send deadline, and telling the sender, of a send given up and of one dropped with its target | `src/kernel.rs`, `src/activation.rs`, `src/model.rs`, `src/door.rs` | `tests/backpressure.rs`, unit tests in `src/model.rs` |
| Deadlines on effects, and calls that come back late | `src/kernel.rs` | `tests/deadlines.rs` |
| Holding an item and releasing it | `src/kernel.rs`, `src/model.rs` | `tests/holds.rs` |
| Recovery with work part-way through the flow | | `tests/flow_recovery.rs` |
| Queues, waiting sends and give-ups on a replay and a branch | `src/replay.rs`, `src/kernel.rs` | `tests/flow_replay.rs`, unit tests in `src/replay.rs` |
| The funder notice | `src/kernel.rs`, `src/model/flow.rs` | `tests/notice.rs` |
| The views | `src/views.rs` | `tests/views.rs` |
| Slice 4 acceptance: tests 1 to 10 under "Capacity and flow" | | `tests/acceptance_slice4.rs` |
| Schedules in the structure, the two operations that set them, what they cost and who may ask | `src/structure.rs`, `src/changeset.rs`, `src/authority.rs` | unit tests in those files |
| A deadline for every effect: the handler's, the adapter's or the kernel's | `src/activation.rs` | `tests/deadlines.rs` |
| Timers, and cancelling one | `src/activation.rs`, `src/kernel.rs`, `src/model.rs` | `tests/timers.rs` |
| A deadline on every hold | `src/kernel.rs`, `src/model.rs`, `src/model/flow.rs` | `tests/holds.rs`, a unit test in `src/model.rs` |
| Schedules firing | `src/kernel.rs`, `src/model.rs`, `src/replay.rs` | `tests/schedules.rs`, `tests/clock_set_back.rs` |
| Slice 5 acceptance: tests 1 to 7 under "Time" | | `tests/acceptance_slice5.rs` |
| Retries: attempts, the wait between them, and calls that come back late | `src/activation.rs`, `src/kernel.rs`, `src/model.rs`, `src/replay.rs` | `tests/retries.rs`, a unit test in `src/model.rs` |
| Suspension, the word to the funder, and the funder's resume | `src/kernel.rs`, `src/model.rs`, `src/model/flow.rs`, `src/structure.rs` | `tests/suspension.rs` |
| What the host can do: pause, drain, resume, cancel a run, send a set-aside message again, and a replay doing the first four where its recording has them | `src/kernel.rs`, `src/model.rs`, `src/model/flow.rs`, `src/replay.rs` | `tests/controls.rs` |
| Slice 6 acceptance: tests 1 to 8 under "Failure" | | `tests/acceptance_slice6.rs` |
| The paths of failure that the sixth slice had no test for | | `tests/failure_paths.rs`, and tests in `tests/holds.rs`, `tests/notice.rs`, `tests/schedules.rs`, `src/model.rs` and `src/kernel.rs` |
| A stored sample of a store in log format 7, and of a branch of it | `tests/samples/log-format-7` | `tests/sample_store.rs` |
| The log in segments, the archive, and reading from both | `graphreact-persistence/src/local.rs` | unit tests in the file |
| Migration by copy from log format 7 | `graphreact-persistence/src/migrate.rs` | unit tests in the file, `tests/sample_store.rs` |
| A failure its adapter reports as final | `src/kernel.rs`, `graphreact-persistence/src/adapter.rs` | `tests/retries.rs` |
| Snapshots, and starting from one | `src/snapshot.rs`, `src/model.rs`, `src/kernel.rs` | `tests/snapshots.rs`, unit tests in `src/snapshot.rs` and `src/model.rs` |
| Archiving behind a snapshot, and what reads the archive: sending again, branching, a run's participants | `src/kernel.rs`, `src/branch.rs`, `src/views.rs` | `tests/archive.rs` |
| Changing a node's component version, and converting its state | `src/changeset.rs`, `src/authority.rs`, `src/door.rs`, `src/model.rs`, `src/kernel.rs` | `tests/version_change.rs`, unit tests in those files |
| Slice 7 acceptance: tests 1 to 8 under "Lasting for months" | | `tests/acceptance_slice7.rs` |
| What the model and a snapshot cost for each run and each message | | `tests/growth.rs` |
| A stored sample of a store in log format 8, and of a branch of it | `tests/samples/log-format-8` | `tests/sample_store.rs` |

The slice 2 acceptance tests, each a test in `tests/acceptance_slice2.rs`:

- **A.** A builder inserts a reviewer between itself and the shipper by its own request, paying from its budget, with the shipper accepting drafts by rule.
- **B.** The same request from a builder with no budget is refused, a `ChangeRefused` is in the log, and the builder receives the outcome.
- **C.** A shipper that accepts drafts only from the reviewer component cannot be wired to directly by a builder.
- **D.** A node that keeps asking for nodes stops at its budget. Two nodes sending to each other for ever stop at the cap, and the run ends stopped-at-cap.
- **E.** Removing a node returns its unit and unspent budget. A hand-over removal followed by its revert leaves every balance exactly as it started.
- **F.** A kill between an activation's commit and the door's submission neither loses nor repeats the request, and balances and the meter come back identical from the log. The first process is a child of the test and is killed outright.

Supporting changes outside the kernel crate:

- `graphreact-persistence`: log format 8, with the log laid out in segments and an archive beside them, the state a change of version replaced on a change record, and a code for a failure that is final; a migration by copy from format 7, `migrate_store` and `migrate_together`; a way for an adapter to report a failure as final; before that, log format 7, with the five records and the fields that failure added; before that, log format 6, with the two records and the fields that time added, and a method by which an adapter says how long its calls may take; before that, log format 5; the structure-change, refusal, run-start, run-stop, host-score and branch-origin records, and the four that capacity and flow added; a lineage of bundles in the local store; `StoreReader`, which reads a store without writing to it; ids derived from their cause; and the effect adapter trait and registry, moved here from `graphreact-durable-runtime`, with a method by which an adapter says whether it is safe on a branch.
- `graphreact-durable-runtime`: updated to compile against the new record fields and the adapter trait. Its behaviour is unchanged. It shares the store's code, so its log is in segments too.

Each new check in the third slice was broken once and its test seen to fail, both in the step that added it and again against `tests/acceptance_slice3.rs`. The same was done in the fourth: 76 rules broken in the steps that added them, and 14 again against `tests/acceptance_slice4.rs`, at least one for each of the ten tests. A test failed every time. After the rulings of 20 November, 60 more were broken: 30 for the four rulings that were changed, 22 for the paths that had no test and the faults found on the way, and 8 for the idle wait and the notice that does not count. A test failed for 59. The other passes because it changes nothing the kernel does: it loosens a condition on a hold that the check beside it makes anyway. In the fifth slice 53 rules were broken in the steps that added them, and 15 again against `tests/acceptance_slice5.rs`, at least one for each of the seven tests. Twice a rule had no test that failed at first: which of two default deadlines a replay's wait follows, and a schedule added together with its node. A test was added for each, and then a test failed every time. After the rulings of 21 November, 15 more were broken: seven for the two rulings that were changed, and eight for the seven paths that had no test. A test failed every time. In the sixth slice 70 rules were broken in the steps that added them: 21 for retries, 22 for suspension and 27 for what the host can do. A test failed at once for 64. For the other six a test was missing or looked the wrong way, each was put right, and then a test failed every time. They were: the count of failures starting again at a resume, a message sent again on a replay, which message a record's body is, a cancel that is the last thing to happen to a run, a node that takes a paused node's id, and how soon following ends at a node that is not working. Twenty-two were broken again against `tests/acceptance_slice6.rs`, at least one for each of the eight tests, and a test failed for 20. The other two are rules that test 6 does not look at, and that `tests/controls.rs` does. After the rulings of 27 November, 41 more were broken: 15 for the stopped node that is not full, 13 for the replay that does what the host did, two for faults found on the way, and 11 for the paths that had no test. A test failed every time. Two things came of breaking them. Where a broken rule left a replay stuck, its test failed only when the replay had waited its eleven minutes, so the tests that replay now give their replays ten seconds. And two tests hung instead of failing, which was the order in which their rigs were dropped: see "Failure: found while building". In the seventh slice 86 rules were broken in the steps that added them: 24 for the log in segments and the migration, four for a failure that is final, 19 for snapshots, eight for archiving, one for a branch and its parent in two formats, and 30 for a change of version. A test failed at once for 72. For 12 no test failed: a log older than format 7 offered to the migration, a record cut short in the middle of the log read through a writer, a whole snapshot of another snapshot version, one of another log format, a snapshot written in place and not moved there, a store started from a snapshot and not checked against its stored structure, a snapshot further on than the log now reaches, a file of another name taken for a snapshot, where a change of version stands among the operations of a record, a converter called for a change that would be refused, the answers to a change a node asked for among what a new contract must take, and a change record whose converted state is not an object. A test was written for each, and then a test failed every time. The other two hung where they should have failed, and now fail: see "Lasting for months: found while building". Writing the list of rules to break also showed a refusal with no test, a branch against a parent in another format, and writing the limits showed a fault with no test, a second archiving after the archive was taken away. Each has a test now, and that last was seen to fail before the fault was put right. After the rulings of 27 November on what had been read and settled, 18 more were broken: seven for a resume that is skipped, three for when a replay is over, five for an effect of a removed node, and three for the state a converter was given. A test failed at once for 16. The other two are parts of what "nothing to resume" means that the kernel itself never reaches, since a resume that can be applied is applied before the rule is asked. They matter to the check made from two stores. A test of the rule where it is defined was written, and then a test failed for both. What has no test is listed under "Limits".

## How the kernel behaves

Everything in this section is built and tested. It is the decisions of 19 November, as they now stand.

### Records

- The log is format 8. A store laid out as format 7 laid it out, with its log in one file, is refused on open with `NeedsMigration`, which says to migrate it by copy. A record in any other format is refused with `UnsupportedVersion`. The structure bundle is format 6, and a bundle in an earlier format is refused. The two are separate numbers. Both went to 4 in one step for judging and replay, each went to 5 in one step for capacity and flow, and each went to 6 in one step for time. The log went to 7 in one step for failure, which changed nothing in the bundle. It went to 8 in one step for lasting for months: the log is laid out in segments, a `StructureChange` carries the state that a change of a node's version replaced, and a failed outcome has a code for a failure that is final. That added no kind of record and changed nothing in the bundle.
- A commit of several records is not atomic on this log: a crash can keep a prefix. So anything that must happen together is one record.
- The kernel writes twenty-two kinds of record: `RunStarted`, `ActivationCommitted`, `EffectDispatched`, `EffectCompleted`, `MessageDeadLettered`, `StructureChanged`, `ChangeRefused`, `RunStopped`, `ScoreRecorded`, `BranchStarted`, `ReplayInterrupted`, `SendGivenUp`, `QueueFullNoticed`, `EffectReturnedLate`, `Resumed`, `HoldExpired`, `ScheduleFired`, `EffectAttemptFailed`, `SuspensionNoticed`, `NodeControlled`, `RunCancelled` and `MessageResent`. The format also has kinds left from the old runtime, for a timer fired, a timer cancelled, a cancellation asked for and a snapshot installed. The kernel writes none of them: a timer is an effect, and its firing is an `EffectCompleted`.
- An activation's commit carries a clock stamp since format 5, and what the activation did about flow: what each send does if its target is full, sends refused at once, a hold, releases, and asks to be told of a full queue.
- `ReplayInterrupted` was added after format 4, as one more kind at the end of the list. That leaves the encoding of every earlier record as it was, so a log written before it reads the same and the format number did not change. A test pins where the kinds sit.

### Ids

- A message from outside, and the run it starts, get fresh ids.
- Every id below that is derived from what caused it: an emitted message from its activation's input and its position among that activation's sends; an effect and a change request likewise; a result from its effect; an outcome from its request.
- So the same activation of the same message gives the same ids wherever it runs. That is what lets a replay be compared with its recording by plain equality.
- An id therefore names work within one store. A branch holds the same ids as its parent for the work it replays.

### How a message becomes durable

- A message a node emits is durable, and will be delivered, because it is listed in that node's `ActivationCommit`. No second record follows.
- A message from outside is durable by one `RunStarted` record, which also carries the run's cap.
- An effect's result is durable by the `EffectCompleted` record that carries it.
- The outcome of a node's change request is durable by the record that settles the request: the `StructureChanged`, or the `ChangeRefused`.
- Word that a send was not delivered is durable by the record that says so: the sender's `ActivationCommit` for a send refused at once, or the `SendGivenUp`. A notice that a queue has stayed full is durable by its `QueueFullNoticed` record.
- A timer's message is durable by the `EffectCompleted` record of its firing, word that a hold ran out by its `HoldExpired` record, and a schedule's message by its `ScheduleFired` record.
- Word to a funder that a node is suspended is durable by its `SuspensionNoticed` record, and a set-aside message that is sent again by its `MessageResent` record.
- **One message is in no record.** Word that a send was dropped because its target was removed is not written anywhere. The `StructureChanged` record lists the dropped send by id and carries no message for its sender. The model works the word out from that send and the record's stamp, and works out the same message every time the log is read, so it is as durable as the record. Every other message has its body in a record. Someone reading the raw log sees the activation that handled this one, and never the message itself.
- A message is finished with by the `ActivationCommit` that names it as input, by a dead letter, which is a `MessageDeadLettered` record or a listing by id inside a `StructureChanged`, a `RunStopped`, a `RunCancelled` or a `BranchStarted`, or by a `SendGivenUp`. A dead letter is what the design calls a message set aside. The two are one thing.
- No record says that a message arrived, got a seat or gave it up. See "Seats and queues".

### Runs

- One run per message that enters from outside, with one attempt. A notice that a queue has stayed full starts a run of its own in the same way. So do a schedule's firing, word to a funder that a node is suspended, and a set-aside message that the host sends again. The run id doubles as the correlation id on every message in the run.
- A run ends when nothing of it is outstanding: no message in hand, queued or waiting to leave its sender, no unfinished effect, no unsettled change request, and no item held. Or it ends when it is stopped at its cap.
- A run ends `Succeeded` unless something in it was dead-lettered (`Failed`), an effect ended indeterminate (`Indeterminate`), it was stopped at its cap (`StoppedAtCap`), or the host cancelled it (`Cancelled`). A refused change request is an answer, not a failure, and does not fail the run. Nor is an effect that was not made because the store is a branch, an effect that timed out or failed, or a send that was refused or given up where the sender was told. A send given up with nobody to tell fails the run, as a dead letter does.
- While a run has no message anywhere and something unsettled, an effect, a change request or a held item, it reads `Waiting`.
- A run that was unfinished where a branch was taken ends `Dropped` on the branch. It goes on in the parent.
- Run status is derived by folding the log; no separate status record is written.

### Edges, emits and system routes

- An edge is directed and lists the message types it carries. Each listed type must be emitted by the source and accepted by the target. An edge's kind is a label only. There is one edge per source, target and kind; changing what it carries is a remove and an add.
- An emit is checked against the edges of the structure version the activation started under. Mail already queued when an edge is removed is still delivered.
- A blocked emit returns an error to the handler and is recorded in `blocked_emits` inside that activation's `ActivationCommit`.
- Four system routes exist without an edge: mail from outside, to a type the node lists in `accepts_external`; effect results, from `__effect__`, to a type the node lists in `accepts`; change request outcomes, from `__door__`, likewise; and what the kernel says about flow, from `__flow__`, likewise: word that a send was not delivered, that a hold ran out or that a node the node funds is suspended, and notice that a queue has stayed full.

### Validation

- "A required input has a source" is a hard rule. A change that would leave a required type with no incoming edge that carries it from a node that emits it is refused.
- "An emitted type has a recipient" is a warning in the plan and in the receipt. The change commits. At run time the send is blocked and recorded.
- A node whose funder does not accept `node.suspended` is a warning too. The funder would not be told if the node were suspended. See "Suspension".
- A funder must exist, and funding cannot go in a circle.
- No node may be left unable to pay for the nodes it funds. This holds for the first structure and for every version after it.
- A judge sends only to other judges. An edge from a judge to a node that is not one is refused, for the first structure and for every change, the host's included.
- A node has at least one seat. Its queue limit may be nought: it then takes work only into a free seat.

The hard rule on required inputs still limits removal. A source cannot drop the last edge that feeds a type its target requires, and a node cannot be removed, by itself or by anyone, while another node requires something only it supplies.

### Authority

- A node has authority over itself and over everything it funded, directly or further down.
- The host has authority over everything and is unlimited.
- Every submission carries who is asking, set by the kernel and never by the caller. A submission made through the public handle, `Kernel::door()`, is the host's.
- Nodes never hold a door handle. A node's request is an output of its activation, and the kernel submits it.
- A judge may not ask for structural changes. Its request is refused before it is looked at, whatever it asks for and whatever authority it has.
- More seats for a node must be asked for by its funder, anything above that, or the host. A node's authority over itself does not count for a raise, because the seats are charged to its funder and every other charge falls on whoever asked. Fewer seats, and a change of queue limit, need ordinary authority.
- A `ChangeDoor` is host authority: whatever holds one can change anything, with no budget, consent or authority check. A handler must never capture one, and one must never be among the things offered to a node written in another language or driven by a model.
- `ChangeDoor::submit` and `revert` refuse, with `CalledFromHandler`, when called on a thread that is running a handler. That guard catches accidents. It does not catch a handler that starts a thread of its own and calls from there; a test states this.

### The change door

- One call, `ChangeDoor::submit`, for every change. `revert` builds a submission from a stored inverse and goes through `submit`.
- The door plans the change, validates it, checks authority and consent, holds the mailboxes of the nodes the change touches, waits for their current activation to finish, appends one `StructureChanged` record, and releases them. The wait has a timeout; on timeout nothing is changed.
- A structure version is a number plus a digest. The first structure is version 1 and has no change record; its digest is the store's identity.
- Nine operations: add node, remove node, add edge, remove edge, change funder, set capacity, set queue limit, set schedule, remove schedule. The last four keep the node's mail and state, and hold the node while they are made. Changing props, code or a contract is not an operation.
- The change record says who asked, the request behind it if a node asked, who paid what, and on what ground each end of each added edge was allowed.

### Node change requests

- A handler asks with `ctx.request_change`. The request is stored in the activation's `ActivationCommit`. Once the activation has committed, the kernel submits it through the door as that node. Requests are submitted one at a time, in the order they were committed.
- A node the request adds is funded by the node that asked, whatever the request says.
- The outcome reaches the node as a message on a system route, of a type the request names, in the same run. A node whose contract does not accept those types cannot ask.
- `ChangeRefused` is written when a node's request is refused, whatever the reason: the asker is a judge, stale, no authority, consent refused, cannot pay, failed validation, a door timeout, the requester gone, or the run stopped. Each has a typed kind. It is never written for the host: a change the host submits and the door rejects writes nothing.
- A request that is in the log with neither a change record nor a refusal is still pending after a restart and is submitted then, once.
- A request is refused as stale if a structural change committed after the asking activation touched any node or edge the request touches. It does not matter who made that change, with one exception: a change made by an earlier request from the same activation does not count. Requests from one activation were made together, and a later one may build on an earlier, a node and then an edge to it. The node is told of a stale refusal like any other, and can ask again.
- What a change or a request touches: every node it adds, removes or moves, every edge it adds or removes, and both ends of each of those edges. That is the door's meaning of the word, plus moves.
- The version a request was asked under is the version current where its activation's commit sits in the log. Nothing is stored for it; it comes from the order of the records.
- Staleness is checked before validation and authority, so a node is told to ask again and is not shown an error caused by the newer structure.

### Structure budget (enforced)

- A unit is a seat or a schedule. A node costs its funder one unit for each of its seats and one for each of its schedules, plus the node's starting budget. With one seat, the default, that is what a node cost before seats.
- More seats are charged to the node's funder, a unit each, and fewer are refunded, inside the change record. A change that would leave the funder unable to pay is refused.
- For a new node the funder is the requester. For a node restored by a revert it is the funder recorded for it, and the change is refused if that funder cannot pay. Only the host can revert.
- The first structure may declare a funder per node. The host funds the top. Each node declares its starting budget, and the first structure must be affordable.
- A node may be removed by anything with authority over it. The default is a cascade: the nodes it funded go too, deepest first. The cascade is expanded when the change is planned and listed in the plan. The removal may instead hand the funded nodes to the removed node's funder.
- Removing a node returns its units and its unspent budget to its funder.
- Change funder moves a node and keeps its mail and state. The new funder pays the old one what the node cost. So a hand-over comes to no new charge, and its revert restores every balance exactly.
- The funder and the starting budget are part of the structure and of its digest. Balances are not; they are kept from the budget entries in the log.
- The charge sits inside the change record.

Under these rules a node's balance always equals its starting budget less what it has paid for the nodes it now funds. The kernel keeps balances from the log as decided, and checks them against that figure at every change, so a change record whose entries do not add up is refused on replay.

### Consent (declared part)

- Adding an edge: each end needs either the requester's authority over it or its own consent, for every type the edge carries.
- Removing an edge: authority over either end suffices. Each end has that over itself.
- Consent is per message type and per end, in the contract, and so per component: accept by rule, optionally only with one of a list of named components at the other end; ask me; or refuse. The default is refuse.
- "Accept by rule" is checked by the kernel with no messages.
- Reverting a removal is an add and needs the same authority or consent. Only the host reverts, and the host has authority.

A first structure is closed to its own nodes unless its contracts open it: a node has authority only over what it funded, and every contract refuses by default.

### Meter (recorded, never enforced)

- Per node, from the log: activations that committed, activations that failed (counted separately), effect dispatches, attempts at an effect that failed and were followed by another, and named counters reported by adapters.
- An adapter returns an `EffectReport`: its result and optional counters, on success or failure. The counters are stored in `EffectCompleted` and summed, not interpreted.
- Every invocation of an effect has a dispatch record of its own, so an effect invoked twice across a crash counts as two. The record is written before the call, so the log counts attempts.
- A removed node takes its meter with it, kept apart as retired. A reused node id starts a fresh meter.
- On a branch, a dispatch that reused a recorded result, went to a stand-in, or was held back is counted as a dispatch and also under its own heading. What a reused result counted when it was first obtained is added to the node's counters again, and also kept apart as reused.
- A call that comes back after its effect timed out is counted as a late return. What it counted is added to the node's counters and also kept apart as late. If the node that asked has been removed, before the time-out or after it, the count goes to that node's retired meter, and not to whatever node has its id by then.
- The same figures are kept per run, for the comparison module.

### Per-run cap (enforced)

- A step is one committed activation or one effect dispatch, repeats included. Every attempt at an effect is a dispatch, so every attempt is a step, and one that would pass the cap stops the run. A failed activation is not a step and a change request is not a step.
- The cap is a kernel setting, which the host can override per outside message with `send_with_cap`. It is recorded with the message that starts the run.
- A run is stopped when it would take a step past its cap. Stopping is one record, `RunStopped`. The run's waiting mail is dead-lettered in it, by id, including the input of any activation in progress, whose work is discarded. A stopped run commits nothing further.
- Effects in flight are asked to stop where the adapter can. An effect that completes after the stop is still recorded, and its result dead-lettered.
- A change request whose run was stopped is refused and not answered.
- The cap replaces the hop limit. `DurableMessage.ttl` stays, because other crates share the type, and the kernel does not use it.
- Stopping a run frees the seats of its items at once, even where an effect of one is still in flight, and dead-letters its sends that were waiting to leave with the rest of its mail.
- The cap does not bound three things. A timer takes no steps while it waits, so a run waiting on one never reaches the cap before it fires; a call that is out is bounded by its deadline and a held item by its hold's. Nor does the cap bound a schedule, each of whose firings is a run of its own. Work that leaves and comes back in from outside, such as an adapter that sends a message into the kernel, starts a new run with a fresh count. The cap bounds a run, not the system.

There are no token budgets, no rates and no per-node caps on work. This narrows target.md: requirement R14 and the Budgets part describe limits on tokens, time and context, per node and per group. Spend is metered but not capped, and the only enforced limits are on node count and on steps per run.

### Removed nodes

- Mail for a removed node is dropped inside the `StructureChanged` record, by message id: what it had in hand, what was queued, and sends still waiting to get into its queue. The bodies are already in the log. Mail of the first two kinds is dead-lettered.
- The sender of a send that was still waiting is told, as it is of a send given up: by `send.undelivered`, with the message itself and the reason `target_removed`. That needs the sender to be there still once the change is made, and its contract to accept the type. Its run is then none the worse, and its seat is freed when it has handled the word. A sender that cannot be told loses the send as a dead letter, and its run has failed.
- The change record lists every dropped message alike and carries no message for the sender. The model works the word out from the send and the record's stamp, the same way live and on recovery. The door asks the model the same question, to say in its receipt which sends were told of and which messages are lost.
- Only the node that sent is told. A node that the same change puts in the sender's place under its id is told nothing.
- The new structure is in force before any of the mail is dropped, so nothing takes a seat or a place in the queue at a node that is going. Sends that never got in are seen to before any of the node's own mail is dropped. The same change may put another node in the removed one's place under its id, and dropping the old node's mail makes room at the new one, which a send still waiting would otherwise take.
- A removed node's seats go with it. An item it was holding no longer keeps its run open.
- A removed node's timers are cancelled by the `StructureChanged` record. They never fire, send nothing, and keep no run open: a run that was waiting only on such a timer ends by that record, none the worse. The record does not list them. The model works them out as it applies the record, and the door's receipt names them by the same rule.
- A send a removed node had left waiting still waits, and goes in when there is room, though its sender and its edge are gone. If it is given up there is nobody to tell, its run fails, and a node that has taken the sender's id since is told nothing.
- A call a removed node had out stays out. Its result is dead-lettered when it arrives, even if a new node has since taken the id. The door does not wait for effects.
- No new attempt is made for an effect once its node has been removed. An attempt that is out is left to return, and if it failed, that failure is the last, whatever the request allows. An effect with nothing out, because it was waiting between attempts or had not yet been dispatched, is ended at once in place of the attempt that was next: by an `EffectCompleted` whose failed outcome has the code `node_removed` and says that no attempt was made. Nothing is called and no dispatch is written. Its word is set aside like any result for a removed node, and its run ends failed.
- A call of a removed node that was out when the process stopped is not made again at the next start, though it is safe to repeat. It is recorded as indeterminate, as a call of a stopped run is.
- A removed node's state is dropped. Re-adding the id starts empty: a node that takes the id of one that was suspended, paused or draining is none of those, and has failed at nothing.

### Failure

- A handler that returns an error or panics commits nothing. Its input is dead-lettered, which is to say set aside, with a `MessageDeadLettered` record whose cause says so. It is not handled again unless the host sends it again. The item's seat is freed unless something else the node asked for on it is still out.
- "Finished effect" means `EffectCompleted` is in the log. An idempotent effect interrupted before that is called again after recovery with the same effect id. A non-replayable one that had been dispatched is recorded as indeterminate and not called again.
- Mail still waiting at a crash is delivered after recovery. On start the kernel dead-letters only what its node no longer takes, and it judges each message by the route it came by: one from outside by the types the node accepts from outside, any other by the types it accepts.

### Retries

- A handler asks with `ctx.effect_with`, which takes terms beside the request: how long each attempt may take, and how many times the call may be made with how long to wait between tries. `ctx.effect` and `ctx.effect_within` ask for one attempt, as before.
- Only an effect that is safe to repeat is tried again. Whether it is, is its adapter's word, which a handler does not know. A request for retries on an effect that is not safe to repeat is taken, recorded as one attempt, and made once.
- Attempts are numbered from one. Each has an `EffectDispatched` record of its own, which says which attempt it is. So each is a step of its run and a dispatch on the meter.
- An attempt that fails, or does not come back within the effect's deadline, and that may be followed by another, is recorded by an `EffectAttemptFailed`: which attempt, why, what it counted, and when the next is due. The node is told nothing. The effect is still outstanding: it keeps its item's seat and its run open.
- The attempt that settles the effect is recorded by `EffectCompleted`, as any result is: a success, or the failure of the last attempt, which the node is given by the request's error type. The node hears of the effect once.
- The wait between attempts goes by the clock, and time with no process running counts toward it, as for a timer. After a restart an effect that was waiting is dispatched when it is due, or at once if that has passed. The restart itself makes no attempt.
- Each attempt has the effect's deadline to itself, measured from its own dispatch.
- A call that comes back after the kernel stopped waiting for it is late and discarded, whatever is out by then: the next attempt, or nothing. `EffectReturnedLate` says which attempt came back, and what it counted is metered as late.
- A call that is not made because the store is a branch is not tried again: nothing was called, and not calling it again would come to the same. Nor is anything tried again in a run that has been stopped or cancelled, or for a node that has been removed: see "Removed nodes".
- An adapter may report a failure as final, with `EffectReport::err_final`: trying again would fail the same way. A final failure is never tried again, whatever the request asks. It settles the effect at that attempt, by an `EffectCompleted` whose failed outcome has the code `final_failure`. The node is given it by the request's error type, with that code as its `kind`, which tells it apart from a failure that ran out of attempts. Because the record says the failure was final, a replay that reuses it stops where the recording stopped, though the change under test asks for more attempts.

### Suspension

- A node whose handler fails three times in a row is suspended. Three is the kernel's setting and a guess. Only a failed handler counts, and any activation of the node that commits starts the count again.
- How many failures suspend a node is a setting and is not in the log. So the `MessageDeadLettered` record of the failure that reaches the number says itself that it suspends the node. There is no second record for a crash to lose.
- A suspended node handles nothing, not even an answer on an item it has in hand. Mail goes on entering its seats and its queue until the queue is at its limit. Then senders wait and the host is refused, so back-pressure builds behind it. The host's error says the node is suspended, not that it is full.
- A timer of a suspended node still fires when it is due, and a hold of its still runs out. Those are the clock's doing. The word waits in the node's mail until the node works again.
- Suspension is operating state, read from the log. It is not a structural change: the structure and its version are as they were.
- The node's funder is told, if the funder is a node and its contract accepts the fixed type `node.suspended`. The word is one `SuspensionNoticed` record. It starts a run of its own with the kernel's default cap, as a notice of a full queue does. It comes from `__flow__` and names the node, how many times it failed, and what the last failure said. A funder that takes nothing more, because it is full or the host is draining it, is told when it does. A funder that is itself paused or suspended takes mail, so the word is sent, and waits there until that funder works again. One word is sent for one suspension.
- A structure in which a node's funder does not accept `node.suspended` gets a warning, not an error, and such a funder is never told. For a node the host funds nobody is told: the record says the node is suspended, and the view shows it suspended with no funder.
- The funder may resume the node with `ctx.resume_node`. That is an output of an activation, in its commit, and by that record the node works again with its count begun afresh. The ask is refused there, and the refusal recorded, if the node is not suspended, is not funded directly by the node that asked, or was already resumed by the same activation.
- Or the funder may replace the node through the door, by a change request like any other.
- The host can resume any node. See "What the host can do".
- The kernel counts as idle while the only mail there is lies at nodes that are not working.

### What the host can do

- Five things beside structural changes and scores, each one record: pause, drain and resume a node (`NodeControlled`), cancel a run (`RunCancelled`), and send a set-aside message again (`MessageResent`). None changes the structure or its version. Each is refused when called on a thread that is running a handler, as the door is, with the same gap.
- **Pause.** The node handles nothing, answers included. Mail still enters its seats and its queue until the queue is at its limit. A timer of its still fires and a hold of its still runs out, and the word waits.
- **Drain.** The node handles what it has in hand and in its queue, answers included, and takes in nothing new, however much room it has: a sender waits, a schedule's firing and a notice wait, and the host is refused. When it is empty it stays closed.
- **A stopped node is not full.** A node that takes nothing more because the host is draining it, or because it is paused or suspended with its queue at its limit, is refused to the host with an error that names which: draining, paused or suspended. Where more than one holds, what the host did is named before a suspension, and a drain before a pause. Only a node that nothing has stopped is called full.
- **Resume** ends a pause, a drain and a suspension, whichever the node is under, and starts its count of failures again. A node works only if it is neither paused nor suspended.
- The later of a pause and a drain stands. Pausing a draining node lets mail in again and stops it handling. Draining a paused node does the reverse: it starts on the mail it has, by that record. A control that would change nothing is refused and writes nothing.
- **Cancel a run.** As stopping at the cap, with the status `Cancelled`. The run's waiting mail is set aside in the record, by id, including the input of any activation in progress, whose work is discarded. Its seats are freed and its timers cancelled, and an effect of it that was waiting between attempts goes with it. Calls it has out are asked to stop, where their adapter can. One that comes back is recorded and its result set aside. A send of the run that was waiting to leave is set aside with the rest, and its sender is not told. A change the run asked for that the door has not yet settled is refused when the door comes to it, and nobody is told. A run that has ended, or that the store does not know, cannot be cancelled.
- **Send a set-aside message again.** Every dead letter is set aside, whatever set it aside. `Kernel::resend` takes its id. It starts a new run with the default cap, by a record that carries the message and names the first one and its run. The run the message was first part of stays as it ended. The message stays set aside, and can be sent again.
- The message sent is the body of the first under a new id. It is work: it needs a seat or room in the queue even if it was first an answer, because the item it answered is gone. It is judged by the route it first came by: one that came from outside by the types the node accepts from outside, any other by the types it accepts.
- The model does not keep the bodies of set-aside messages. The body is read from the log, the archive included, without holding the kernel up. Sending again is refused, with nothing written, if the body cannot be read, or if the message's node is gone, no longer takes the type, or takes nothing more. Where the body is in a segment that was archived and taken away, and the kernel was not told where, the error says which records could not be found. In the last case the error says whether the node is full, draining, paused or suspended.


### The store

- The frame header keeps the first structure's digest as the store's identity. Later structures are stored as further bundles under their own digests, and each change record names the digest before and after.
- A kernel that is shut down lets go of its store though a call it made is still out, so the store can be opened again at once. The result of such a call, if it ever comes, goes nowhere. Its dispatch is in the log, and the next kernel to open the store settles the effect from that.
- `read_model` reads a store into the kernel's model without starting anything. It reads through `StoreReader`, which opens nothing for writing, takes no lock, creates nothing and leaves a torn tail alone, so it never changes the store and can read one a kernel is running on. It reads as a kernel does on starting: from the newest snapshot that can be used and the records after it.
- A store is named by its path. One whose archived segments were taken somewhere else is named with that place as well: `StorePlace::new(root).with_archive(dir)`, or `KernelConfig::with_archive` for a kernel.

### Segments and the archive

- The log is a row of files under the store's `segments` directory, each named by the sequence of its first record, in twenty digits. A record is never split across two files, and nor is a commit of several records. The first commit after a segment has reached its size begins the next. The size is 64 MiB unless the kernel is given another with `KernelConfig::with_segment_target`.
- Only the last segment is written to. A writer that opens a store cuts a record that was cut short off the end of the last segment. A record cut short anywhere else is an error, for a writer and for a reader.
- `Kernel::archive` moves the segments the store can start without into the store's `archive` directory. Nothing is deleted, by this or by anything else in the kernel. A segment is moved by a rename, so it is whole in one place or the other at every moment.
- A segment is moved only behind a snapshot that has been read back and checked: the file is whole by its checksum, the model in it reads, and the log still holds the record it was taken after. The newest snapshot that passes is used, and the report says which, and which newer ones were passed over and why. With no snapshot that passes, nothing is moved and the call is refused.
- Two segments stay whatever the snapshot stands in for. The last, which is being written to. And the one that holds the record the snapshot was taken after: a snapshot is checked against that record every time it is used, so the store could not start from the snapshot without it.
- The host may move the `archive` directory away. Whatever then has to read old records is told where it went. The store's own `archive` directory and the place it was told of are both read, because a kernel whose archive was taken away goes on archiving into its own directory. A segment found in more than one place is read once.
- What needs the archive: reading the whole log, sending a set-aside message again when its body is there, making or replaying a branch, checking a branch against its parent, and working out a run's participants. Each says which records it could not find. What does not: starting, running, taking a snapshot, the flow view, and comparing.

### Snapshots

- A snapshot is the kernel's whole model at a place in the log, in one file under the store's `snapshots` directory, named by how many records it holds.
- It is taken by reading. `write_snapshot(store)` takes one of any store, and `Kernel::snapshot` is the same call on the kernel's own. Whoever takes one holds no lock and opens nothing of the store for writing: the log is read, and one file is added. A kernel running on the store is not held up, and the snapshot is of the log as far as it had been written when it was read. Reading begins from the newest snapshot that can be used, so taking one reads only what is new.
- The file is written under another name, synced, and moved into place, so a snapshot is whole or it is not there. One taken again at the same place in the log takes the place of the file that stood there, and does not write into it. A writer that is cut off leaves a file of another name, which nothing reads.
- The file says what it is: the version of the snapshot file itself, the log format it was taken of, the store it is of, how many records it holds, the checksum of the last of them, and a checksum over all of that and the model.
- Start-up loads the newest snapshot that can be used and applies the records after it. A snapshot can be used if its file is whole by its checksum; it is of this store, this snapshot version and this log format; the log still holds the record it was taken after, and that record is the same one; and every record after it can be found. One that cannot is passed over for the next newest, with the reason kept.
- With no snapshot that can be used, the log is read from its first record. If that cannot be found either, the kernel does not start. The error says where the log that could be found begins, and names each snapshot that was passed over with why.
- A store started from a snapshot is checked as one started from its first record is: it must still hold the stored structure its log arrives at.
- `Kernel::started` says how the kernel started: from which snapshot, how many records it applied after it, and what it passed over.
- The snapshot is a file kind of the kernel's own. The old runtime's snapshot, with its pointer file, is another thing, and the kernel still refuses a store that has one.
- Nobody takes a snapshot unless asked, and nothing removes one.
- **A change to the snapshot's version ships with a converter from the version before, tested on the stored sample.** That is the rule from version 1 on, beside the one for the log's format, so that a store does not have to read its whole log, archive and all, because the code changed. The stored sample of a store holds a snapshot, and the test is that a kernel still starts on a copy of the sample from that snapshot. A snapshot this code has no way to read is still passed over.

### Migration

- A store in log format 7 is migrated by copy. `migrate_store(from, to)`, in `graphreact-persistence`, reads the old store and writes a new one in format 8 somewhere else. The old store is not changed in any way, so a migration that fails or is cut short has lost nothing, and is run again.
- The new store is built beside its place under another name and moved there by one rename once everything in it is on disk. Its place holds nothing, or a whole store, at every moment.
- A migration is the same for the same input: two stores that held the same records come out holding the same bytes. So a branch still fits its parent whether the two are migrated together or one at a time.
- A branch's origin record holds a hash of the records the branch copied from its parent. Those records are other bytes after a migration, so the hash is made again over the migrated records.
- `migrate_together` migrates several stores, a store and its branches, and takes away what it made if one of them cannot be migrated.
- A branch and its parent in different formats cannot be replayed, and the error says so. With the parent left in the old format, checking the branch against it, opening the branch, and taking another branch of the parent are each refused with an error that names the two formats and says to migrate the parent. With the branch left in the old format, the branch is the store that is not read, and is refused as any store in the old format is.
- Carried over: every whole record, the bundles, and artifacts and the old runtime's snapshots as they are. Not carried over: the lock file, and a record cut short at the end of the old log, which the report counts.
- A kernel's own snapshot says which log format it was taken of. One that a later migration carries over is passed over at start-up, and the migrated store starts from its first record until a snapshot of it is taken.
- There is no migration from a format before 7.
- Each change of format from here on ships with a stored sample of the format it replaces. `tests/samples/log-format-7` is what the migration to 8 is tested on. `tests/samples/log-format-8` waits for the next. The snapshot's own version has a rule of the same kind: see "Snapshots".

### Components and versions

- A component is registered under its name and the version it declares. Several versions of one component can be registered at once.
- A node names its component and its version, and says whether it is a judge. All three are in the structure and in its digest, so a digest says exactly which code every node runs.
- The kernel will not start on a structure, and the door will not add a node, where a node disagrees with what is registered: a version nobody registered, a different contract, or a different answer about being a judge.
- A node is moved to another version of its component by the operation for that, and keeps what it has. See "Changing a node's version". `Changeset::between` does not ask for that operation: where two structures differ in a node's version it removes the node and adds it, and the node's mail and state go.

### Changing a node's version

- The operation names the node, the version, the contract that version declares, and whether it is a judge. `Changeset::change_version` asks for it. `Components::change_to(node, component, version)` builds the changeset from what is registered.
- The node keeps its id, its state, its mail, its seats, its funder, its budget and its schedules. From its next activation the new version's code handles everything: mail that was queued for the old version, and the answer to an effect the old version asked for.
- It is refused, as any changeset that does not fit is, where the version and contract are the ones the node has, where the version is not registered or is not as the operation says, and where an edge of the node carries a type the new contract does not emit or accept. An edge that would break may be taken away by the same changeset, and one that only the new contract allows may be added by it: a changeset is judged on the structure it comes to.
- The host may ask, and so may a node with authority over the node. The node itself may not. It costs nothing.
- It is refused while the node has, or has still to come back to it, anything of a type the new contract does not accept, and the refusal names each: mail in its hand, in its queue or waiting to get in, where a message from outside is judged by the types the contract takes from outside; the answers an effect it asked for may give; the answers a change it asked for may be given; `hold.expired`, if it holds an item; `send.undelivered`, if a send of its is waiting and it is told of such as it stands; and the notice it asked for of a queue that stays full.
- **The way to upgrade a busy node is to drain it first.** Drain it, let it finish what it has, change its version, and resume it. A change of version does not end a drain or a pause: the host began those, and the host ends them.
- A host that wants the state changed registers a converter with the components, for one component from one version to another: `Components::with_converter`. The door calls it once, as the change commits, with the node held and nothing of it running, and the change record carries the state that results. The model takes the state from the record and never calls a converter, so a restart, a reader and a replay come to the same state with no converter registered. With no converter for that pair of versions the state passes as it is.
- A converter that returns an error, or panics, refuses the change, and nothing is changed. No state is converted for a change that is going to be refused.
- The converter runs with the kernel's lock let go, so every other node goes on working however long it takes. What arrives for the held node meanwhile is looked at again as the change commits. Inside a converter the door and the host's controls refuse, as they do inside a handler.
- What a converter gave takes the place of the node's state whole, so the state must not change while the converter runs. The door's hold keeps it still: a held node starts no activation, only a node's own activations and a change record write its state, and the door takes one change at a time. As the change commits the door also holds the state each converter was given against the state its node has, and refuses the change if they differ.
- Taking a change of version back is a change of version the other way. The state passes as it is unless a converter is registered for that direction.
- A change of version ends a suspension and starts the node's count of failures again: it is other code under the same id.
- The receipt says which nodes had their state converted.

### Judges and scores

- A judge is a node whose component is declared a judge, or the host.
- A judge node scores with `ctx.score`. The host scores with `Kernel::score`, under a label of its choosing.
- A score names its subject, a run or one message; one or more named measures, each a number or a yes/no; and the judge: the node with its component and version, or the host's label.
- The kernel adds every structure digest the subject ran under, in order, from the log. A judge cannot supply them. That is every version current from the subject's first record to its last, or to the moment of scoring if it has not finished. For a message it runs from the record that created it to the record that took it out of its mailbox.
- A judge node's scores are in the `ActivationCommit` of the activation that gave them. A host's score is a `ScoreRecorded` record.
- A score from a node that is not a judge returns an error to the handler and is recorded in `refused_scores` in that activation's commit.
- A score for a run or message the store does not know is recorded as refused in the same place, when the activation commits. The handler has returned by then and is not told.
- A host's score that is refused writes nothing.

### Replaying a recording

- A recording is the part of a log that belongs to chosen runs, in the order it was written.
- A kernel that replays one sends the same outside messages again exactly as recorded, with the same message id, run id and cap.
- While it is following the recording, it takes each step in the recorded order. It starts only the activation the recording committed next, and it dispatches, completes and submits only what the recording did next.
- Every record written for a replayed run is compared with the recording. Clock stamps and how each effect was settled are set aside; everything else must be equal. The first record that differs ends the following, the kernel notes where, and the ordinary scheduler takes over.
- A replay that reaches the end of the recording with no difference has reproduced it. That is the reproduction check. `Kernel::followed` gives it from the kernel that ran the replay; `Recording::compare` and `Branch::check_reproduction` give it from two logs, running nothing.
- **Handlers must be deterministic.** What a handler does may depend only on its node's state and the message it is given. A handler that reads a clock, a random number or anything else from outside writes a different record on replay, and the check says at which activation.
- Without following, outside messages are still sent in their original order, and each waits until every chosen run that had ended before it in the recording has ended here. Runs that overlapped in the recording may overlap.
- A replay goes on waiting for as long as records are being written in the store, by any run. It gives up only when nothing has been written for a set time: eleven minutes unless the branch says otherwise, which is the ten a send may wait for room by default and one more. The time is counted from the last record, or from when the replay began this wait if that is later. So a replay that is slow but moving is never given up.
- A run that keeps taking steps ends at its cap, and a reused call returns at once. What can leave a replay with nothing written is a call that never returns, or nodes waiting on each other until a send's deadline parts them. When the time passes the replay records that it gave up, sends nothing further, stops following, and returns an error that names the runs it was waiting on. Chosen runs that were never sent have no record in the store.
- A replay that was interrupted says so in its log. `ReplayInterrupted` is written when a replay gives up, and when a kernel opens a branch and finds a replay begun and not finished, whichever way it opens it. The record lists the chosen runs that were unsent and unfinished at that moment. A branch whose replay had finished is not interrupted by being opened again.
- A structural change the host made during the recording is not replayed. Changes that nodes asked for are, because the nodes ask again. The check reports how many host changes the recording has.
- What else the host did during the recording is done again while the replay is following: see "Flow on a replay and a branch".
- A replay that is following is not over until it has written everything the recording has for its runs. A run can have ended with something of it still to be written: a cancelled run whose call has yet to come back. If every run has ended and the rest is not written within the replay's wait, following ends there and the replay returns, with a report that says where. That is a replay that differed, not one that gave up, and nothing records it as interrupted. A replay that is not following is over when its runs have ended.

### Branches

- A branch is a new store. It holds the parent's records up to just before the earliest chosen run began, byte for byte, with its own copy of every bundle they name, and then one `BranchStarted` record: its origin.
- The origin record names the parent store, the position, the changeset and its digest, a label the caller supplied, the settings, and the chosen runs.
- The same record drops whatever was unfinished at the branch point, by id: waiting mail, effects without a result, change requests the door had not settled. Runs still going end there, `Dropped`. Node state is kept as it was.
- Dropping is part of the origin record because several records are not atomic. A record that leaves anything unfinished is refused when the log is read, since the next kernel to start would take that work up as if the store were still the parent.
- The branch is built beside its place under another name and moved in once the origin record is on disk.
- The parent is only read, through `StoreReader`. It is never written to, and a kernel may be running on it.
- Opening a branch checks that the store given as the parent is the one the branch was taken from, by its identity and by a hash of the records the branch copied. It then applies the changeset through the change door as the host, if that has not been done, and is ready to replay.
- Reuse and following are on unless switched off. With reuse off, following is off too.
- A branch opened part-way through its replay does not follow: there is no beginning to follow from. It sends the outside messages not yet sent and lets the scheduler run.
- A branch can itself be branched. Its log then holds each origin record in turn, and what it wrote for a run is the recording its own branches replay.
- A branch is a store like any other and can be recovered like one. The rule about calls below still holds then.
- A branch is made from its parent's whole log, replayed against it and checked against it, the archive included. A parent whose archive was taken away is named with where it went. Without it each of the three is refused, and the error says which records could not be found.
- A branch and its parent must be in one log format. See "Migration".

### Calls on a branch

- A call is settled in this order.
  1. A call identical to one the recorded run completed reuses that result, and nothing is called. Identical means the same run, node, adapter, operation and input, and the k-th such call here matches the k-th in the recording.
  2. Otherwise a stand-in is called, if the host supplied one for the adapter when it opened the branch.
  3. Otherwise the registered adapter is called, if it says it is safe on a branch.
  4. Otherwise the call is not made. The node receives the request's error type with the kind `not_available_on_branch`, which tells it apart from a failure of the adapter's own. The run is none the worse for it.
- An adapter says it is safe with `safe_on_branch`. One that says nothing is taken to change the outside world.
- The fourth rule comes from the store, not from how the kernel on it was started. Any kernel on a store whose log has an origin record keeps to it.
- Every effect takes one dispatch step however it is settled, so a replay stops at its cap where the recording did. The dispatch record and the completion record both say how the effect was settled.
- A reused result carries the counters of the call it came from.
- A crash between the dispatch that said a result would be reused and the result itself loses nothing. On recovery the effect is settled again, by reuse again, with no call, even for an adapter that must never be called twice: that first dispatch called nothing. The same holds for a call that was held back.
- What can be reused is a success or a failure the node saw, whether it was called, reused or from a stand-in in the recording. A call that was held back, and an effect that ended indeterminate, cannot.

### Comparing

- `compare` is given stores and only reads them: the original recording and the branches that replayed its runs.
- It groups runs by what was tested: a branch's label and the digest of its changeset, together. Repeats with one label and one changeset are one group. One label over two different changesets is two groups. A store that is not a branch is the original recording, a group of its own.
- From a branch it takes the runs the branch replayed. From the original it takes the runs those branches chose from it, or every run it holds if none of the given branches was taken from it.
- For each group, across its runs, it gives each measure's average and range; steps; calls; how many calls in all ran fresh, were reused, or were not made; each counter with its reused part; how many runs were stopped at the cap, failed, or had not finished; the distinct digest lists the runs ran under; and the judge's own spread, where one judge scored one subject more than once in one store.
- A call ran fresh if it was made here, by the registered adapter or by a stand-in. Only those can differ from one repeat to the next.
- Each group carries warnings, of three kinds. No repeat in it made any call afresh, so its repeats are the same by construction and their range says nothing about variance. The log of one of its stores records that the replay was interrupted. Or the replay in one of its stores can be seen not to have finished: chosen runs were never sent, which are then not in the figures at all, or had begun and not ended.
- One branch is one replay. Five repeats are five branches from one parent with one changeset and one label.

### Seats and queues

- A node has a capacity: how many work messages it may have in hand at once. Each is a seat. The default is one. Handlers still run one at a time per node.
- Work that arrives when a seat is free takes it. Otherwise it waits in the node's queue, oldest first, up to the queue's limit, which is 100 unless the structure says otherwise. That figure is a guess.
- A node is full when every seat is taken and its queue is at its limit, and nothing but its work keeps it so. It will make room as it works.
- A node can take nothing more and not be full: the host is draining it, or it is paused or suspended and its queue has reached its limit. The model says which, and only the first kind is called full. See "What the host can do".
- An item keeps its seat until nothing the node asked for on it is outstanding: its own message until that is handled, each effect until its result is handled, each change request until its outcome is handled, each send that is waiting to leave, and word of an undelivered send until that is handled. A timer is an effect and keeps the seat until it has fired and the node has handled its message, or until it is cancelled. Word that a hold ran out keeps it until that is handled. Then the seat is freed, and the oldest message in the queue takes it.
- Results of the node's own effects, outcomes of its change requests, and word of its undelivered sends need no seat and no room in the queue. A full node still gets them.
- So with one seat a node takes no other work while an effect of its item is out. Before seats it took its next message.
- None of this has a record of its own. When a message arrived, when it got a seat and when the seat was freed are worked out from the log in order, the same way every time, as run status is. The time of each is the stamp of the record that caused it: the sender's commit, or the record that freed the seat or made the room. The model keeps the three times for every work message.
- A message from outside to a full node is refused to the host as full, and nothing is written. One to a node that takes nothing more for another reason is refused the same way, with an error that names the reason.
- More seats, or more room in the queue, take in what was waiting for them, by the change record. Fewer put nothing out: nothing more is taken in until the node is below its new figure.

### Sends that wait

- A send to a full node waits to leave. The item it came from keeps its seat at the sender until the send goes through. Sends from one activation take what room there is in the order they were made.
- When room appears, the oldest waiting send goes in, whoever sent it, by the record that made the room. A line of full nodes, each waiting on the next, moves in one record.
- A handler may ask for a send to be refused at once instead, with `emit_with` or `emit_to_with`. Whether the target is full is known only when the activation commits, so it is decided there, and a refused send is listed in that commit. The handler is not told anything while it runs.
- Every waiting send has a deadline, recorded with it as a length of time. It is ten minutes unless the handler gave its own or the kernel's setting says otherwise. Ten minutes is a guess until real work has run. Past the deadline a clock thread gives the send up with one `SendGivenUp` record, and the sender's seat is freed.
- Time with no process running does not count toward the deadline. A kernel that starts on a store with sends waiting writes a `Resumed` record, and the time between the last record before it and the restart is left out.
- Refused or given up, the sender is told by a message of the fixed type `send.undelivered`, from `__flow__`. It names the message, its target and its type, carries its payload, and says why: `refused_full` or `deadline`. A third reason, `target_removed`, is for a send that was still waiting when its target was removed: see "Removed nodes".
- A node whose contract does not accept `send.undelivered` cannot ask for refuse-at-once: the call is an error to its handler. Its plain send that is given up is still recorded, and with nobody told its run ends `Failed`, with a dead letter that says so. Where the sender is told, the run is none the worse.

### Deadlines on effects

- Every effect has a deadline, measured from each dispatch, so each attempt at an effect has the deadline to itself. A handler gives one with `effect_within` or `effect_with`. An effect given none takes the one its adapter declares, and failing that the kernel's, which is ten minutes unless the kernel is set otherwise. Ten minutes is a guess. No effect waits for ever.
- Which deadline applies is settled when the effect is asked for, and it is recorded with the request in the activation's commit. A replay under other defaults differs at that record, where it can be seen.
- Past the deadline the kernel settles the effect as timed out: one `EffectCompleted` record like any other, a failure with the kind `timed_out`, delivered by the request's error type. The run is none the worse for it. The adapter is asked to cancel the call.
- A time-out is a failed attempt. Where the effect may be tried again, the time-out is recorded as an `EffectAttemptFailed` and the next attempt follows after its wait. Only the time-out of the last attempt settles the effect.
- A call that comes back after that is discarded as a result. One `EffectReturnedLate` record says that it came back, and what it counted is metered, marked late.
- Only a call this process made is timed. One cut off by a crash is made again on recovery, if its adapter allows that, and is timed from the new dispatch. So time down does not count.
- An effect of a run that has been stopped at its cap is still timed out when its deadline passes. Its result is dead-lettered, as any result for a stopped run is, and a call that comes back after that is still metered as late.
- A timer is the one effect with no deadline. When it is due is its bound.

### Holding an item

- A handler holds the item its activation is part of with `ctx.hold`. The item keeps its seat with nothing outstanding, and keeps its run open, until a later activation of the same node releases it with `ctx.release`, by the id of its message. `ctx.item` gives that id.
- A hold is refused when the activation commits, and the refusal recorded in that commit, when it would take the node's last free seat while nothing of the node is outstanding. Nothing could then run the node again to release it.
- A release of something the node is not holding is recorded and changes nothing.
- Every hold has a deadline: the kernel's, ten minutes unless set otherwise, or the handler's own with `ctx.hold_for`. It is recorded in the commit that holds. Ten minutes is a guess. Time with no process running does not count toward it.
- Past the deadline the clock writes one `HoldExpired` record. The item is held no longer and its run is no longer kept open by the hold. The node is told by a message of the fixed type `hold.expired`, from `__flow__`, which names the item and how long the hold was for.
- That word is an answer on the item. The item keeps its seat until the node has handled the word, and is freed by that commit if nothing else is outstanding on it. The handler may hold it again there, which is a new hold with a deadline of its own.
- A node whose contract does not accept `hold.expired` cannot hold. Its hold is refused when the activation commits, and the commit says why.

### Timers

- A handler asks the kernel's own clock to answer it with `ctx.timer_after`: after this long, by a message of this type. The delay is counted from the stamp of the commit that asked. A handler cannot read a clock and stay the same on a replay, so it asks for a delay. `ctx.timer_at` takes a time instead, for a handler that was given one in its message or its state; a time already past fires at once.
- A timer is an effect. It keeps its item's seat and its run open until it fires, and its dispatch is a step. Its request names the clock, `__clock__`, where another effect names its adapter. No adapter may be registered under that name: a kernel given one does not start.
- The clock is the kernel's clock thread. A timer has one `EffectDispatched` record, written when it is asked for. That arms it. When it is due the clock writes one `EffectCompleted` record that carries the message, and the node is told the key it gave the timer and when the timer was due.
- Time with no process running counts toward a timer. After a restart a timer is armed again from the log, with nothing called and no new record, so it costs its run no further step however many restarts it spans. One that came due while the kernel was down fires when the kernel next starts.
- A timer of the node's own can be cancelled before it fires, with `ctx.cancel_timer` and the id it was given when asked for. The cancel is an output of an activation, in its commit, and may come from any activation of the same node, in any run. A cancelled timer never fires and sends no message. It is one thing less on the item that asked for it, which gives up its seat if nothing else is outstanding.
- Whether a cancel came in time is settled by the order of the log, when the cancelling activation commits. A cancel of a timer that has fired, of a timer of another node, or of an effect that is not a timer is recorded as refused and changes nothing.
- A run stopped at its cap takes its timers with it, by the record that stops it. A call that is out is kept, since it may still come back; a timer is nothing that is out.
- A node that is removed takes its timers with it too, by the record that removes it. See "Removed nodes".
- A cancel may come before the timer's dispatch record is written. It is taken all the same, and then nothing is dispatched: no record, no step.

### Schedules

- A schedule is part of the structure: a message type, a payload and an interval, under a name on the node the message is for. The type must be one the node accepts from outside, and the interval is at least a second.
- A schedule belongs to its node and goes when the node goes. It costs the node's funder one unit, as a seat does, and the unit comes back when it is removed.
- `SetSchedule` gives a node a schedule or changes the one it has, and `RemoveSchedule` takes one away. Both go through the door and make a new version.
- A node may not give itself a schedule, since its funder pays: its funder, anything above that, or the host must ask. Making a schedule fire more often needs the same. Making one fire less often, changing what it sends at the same interval, or removing it needs ordinary authority, the node's own included.
- Slots are counted from the stamp of the change that gave the schedule or last changed it: slot one is due one interval after that. A schedule of the first structure, which no change gave, counts from the kernel's first start on the store, which is recorded.
- A firing is one `ScheduleFired` record. It starts a run of its own, as a message from outside does, with the kernel's default cap. The message comes from `__ingress__`, like the host's. The record says which slot the firing is for and how many slots it stands for.
- Time with no process running counts. Slots that passed while the kernel was down are due when it starts, and one firing stands for all of them. The next firing is for the next slot.
- A firing for a node that is full waits for room, as a notice does, and nothing is written meanwhile. At most one firing waits for a schedule, and it stands for every slot that came due while it waited.
- A schedule that is changed counts afresh from the change. Slots of the old one that had come due and not fired, because the node was full, are dropped: nothing fires for them.
- A slot fires once. If the machine's clock is set forward, the slots it jumped over are due at once and one firing stands for them. If it is set back, nothing fires until the clock reaches the next slot again.

### The funder notice

- A handler asks to be told when a queue has stayed full with `ctx.tell_me_when_full`, naming the node whose queue it is, how long, and the type of the notice. The node must fund that node directly, and its contract must accept the type.
- The ask is an output of the activation, in its commit. It stands apart from the item that made it and keeps no seat. It lasts until the node asks again about the same queue, withdraws the ask, or stops funding the queue.
- The notice is one `QueueFullNoticed` record, which starts a run of its own with the kernel's default cap, as a message from outside does. It comes from `__flow__` and says which queue and for how long.
- A notice is work like any other. If the node to be told takes nothing more, because it is full or the host is draining it, it is told when it does, if the queue is still full then.
- One notice is sent for each spell of fullness. A spell ends when the queue has room.
- A queue behind a node the host has paused or is draining is not a full queue. The spell ends at the pause or the drain, the queue is not timed while it lasts, and nobody is told. If the queue is still at its limit when the node is resumed, a new spell begins there, counted from the resume. A queue that has filled behind a suspended node is timed like any full queue, and the node that funds it is told of that as well as of the suspension.
- A notice the node was handed is the one for its spell, whatever became of it, a handler that failed on it included. One that was dead-lettered because the node was full does not count: the node was never able to take it. That happens only on a replay. See "Flow on a replay and a branch".

### Flow on a replay and a branch

- A branch starts with every seat free and nothing queued or waiting. Sends that were waiting to leave at the branch point are dropped with the rest of the mail, by the origin record. Asks to be told of a full queue are kept, like node state.
- While a recording is followed, the clock is not consulted for the runs being replayed. A send is given up where the recording gave it up and nowhere else. A send the recording let through is let through, however long the replay takes. The clock raises no notice.
- A notice whose run is among the chosen is sent again as it was recorded, with the messages from outside. If the node it is for is full on the branch, it is recorded and then dead-lettered as full, as a message from outside is.
- Such a notice does not count as the one for that spell of fullness. Once the recording is no longer followed, the clock tells the node when it has room, if the queue is still full then. That is a notice of the clock's own, with new ids, in a run the recording does not have. How long the queue has been full is still counted from when it first filled.
- A recorded time-out is reused only by a call with the same deadline. It says the call did not answer within the deadline it had, and nothing about the same call under another deadline, or under none. Any other result is the call's own answer and is reused whatever deadline the call has. The deadline is no part of what makes two calls the same, so calls still line up one for one with the recording's.
- A time-out that is not reused is settled like any call the recording has no result for: by a stand-in, by the adapter if it is safe on a branch, or not at all. With a time-out that is reused comes what the recorded call counted when it came back late, written where the recording has it and marked reused. Where two attempts at one effect both came back late, each is written in its own place.
- A replay gives up only when nothing has been written on the branch for its wait. By default that is the longer of the two default deadlines, a send's wait for room and an effect's, and a minute more. Giving a send up is a record. So on a branch that is not following, nodes waiting on each other are parted by a send's deadline before the replay gives up on them, however late they came to wait. That holds where the sends may wait no longer than the replay does. Both figures are guesses.
- A replay stops following, and says where, when the recording's next step cannot be taken here and no record would ever show it: the step handles a message that is still queued or waiting to leave, or gives up a send that is not waiting. A branch that changes seats or queue limits would otherwise stand still until its wait ran out.
- A message from outside that a replay sends to a node that takes nothing more here is recorded and then dead-lettered, so its run is seen on the branch, and seen to have failed. The cause in the record is the one for a message that found no room, whatever kept the node so. The reason says whether the node is full, draining, paused or suspended.
- With following ended or off, deadlines and notices run by the clock.
- A recorded timer is reused like any result: it fires in its turn with no waiting, and the node is told what it was told in the recording. A timer the recording does not have really waits, unless the host gave the branch a stand-in under the clock's name. A stand-in says when; what the node is told is in the same form as when the clock fires. `ClockAtOnce` is a stand-in that answers at once.
- A hold runs out where the recording let it run out, and nowhere else, while the recording is followed. If the recording's next step lets a hold run out that is not a hold here, following ends there.
- No schedule fires by the clock on a branch, or in any other replay. A recorded firing whose run is among the chosen is sent again as it was recorded, with the messages from outside.
- On a branch each attempt at a call reuses the recorded attempt of the same number, a failure for a failure. Nothing is waited for after a failure that was reused. Whether another attempt follows is decided on the branch, by the request made there.
- While a replay is following its recording, it does what the host did to nodes and runs, where the recording has it: it pauses, drains and resumes the same nodes and cancels the same runs, each by one record as the host's own are. Every other step is held back until that is done, so a pause falls between the same two steps here as there.
- A recording takes in the host's pauses, drains and resumes that fell after its first run began and before a later record of one of its runs. A cancel of one of its runs is a record of that run, wherever it falls. A cancel of a run that is not in the recording is never applied: that run is not replayed.
- A recorded pause, drain, resume or cancel that cannot be done here ends the following there, as any step that cannot be taken does: the node is not in the structure, or is already paused or draining, or the run has ended. One case does not end it: a resume of a node that is here and has nothing to resume.
- Once following has ended, or where it was never on, nothing the host did is applied.
- The reproduction check counts what the replay did not apply, beside the count of the host's structural changes: what the recording has after the point where following ended, and every cancel of a run that is not in it. A replay that followed to the end has applied all the rest, and the count is of those cancels alone.
- Something the host does to a node on the branch itself, while a replay is following, is no record of a replayed run. It is passed over, unless it is the very thing the recording has next.
- A set-aside message that the host sent again starts a run. If that run is among the chosen it is replayed as a message from outside is: the same record is written again, and the message is judged by the route it first came by.
- Word of a suspension whose run is among the chosen is sent again as it was recorded, and the clock raises none while the recording is followed. If the funder is full on the branch the word is recorded and dead-lettered as full, and does not count as the word: the clock tells the funder when it has room.
- At a branch point suspensions and counts of failures are kept, because runs caused them. The host's pauses and drains are dropped.
- A replay stops following, and says where, when the recording's next step handles a message that is in the hand of a node that is not working here, and is not handling something this moment. That happens where the host has stopped a node on the branch itself. A node that was stopped while its handler ran still commits what that handler did, and is looked at again when it has.
- A branch drops the host's pauses and drains at the branch point, as before. So where the recording resumes a node that was paused before the branch point, there is nothing to resume on the branch: the node is there, and is neither paused, draining nor suspended. That resume is skipped, with nothing written, and following goes on. The report counts the resumes a replay skipped. A replay that skipped some and matched everything else has reproduced its recording, and the check made from the two stores says the same.

### Views

- `flow_view` reads a store and says how its flow stood at the last record. It reads through `StoreReader`, so it changes nothing and can be taken while a kernel is running on the store.
- By node: queue depth against limit, seats in use against capacity, how many of those seats are held, sends waiting to leave, and the average and longest wait from arriving to getting a seat, over the messages that have got one.
- Also by node: whether the host has paused it or is draining it, how many times in a row its handler has failed, and, if it is suspended, since when, after how many failures, which node funds it, and whether that funder has been told. A suspended node the host funds is shown with no funder and nobody told.
- Beside that, the average and longest time the node's sends spent waiting to leave it, and how many sends that is over. Every send that has got in to its target is counted, at nought if it found room at once. So is every send that stopped waiting without getting in, because it was given up or dropped. A send that is still waiting is not in the figure yet, and one refused at once never waited.
- By run: every message queued, in hand or waiting to be sent, at which node and since when. A message waiting to be sent is shown at its sender.
- `run_participants` says who took part in a run: every node that handled one of its messages, failed on one, or had an effect of it dispatched, in the order they first took part, each with the component and version it then was, the structures it took part under, and how many of each of the three it did. A node that was replaced under its id, or moved to another version, while the run was going is two participants. It reads the store's records from the first, the archive included, so that it can be worked out for a run however old.

## Rulings on what the decisions did not state

Eight points came up while building the second slice that the decisions did not cover. Bukola ruled on them afterwards: seven stand as built, and one was changed.

Stand as built:

- **The default cap is 10,000 steps.** The reasoning is beside `DEFAULT_STEP_CAP`: the largest run sketched in target.md is about 1,500 steps, a loop that only sends to itself reaches the cap in ten thousand log writes, and a run in which half the steps are model calls stops at five thousand calls.
- **A node cannot move another node between funders directly.** A node's request moves a funder only through a hand-over. The host may move any node.
- **The host cannot add a new node under another funder.** It can add the node under itself and then move it, which charges the new funder in the open.
- **Markup.** `Structure::from_ir` reads an edge's `filter` attribute as the types it carries, and otherwise takes what both ends share. Every node from markup is funded by the host with no budget.
- **The outcome message's types are named by the request,** one for committed and one for refused, as an effect request names its result and error types.
- **An effect in flight when its run is stopped, then interrupted by a crash,** is recorded as indeterminate and not called again, whatever its replay rule.
- **A run waiting on an unsettled request reads `Waiting`.** The status was called `WaitingEffect` until log format 4.

Changed, and built:

- **Accept by rule takes a list of components,** where it took one.

## Decided, not built

- **The "ask me" handshake.** A contract may say it. An edge that depends on it is refused with a reason that says the handshake is not built. `ActivationCommit.edge_responses` and `ConsentGround::Acceptance` have been in the log format for it since format 3 and are never written.
- **Anyone but the host restoring a removed node.** Only the public handle can revert.

## Judging and replay

Decided on 19 November and built on branch `kernel/slice-3`, which continues from `kernel/slice-2`. This section keeps the design as it was given, the rulings made before building, and the rulings on what was settled while building. How the kernel behaves as built is under "How the kernel behaves", from "Components and versions" on. All eight steps are built and all eight acceptance tests pass, in `tests/acceptance_slice3.rs`.

### Judge

- A judge is a node whose component is declared a judge, or the host.
- Only judges may score. A score from any other node is refused and recorded.
- A judge node has no outgoing edges except to other judges. This is a validation rule.
- A score names four things: its subject, which is a run or one message; the judge, which is a node and its component version, or a host label; one or more named measures, each a number or a yes/no; and every structure digest the subject ran under, in order.
- Each component declares a version, recorded in the structure and its digest.

### Replay

- A branch is a new store. It holds the parent's records up to just before the earliest chosen run began, then a record of its origin (parent, position, changeset, settings), then the changeset applied through the door with host authority, then the same outside messages in their original order.
- Other work in progress at the branch point is dropped on the branch, with records. Node state is kept as it was.
- The parent store is never written to. A branch can itself be branched.
- A call on a branch that is identical to a call completed in the recorded run reuses that result without calling. Identical means the same node, adapter, operation and input, and the k-th such call matches the k-th. Its original counters are metered, marked reused.
- A call not seen before runs for real if its adapter says that is safe.
- A call that would change the outside world is never made. The node gets a typed "not available on a branch" result, unless the host supplied a stand-in for that adapter.
- Reuse is on by default and can be switched off.
- Handlers must be deterministic: a decision depends only on node state and the message.
- A comparison is a module that only reads stores. Per structure, across repeats, it gives each measure's average and range, steps, calls, counters with reused ones shown, runs stopped at the cap, and the judge's own spread where one subject has several scores from the same judge.

### Build order

1. Log format 4 and bundle format 4 in one step: score output, origin record, reused mark, component version, judge flag, and the `Waiting` rename.
2. Component versions, judge components, and the validation rules.
3. Scores, from a judge node and from the host.
4. A mode that follows the recorded message order, and the reproduction check.
5. Creating a branch.
6. Adapter behaviour on a branch, and reuse.
7. The comparison module.
8. Branching a branch.

### Acceptance tests

1. A recorded run replayed with no change and reuse on, following recorded order, gives identical records.
2. A handler that reads the clock directly is caught by that check.
3. The reviewer change, replayed five times against a fake adapter with known behaviour, shows the expected difference in a measure and in cost.
4. A branch never invokes an adapter marked as changing the outside world.
5. A worker's attempt to score is refused and recorded; a judge with an edge back to a worker fails validation.
6. A run that changed its own structure gets a score listing both digests.
7. After several branches, the parent store is byte for byte unchanged.
8. A second change replayed from the first branch's result matches both changes replayed together from the original.

Each new check was broken once and its test seen to fail without it.

### Out of scope

Searching over structures, credit assignment, storage shared between a branch and its parent, snapshots, and CLI and observer work.

### Rulings before building

Eighteen points came from reading the design against the code on 19 November: six where it disagreed with the code or with itself, and twelve it did not state. Bukola ruled on all of them the same day. They are part of the design.

Where the design disagreed with the code or itself:

1. **"Identical records".** Every id the kernel makes below the outside message was a fresh random one, every record carries a clock stamp, and a reused call is marked reused. Ruling: each id is derived from what caused it (an emitted message from its activation's input and its position, an effect likewise, a result from its effect, a request from its activation's input and its position, an outcome from its request), and an outside message is sent again exactly as recorded, with its message id, run id and cap. "Identical" means equal once clock stamps and the reused mark are set aside.
2. **Reading a store wrote to it.** `read_model` took the writer lock, created any missing directory and the lock file, and cut off a torn tail. Ruling: a read-only reader in `graphreact-persistence` that opens nothing for writing, takes no lock, creates nothing and stops at a torn tail without repairing it. Branching and comparison use only that.
3. **Dropping "with records" was unsafe across a crash,** because several records are not atomic and a kernel that starts on a store calls again any idempotent effect it finds in flight. Ruling: the origin record itself lists what is dropped, by id. The branch is built under a temporary name and moved into place once that record is durable. The branch rules belong to the store: any kernel started on a store whose log has an origin record applies them, however it was opened.
4. **The format list was short.** Ruling: a `ScoreRecorded` record for the host; `refused_scores` in the activation's commit, beside blocked emits; a run status `Dropped`; and one field saying how an effect was settled: called, reused, stand-in or not available.
5. **A host change made during a recorded run is not replayed.** A branch applies one changeset before the first message and then sends outside messages only. Changes that nodes asked for are replayed, because the nodes ask again. Ruling: accepted as a limit. The reproduction check names the host change when the recording has one.
6. **Two versions of a component could not be registered at once.** Ruling: the registry is keyed by name and version.

What the design did not state:

7. **"Ran under"** means every version current from the subject's first record to its last, or to the moment of scoring if it has not finished. For a message that is from the record that created it to the record that took it out of its mailbox. The kernel fills the list in; a judge cannot.
8. **A score for a subject the store does not know** is refused and recorded, like a worker's. The handler has returned by then and is not told.
9. **A reused call is a step.** Every effect a node asks for on a branch takes one dispatch step however it is settled, so a replay stops at its cap where the recording did. Calls and counters include reused ones, with the reused part also kept apart.
10. **What can be reused:** a success or a failure the node saw, whether it was called, reused or a stand-in in the recording. Not an indeterminate result, and not "not available".
11. **An adapter that says nothing about safety** is treated as changing the outside world. A call is settled by reuse first, then by a stand-in if the host gave one for that adapter, then by the real adapter if it says it is safe, and otherwise it is not available.
12. **Outside messages are sent in their original order,** and each waits until every chosen run that had ended before it in the recording has ended on the branch. Runs that overlapped in the recording may overlap. The wait is bounded; see below.
13. **Following the recorded order is on whenever reuse is on, and off when reuse is off.** It stops at the first difference and says where, and the ordinary scheduler takes over. The reproduction check passes when the end of the recording is reached with no difference.
14. **The caller names the chosen runs.** The outside messages of other runs that began after the branch point are not sent.
15. **The comparison groups runs by what was tested, not by digest list.** The origin record carries the changeset's digest and a label the caller supplies. Repeats with the same label are one group, and the original recording is a group of its own. Each group still shows the digest lists its runs ran under. One branch is one replay, so five repeats are five branches.
16. **The judge's own spread** is taken within one store: where one subject has two or more scores from the same judge, the range of each measure.
17. **"Matches" in test 8** means the same structure digest, the same node state, and the same figures from the comparison module for the replayed run. Version numbers differ by one by construction and are set aside.
18. **A judge may not ask for structural changes.** Such a request is refused and recorded.

Two things Bukola asked to have stated:

- **What bounds the wait in point 12.** A run that keeps taking steps ends at its cap, and a reused call returns at once. What can hold a run open without a step is a real call, or a stand-in, that never returns, and nothing stops such a call. So a bound is added: a replay waits a set time, recorded in the origin's settings, for the runs it is waiting on. When that passes it sends nothing further and returns an error that names them. The branch is left as it is, and the chosen runs that were never sent have no record in it.
- **The limit from point 5, plainly:** a change the host made during a recorded run is not replayed. Changes that nodes asked for are.

### Rulings on what was settled while building

Twelve points came up after the first rulings, while building, and were settled without asking. Bukola ruled on them afterwards: ten stand as built, and two were changed.

Stand as built:

1. **An outside message for a node the change removed** is still recorded on a replay and then dead-lettered, so the run is seen to have failed on the branch.
2. **The bound on waiting** is five minutes unless the branch plan says otherwise. It applies to each wait, not to the replay as a whole, and when it passes the kernel also stops following. Both halves were changed with the fourth slice. The five minutes became eleven: see ruling 22 under "Capacity and flow". And the wait became an idle wait, counted from the last record written and not from when the wait began: see the rulings on what was read into that one.
3. **Reuse is per run.** A call matches a recorded call of the same run only.
5. **The original's runs that are compared** are the ones the given branches chose from it, or all of them if no given branch was taken from it.
7. **The host's score is refused from inside a handler,** as the change door is, and with the same gap.
8. **A score with no measure, or a number that is not finite,** is an error to the caller and is not recorded.
9. **The dispatch record says how the effect is about to be settled,** as well as the completion.
10. **`Components::with` registers at version `1`, not a judge.** Markup cannot name a version.
11. **Test 8 sets aside how much was reused,** as well as the version number.
12. **A stand-in does not remove the need for a registered adapter.**

Changed:

4. **A replay that was interrupted.** The behaviour stands: a branch opened again part-way through its replay does not follow, sends the outside messages not yet sent and lets the scheduler run. But the interruption is recorded, and the comparison flags any such branch.
6. **A label used for two different changes** is two groups. The comparison groups by label and changeset digest together.

Added with these rulings:

- The comparison shows, per group, how many calls ran fresh and how many were reused. It warns when every repeat in a group was fully reused, since the group's range then says nothing about variance.
- A test for a crash between a reused dispatch and its result on a branch.

All four are built.

### Rulings on what was read into those rulings

Building them took these readings. Bukola accepted all seven on 19 November. They are decided, and each reads below as it was built.

1. **Giving up is an interruption too.** A replay that waits as long as it may and gives up writes the record, as well as one found part-way when its store is opened.
2. **However the branch is opened.** A replay found part-way is recorded by `Kernel::recover` as it is by `Branch::open`. Otherwise a branch recovered like any other store would finish its runs with nothing to show it had been interrupted.
3. **A replay that can be seen not to have finished is flagged too,** with no record needed: chosen runs never sent, or begun and not ended. A process that dies writes nothing, so a branch that crashed and was never opened again can be told only this way.
4. **Flagged, not left out.** The runs of an interrupted or unfinished branch stay in its group's figures.
5. **"Fully reused"** is read as: the repeat made no call afresh, and reused at least one result. A call that was not made at all is not a fresh one, so a repeat of reused results and held-back calls is warned about as well.
6. **"Ran fresh"** counts calls made here by the registered adapter or by a stand-in. Calls not made are shown as a third figure, so the three add up to the calls.
7. **No new log format number.** `ReplayInterrupted` was added as one more kind at the end of the list, as the `Stale` refusal kind was.

### Found while building the crash test

The test for a crash on a branch failed at first for a reason that had nothing to do with branches. On recovery the kernel dead-lettered every outside message that had still been waiting at the crash, where its type was one the node takes only from outside. The fault is older than this slice. It is fixed, and `tests/recovery.rs` has a test for it that uses no branch.

## Capacity and flow

Given on 19 November as the first theme of gap 3, and built on branch `kernel/slice-4`, which continues from `kernel/slice-3`. This section keeps the design as it was given, the rulings made before building, the rulings on what was settled while building, the rulings on what was read into those, the rulings on what was read into the last two, and what was found on the way. How the kernel behaves as built is under "How the kernel behaves", from "Seats and queues" on. All eleven steps are built and all ten acceptance tests pass, in `tests/acceptance_slice4.rs`.

### Seats

- Each node has a capacity: the number of work messages it may have in hand. The default is 1. Handlers still run one at a time per node.
- A work message takes a seat when accepted and keeps it until nothing the node asked for on that item is outstanding. A handler may hold an item explicitly and release it later.
- Results of the node's own effects, and outcomes of its change requests, never need a seat or a queue slot.

### Queue

- Mail arriving when every seat is taken waits in the node's queue, which has a limit set in the structure. The default is to be proposed. Oldest first.
- The log records when a message arrived, when it got a seat, and when the seat was freed.

### Back-pressure

- A send to a full queue waits for room, and the sender keeps its seat for that item until the send goes through. A handler may ask for refuse-at-once instead.
- When room appears, waiting sends go in oldest first across all senders.
- Every waiting send has a deadline, with a kernel default to be proposed. Past it the send is given up and recorded, the sender is told, and the seat is freed.
- An outside message to a full queue is refused to the host as "full".

### Deadlines on effects

- An effect request may carry a deadline. Past it the kernel settles it as timed out, recorded like any result, so replay reuses it. No timers a node can set.

### Funder notice

- A node may ask to be told when a queue it funds has stayed full for a set time. The notice is an ordinary message its contract must accept.

### Structure and budget

- Two new operations: set capacity and set queue limit.
- A node costs its seats in units plus its starting budget. Raising capacity is charged to the funder; lowering it is refunded.

### Views

- A module that only reads a store, usable on a running system.
- By node: queue depth against limit, seats in use against capacity, sends waiting to leave, average and longest wait.
- By run: every message queued, in hand or waiting to be sent, at which node and since when.

### Acceptance tests

1. A reviewer with two seats given five drafts never has more than two in hand, and the waits are recorded.
2. A node with a full queue still receives the results of its own effects.
3. A full reviewer makes the builder's sends wait, the builder fills, and the host's send is refused as full. When a seat frees, work resumes in order with nothing lost or repeated.
4. Builder and reviewer, both full and each waiting on the other: the deadline passes, the send is given up and recorded, the sender is told, work moves.
5. Raising seats through the door makes a new version charged to the funder; a funder that cannot pay is refused.
6. An effect that never returns is settled as timed out, its seat is freed, and its run ends.
7. A kill with mail queued, seats held and sends waiting recovers exactly, and nothing is delivered twice.
8. The views match a staged situation and leave the store byte for byte unchanged.
9. A recorded run with queues and waiting sends replays to identical records.
10. A lead told its reviewer is full asks for a second reviewer, pays for it, and the backlog falls.

### Out of scope

Timers, scheduled work, snapshots, trimming, reading old log formats, upgrading a component in place, retries, priorities, detecting a locked loop, throughput, and CLI and observer work.

### Rules for the build

- One log format change and one bundle format change, each in a single step.
- Something unstated that comes up while building is settled the narrowest way and listed for a ruling. None of it is recorded as decided.
- Each new check is broken once to confirm its test fails without it.
- This file is kept current and ends with an honest list of limits.

### Rulings before building

Thirteen points came from reading the design against the code on 19 November: eight where it disagreed with the code, three where it disagreed with itself, and the two defaults it asked for. Bukola ruled on all of them. They are part of the design.

Agreed as proposed:

1. **One seat by default changes what every node does now.** The default stays 1. A node takes no other work while an effect of its one item is out, where before it took its next message. The tests that had to change are listed below.
2. **No record for a message arriving, getting a seat or giving it up.** Each of the three moments is caused by a record that is already written, the model works them out from the log in order, and the time is that record's stamp. `ActivationCommitted` gained a stamp. Only what the clock causes has a record of its own.
3. **A handler cannot be told anything at once.** Refuse-at-once is decided when the activation commits and listed in that commit. Refused or given up, the sender is told by a `send.undelivered` message on a system route, which needs no seat. A node whose contract does not take that type cannot ask for refuse-at-once, and its plain send that is given up fails its run. Where the sender is told, the run is none the worse.
4. **A notice belongs to no run.** It starts a run of its own with the kernel's default cap, by one record. It needs a seat or a queue slot like any work. If the funder is itself full, it is sent when the funder has room, if the queue is still full then.
5. **Deadlines are by the clock, and a replay must give identical records.** While a recording is followed, the clock is not consulted for waiting sends or notices. A send is given up where the recording gave it up, a recorded notice is sent again if its run is chosen, and a timed-out effect is reused. With following ended or off, deadlines run by the clock.
6. **Following waits for a step that a change to seats can make impossible.** That is a difference: where the recording's next step handles a message that is queued or waiting to leave here, or gives up a send that is not waiting here, following ends there and says so.
7. **A node could raise its own seats at its funder's cost.** Raising a node's capacity needs authority over it other than its own. Lowering it, and setting the queue limit, need ordinary authority.
10. **An ask to be told never stops being outstanding.** The ask is an output of an activation and stands apart from the item that made it. It lasts until the node asks again about the same queue or stops funding it. "No timers a node can set" does not rule it out.
11. **A full judge slows the judged.** Accepted, and recorded as a limit.
12. **The queue limit is 100 by default.**

Ruled differently:

8. **A call that returns after its effect timed out** is discarded as a result, but what it counted is still metered, marked late, and what that needs is part of the one format change. The call is cancelled where the adapter supports it. The proposal had been to meter nothing.
9. **A hold on a node's only seat.** As proposed: a hold and a release are outputs of an activation, any later activation of the same node releases a held message by its id, and a held item keeps its run open. Added: a hold is refused at commit, and recorded, when it would take the node's last free seat while nothing of that node is outstanding. The proposal had been to detect nothing.
13. **The send deadline is ten minutes by default,** not the 60 seconds proposed, and time while the process is down does not count toward it. The figure is a guess until real work has run.

Asked for with the rulings: before settling whether time down counts toward an effect's deadline, say which and why. The answer given was that it should not. A process that stops takes its calls with it, so the call has to be made again and has had no time at all; counting time down would turn every restart longer than the deadline into time-outs the adapter never caused. It was built that way, and Bukola agreed it afterwards: it is decided, and is point 1 of the rulings below.

### Tests changed for the one-seat default

Five unit tests wrote a log by hand in which the builder handled a second message while something it had asked for on the first was still out. They were given a builder with two seats: four in `src/replay.rs` and one in `src/model.rs`. One test in `tests/door.rs` read a node's mailbox to count its waiting mail; it now counts all the node's mail, queued included. No other test from the first three slices changed.

### Rulings on what was settled while building

Twenty-two points came up while building and were settled the narrowest way, without asking. Bukola ruled on them on 20 November: eighteen stand as built, and four were changed. All are decided.

Stand as built.

Deadlines and time down:

1. **Time down does not count toward an effect's deadline.** The deadline is measured from each dispatch, and only a call this process made is timed. A call cut off by a crash is made again and timed from then.
2. **How time down is known.** A kernel that starts on a store with a send waiting, or a watched queue full, writes a `Resumed` record. The time between the last record before it and the restart is taken as time down. A process cannot say when it stopped, so quiet time before a stop is left out as well: a send can wait longer than its deadline by that much, never less. `Resumed` is one of the four new kinds of record.
4. **A late return is always recorded,** even if it counted nothing. If the node that asked has been removed, it goes to that node's retired meter. On a branch a reused time-out writes its late count where the recording has it, marked reused, and the kernel is not idle until it has.

Seats and queues:

5. **What keeps a seat.** The item's own message until handled; each effect until its result is handled, or until it completes with no result; each change request until its outcome is handled; each send waiting to leave; and word of an undelivered send until handled.
6. **A queue limit may be nought.** A node needs at least one seat.
7. **Fewer seats, or a shorter queue, put nothing out.** Nothing more is taken in until the node is below the new figure.
8. **A run stopped at its cap gives up its seats at once,** even where an effect of one of its items is still in flight.
9. **Messages a replay or the kernel puts in are not held to the queue limit by the model.** The kernel checks for room before it writes. On a replay a message from outside for a node that is full here is written and then dead-lettered with the cause "full", so the run is seen and seen to have failed.

Sends:

10. **Word of an undelivered send carries the message's payload,** with its id, target, type and why. The office test's router uses it to send the draft elsewhere.
11. **A send asked to be refused at once that finds room** goes in like any other, and its commit says it would not have waited.
13. **The kernel is not idle while a send is waiting.** It is idle while an item is held, and while a notice is not yet due.

Holds:

14. **The check for a stuck hold is made once, when the activation commits.** A hold allowed because something was still out can become stuck when that comes back. A release in the same activation that frees another seat counts. A hold where the node has no seat for the item is refused and recorded. Holding an item that is already held changes nothing.

The notice:

15. **"A queue it funds" means a node it funds directly.** An ask about any other node, or by a type the contract does not accept, is an error to the handler and is not recorded.
16. **One notice for each spell of fullness,** timed from when the queue is first seen full after the ask. Time down does not count. The notice says which queue and for how long. Its ids are fresh, like those of a message from outside.
17. **Asks are kept across a branch point,** like node state. On a branch that is not following, the clock raises notices from them.

Views and the rest:

19. **Markup cannot set seats or a queue limit.** Every node from markup has the defaults.
20. **`Changeset::between` resizes a node** whose seats or queue limit alone differ, and keeps its mail and state.
21. **`Model::mailbox` and `Kernel::mailbox_len` changed meaning.** The first is what a node may handle now; work waiting for a seat is in `Model::queue`. The second counts both.

Changed:

3. **A recorded time-out is reused only where the deadline is the same.** As built, the deadline was no part of what made two calls the same, so a time-out was reused whatever deadline the call had on the branch. The rest of the point stands: a time-out is recorded as the dispatch was, called or by a stand-in, and an effect of a run that has been stopped is still timed out, and its result dead-lettered.
12. **A sender whose waiting send is dropped because the target was removed is told,** as for a send given up, when its contract accepts that type. As built it was not told, and the send was dead-lettered with the node's other mail. The rest of the point stands: a send whose sender is removed goes on waiting, and if it is given up there is nobody to tell and its run fails; a send whose edge is removed while it waits is still delivered, as queued mail is.
18. **The by-node view also gives how long sends spent waiting to leave that node,** average and longest, beside the queue wait. As built the view had the queue wait alone. The rest of the point stands: the queue wait is from arriving to getting a seat, over messages that have got one, for the whole log; a message waiting to be sent is shown at its sender; an item is shown in hand for as long as it has a seat, handled or not.
22. **A replay's default wait is derived from the send deadline plus a margin,** so a jam is parted by the deadline before the replay gives up. As built a replay waited five minutes for a run and a send ten, so two nodes waiting on each other outlasted the replay.

Asked for with these rulings: a test for each of the seven paths listed as not tested. The two rules that no log the kernel writes can reach are left as they are.

All four changes are built. The seven paths have tests, but for one half of one path, which turned out to have no way to it: see point 5 of "Found while building these".

One test from before the rulings changed with ruling 12. The test in `tests/backpressure.rs` for a send waiting for a node that is removed expected a dead letter and a failed run. It now expects the sender to be told and the run to be none the worse.

### Rulings on what was read into them

Building the four changes took nine readings. Bukola ruled on them on 20 November: eight stand as built, and one was replaced. All are decided.

Stand as built:

1. **Only a time-out is tied to its deadline (ruling 3).** A recorded success, or an adapter's own failure, is reused whatever deadline the call has on the branch, a shorter one included. A recorded time-out is not reused by the same call with no deadline. Nothing of the late count comes with a time-out that is not reused. This is recorded as a limit.
2. **The word to the sender is in no record (ruling 12).** The change record lists every dropped message by id, as before, and carries no message. The model works the word out from the send and the record's stamp. It is the one message whose body is in no record. This is stated under "How a message becomes durable".
3. **The reason it gives (ruling 12)** is `target_removed`, a third beside `refused_full` and `deadline`.
4. **What being told changes (ruling 12).** As for a send given up: the run is none the worse and there is no dead letter. The door's receipt lists such sends apart, as `undelivered`, and no longer among its dead letters. A waiting send whose sender cannot be told is listed by the model among undelivered sends as well as being a dead letter.
5. **Who is not told (ruling 12).** A node that the same change puts in the sender's place under its id, and a node that took the id of a sender removed earlier.
6. **Which sends are in the wait to leave (ruling 18).** Every send from the node that has got in, at nought for one that found room at once, and every send that stopped waiting without getting in. A send that is still waiting is not.
7. **Both waits go by record stamps (ruling 18),** so time with no process running is in them, unlike the deadlines.
9. **The margin (ruling 22)** is one minute, so the default wait is eleven. It is a guess.

Replaced:

8. **The replay's wait is an idle wait.** It gives up only after that long with no new record written on the branch. The default stays the send deadline plus the margin. As read, the wait was counted from when the replay began to wait, and the question put was which send deadline the default should follow.

Ruled with these, on finding 6 below: a notice that is dead-lettered does not count as the notice for that spell of fullness.

Both are built.

### Rulings on what was read into those two

Six readings were taken in building the idle wait and the notice that does not count. Bukola accepted all six on 20 November. They are decided, and with them the fourth slice is closed: nothing in it is waiting for a ruling.

1. **What counts as a record (the idle wait).** Any record the kernel writes in the store, for any run, the replay's own sends included. The time is counted from the last record, or from when the replay began this wait if that is later, so time before the replay was asked for does not count against it.
2. **The wait in a branch's origin** keeps its place and its name, and now means the idle time. The bytes of the record are unchanged. A replay that is not on a branch waits the same way.
3. **What the error says.** The time in the error is still how long the replay had been waiting for those runs, which can now be far longer than its wait.
4. **The idle wait does not take the limit away altogether.** It takes away the jam that forms late: whenever nodes come to wait on each other, a send that may wait the default ten minutes is given up, which is a record, a minute before the replay would give up. It does not help where a send may wait longer than the replay does: a kernel given a longer send deadline than the default, or a handler that gives one send a longer wait. Nothing is written while such a send waits, and the replay gives up first unless its plan was given a longer wait. The default still follows the default deadline and not the deadline a kernel was given, for the reason first given in reading 8: a branch's origin cannot say that no wait was given.
5. **Which dead-lettered notices do not count.** Only one dead-lettered because its node was full, which is what the finding was and happens only on a replay. A notice the node was handed counts whatever became of it. A notice whose handler failed is dead-lettered too. Were that not to count, the clock would raise another at once, it would fail the same way, and so on for as long as the queue stayed full. A test holds the kernel to this.
6. **How the node is then told.** By the clock, once the recording is no longer followed, when the node has room and if the queue is still full: a new notice with ids of its own, in a run the recording does not have. How long the queue has been full is counted from when it first filled, not from the dead letter.

### Found while building these

Three faults in the kernel, two in tests, a path with no way to it, and one consequence nobody had chosen, since ruled on.

1. **A change record was applied with the old structure still in force while mail was dropped.** Dropping a removed node's own mail made room at it. A send that had been waiting for that room went in, and was then dropped as the node's mail. Before ruling 12 that did no harm. With it, the sender was never told, while the door's receipt said it had been. The new structure is now in force before any mail is dropped. A test of the model found it.
2. **A late return for a node removed after its call had timed out** was metered against whatever node had the id by then. Point 4 of the rulings says it goes to the retired meter, and that held only where the node was removed before the time-out. It now holds both ways. The test for that path found it.
3. **A kernel that was shut down kept its store locked while a call it had made was still out,** because the task making the call held the kernel. Opening the store again at once could fail as locked. Two recovery tests from the first slices failed that way: one once at 24 test threads while this work was being verified, the other once in forty runs with the machine under load. The fault is older than this slice. With the change, the same forty-run trial was run sixty times with no failure. The task now keeps only a weak handle while the call is out, and `tests/recovery.rs` has a test in which the call never returns.
4. **Acceptance test 3 of this slice had a race in it.** It sent four briefs at once to a builder with room for two, and relied on the first being handled before the third arrived. It lost that race once at 24 test threads. It now sends them one at a time. The kernel was right.
5. **A hold refused because the node has no seat for the item cannot happen.** It was listed as untested. Every message a node handles is work that has a seat, or an answer on an item that still has one. Mail with neither belongs to a stopped run or a removed node, and is dead-lettered, not handled. No activation in the whole test suite runs without a seat for its item. So this is a third rule that no log the kernel writes can reach. It has no test, and the check is left in.
6. **A replayed notice that was dead-lettered as full counted as the notice for that spell of fullness.** Once following had ended the clock raised no other for it, so the node was not told of that spell at all. Nobody had chosen that. Bukola ruled that it does not count, and it is built that way, with a test.
7. **Five tests added with these rulings looked at the clock.** Each needed one thing to happen before a short deadline: a run to reach its cap, or a node to be removed. One failed once at 24 test threads, when twelve steps took longer than its 300 ms. They now use deadlines of a second or more, and rest on the order of the records. The kernel was right.

### Tests for the seven paths

| Path | Where |
| --- | --- |
| Time down against how long a queue has been full | `tests/notice.rs`, one test |
| A send left waiting by a sender that is then removed | `tests/backpressure.rs`, three tests, and one in `src/model.rs` |
| A late return for a node that has been removed | `tests/deadlines.rs`, two tests: removed after the time-out, and before it |
| A time-out in a run that has been stopped | `tests/deadlines.rs`, one test |
| A hold refused for want of a seat | None: it cannot happen. See above |
| A hold and a release in one activation | `tests/holds.rs`, two tests |
| A held item in a run stopped at its cap | `tests/holds.rs`, one test |
| A replayed notice for a node that is full on the branch | `tests/notice.rs`, one test |

### Build order, as built

1. Log format 5, in one step.
2. Bundle format 5 in one step, with capacity and queue limit in the structure, the two operations, what a node costs, and who may set them.
3. Seats and the queue in the model and the scheduler, and "full" for a message from outside.
4. Sends that wait, refuse-at-once, the deadline, and telling the sender.
5. Deadlines on effects, and calls that come back late.
6. Hold and release.
7. Recovery with mail queued, seats taken and sends waiting.
8. Replay and branches with queues and waiting sends.
9. The funder notice.
10. The views.
11. The ten acceptance tests.

After the rulings of 20 November:

12. A recorded time-out is reused only by a call with the same deadline.
13. A sender is told when the target of its waiting send is removed.
14. The by-node view gives the wait to leave.
15. A replay's default wait is worked out from the send deadline.
16. Tests for the paths that had none, with the two faults they found.
17. A stopped kernel lets go of its store though a call is out.
18. The replay's wait is an idle wait.
19. A notice dead-lettered because its node is full does not count for its spell.

## Time, failure and lasting for months

Given on 20 November as the rest of gap 3: three slices, to be built in this order, each on a branch off the one before.

| Slice | Branch | State |
| --- | --- | --- |
| Time | `kernel/slice-5`, off `kernel/slice-4` | Built, and ruled on |
| Failure | `kernel/slice-6`, off `kernel/slice-5` | Built, and ruled on. The ruling on a failure an adapter calls final is built in the seventh slice, with its change to the log. So are the three rulings that changed what was read into the others. What was read into those three waits to be ruled on |
| Lasting for months | `kernel/slice-7`, off `kernel/slice-6` | Built, and ruled on. What was read into the two additions waits to be ruled on |

This section keeps the three designs as they were given, and the rulings on the points raised from reading them against the code, each other and themselves. Those rulings are part of the designs. After the rulings the fifth slice is built and reported, Bukola rules on what was settled while building it, the sixth is built, and the same for the seventh.

Three statements elsewhere in this file are overturned by these designs as given. Two went with the fifth slice: that there are no timers a node can set, and that an effect with no deadline is waited for without limit. The third went with the seventh: that there is no operation to move a node to another version of its component. The seventh also overturned two that the designs did not name: that recovery reads the whole log, and that the views read the whole log each time. Both now begin from a snapshot where there is one.

### Time

- A timer is an effect answered by a built-in clock: "answer me at this time". It can be cancelled. It keeps its item's seat and its run open like any outstanding effect. Its firing is recorded, so a replay reuses it.
- Schedules are part of the structure: send this message to this node every interval. Each firing is an outside message with its own run. Adding, changing and removing a schedule go through the door.
- Firings missed while the process was down: one firing on restart.
- Downtime counts for timers and schedules. It still does not for deadlines.
- Every hold has a deadline, with a default to be proposed. Past it the item is released and the node told.
- An effect given no deadline takes its adapter's declared default, or else a kernel-wide fallback to be proposed. No effect waits for ever.

Tests:

1. A timer fires, is recorded, and a replay reuses it without waiting.
2. A cancelled timer never fires.
3. A schedule fires each interval with its own run, and once after downtime spanning three slots.
4. A timer due during downtime fires on restart.
5. A hold past its deadline is released, the node told, and the run can end.
6. An effect with no deadline takes the default and times out.
7. A schedule change makes a new version.

### Time: as built

All seven tests pass, in `tests/acceptance_slice5.rs`. How the kernel behaves is under "How the kernel behaves": "Timers", "Schedules", and what was added to "Deadlines on effects", "Holding an item" and "Flow on a replay and a branch".

Built in eight steps:

1. Log format 6, in one step.
2. Bundle format 6 in one step: schedules in the structure, the two operations, what a schedule costs and who may ask.
3. A deadline for every effect, and the replay's default wait worked out from the longer of two deadlines.
4. Timers, and cancelling one.
5. A deadline on every hold.
6. Schedules firing.
7. The seven acceptance tests.
8. This file.

Three tests kill a real process: a schedule after three slots down, a timer that comes due while down, and time down against a hold. A child process runs the kernel until it says it is ready, and the test kills it outright.

Tests from before that changed: the three test components that hold an item had `hold.expired` added to what they accept, since a node that could not be told can no longer hold. No assertion of an earlier test changed.

### Time: rulings on what was settled while building

Twenty points came up while building and were settled the narrowest way. Bukola ruled on them on 21 November. Eighteen stand as built. Points 4 and 11 were changed, and are built as ruled. Each point below reads as ruled.

Timers:

1. **What a node is told when a timer fires** is the key it gave the timer and when the timer was due. A timer carries no payload of the handler's own, and answers by one type: it has no failure to report. Its message comes from `__effect__`, as any result does.
2. **Who may cancel, and when it is too late.** Any activation of the same node may cancel, in any run. A second cancel of one timer in one activation is refused, and so is a cancel of a timer asked for in that same activation, which is not yet in the log.
3. **A run stopped at its cap takes its timers with it,** though it keeps its calls that are out.
4. **Removing a node cancels its timers, in the change record.** They do not fire and keep no run open. Changed by the ruling: as first built, a removed node's timer stayed, like any effect of a removed node, fired when it was due, and had its message dead-lettered.
5. **A stand-in for the clock is asked when, and no more.** What the node is told is made by the kernel either way, with the time the timer was due by the clock.
6. **On a branch with nothing recorded and no stand-in, a timer waits** as it would anywhere.

Schedules:

7. **A firing's ids are fresh,** like those of a notice, and its run has the kernel's default cap. A schedule cannot name a cap.
8. **A schedule of the first structure counts from the kernel's first start on the store.** That start is recorded by a `Resumed` record that says the store was not down before it. The first structure has no change record to count from, and no other record carries a stamp before the first message.
9. **Slots are a fixed grid** from where the schedule counts. A firing is for the latest slot that is due and stands for every slot since the last firing. The next is for the next slot on the grid, not an interval after the last firing.
10. **A node added with a schedule** counts its slots from the change that added the node. A change that is taken back and made again counts afresh.
11. **Who may ask.** A node may not give itself a schedule, as it may not give itself a seat. Making a schedule more frequent needs the same authority as adding one. Making it less frequent, or removing it, needs ordinary authority. Changed by the ruling: as first built, any change to a schedule a node had needed only ordinary authority.
12. **Changing a schedule costs nothing and still writes one budget entry,** of nought, so that the entries of a change line up one for one with its operations.
13. **The diff of two structures** sets and removes schedules where they alone differ, and the node keeps its mail and state. The node is held while a schedule of its is set, as it is while it is resized.
14. **No schedule fires in any replay,** on a branch or not. A branch does not record its start for a schedule to count from.
15. **A firing that waits for room has no deadline.** It waits for as long as the node is full.

Holds and deadlines:

16. **What a node is told when a hold runs out** is the item and how long the hold was for. The word's ids come from the item and from how many of its holds have run out, so a replay writes the same record.
17. **Holding an item that is already held does not move its deadline.** Holding it again after a hold ran out is a new hold.
18. **The kernel is still idle while an item is held,** as ruled for the fourth slice, though the hold will run out and write a record.
19. **The adapter's default is read when the effect is asked for,** by the handler's context. A deadline stays optional in the format, and only a timer has none.
20. **The kernel has two new settings,** for the default deadline of an effect and of a hold, beside the one for a send.

### Time: rulings on what was read into those two

The two changed rulings left these to be read. Bukola ruled on them on 27 November: all seven are accepted, with one change to the sixth. Each point below reads as ruled.

1. **"In the change record" is taken to mean by it.** The record that removes the node is the record that cancels its timers, and they have no record of their own. It does not list them by id, as it lists the mail it drops: that would have been a second change to the log format in this slice. The model works them out when it applies the record, the door's receipt names them by the same rule, and a test checks both.
2. **A run is none the worse for losing a timer this way.** If it was waiting on nothing else it ends as it stood, `Succeeded` unless something in it had failed. A held item of a removed node already ended its run so. A run that also lost mail to the removal ends `Failed`, because of the mail.
3. **Every timer of the node goes:** armed, or asked for and not yet dispatched. On a branch a timer that a stand-in was answering goes too, and the stand-in's answer is discarded when it comes.
4. **A change that keeps a schedule's interval and changes what it sends needs ordinary authority,** the node's own included. It is neither more frequent nor less.
5. **"More frequent" is a shorter interval than the schedule has in the structure the change starts from.** A node cannot get round it by removing its schedule and adding a quicker one, in one request or two: the second is adding one.
6. **A hidden call shifts the kernel's reading of the machine's clock,** `skew_clock_for_tests`, for every kernel in the process. A test cannot set the machine's clock, and the seventh path below needs it set. The call is behind a cargo feature, `test-clock`, that is off unless asked for. Changed by the ruling: as first built, the call was in every build of the crate, public and left out of the documentation.
7. **A log in which a removed node's timer went on to fire can no longer be read.** The firing names a timer the model has by then cancelled. Only stores written by tests between 20 and 21 November could hold one, and the sixth slice changes the format.

Two things the tests below showed, which follow from points that stand:

- A schedule's slots that came due while its node was full are dropped when the schedule is changed. Point 10 has a changed schedule count afresh.
- The clock thread sleeps for the wait it last worked out. A clock that is set forward while it sleeps is noticed when that wait ends or at the next record, whichever comes first. For a schedule that is within one interval.

### Time: tests for the seven paths

The seven paths the fifth slice listed as not tested each have a test now. One of them, a timer of a node that is then removed, became the fourth ruling above.

| Path | Test | How it is reached |
| --- | --- | --- |
| A cancel that arrives before its timer's dispatch record | `tests/timers.rs`, `a_cancel_that_comes_before_the_timers_dispatch_record_settles_it_and_nothing_is_dispatched` | Two calls to an adapter that keeps hold of its thread take both of the threads the kernel settles effects on, so the timer's dispatch cannot be written until they return |
| A timer of a node that is then removed | `tests/timers.rs`, `removing_a_node_cancels_its_timers_and_they_keep_no_run_open` | Through the door. A timer of a node that stays is checked to fire all the same |
| A timer for a time, on a replay | `tests/timers.rs`, `a_timer_for_a_time_replays_to_the_same_word_whether_its_firing_is_reused_or_not` | A branch that reuses the firing, and one that makes it afresh. The second gives the recording's records too: the time named is the same time, and the node is told when the timer was due, not when it fired |
| The end of following where the recording lets a hold run out that is not a hold here | `tests/holds.rs`, `following_ends_where_the_recording_lets_a_hold_run_out_that_is_not_a_hold_here` | While the replay stands at a gate, the host sends the branch a message that has the node release the item. That is a run the recording does not have |
| A recorded firing sent again to a node that is full on the branch | `tests/schedules.rs`, `a_recorded_firing_sent_again_to_a_node_that_is_full_on_the_branch_is_recorded_and_dead_lettered` | The change under test takes away the room in which the firing waited in the recording |
| A schedule changed while a firing of its waits for room | `tests/schedules.rs`, `a_schedule_changed_while_its_firing_waits_for_room_counts_afresh_and_the_slots_that_waited_are_dropped` | Through the door, with the node's one seat taken |
| What a schedule does when the machine's clock is set back | `tests/clock_set_back.rs` | The kernel's reading of the clock is shifted five seconds forward and then back. The machine's clock is not touched |

The fourth path was found to be reachable only by something the recording does not have: a run the host starts on the branch, or a change the host makes there, while the recording is followed. A hold that the replay itself refuses shows in the activation's record, and following ends there by the ordinary rule.

### Failure

- Retries are declared on an effect request: attempts, and the wait between them. Only for effects safe to repeat. Each attempt is metered and is a step.
- A failed handler is not retried; its input is set aside as now.
- A node that fails a set number of times in a row, to be proposed, is suspended: it takes no more work, so its queue fills. Its funder is told by a message its contract must accept. The funder may replace it through the door or ask for it to be resumed.
- Host controls, all recorded: pause, resume and drain a node; cancel a run; send a set-aside message again.
- Pause and suspend are operating state in the log, not a structural change.

Tests:

1. An effect failing twice then succeeding, with three attempts, reaches the node as one success with three dispatches metered.
2. An effect not safe to repeat is never retried.
3. When attempts run out the node gets the failure.
4. A node failing the set number of times is suspended, takes no work, and its funder is told while back-pressure builds.
5. The funder replaces it and work resumes.
6. Pause, resume, drain, cancel and re-send behave as described.
7. All of it survives a crash.
8. A recorded run with retries replays to identical records.

### Failure: as built

All eight tests pass, in `tests/acceptance_slice6.rs`. How the kernel behaves is under "How the kernel behaves": "Retries", "Suspension", "What the host can do", and what was added to "Failure", "Removed nodes", "Deadlines on effects", "Flow on a replay and a branch" and "Views".

Built in six steps:

1. Log format 7, in one step: how often an effect may be tried and the wait between tries on the request, which attempt it is on a dispatch and on a late return, whether a failure suspends its node on a dead letter, the nodes an activation resumed on its commit, and five kinds of record.
2. Retries.
3. Suspension.
4. What the host can do.
5. The eight acceptance tests.
6. A stored sample of a store in log format 7, and this file.

Test 7 kills a real process. A child process runs a kernel until it has a call between attempts, a draining node, a suspended node whose funder has been told, a message sent again, a paused node, and two cancelled runs, one with a call out. The test kills it outright, reads the store, starts a new process's kernel on it with new adapters, and has each go on from where it was. The count of calls the adapter has had is kept on disk, since the first process's memory is gone.

No assertion of an earlier test changed. `tests/timers.rs` now takes one of its adapters from the shared support file, where the retry tests use it too. The warning for a funder that would not be told is new on many of the structures the earlier tests use, and none of them asserts that such a structure has no warning.

The sample store is the last step, as ruled in point 26. It was written twice. The first, of 32 records, was one store. On 27 November Bukola ruled that it be rebuilt to hold more, and it is now two stores side by side, a parent of 70 records and a branch of it of 15, each the log and the bundles of a store written by the kernel as it stood on the sixth slice's branch after the rulings were built. What each held is written beside them as plain facts in `expected.json`.

- **The parent** holds mail queued, seats taken, a send waiting to leave, a hold that will not run out for ten years and one that ran out, a timer armed, a call between attempts, a schedule that has fired once and then been changed, a change a node asked for and paid for, and a second ask that was refused, two scores of one run, the host's and a judge node's, a paused node, a draining node, a node the host paused and resumed, a node that was suspended and resumed by its funder and then suspended again with its funder told, seven set-aside messages of which one was sent again, a cancelled run, and balances.
- **The branch** was taken for one run of the parent, a call that failed once and then succeeded, with a change under test that alters nothing the run does. It holds the parent's first records, the record of where it came from, the change, the run replayed with both attempts reused, and a score the host gave on the branch.

Three tests work on copies of it. It reads back to the facts written beside it. It holds what the ruling lists, and the branch is checked against its parent. A kernel starts on the parent and goes on, the branch opens against that parent, and a branch can be taken of the branch. The seventh slice migrates it.

### Failure: found while building

- **A send waiting for a node was lost, untold, when the same change put a node in that node's place.** The change record lists what was for the removed node, and the model dropped it in the order listed: the node's own mail first. With a node of the same id in the new structure, dropping that mail made room at the new node, a send that was still waiting took it, and was then dropped as the node's mail. Its sender was never told, though the door's receipt said it was, and its run failed. This was in the fourth slice's work, from the ruling that a sender is told when its send is dropped with its target. The model now sees to the sends that never got in before it drops any of the node's own mail. The test of a funder replacing its node found it. A unit test and that test pin it.

Three more were found on 27 November, building the rulings and writing tests for the paths that had none. Each is fixed, and pinned by the test that found it:

- **A paused node that was then drained did not start on its mail.** A draining node works, and a paused one does not. The record that turned the one into the other let in no mail and made nothing ready, so nothing looked at the node again until something else arrived for it, and to a draining node nothing does.
- **On a branch, what two attempts at one effect counted when they came back late could be written each in the other's place.** Both waited at once for the recording to reach a late return of their effect, and whichever was woken first wrote. Each now waits for the late return of its own attempt.
- **A node stopped while its handler ran was taken for a step that could not be taken.** Following ended there, though that handler goes on to commit. The check now leaves a node alone while it is handling something, and looks again when it has finished.

And one in the tests themselves. Three test rigs kept the guards that open a gate and answer a desk after the kernel, in a struct, whose fields are dropped in the order written. A test that failed while a handler stood at the gate hung in the kernel's drop instead of failing. Breaking a check showed it. The guards come first now.

### Failure: rulings on what was settled while building

Thirty-five points came up while building and were settled the narrowest way. Bukola ruled on them on 27 November. Thirty-two stand as built. Points 5, 25 and 32 were changed. Points 25 and 32 are built as ruled, on the sixth slice's branch, and needed nothing in the log. Point 5 needs the log to say that a failure was final, so that a replay which reuses it stops where the recording stopped. It went into the seventh slice's one change to the log format, as ruled, and is built there: see "Retries". Each point below reads as ruled.

The log format:

1. **The names and shapes of what the format gained.** The rulings say what must be recorded and not how. On an effect's request, `max_attempts` and `retry_wait_ms`. On `EffectDispatched` and `EffectReturnedLate`, `attempt`. On `MessageDeadLettered`, `suspends_node`. On an activation's flow, `resumed` and `refused_resumes`. The records `EffectAttemptFailed`, `SuspensionNoticed`, `NodeControlled`, `RunCancelled` and `MessageResent`. A pause, a drain and a resume share one kind of record.
2. **No new cause for a dead letter.** A message set aside because its run was cancelled has the cause `RunStopped`, which it shares with a run stopped at its cap. The reason says which. A change request of a cancelled run is refused with the kind `RunStopped` likewise.
3. **The record type is allowed to be large.** An activation's commit grew past the size at which the lint asks for it to be boxed. It is not boxed: that would cost an allocation for every activation.

Retries:

4. **How a handler asks.** `ctx.effect_with(request, terms)`, where the terms are an optional deadline and optional retries. `effect` and `effect_within` stay as they were. Fewer than one attempt is taken as one.
5. **Which failures are tried again.** Any failure the adapter reports, a time-out, and a call to an adapter that is not registered. Not a call that was not made because the store is a branch. And not a failure its adapter reports as final: an adapter may say so, and a final failure is never tried again, whatever the request asks. Changed by the ruling: as first built, an adapter could not say that a failure was final. Built in the seventh slice.
6. **The wait is the same after every attempt.** There is no back-off and no limit on the whole.
7. **What the node is told of the last failure** is what it is told of any failure. Nothing in it says how many attempts were made.
8. **A failed attempt that was reused is followed at once.** One that a stand-in made waits as the request says.
9. **On a branch whether another attempt follows is the branch's own decision,** from the request made there. A change under test that asks for more attempts goes on past the recording's last one with a call of its own.
10. **A dispatch for an attempt other than the one its effect is at does not fit the log.** The model refuses it, as it refuses a commit for a message that is not in hand.
11. **The meter counts attempts that failed and were followed by another,** per node and per run, beside dispatches.
12. **An effect waiting between attempts goes with a run that is stopped or cancelled,** as one not yet dispatched does. A failed attempt of such a run settles its effect.

Suspension:

13. **The setting.** `KernelConfig::with_suspend_after`. Less than one is taken as one. A kernel started with another figure applies it from then on, and what the log already says stands.
14. **A suspended node takes mail as a paused one does,** and handles none of it, answers on what it has in hand included. Timers of its items fire and their holds run out, and the words wait.
15. **The kernel is idle with mail at a node that is not working.** That mail stays where it is until someone sees to the node.
16. **What the funder is told:** the node, how many failures, and what the last one said. One word for a suspension. A node suspended again after a resume is told of afresh.
17. **Word that found its funder full does not count as the word.** That is the ruling on a notice of a full queue, applied here. It happens only on a replay.
18. **Who may resume, and how.** Any activation of the node that funds it directly, in any run. A second ask for one node in one activation is refused.
19. **The message a handler failed on is not handled again by a resume.** It is set aside. What the node has in hand and in its queue is handled from where it was.
20. **The warning is for every node whose funder is a node that does not accept the word.** A plan shows it where the change newly brings such a pair about.

What the host can do:

21. **Where the calls are.** On the kernel, beside `send` and `score`: `pause_node`, `drain_node`, `resume_node`, `cancel_run` and `resend`. Not on the door.
22. **A control that would change nothing is refused,** and nothing is written: pausing a paused node, draining a draining one, resuming a node that is none of paused, draining and suspended.
23. **The later of a pause and a drain stands,** and one resume ends whichever it is, and a suspension with it.
24. **A paused node handles no answers either.** A draining one does: an answer is part of what it has in hand.
25. **A node that is draining, paused or suspended is not full.** The host is refused with an error that names which it is. No notice of a full queue is raised for a node that is draining or paused. The rest stands: a send that waits for a draining node is given up at its deadline, and a schedule's firing and a notice wait. Changed by the ruling: as first built, a draining node was full for every purpose, the host was refused with the error for a full node at all three, and a funder that asked to be told when its queue stays full was told of a draining one.
26. **A run that has ended cannot be cancelled,** and nothing is written.
27. **Which messages can be sent again.** Any dead letter, by the id of its message, any number of times. The model records which runs came of each. Nothing marks a dead letter as dealt with.
28. **A message sent again keeps who it was from,** and is judged by that route. Its run has the kernel's default cap.
29. **The body is found by reading the whole log,** outside the kernel's lock.
30. **Word that a send was dropped with its target cannot be sent again.** It is the one message whose body is in no record.
31. **What a recording counts.** The host's pauses, drains, resumes and cancels after its first run began and before its last record, as the host's structural changes are counted. A cancel of one of its runs is counted wherever it falls. A message sent again is not counted: its run is replayed or it is not.
32. **While a replay is following its recording, the host's recorded pauses, drains, resumes and cancels are applied where the recording has them. Once following has ended they are not.** The check stops counting those it applied. This replaces the part of ruling 20 before building that said host controls are never replayed. Following still ends where the next recorded step is at a node that is not working here, which now takes something the recording does not have. Changed by the ruling: as first built, nothing the host did was applied, so a recording in which the host resumed a node could not be followed past that node's next step.

The sample:

33. **Where it is and what is in it.** `tests/samples/log-format-7`: the log and the bundles of each of its two stores, and not the lock file or the empty directories a store also has. The facts beside it are in a form that does not depend on how the code keeps them.
34. **A test of the sample reads the clock as the sample's own time,** by the hidden call that the fifth slice added. The sample has a schedule and a timer in it, and by the true time a kernel started on it would fire the schedule for every hour since it was written.
35. **The test that writes the sample is run by hand** and refuses to write over one that is there.

### Failure: rulings on what was read into those rulings

The rulings of 27 November left these to be read. Bukola ruled on them later the same day. Fifteen stand as read. Points 14, 16 and 18 were changed. The three are built as ruled, on the seventh slice's branch, which already stood on the sixth's, and none of them needs anything in the log's format. Each point below reads as ruled.

On the clock call:

1. **The kernel's own tests ask for the feature by a dev-dependency of the crate on itself.** A plain `cargo test` then still runs the two test files that need the call. The alternative, tests that are left out unless the feature is named, would have a plain run pass without them, the sample's tests among them. A default build of the crate has no such call: the built library was looked at, with and without the feature.

On a stopped node:

2. **Which is named where more than one holds:** draining, then paused, then suspended. What the host did is named before a suspension.
3. **A paused or suspended node with room still takes mail, and nothing is refused.** The error names the pause or the suspension only once the queue is at its limit. A draining node is refused at once.
4. **"No notice for a node that is draining or paused" is built as: its queue is not timed while it is.** The spell of fullness ends at the pause or the drain. If the queue is still at its limit at the resume, a new spell begins there, and time the queue was full before the pause is not carried into it. The other reading was to go on timing and hold the notice back, which would have the funder told the moment the host resumed.
5. **A queue behind a suspended node is still timed, and its funder told.** The ruling names draining and paused only.
6. **The cause in the log for a recorded message that finds a stopped node is still the one for a full queue.** The reason says which it was. A cause of its own would be a change to the log format. It did not go into the seventh slice's.
7. **The names.** On the model, `no_room` says why a node takes nothing more, `takes_no_more` says whether, and `is_full` now means full and nothing else. `SendError` and `ResendError` each gained `Draining`, `Paused` and `Suspended`.

On a replay doing what the host did:

8. **Which of the host's acts are in a recording.** A pause, drain or resume of a node that fell after the first chosen run began and before a later record of a chosen run. A cancel of a chosen run, wherever it falls: it is now a record of that run. One that came after everything the chosen runs did is no part of their recording and is not counted.
9. **A cancel of a run that is not chosen is never applied, and is always counted.** That run is not on the branch, or goes its own way there.
10. **One that cannot be applied ends following there,** as any step that cannot be taken does, and is counted with the rest that were not applied.
11. **An applied act is the host's own kind of record.** Nothing in the log says the replay wrote it, as nothing says so of a message a replay sent again. So nothing in the log changed.
12. **The host's structural changes are still not replayed.** The ruling names pauses, drains, resumes and cancels.
13. **A replay that is not on a branch does the same.**
14. **A recorded resume that has nothing to resume on the branch is skipped, and following goes on.** The host's pauses and drains are still dropped at a branch point, as ruled before building, so a node that was paused before the point and resumed after it is working on the branch already. Changed by the ruling: as first built, following ended at such a resume.
15. **What the host does on the branch itself while a replay follows is passed over by the check,** unless it is what the recording has next.

On the paths that had no test:

16. **No new attempt is made for an effect once its node has been removed. An attempt already out is left to return.** Changed by the ruling: as first built, an effect of a removed node went on being tried, each attempt a real call whose result nobody would get.
17. **Word of a suspension is sent to a funder that is paused or suspended,** since such a node takes mail, and counts as the word. It waits there unhandled. For a funder that is draining the word waits unsent.
18. **A replay that is following is not over until it has written everything the recording has for its chosen runs.** A cancelled run has ended though a call of it is still to come back, and the recording has that return too. Changed by the ruling: as first built, a replay was over when its runs had ended, and could report that it was finished a moment before it had reproduced its recording.

### Failure: read into those three, not ruled on

Building the three changed rulings took these readings. They are built as described and listed to be ruled on. None is decided.

On a resume that is skipped:

1. **"Nothing to resume" is read as: the node is on the branch, and is neither paused, draining nor suspended there.** A resume of a node that is not on the branch, because the change under test took it away, is not skipped. It is a step that cannot be taken, and following ends at it.
2. **A replay that skipped a resume and matched everything else has reproduced its recording,** though it wrote one record fewer than the recording has. The report says how many resumes were skipped, as a figure and in words.
3. **A skipped resume does not start the node's count of failures again,** as the recorded resume did. Nothing is written, so nothing can. A node that had failed twice, and was then paused before the branch point and resumed after it, goes on with a count of two on the branch and of none in the parent.
4. **The check made from two stores reads the replay's log into a model,** from the store's first structure, to know whether the node had anything to resume when the recorded resume came up. So it has to be given the replay's whole log, from its first record. If what it is given does not read as that, nothing in it is taken as skipped.
5. **That check passes over such a resume whether or not the replay was following** when it came to it: nothing was to be written for it either way.

On an effect of a removed node:

6. **"No new attempt" is read to include the first.** An effect that had been asked for and not yet dispatched when its node was removed is not dispatched. In ordinary running that is a window of moments, since a dispatch follows its commit at once.
7. **An effect with nothing out is ended at once,** as soon as the clock thread sees the removal, and not when its next attempt would have been due. There is nothing to wait for.
8. **What is written for it.** An `EffectCompleted` with a failed outcome, the code `node_removed`, a message that says which attempt was not made and in which version the node went, and the source that means the call was not made. No dispatch is written, so it is no step of its run and nothing on a meter. Its word is set aside as any result for a removed node is, so the run ends failed, as it did when the attempts ran out.
9. **`node_removed` is a code the kernel writes, as `adapter_error` is,** in a field that holds a string. The format's number did not change, and a log written before reads as it did. The source "not made" was for a call held back on a branch, and now has this second use; its comment says so.
10. **Such an end is no result a replay may reuse.** Nothing was called.
11. **A failed attempt that was out is the last,** recorded as the last attempt's failure always was, with the adapter's own word. A success that comes back is set aside, as before.
12. **After a restart, a call of a removed node that was out when the process stopped is not made again,** though it is safe to repeat. It is recorded as indeterminate, as a call of a stopped run is: it will not return, and whether it happened is not known. Its run ends indeterminate, with nothing set aside.
13. **While a recording is followed, the end is written where the recording has the effect's dispatch or its end.** A recording made before this ruling has a dispatch there, and a replay differs from it at that record.

On when a replay is over:

14. **Only a replay that is still following waits for more.** One that has stopped following, or never followed, is over when its runs have ended, as before.
15. **If every run has ended and the rest of the recording is not written within the replay's wait, following ends there and the replay returns,** with a report that says where. No error is returned and nothing records an interruption: the runs ended, and the replay differed. The wait is the idle wait a replay already has, eleven minutes by default.

Tests that changed with the three. `tests/controls.rs`: the test that following ends at a resume with nothing to resume is now a test that it is skipped, with one beside it for a resume of a node that is not on the branch; two tests that waited a moment after a replay returned for its recording to be reproduced no longer wait; and a new test has the rest of a recording never come. `tests/failure_paths.rs`: the test that an effect of a removed node is tried again all the same is replaced by three, for an attempt that is out, an effect between attempts, and a restart. And `tests/door.rs`, from the first slice: a test removed a node while its call was out, and began the removal as soon as the call was asked for. Where the removal came before the dispatch, the call is now not made, so the test waits for the dispatch.

With these three built, and the two additions to the seventh slice's points, the three crates have 515 tests that pass, and the same eight left out of a plain run.

### Failure: tests for the paths that had none

The sixth slice listed thirteen paths as not tested. Each has a test now. Most are in `tests/failure_paths.rs`.

| Path | Test | What it shows |
| --- | --- | --- |
| A retried effect on a branch where the change under test asks for more attempts than the recording made | `on_a_branch_a_change_that_asks_for_more_attempts_goes_past_the_recordings_last_with_a_call_of_its_own` | The recording's attempts are reused, the last of them as one more that failed, and the next is the branch's own: a stand-in's, or not made |
| A reused attempt that timed out and came back late, attempt by attempt | `attempts_that_timed_out_and_came_back_late_are_carried_over_to_a_branch_attempt_by_attempt` | Two attempts that came back late in the other order from the one they were made in are written in that order. Found a fault |
| A call to an adapter that is not registered, tried again | `a_call_to_an_adapter_that_is_no_longer_registered_is_tried_again_like_any_failure` | A handler cannot ask for such an adapter, so the kernel is restarted without it between two attempts |
| A retry of an effect whose node is then removed | As first written, one test that the attempts go on. The ruling on reading 16 changed that, and there are three now: `an_attempt_that_is_out_when_its_node_is_removed_is_left_to_return_and_no_other_is_made`, `an_effect_between_attempts_when_its_node_is_removed_is_ended_at_once_and_not_tried_again`, `a_call_left_out_at_a_stop_is_not_made_again_after_a_restart_if_its_node_was_removed` | No new attempt is made once the node is gone |
| A cancel of a run that has a send waiting to leave | `cancelling_a_run_sets_aside_a_send_of_its_that_was_waiting_to_leave` | Set aside by the record that cancels, the sender's seat freed, the sender not told |
| A cancel of a run that has a change request not yet settled | `a_change_asked_for_by_a_run_that_is_then_cancelled_is_refused_and_nobody_is_told` | The door is kept busy by the host while the request waits behind it |
| Word of a suspension for a funder that is itself paused or suspended | `word_of_a_suspension_is_sent_to_a_funder_that_is_paused_and_waits_there`, `..._that_is_itself_suspended_and_waits_there`, `word_of_a_suspension_waits_while_the_funder_is_draining_and_is_sent_when_it_is_resumed` | Sent and waiting, or for a draining funder not sent |
| A funder that resumes a node in the activation that handles the word of another | `a_funder_resumes_one_node_in_the_activation_that_handles_word_of_another` | Allowed: the ask is judged by who funds the node, not by what the word was about |
| Draining a node that is paused | `draining_a_node_that_is_paused_has_it_finish_what_it_has_and_take_in_nothing_new`, and a unit test in `src/model.rs` | Found a fault |
| A drain while a schedule's firing or a notice waits for the node, and the notice a draining node's funder would get | `tests/schedules.rs`, `a_firing_waits_while_its_node_is_draining_and_one_firing_stands_for_the_slots_that_passed`. `tests/notice.rs`, three tests of a paused queue, a draining queue and a draining node that is to be told | The second part became ruling 25: no notice |
| A timer that fires, or a hold that runs out, at a node that is suspended or paused | Two tests of a timer here, and two of a hold in `tests/holds.rs` | Recorded when due, and the word waits |
| Sending again each kind of dead letter there is | A unit test in `src/kernel.rs` finds the body in each of the fourteen kinds of place a record can carry a message. Four tests here send again a send set aside with its cancelled run, work of a run stopped at its cap, a message that was sent again and set aside again, and a message left behind at a branch point | |
| A kernel restarted with another figure for how many failures suspend a node | `a_kernel_started_with_another_figure_applies_it_from_then_on_and_what_the_log_says_stands` | Three restarts, under two, nine and three |
| The record's own word that it suspends, against a count that says otherwise | A unit test in `src/model.rs` | The model takes the record's word, and only for a failed handler |

### Lasting for months

- Snapshots: the full state at a log position, written beside the log by the read-only reader. Start-up loads the latest and replays what follows.
- The log is split into segments. Segments older than a snapshot can be archived; the kernel no longer needs them. Nothing is deleted by the kernel.
- Anything a branch was made from, and any judged run, stays readable from the archive.
- From this slice on, every log or bundle format change ships with a migration and a stored sample of the old format to test it. A store is migrated by copying, never in place. No migration for earlier formats.
- A new operation: change a node's component version. The node keeps its id, state, mail and seats; the new behaviour applies from its next activation. Old state is passed as it is unless the host supplied a converter.

Tests:

1. Start-up from a snapshot plus what follows equals replaying the whole log, including queues, seats, waiting sends, timers and balances.
2. A snapshot written while the kernel runs does not hold it up.
3. The kernel starts with old segments archived.
4. A branch can be made and replayed from an archived point, and a judged run's participants worked out.
5. A stored sample of the previous format is migrated by copy, the original untouched, and starts in the same state.
6. A version change keeps state, mail and seats; the next activation is the new behaviour; the result of an effect the old version asked for is handled by the new one; and a converter is applied.
7. A version change whose contract breaks an existing edge is refused.
8. A kill during a snapshot write or a migration leaves a usable store.

### Lasting for months: as built

All eight tests pass, in `tests/acceptance_slice7.rs`. How the kernel behaves is under "How the kernel behaves": "Segments and the archive", "Snapshots", "Migration", "Changing a node's version", and what was added to "Records", "Retries", "What the host can do", "The store", "Components and versions", "Branches" and "Views".

Built in six steps, and then three more that came of checking them:

1. Log format 8, in one step, with the migration from 7: the log in segments with an archive, the state a change of version replaced on a change record, and a code for a failure that is final.
2. A failure its adapter reports as final, which the ruling of 27 November left to this slice's change to the log.
3. Snapshots, and starting from one.
4. Archiving, and reading what was archived.
5. The operation that changes a node's version.
6. The eight acceptance tests.
7. The test of what the model and a snapshot cost, which ruling 23 asked for.
8. A stored sample of a store in log format 8.
9. Tests for the checks that breaking them did not fail, and this file.

Tests 1, 3 and 8 kill a real process. The test binary runs itself again as a child, and the test kills the child outright.

As the slice ends, the three crates the kernel work touches have 507 tests that pass and eight that are left out of a plain run: the child-process workers, and the test that writes a sample. They were run together three times, and the kernel's alone six times at 24 threads. One of those runs failed, in a test of the fourth slice: see the last paragraph of this section. Clippy and fmt are clean, and the CLI, the observer and `graphreact-dist` compile.

- **Test 1.** A child fills a store, takes a snapshot, does more, and is killed. The store is read from the snapshot and what follows, and again from its first record with the snapshot taken away, and the two are the same model: queues, seats, waiting sends, timers, balances and the rest. A kernel then starts on it from the snapshot and goes on.
- **Test 2.** A kernel does one job after another while snapshots of its store are taken from another thread. The test passes when a snapshot is seen to have been taken while the kernel wrote: a record stamped strictly inside the time the snapshot took. The kernel stamps a record under its lock, so a snapshot that held the kernel up would have none. The store read from that snapshot is then the store read from its first record.
- **Test 3.** As test 1, with the segments behind the snapshot archived before the kill, and then with the archive taken away.
- **Test 4.** A run is judged, more runs follow, everything of the first is archived and the archive taken away. Without the archive a branch cannot be made and the run's participants cannot be worked out, and each error says which records are missing. Told where the archive went, a branch is made from before the judged run and replayed, the replay reproduces the recording, and the judged run's participants are worked out with the components and versions they were.
- **Test 5.** The stored sample of format 7, a store and a branch of it, is migrated by copy. The sample is untouched, byte for byte, and is still refused where it lies. Each copy holds the records and comes to the state written beside the sample when it was made, the branch still reproduces its parent's recording, and a kernel starts on the migrated store and goes on from where the sample stopped.
- **Test 6.** A node with state, two items in hand with a question out for each, and mail in its queue is moved to another version with a converter. Its state is the converter's, its mail and seats are as they were, the next activation is the new version's, and the answers to the old version's questions are handled by the new one.
- **Test 7.** A change to a version whose contract no longer emits what an edge of the node carries is refused, with nothing changed and nothing written.
- **Test 8.** Twenty times, a child works and takes snapshots in a loop and is killed: a quarter of the kills aimed at the moment a snapshot file is there under its other name, a quarter at a snapshot in the taking, the rest at times chosen by a fixed sequence. After each the store starts, and what it starts as equals a replay of its whole log. Twenty times more, a child migrates the sample to one place after another and is killed. After each the sample is untouched, every place a migration reached holds a whole store in the sample's state, and the place it did not reach is migrated again. In addition, a snapshot file is cut short at every length under its own name, and start-up passes over each.

Where the kills in test 8 land is counted and printed, and not asserted: a kill from outside cannot be aimed at a moment inside a write. As run here, five or six of the twenty left a snapshot half written under its other name, and sixteen to nineteen of the twenty came while a migrated store was being built.

Four tests from before changed, none in what it asserts of the kernel. Two named the log's one file, to cut a record short or to copy a store, and now name the last segment. The tests of the sample of format 7 now migrate it before they read it, since this code no longer reads that format where it lies. And a test of the fourth slice, in `tests/flow_replay.rs`, looked for a send in the 60 ms it waits before it is given up. Run with everything else at 24 threads it missed that once in three runs. It now takes the send as seen waiting or seen given up, and the record of the give-up, which it already asserted, is what shows the send waited.

### Lasting for months: what the model keeps for ever, and what it costs

Nothing is trimmed, as ruled in point 23. This is what the model keeps for as long as the store lives, and so what every snapshot holds and every start loads:

- **For every run:** how it ended, what it had taken of its cap when it ended, the versions of the structure it lived through, what it spent on outside work, and its place in the order runs began.
- **For every message:** which run it belongs to and the versions of the structure it lived through. For every message that was work, also when it arrived, when it got a seat and when it gave the seat up.
- **For every message that was set aside:** the message's id, its run, its node and why, and the runs that came of sending it again. Not its body.
- **Every send that was not delivered,** and every effect that timed out.
- **Every score,** and every score that was refused.
- **Every version of the structure:** who made it, why, what it touched, and the changeset that would take it back.
- **The meter of every node that was removed.**
- **On a branch,** each origin record with its list of what was dropped, each interruption of its replay, and how many calls of each kind have been asked for.

What goes when its work is done: mail, queues, seats, sends that wait, effects that are out, change requests not yet settled, and the working figures of a run that has not ended.

`tests/growth.rs` measures the cost, with an allocator that counts for the model in memory and the size of the file for a snapshot. It runs runs of one message and runs of four, 150 and then 150 more of each, and checks that each run costs what the one before it did. A run of four messages is a run of one and three messages more, which gives the two figures apart.

| Kept for ever, in bytes | For each run | For each message |
| --- | --- | --- |
| Model, in memory | 388 | 651 |
| Snapshot, on disk | 165 | 215 |
| Log, on disk | 103 | 414 |

So a run of one message keeps 1,039 bytes of model and 380 of snapshot, and a run of four keeps 2,993 and 1,025. A store that has seen a million runs of four messages has a model of about 3 GB in memory and a snapshot of about 1 GB, loaded whole at every start and written whole at every snapshot. The messages here are small, with a payload of a dozen bytes, and nothing in them is kept by a node. State a node keeps, and scores, are on top. The test fails if any figure stops being steady or grows several times over, so these figures cannot go out of date unnoticed. How long a start or a snapshot takes at such a size was not measured.

### Lasting for months: found while building

- **A snapshot's header was not covered by its checksum.** The checksum was of the model alone, so a file whose header had one byte changed, in the checksum of the record it was taken after, read as whole. The test that spoils every byte of a file found it. The checksum is now over the header and the model.
- **Archiving moved the segment a snapshot is checked against.** A snapshot is used only if the log still holds the record it was taken after. Archiving everything before the snapshot's place moved that record's segment, and with the archive taken away the store could not start from the very snapshot that had let the segment go. Archiving now stops one record short.
- **A kernel told where its archive went lost sight of what it archived next.** Archiving always moves segments into the store's own directory, and a reader told of another place looked only there. After a second archiving the records just moved were in neither place it looked, and everything that reads the whole log was refused, though nothing was lost. A reader now looks in both. Found while writing the limits below, not by a test: there was none, and there is one now.
- **The reason given for passing over a snapshot was wrong where the log had lost its end.** It spoke of records after the snapshot that could not be found. The records lost were before it. It now says how far the log goes.
- **A comment said the order of operations was what let one changeset take an edge away and change a version.** It is not: a changeset is judged on the structure it comes to. The order is the order they are recorded in. Breaking it failed no test, which is how it was found. The comment is corrected and the order is pinned by a test.
- **A test of mine claimed two snapshots of one place are the same bytes.** They are not: see the limits. It passed because its store had one run. The claim is gone.

And four in the tests themselves:

- **Two tests hung where they should have failed,** when the check each is for was broken: a converter that is let into the door waits there for the change it is part of, for ever, and so does a kernel that stays locked while a converter runs. Each now asks from a thread of its own and waits only so long.
- **A test that sets the clock failed other tests in the same binary, and only once the sample was some hours old.** The tests of a sample set the clock every kernel in the process reads back to the sample's own time, and put it right when they end. A kernel of another test with a call out at either moment saw the call's ten-minute deadline pass in an instant, the call timed out, and its run failed. While the sample was minutes old the clock moved by less than the deadline and nothing showed. Now a test that sets the clock has it alone, and every test that runs a kernel in the same binary keeps the clock true while it does.
- **A test of a kill in the middle of a migration read a marker file its child had not finished writing.** The child now writes it whole.
- **One refusal had no test at all,** a branch against a parent in another format.

### Lasting for months: rulings on what was settled while building

These came up while building and were settled the narrowest way. Bukola ruled on them on 27 November. All 38 stand as built, and points 12 and 27 were added to. Each point below reads as ruled.

The log format:

1. **How segments are named and when one ends.** `segments/<sequence of its first record, in twenty digits>.grxlog`. A commit is never split, so a segment can run past its size by one commit. The size is a setting, 64 MiB by default, and is not in the log: a store may be opened with another.
2. **A store in the old layout is told apart by its one log file,** and refused with `NeedsMigration`. A record of another format inside a segment is `UnsupportedVersion`.
3. **A final failure is a code on a failed outcome,** `final_failure`, not a new field or a new kind of record. An adapter reports one with `EffectReport::err_final`. The node is told by the `kind` of the message it gets, as it is for a time-out.
4. **The state a change of version replaced** is a list on the change record of node ids, each with the whole state that took the place of the node's.
5. **The new operation is written in a change record's list of operations as JSON,** as the others are. It was added after the step that made format 8, with no change to the format's number: a store written before it has no such operation in it.
6. **The bundle format did not change,** and the cluster block's version went to 8 with the log's.

Migration:

7. **The one changed kind of record is read by its old shape and written by its new.** Every other record is carried as the bytes it was, under a new frame.
8. **A record cut short at the end of the old log is not carried over,** and the report counts its bytes. The lock file is not copied. Artifacts and the old runtime's snapshots are copied as they are.
9. **`migrate_together` takes away what it made if one store fails.** A single migration that fails leaves nothing at its place.
10. **Nothing migrates a store where it lies,** and nothing takes the old store away afterwards. That is the host's.

Snapshots:

11. **The file's name, header and version.** `snapshots/kernel-<records, in twenty digits>.grxksnap`. The snapshot has a version of its own, beside the log format's, for how the model is laid out in it.
12. **A snapshot of another version or another log format is passed over, not converted.** Added with the ruling: from now on a change to the snapshot's version ships with a converter from the version before, tested on the stored sample. That is recorded as a rule beside the one for log formats, under "Snapshots".
13. **The checksum of the last record,** and the rule that the log must still hold that record. Ruling 24 asks that a snapshot's later segments be there. This also asks for the record before them, so that a log that lost its end and was written on from there is not taken for the log the snapshot was taken of.
14. **Taking a snapshot begins from the newest usable one.**
15. **`write_snapshot` makes the `snapshots` directory if the store has none.** A store that was only ever copied may not. That is the one thing other than the file that taking a snapshot may add.
16. **Nothing is ever removed:** not an old snapshot, and not the file a cut-off writer left.
17. **`Kernel::started`** says how a kernel started, and the views and the comparison read a store the way a kernel starts on it.

Archiving:

18. **The call is on the kernel,** not on a reader, because it moves files the writer owns. A store with no kernel on it cannot be archived.
19. **Two segments are always kept:** the last, and the one that holds the record the snapshot was taken after.
20. **Segments always go into the store's own `archive` directory,** wherever the kernel was told an earlier archive went, and a reader looks in both places. A segment that is in more than one place is taken from among the live ones first, then from the store's own archive.
21. **`StorePlace`.** Whatever read a store by its path now takes a path, or a path with the place its archive went.
22. **A branch needs its parent's whole log,** as before, and so its archive. Nothing was done to let a branch be made from a snapshot of the parent.

A run's participants:

23. **What "participants" means.** The design says a judged run's participants can be worked out from the archive, and does not say what they are. Built as: every node that handled a message of the run, failed on one, or had an effect of it dispatched, as the component and version it then was. A node that only received mail it never handled, and the judge that scored the run from outside it, are not among them.
24. **`run_participants` reads the log from its first record,** not from a snapshot: the model does not keep who handled what.

Changing a version:

25. **What counts as something the new version does not take.** Ruling 28 names what is in the node's hand or queue, waiting to get in, or still to come back to it. Built as the six things listed under "Changing a node's version". The last three are read into "still to come back": word that a hold ran out, word of a send given up, and a notice the node asked for.
26. **A message from outside is judged by the types the new contract takes from outside,** any other by the types it takes.
27. **The converter runs with the kernel's lock let go,** and the change is looked at again when it commits. So a change can be refused after its converter has run, for mail that came meanwhile. Added with the ruling: a test shows that the state a converter was given is the node's state when the change commits, and the change is refused if it is not.
28. **A converter that panics refuses the change,** as one that returns an error does. Inside a converter the door and the host's controls refuse.
29. **No state is converted for a change that will be refused.**
30. **A change of version does not end a drain or a pause.** Ruling 30 says it ends a suspension.
31. **Where the operation stands among the others in a record:** after the edges that go and before the edges that come.
32. **A node's request for a change of version that is refused because it would strand the node, or because the converter refused, is refused with the kind `Invalid`.** No kind of its own was added.
33. **`Components::change_to`,** and the receipt's list of the nodes whose state was converted.
34. **The operation's cost is nothing in the record as well:** no budget entry is written for it.

The tests and the sample:

35. **Where the kills in test 8 land is printed, not asserted.**
36. **The sample of format 8** is written by the kernel as it stands at the end of this slice, by the same test that wrote the sample of format 7, with a teller at two versions added to its floor. It keeps the store's snapshot and its archive as well as its segments and bundles.
37. **A test reads the sample of the present format,** so that it is known to be whole while it waits. That test will have to change if the snapshot's version changes before the log format does: the sample is not written again.
38. **A test that sets the clock for a sample has the clock alone,** since it is one for the whole process: the tests that run kernels by the true time in the same binary wait for it, and it for them.

### Lasting for months: what the two additions took

**The rule for the snapshot's version.** It is written under "Snapshots", beside the rule for the log's format under "Migration", and in the code where the version is. Nothing was built for it: version 1 is the first, and there is nothing to convert from. What it will be tested on is there. The stored sample of format 8 holds a snapshot of version 1, and its test has a kernel start on a copy of the sample from that snapshot. Once the version changes, that passes only with a converter.

**What holds a node still between its converter and the commit.** Three things, none of them new:

- **The door's hold.** Before a converter is called the door has put the node among those it holds, and has waited until the node is running nothing. A held node starts no activation: the scheduler passes over it until the door lets it go, after the change has committed or been refused.
- **Who writes a node's state.** Only the node's own activations, each in its commit, and a change record: one that removes the node, or one that carries converted state.
- **One change at a time.** The door takes one change at a time, the host's and the nodes' alike, so no other change is made while a converter runs.

So with the kernel's lock let go, records are written, and some of them for the held node: mail comes for it, answers come back to it, its timers fire, the host may pause it or cancel a run of its. None of them writes its state.

What was added is a check that relies on none of that. The door keeps the state each converter was given, and as the change commits it holds that against the state the node has. If they differ the change is refused, with an error that names the node, and nothing is written.

Two tests. In `tests/version_change.rs`, a converter is held at a gate while a count arrives for its node and the answer to the node's question comes back, two records in all. The change then commits. Read back from the log, the state that every record before the change record comes to is the state the converter was given, and what the change put in its place is what the converter made of that. In `src/door.rs`, a test does what no part of the kernel can: while a converter runs it commits, for the held node, the activation that the hold is keeping from starting, with a write to the node's state. The change is refused, the node is at its first version with its state unconverted, and it works again when the door lets it go.

### Lasting for months: read into those two, not ruled on

Listed to be ruled on. None is decided.

1. **The refusal is an error of its own,** `StateMoved`, which names the node. A node whose request is refused for it is told with the kind `Invalid`, as for the two refusals beside it.
2. **The states are compared whole, as the model has them,** after the check for what the new version does not take.
3. **The refusal is reached by nothing the kernel does,** which is what the hold is for. Its test reaches it from inside the crate. A test outside the crate cannot.
4. **"Tested on the stored sample" is read as: a kernel still starts on a copy of the sample from the sample's snapshot.** The sample is not written again when the version changes.
5. **The rule asks for a converter from the version before, and no more.** A snapshot two versions old is passed over unless converters are applied one after another, which nothing says they are.

### Out of scope for the three

Detecting locked loops, priorities, a host wait for room, CLI and observer work, throughput, more than one machine.

### Rules for the three

- One log format change per slice.
- In these slices, crash tests kill a real process. Copying the store is allowed only in addition.
- Something unstated that comes up while building is settled the narrowest way and listed for a ruling. None of it is recorded as decided.
- Each new check is broken once to confirm its test fails without it.
- This file is kept current, and each slice ends with an honest list of limits.

### Rulings before building

Thirty-three points came from reading the three designs against the code, each other and themselves on 20 November, each with a proposal. Bukola ruled on all of them the same day. Thirty stand as proposed. Point 14 was changed, and points 9, 23 and 28 were added to. The three defaults were accepted as guesses: a hold lasts ten minutes, an effect with no deadline of its own has ten minutes, and a node is suspended after three failures in a row. Each point below reads as ruled, with "Proposal" now meaning what was agreed.

Time:

1. **A handler cannot say "at this time" without reading a clock.** Handlers must be deterministic, and nothing gives a handler the time. A time worked out in a handler would differ on every replay. Proposal: a timer is asked for as a delay, "after this long". The kernel works the due time out from the stamp of the commit that asked, and the record holds the delay. An absolute time is also taken, for a handler that was given one in its message or its state.
2. **As an effect like any other, a timer would be dispatched again at every restart,** each a step of its run and a metered attempt, because the log counts attempts. A month-long timer across thirty restarts would spend thirty steps. Proposal: the built-in clock is the kernel's clock thread, not an adapter. A timer has one dispatch record, written when it is asked for, which is one step. After a restart it is armed again from the log with no new record. The name of the clock is reserved, and a host cannot register an adapter under it.
3. **"No effect waits for ever" would time a long timer out.** A timer is an effect, and one due later than the fallback deadline would be timed out before it fired. Deadlines also leave downtime out, and timers count it. Proposal: a timer has no deadline. Its due time is its bound.
4. **No effect can be cancelled by a node today, and a cancel can lose the race with the firing.** Proposal: cancelling is for timers only. A timer is named by the id it was given when asked for. The cancel is an output of an activation of the same node, recorded in its commit, and settled by the order of the log: a cancel of a timer that has fired, or is not that node's, is recorded as refused and changes nothing. A cancelled timer ends with no message, and its item's seat is freed as for any finished effect.
5. **A scheduled firing for a node that is full.** A message from outside to a full node is refused to the host and nothing is written, and a schedule has no host to refuse. Proposal: the firing waits for room, as a notice does. At most one firing waits for each schedule, and slots that come due meanwhile are folded into it, which is the rule already given for downtime. The record of a firing says which slot it is for and how many it covers.
6. **Schedules cost nothing and make work without end.** Budget is the enforced limit on what a node can add, and the cap bounds a run, not the system. Proposal: a schedule belongs to its target node and goes when the node goes. It costs one unit, charged and refunded as a seat is. Its message type must be one the target accepts from outside. A node may ask for one only where it has authority over the target. The interval is at least one second, and slots are counted from the stamp of the change that added or last changed the schedule.
7. **Schedules on a branch.** Fired by the clock, they would start runs the recording does not have on every branch. Every schedule would fire the moment an old branch was opened, as a firing missed while down. And their records would keep a replay's idle wait from ever running out. Proposal: on a branch no schedule fires by the clock. A recorded firing whose run is chosen is sent again as recorded, as a notice is.
8. **A timer that is new on a branch outlasts the replay.** A recorded timer is reused without waiting. One that the change under test adds really waits, and an hour's timer outlasts an eleven-minute idle wait. Proposal: a host may give a branch a stand-in for the clock, which answers at once, as it may for any adapter. Without one the timer waits, and that is a limit.
9. **The hold deadline.** Three things. The node can be told only by a type its contract accepts: proposed is a fixed type, `hold.expired`, on a system route, and a node whose contract does not accept it cannot hold, the hold being refused at commit and recorded, as refuse-at-once needs `send.undelivered`. The word is an answer on the item, so the item keeps its seat until the word is handled; otherwise it would be the first message handled with no seat behind it. And the refusal of a hold that would strand its node stays: such a hold could now end only by expiring. Proposed default: ten minutes, a guess. Time down does not count, and on a replay that is following, a hold expires where the recording expired it. Added with the ruling: a handler may give a hold its own deadline, as it may a send.
10. **The default deadline for an effect.** The deadline that applied has to be in the record, as a send's is, or a replay under a changed default would differ with nothing to show why. Proposal: it is worked out when the effect is asked for, the adapter's own or else the kernel's, and recorded in the commit. Proposed fallback: ten minutes, a guess. With it every call can time out, so a call that is not safe to repeat can always end as "timed out, and not known whether it happened". That is a limit now and becomes the ordinary case.

Failure:

11. **Attempts, and the rule that an effect completes once.** A failed attempt needs a record of its own, since what it counted must be metered. And an attempt that timed out can come back while the next is out, where today it would be taken for the result, because a late return is told from a result only by whether the effect is still pending. Proposal: one new record for a failed attempt that will be tried again, with what it counted and when the next is due. Attempts are numbered, and a return from an attempt that timed out is late and discarded whatever is out by then. A time-out counts as a failed attempt.
12. **A retry asked for on an effect that is not safe to repeat.** A handler cannot know what its adapter declares. Proposal: the request is taken, recorded as one attempt, and never retried.
13. **The wait between attempts is neither a timer nor a deadline.** Proposal: it is a wait like a timer's, so downtime counts toward it. Each attempt has the effect's deadline to itself. On a replay the recorded attempts are reused in order, without waiting.
14. **"Set aside", and sending again.** The code says dead letter; the two are taken as one, and every dead letter is set aside. Ruled differently from the proposal on the first of three things: the model does not keep the body of a set-aside message. Sending one again reads its body from the log, the archive included, and is refused with a clear error if the segment that holds it cannot be read. The proposal had been to keep the bodies in the model. The other two stand. A set-aside message's run has usually ended, and the model cannot reopen a run: sending again starts a new run, by a record that carries the message and names the first, and the old run stays as it ended. And a message sent again is work, needing a seat or room in the queue even if it was first an answer, because the item it answered is gone. It is refused, with nothing written, if its node is gone, no longer takes the type, or is full.
15. **Suspension has to be in the record that causes it.** How many failures suspend a node is a setting, not in the log, so the model cannot work it out. A separate record after the last failure could be lost to a crash. Proposal: the dead-letter record of the failure that reaches the number itself says the node is suspended. Proposed number: three in a row. Only a failed handler counts, and any activation that commits starts the count again.
16. **"Its funder is told by a message its contract must accept."** Most nodes are funded by the host, and there is no node to tell. And if every node that funds another had to accept the type, every structure there is with such a node would be invalid. Proposal: the word is a fixed type, `node.suspended`. A funder is told if its contract accepts it. A structure in which a funder could not be told gets a warning, not an error. For a node the host funds, the record and a view say so. The word starts a run of its own and waits for room at the funder, as a notice does.
17. **How a funder asks for a node to be resumed.** It is not a structural change, so it is not a change request. Proposal: it is an output of an activation, allowed to the node's direct funder, recorded in the commit, and refused there if the node is not suspended or not its to resume. The host can resume any node.
18. **Drain is not described,** and the test says "behave as described". Proposal: a paused node handles nothing and still takes mail into its queue until it is full. A draining node handles what it has in hand and in its queue and takes in nothing new, as if it were full; when it is empty it stays closed until it is resumed. Pause and drain are the host's. Suspension is kept apart from them, and a node works only if it is neither paused nor suspended.
19. **Cancelling a run.** The mechanics exist as stopping at the cap. Proposal: the same, by one record, with the status `Cancelled`, which the format already has: the run's mail is set aside by id, calls in flight are asked to stop, its timers are cancelled and its seats freed.
20. **Host controls and replay.** What the host does is not replayed: its changes are not, and its scores are not. Proposal: nor are its pauses, resumes, drains and cancels, and the reproduction check counts them. A message sent again starts a run and carries its message, so if that run is chosen it is replayed as a message from outside is. At a branch point, suspension and the count of failures are kept, because runs caused them, and the host's pauses and drains are cleared.

Lasting for months:

21. **"Written by the read-only reader."** Today the reader opens nothing for writing and creates nothing, and tests check a store byte for byte after a read. Proposal: a snapshot is taken by a caller that holds no lock and only reads the log. It adds one file under the store's snapshot directory, written to one side, synced and renamed, and changes nothing else. The views still write nothing.
22. **The store already has a snapshot of another kind:** the old runtime's, written by the holder of the lock, with a pointer file. The kernel refuses any store that has one. Proposal: the kernel's snapshot is a file kind of its own, holding the kernel's whole model with its log position and a checksum. The old kind is left to the old runtime, and the kernel goes on refusing a store that has one.
23. **A snapshot is as big as everything that ever happened.** The model keeps something for every run and every message the log has seen. Archiving segments bounds the log the kernel reads and not the state it loads, so start-up time and memory still grow without limit. Proposal: nothing is trimmed in this slice. A test reports how a snapshot grows with runs, and it is a limit. What the model may forget is a design of its own, since scoring and comparing read it. Added with the ruling: the test reports the bytes of model and of snapshot for each run and for each message, so that the cost is known, and this file lists plainly what the model keeps for ever.
24. **Which snapshot lets a segment be archived.** If the latest snapshot cannot be read and the segments before it are gone, the store cannot start. Proposal: a segment may be archived only once a snapshot after it has been read back and checked. Start-up uses the newest snapshot it can read whose later segments are all there, and otherwise says what is missing. Archiving moves segments into an archive directory in the store, by an explicit call. The host may move that directory away, and has to give its place to the reader to branch from an old point.
25. **A branch is tied to its parent's bytes.** It is a copy of the parent's records up to the branch point, checked by a hash of those bytes each time it is opened, and its recording is read from the parent's whole log. A migration changes the bytes. Proposal: migration is the same for the same input, a store and its branches are migrated together, and the hash in a branch's origin is made again over the migrated records. A branch and a parent in different formats cannot be replayed, and the error says so. A branch from an old point still copies everything before it, which is a limit.
26. **The migration test needs a store in the sixth slice's format,** and the seventh changes the format. Proposal: the last step of the sixth slice writes a sample store with its own code, with mail queued, seats taken, sends waiting, timers, schedules, a paused and a suspended node, set-aside messages and balances, and commits it with the tests. The seventh migrates it. From then on every format change adds a sample of the format it replaces.
27. **The operation has to carry the new contract.** The structure holds each node's contract, start-up requires it to equal the registered component's, and the model has no registry to look one up in. Proposal: the operation carries the version, its contract and whether it is a judge. The edges are validated against the new contract, which gives the refusal the test asks for.
28. **Mail and results of a type the new version does not take.** The node keeps its mail, and today a result its node does not accept is dead-lettered when it arrives. Proposal: the change is refused while anything in the node's hand or queue, waiting to get in, or still to come back to it is of a type the new contract does not accept, and the refusal names it. Added with the ruling: this file says that the way to upgrade a busy node is to drain it first.
29. **A converter is code, and recovery has none.** The model must reach the same state without calling it. Proposal: the door calls the converter once, as the change is committed, with the node held, and the change record carries the state that results. A converter that fails refuses the change. Converters are registered with a component version by the host, from one version to another, so that a change a node asks for can use one. Taking a version change back is a version change the other way, with the state passed as it is unless a converter is registered for that direction.
30. **`Changeset::between` moves a node to another version by replacing it,** and a test asserts that its state starts empty. Proposal: `between` goes on replacing, and the new operation is asked for by name. It may be asked for by the host and by a node with authority over the node, not by the node itself, and costs nothing. A version change of a suspended node ends the suspension and starts its count again.

Across the three, and the rules:

31. **Formats.** The rules allow one log format change in each slice and say nothing of the bundle. The fifth slice needs a bundle change for schedules. Proposal: log format 6 and bundle format 6 in the fifth, log format 7 in the sixth, log format 8 in the seventh with the first migration, from 7. Each in one step. The log's layout in segments is part of the seventh's one change, and the old runtime, which shares the store's code, reads and writes segments too. The format already has record kinds for a timer fired, a timer cancelled, a cancellation asked for and a snapshot installed, left from the old runtime; they stay unused.
32. **Killing a process during a write.** A kill from outside cannot be aimed at a moment inside a write. Proposal: for the snapshot and for the migration, a child process writes in a loop while the test kills it at times of its choosing, twenty times over, and after each kill the store must start and equal a replay of its whole log. In addition, a snapshot file is cut short at every length and start-up is checked to pass over it.
33. **The replay's wait and the effect fallback.** With a fallback of ten minutes a call that never returns is timed out a minute before an eleven-minute idle wait runs out, so a replay no longer gives up on one. A longer fallback would bring that back. Proposal: the replay's default wait is the longer of the send deadline and the effect fallback, plus the margin.


## Consent, against `graphreact-core`

The decision is closer to core's channel policies than to its edge acceptance hooks, so both are compared. In core the hook names mislead: `use_accept_edge` is called by the node that wants the edge, and `use_edge_accept_handler` installs a yes-or-no predicate on the node at the other end. A channel policy is an entry in a node's manifest that lists the types it accepts from one named sender, or from any.

How this was checked: the six CLI tests for the hooks pass (silence means yes, a predicate can veto, an edge is created between nodes that declare no message types). A throwaway test confirmed that spawn connects a child to a node whose predicate refuses the same request made directly. The six core tests for channel policies pass (accept lists per sender, a wildcard, and overriding the node's general list). The edge `filter` attribute, the compose path and the unenforced `emits` list are from reading only.

| | `graphreact-core` | This decision |
| --- | --- | --- |
| Silence | Means yes. A node that installed no predicate gets the edge, and its code is never asked. | Means no. "Accept by rule" gives the old behaviour back for the types where it is chosen. |
| A declared answer | A channel policy lists the types accepted from a sender. It is checked at every delivery, and has no say in whether an edge is made. | A contract entry per type and per end. It is checked once, when the edge is added. |
| Naming the other side | By node id, or a wildcard. | By a list of components, or anyone. |
| An answer in code | The predicate: yes to one source and no to another, on the spot, with no messages. | "Ask me", a handshake across two activations. Decided, not built. |
| Asking without doing | The predicate answers "would you accept?" for the CLI's Tier 3 graph queries. | The declared part can be read from contracts with no messages. An "ask me" answer is unknown until asked. |
| What an edge carries | Whatever the target accepts. An edge can have a `filter` attribute that lists types, but an edge made by `use_accept_edge` has none. | Exactly the types it lists. |
| Whose policy, and for how long | Each node's own, installed afresh every time its body renders. It can change from one render to the next. | The component's, in the contract, in the structure and its digest. Nothing changes it. |
| Direction | Edges are undirected. Only receiving is checked: the scheduler never consults the types a node says it emits. | Directed. Consent is given separately for the types a node accepts and the types it emits, and an emit is checked. |
| Authority | None stated. Compose connects children to their parent. Spawn connects a child to any existing node without asking it. | Over itself and what it funded. Each end of a new edge needs the requester's authority or that end's consent. |
| Removing an edge | A node cannot. | Anything with authority over either end. |
| Refusal | Silent. Nothing is recorded and the asker is not told. | `ChangeRefused`, and a message to the node that asked. |
| Validation | None. An edge is added between two nodes that could exchange nothing. | Each listed type must be emitted by the source and accepted by the target. |
| Record | None. The graph changes in memory. | The request in its activation's commit; the edge as a `StructureChanged` version. |
| When it applies | Between rounds, when the whole scheduler is idle. | Through the door: the touched nodes are held, nothing else, with a timeout. |
| Asking twice | A silent no-op. | Rejected by validation as an existing edge. |

## Limits

The kernel as a whole:

- **One lock.** One lock guards the model and the scheduling flags, and every record is synced to disk under it. Handlers and adapters run outside it, so a slow node delays no other node, but total throughput is bounded by the disk sync. A slow effect now delays its own node's next work, unless the node has more than one seat.
- **The door's reach.** A change holds every node it touches, and a cascade touches every node it removes and their neighbours. A large cascade waits on all of them under one timeout.
- **Requests queue.** Node requests are submitted one at a time. One that waits at the door, up to the timeout, delays those behind it.
- **Staleness is by what a request touches, not by everything it relied on.** A request that touches nothing a later change touched goes ahead, even if the node's reasons for it no longer hold.
- **The door handle is the host.** Anything holding a `ChangeDoor` acts as the host, unlimited. The door refuses a call made on a thread that is running a handler, which catches a handle captured by accident. It does not catch a handler that starts its own thread, and it cannot stop host code from offering the handle to a node as a tool or a host function. Keeping it out of reach is the host's job. The host's way of scoring has the same guard and the same gap.
- **The cap bounds a run, not the system,** as described above. A schedule makes runs for as long as it is in the structure.
- **Cancelling is best effort.** Most adapters will not implement it.
- **A stopped kernel lets go of its store when the last handle to it is dropped.** A call that is out no longer holds it. An effect task that is inside the kernel at the instant it stops lets go a moment later, and a door handle the host has kept holds the store until the host drops it.
- **The meter counts attempts,** and keeps retired meters for as long as the process lives. It is reachable only through the kernel's own calls.
- **Refusals grow the log.** A node that keeps asking for what it will not get writes a record each time. The per-run cap bounds how often within one run.
- **There are no artifacts or supervision trees.** Start-up reads a snapshot and what follows it, where there is one that can be used. See the limits under "Lasting for months".
- **Six crash tests copy the store instead of killing a process,** four of them in the fourth slice, acceptance test 7 among them. They hold the kernel still at the moment wanted and copy the directory. That is what a crash would leave only because every record is synced to disk as it is written. The earlier crash tests kill a child process outright.
- **The model keeps something for every run and every message the log has seen:** when each began and ended, which run a message belonged to, what each run spent, when each work message arrived, got a seat and gave it up, every send that was not delivered, and every effect that timed out. That is what scoring, comparing and the views read, and it grows with the log. What is kept, and what each run and message costs, is under "Lasting for months: what the model keeps for ever, and what it costs".
- **Replacing a node loses its mail and state.** There is no operation to change props. `Changeset::between` removes and adds, unless only the funder, the seats or the queue limit differ, and so it replaces a node whose version differs. Only the operation asked for by name moves a node to another version and keeps what the node has.
- **An id no longer says when it was made.** Ids below the outside message are derived, not taken from a clock, so they do not sort by time.
- **`ClusterPersistence` keeps no lineage.** It still accepts only the first bundle. Its block version goes with the log format and is now 8, so its older blocks are refused. Nothing migrates them.
- **The old runtime's adapters report no counters** and say nothing about being safe on a branch. They were wrapped, not extended.
- **The fuzz targets** under `fuzz/` were not rebuilt against the changed records.
- **Nothing uses the kernel yet.** The CLI, the observer and `graphreact-dist` are untouched.

Capacity and flow:

- **The defaults are guesses.** One seat, a queue of 100, and ten minutes each for a waiting send, an effect and a hold. None has been tried against real work. At thirty seconds an item, a queue of 100 is fifty minutes of backlog.
- **With one seat a node works on one item at a time,** however long its effect takes. A structure that wants a node to overlap its work has to give it seats, and pay for them.
- **A full node refuses the host.** `send` returns "full" and nothing is written. The host cannot wait for room; it has to try again.
- **Nothing detects nodes locked in a loop.** Each waits on the next until a send's deadline passes, ten minutes by default. The deadline parts them one send at a time.
- **A send that is given up is lost,** unless its sender does something with the word it gets. A send is not tried again. A sender that cannot be told loses the message and fails its run. The same goes for a send dropped because its target was removed.
- **Word of a send dropped with its target is in no record.** The model works it out from the change record. Someone reading the raw log sees the activation that handled it, and not the message. The change record's list of dropped messages is still named `dead_lettered`, though the sends whose senders are told are not dead letters.
- **A hold can still stall its node, until it runs out.** The check for a hold that would strand its node is made once, when the activation that holds commits. A hold allowed because something was still out can leave the node with every seat held when that comes back. The node then does nothing until a hold's deadline passes, ten minutes by default.
- **A timed-out call may still be running.** Cancelling is best effort. For a call that must not be made twice, the node is told only that it timed out, not whether it happened.
- **Time down is an estimate.** A process cannot write when it dies, so the time of the last record is taken for when it stopped. Quiet time before the stop is left out of every wait as well. A wait can come out longer than its deadline, never shorter.
- **Deadlines go by the machine's clock,** in milliseconds since 1970. A clock that is set back or forward moves them.
- **One thread watches the clock.** It is woken by every record and looks at every waiting send, every call with a deadline and every ask. That is untried beyond a few hundred of each.
- **Oldest first is the only order.** There are no priorities. One busy sender can keep a queue full, and the others wait behind its sends.
- **A full judge slows the judged.** A judge may not send to a worker, but a judge whose queue is full makes a worker's send wait and holds the worker's seat.
- **A notice can be late, and is sent once.** It waits for room at the node it is for, and one is sent for each spell of fullness however long that lasts. It says which queue and for how long, and nothing about what is in it. A notice whose handler fails is not sent again: the node was handed it.
- **Only a time-out is tied to its deadline.** A success recorded under a long deadline is reused by the same call under a shorter one, though made afresh it might have timed out.
- **A late count on a branch can be lost.** A branch that crashes between a reused time-out and the late count that goes with it does not write the count on recovery.
- **Following ends at the first step it cannot take,** even where another run on the branch would have freed the seat a moment later.
- **A send that may wait longer than a replay does can still outlast it.** The replay's wait is an idle wait, and by default it is eleven minutes against the ten a send may wait by default, so nodes waiting on each other are parted first however late they came to wait. But a kernel given a longer send deadline, or a handler that gives one send a longer wait, leaves nothing written for longer than the replay waits. The replay then gives up first, unless its plan was given a longer wait. The default does not follow the deadline a kernel is given.
- **An idle wait runs out only when nothing is written.** Any record keeps a replay waiting, whichever run it is for: a message the host sends to the branch while a replay waits there counts too.
- **On a branch that is not following, asks made before the branch point still raise notices** by the clock. Those start runs the recording does not have.
- **The views read a snapshot and what follows it each time,** or the whole log where there is no snapshot that can be used, one model in memory for each call. They say how things stood at the last record, not now. Both waits go by record stamps, so time with no process running is in them. The figures are kept by node id: a node added under the id of one that was removed is shown with the old node's waits.
- **Not tested.** A kernel recovered on a store that stopped between a change record and the handling of the word it gave a sender: the fold that recovery uses is tested to work the same word out, and no kernel is run on such a store. The word to a sender while a recording is followed. A recorded time-out on a branch of a branch, and against the same call with no deadline beyond a unit test. The default wait of eleven minutes itself: the test of a replay and a jam uses shorter figures, and the default is checked as a number. A replay kept waiting by records of runs it is not waiting on. The moment in which an effect task is inside a kernel that is stopping. Three rules have no test because no log the kernel writes can reach them: that a new message never gets ahead of sends already waiting for the same node, the part of the stuck-hold check that looks at other mail ready at the node, and a hold refused because the node has no seat for the item.

Time:

- **Every call can time out, so a call that is not safe to repeat can always end unknown.** The node is told it timed out, and not whether it happened. Before the default deadline that took a deadline the handler chose.
- **A timer keeps its seat.** A node with one seat that sets a timer takes no other work until the timer fires or is cancelled.
- **Only a timer can be cancelled by a node.** A call that is out cannot.
- **A timer that is new on a branch waits,** unless the host gives the branch a stand-in for the clock. An hour's timer outlasts a replay's wait.
- **Timers and schedules go by the machine's clock.** A clock set forward fires them early, and one set back holds them up. A timer's time is worked out from the stamp of the commit that asked, so a replay that does not reuse it has it due at another time.
- **A handler is still not given the time.** A timer's message says when the timer was due, which is recorded and so the same on a replay. Nothing else tells a handler what time it is.
- **A schedule's message does not say how many slots it stands for.** Its payload is the schedule's own. Only the record says.
- **A schedule cannot be stopped without removing it,** and its firing waits for room for as long as its node is full, with no deadline.
- **A change under test that adds a schedule cannot be tried by a replay.** No schedule fires on a branch.
- **A node that holds must accept `hold.expired`.** A hold, a word that it ran out and a hold again can go round for as long as the run's cap allows, since handling the word is a step.
- **Three crash tests kill a real process.** The other restart test in this slice shuts the kernel down cleanly, and the crash tests of the fourth slice still copy the store.
- **The change record does not list the timers it cancels.** Someone reading the raw log sees a node removed and its timers never fire. Which they were is worked out, as the word to a sender of a dropped send is.
- **Slots that waited for room are dropped when their schedule is changed.** Nothing fires for them.
- **A clock set forward is noticed late.** The clock thread sleeps for the wait it last worked out, and looks again when that ends or at the next record.
- **Not tested.** A removed node's timer that had not yet been dispatched, or that a stand-in was answering on a branch. A kernel whose machine really has its clock set: the test shifts the kernel's reading of the clock, by a call that exists for that test. What a timer does when the clock is set back, as against a schedule. A cancel refused because its timer went with a node that had the same id before.

Failure:

- **The defaults are guesses.** Three failures in a row suspend a node. Nothing has been tried against real work.
- **The wait between attempts does not grow,** and nothing limits the time a retried effect may take as a whole: attempts times the deadline and the wait.
- **A retried effect keeps its seat throughout.** A node with one seat takes no other work until the effect is settled.
- **The node is not told how many attempts were made,** nor of any failure but the last.
- **Every attempt shares its effect's id.** That is what lets an adapter treat a retry as the same call. It is also the id by which an adapter is asked to cancel an attempt the kernel gave up on, and the next attempt is made under it.
- **Suspension is by a count in a row and nothing else.** A node that fails two messages in every three is never suspended.
- **A suspended node is seen to by whoever is told, or by nobody.** A funder whose handler fails on the word is not told again. A funder that does not take the word is never told. The host is never told: it has to read a view.
- **A suspended or paused node still fills.** Sends that wait for it are given up at their deadlines, ten minutes by default, and those messages are lost unless their senders act.
- **The kernel reads idle with mail at a node that is not working.**
- **Cancelling is best effort for what is out.** A call of a cancelled run may still be made and come back. It is recorded and its result set aside.
- **Sending a message again reads the whole log,** the archive included, and is refused where the segment its body is in cannot be found. It can be done any number of times, and nothing ties the new run to the old one for a judge: the first run stays failed.
- **One message cannot be sent again:** word that a send was dropped with its target, which is in no record.
- **The host's structural changes are still not replayed.** Its pauses, drains, resumes and cancels are, while a replay is following, and not once following has ended.
- **A resume that a replay skips does not start the node's count of failures again,** as the recorded resume did. A branch drops the host's pauses and drains, so there was nothing to resume, and nothing is written.
- **A following replay whose runs have ended waits out its wait if the rest of its recording never comes.** That is eleven minutes by default, with nothing to show for them but a report that says where it stopped.
- **Time a queue was full before the host paused or drained its node is lost to the notice.** The spell begins again at the resume.
- **An effect of a removed node that is ended without an attempt fails its run,** and what its record says is a code of the kernel's own. A call of such a node that was out at a restart ends indeterminate, though it was safe to repeat.
- **A final failure is the adapter's word.** The kernel cannot check it, and a failure wrongly called final is never tried again.
- **A branch drops the host's pauses and drains.** A node that was paused in the parent works on the branch.
- **One crash test in this slice kills a real process,** acceptance test 7, with everything in it at once. The other restart tests shut the kernel down cleanly.
- **The sample of format 7 is small:** 70 records and 15. It has no call that timed out, no send given up, no notice of a full queue, no stand-in, and its branch has no branch of its own.
- **Not tested.** A recorded cancel of a run that the branch has already ended. A queue's spell of fullness across a restart with its node paused. Sending again a notice of a full queue or a word of suspension whose handler failed, and a send that was given up with nobody told: the body is found for each by a unit test, and no kernel sends one again. A timer of a suspended node on a replay. The clock call's feature left off in a build that something else depends on: the built library was looked at once, by hand. A first attempt that had not been made when its node was removed: an effect between attempts and one at a restart are tested, and the same lines stop all three. An effect ended without an attempt on a replay that is following, where the end waits for its place in the recording. A resume skipped by a replay that was not following, beyond what the check from two stores makes of it. A recorded resume of a node that is suspended on the branch and was paused in the parent.

Lasting for months:

- **Nothing is trimmed, so memory and start-up time grow without limit.** Archiving bounds the log a start reads. It does not bound the model, and a snapshot is the whole model. As measured, a run keeps 388 bytes of model and 165 of snapshot for ever, and a message 651 and 215: a million runs of four messages is about 3 GB in memory and a snapshot of about 1 GB. What the model may forget is a design of its own.
- **A snapshot is written whole every time,** though taking one reads only what is new in the log. How long a snapshot or a start takes against the size of a store was not measured.
- **Nobody takes a snapshot or archives unless asked.** Both are calls the host makes. A store that is never given a snapshot starts from its first record every time, and one that is never archived keeps every segment live.
- **Nothing is ever removed, and nothing says what may be.** Old snapshots, files a cut-off writer left, archived segments and the store a migration read all stay until the host clears them by hand.
- **A store cannot start without its archive once no snapshot can be used.** "The kernel no longer needs them" holds only while a snapshot does. A snapshot is passed over if its file is spoiled, or if it is of another snapshot version or log format, and then the whole log is read, the archive included. So the archive has to be kept, and a kernel told where it is.
- **A snapshot is tied to the code that wrote it.** It is the model as this code lays it out, in an encoding that does not describe itself. A change to what the model keeps needs the snapshot's version raised by hand, and by the rule a converter from the version before written with it. Nothing but one test checks either: the stored sample of format 8 holds a snapshot, and a kernel must still start from it. No converter exists yet, there being one version, and nothing says that converters are applied one after another: a snapshot two versions old is passed over, and the start after it reads the whole log.
- **Two snapshots of one place in the log are not the same bytes.** The model's tables are written in whatever order they come. Each reads back as the same model. A migration is the same for the same input, and a snapshot is not.
- **Archiving keeps two segments whatever it is asked,** and can be done only by a kernel running on the store.
- **A reader is told of one place its archive went.** Archived segments spread over more places than that one and the store's own directory cannot all be found.
- **A branch still copies everything before its branch point,** and is made from its parent's whole log. A branch from an old point of a long-lived store is as large as the store was then, and making it reads the archive.
- **A run's participants are worked out by reading the whole log** from its first record, each time.
- **There is one migration, from format 7.** A store in an older format cannot be brought forward. A store and its branches may be migrated one at a time, and nothing checks that all of them were: a branch left behind is refused when it is opened, by its format.
- **A migrated store starts from its first record** until a snapshot is taken of it. The kernel's snapshots do not exist in format 7, so the first migration carries none. A later one would carry them and pass them over.
- **A change of version is refused while the node has anything the new version does not take,** and the kernel does not drain the node for the host. Between the drain and the change, senders wait and the host is refused.
- **A converter sees one node's state and nothing else.** It cannot change the node's mail, what the node has out, or another node. It runs once, on the host's machine, at the change: a store read later holds the result and no record of the code that made it.
- **A converter is found by component and the two versions.** One registered for another pair is not used, and a move across two versions at once needs a converter of its own.
- **A change can be refused after its converter has run,** for mail that came for the node meanwhile. The converter's work is thrown away.
- **The meter of a node does not start again at a change of version.** It counts under the node's id, across both versions.
- **Three of the eight acceptance tests kill a real process.** In test 8 a kill cannot be aimed at a moment inside a write: where the kills land is counted and printed, and not asserted.
- **The sample of format 8 is small:** 84 records in seven segments, and a branch of 15 in two. Its snapshot is at one place, behind three archived segments. It has no call that timed out, no send given up, no notice of a full queue, and its branch has no branch of its own.
- **Not tested.** A store of more than a few hundred runs: the growth test stops at 300, and nothing starts a kernel on a large snapshot. A snapshot taken by another process while a kernel runs: test 2 takes it from a thread of the same process, by the same call. Archiving while a snapshot is being taken, or while a branch is being made from the store. A segment that is being moved to the archive at the moment a reader lists it, beyond a unit test of a segment found in both places. A disk that fills while a snapshot or a migration is written. A migration of a store that is open for writing. A change of version asked for by a node on a branch, and a change of version of a judge. A kernel started on a store whose archive is on another volume. The host's controls called from inside a converter: they share the door's guard, and only the door is tried. Other tests that look for a state that lasts tens of milliseconds, as the one in `tests/flow_replay.rs` did: `tests/backpressure.rs` has one of 80 ms, which has not been seen to miss.

Judging:

- **A judge is kept apart from the judged in the graph only.** It cannot send to a worker or ask for a structural change. It can still call an adapter, and nothing stops an adapter carrying word back.
- **A score is the judge's word.** Nothing ties a score to the judge having seen its subject: a judge may score any run or message the store knows. The kernel vouches only for who judged and which structures the subject ran under.
- **Scores the host gave are not replayed.** They are the host's actions, like its structural changes.

Replay:

- **Determinism is assumed, and checked only by replaying.** Nothing stops a handler reading a clock. The check catches it when a replay is run, and only where the difference reaches a record: a state write, a message, an effect or a score.
- **A change the host made during a recorded run is not replayed.** Changes that nodes asked for are. A recording with a host change in it does not reproduce, and the check says how many it has.
- **Runs not chosen are not replayed,** so a chosen run that depended on what an unchosen run wrote to a shared node will differ.
- **Following holds everything to one record at a time.** A slow call made for real delays every step behind it in the recorded order.
- **Following cannot be resumed.** A branch whose replay was interrupted, and is opened again, runs the rest without following. The log records the interruption and the comparison flags the branch.
- **A replay that gives up leaves the branch part-way.** It is not undone, though the log records that it gave up. The call that never returned is still pending in that kernel.
- **An interruption is recorded when the store is next opened, not when it happens.** A process that dies cannot write. A branch that crashed and was never opened again has no record; the comparison flags it only by the runs left unsent or unfinished.
- **Reuse is by exact match.** A change that alters one input upstream makes every call downstream of it new. A node replaced under the same id reuses the old node's results wherever the call is the same.
- **"Safe on a branch" is the adapter's word.** The kernel cannot check it.
- **Stand-ins are code, not data.** They are given when a branch is opened and the origin record does not name them. A branch opened later without them settles new calls differently. Each completion says whether a stand-in answered.
- **A branch is a full copy** of the parent's records up to the branch point and of the bundles they name. Nothing is shared.
- **A branch needs its parent to replay.** The recording is read from the parent each time the branch is opened. With the parent gone, a branch can be read and compared but not replayed or checked.

Comparing:

- **It gives averages and ranges and nothing more.** It does not say whether a difference means anything.
- **Repeats that reuse everything are identical by construction.** Their range says nothing about how much a result varies. Only calls made afresh vary between repeats. The comparison warns of a group in which no repeat made a call afresh. It does not say how many fresh calls are enough.
- **An interrupted or unfinished branch is flagged, not left out.** Its runs are in its group's figures.
- **The original recording is one sample,** unless it is replayed with reuse off against safe adapters.
- **The figures are read from stores, one model in memory per store.**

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

That was the prompt for the first slice. Two items in it were changed on review: the adapter trait and registry moved from `graphreact-durable-runtime` into `graphreact-persistence`, so the kernel does not link `graphreact-core`; and the kernel diffs two structures itself instead of reusing `diff.rs`, whose output is a reload classification, not a changeset.

## Open questions

- Supervision: where a new node sits in the supervision tree, and what removing a supervisor does. The kernel has no supervision.
- Author of a change: it stays a free-text label, and the payer is set by the kernel. Whether the label becomes the identity behind the bearer token is open.
- Policy rules such as "nothing ships without passing a review".
- What the model may forget. Snapshots and archiving are built and bound the log a start reads, without losing old fork points. They do not bound the model: scoring, comparing and the views read what it keeps for every run and message.
- Who takes snapshots and archives, and when: now only the host, by a call. And who clears old snapshots and archived segments, and how it is known which are safe to remove.
- Whether a snapshot should be the same bytes for the same model, as a migration is for the same store.
- Whether a branch should be made from a snapshot of its parent, where now it copies every record before the branch point.
- Whether the kernel should drain a node for a change of version, where now the host does it in three calls.
- What a run's participants are: whether a node that was sent mail it never handled, or the judge that scored the run, is one.
- What a run is once work is split and joined (the task id in target.md).
- What makes a difference between two groups of replays mean something: how many repeats, and how many calls made afresh. The comparison warns when there are none of the second and says nothing about the first.
- Whether a branch should carry its recording with it, so that it can be replayed and checked without its parent.
- How a judge's own calls are kept from reaching the judged, now that the graph no longer lets it send to them. A full judge's queue reaches them too.
- What the defaults should be once real work has run: one seat, a queue of 100, and ten minutes each for a waiting send, an effect and a hold.
- Whether a handler should be given the time, recorded so that a replay gives the same.
- Whether a firing that waits for room should have a deadline, and whether a schedule should be able to be stopped without being removed.
- Whether the host should be able to wait for room, where now it is refused.
- Whether a hold that gets stuck after it was allowed, or nodes locked in a loop, should be detected. Both are out of scope for now.
- Whether a replay's default wait should follow the send deadline a kernel is given, or the longest wait any send was given, now that only such sends can outlast it. The first needs a branch's origin to record that no wait was given.
- Whether a notice whose handler failed should ever be sent again, and how often.
- Whether a message that was set aside should ever be sent again without the host doing it, and by whom.
- Whether the wait between attempts should grow, and whether a retried effect should have a limit on its time as a whole.
- How the host is to learn that a node it funds is suspended, where now it has to look.
- Whether a node should be suspended for failing often, where now only failing three times with nothing done in between counts.
- Whether a branch should carry the host's pauses and drains over the branch point, now that a replay applies the host's resumes and skips those that have nothing to resume.
- Whether converters of the snapshot's version should be applied one after another, so that a snapshot more than one version old is still used.
- Whether a message set aside because its node was stopped, and not full, should have a cause of its own in the log.
