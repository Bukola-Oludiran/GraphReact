# Target architecture: a runtime built for the three gaps

19 November 2026. Exported from the design doc; see README.md in this folder for status.

The target is an event-sourced graph: one append-only log is the single source of truth for both the work and the structure, and everything else is rebuilt from it. This document is written without reference to GraphReact's code; comparison.md sets the two side by side.

## Requirements

Sixteen requirements follow from the three gaps and from enforcement, and each one traces to something that was observed or published.

| # | Requirement | Evidence |
| --- | --- | --- |
|  | **Gap 1: structure that persists its changes** |  |
| R1 | Structure is a versioned object of its own: nodes, edges and their types, with an identity separate from the code inside nodes | [Survey](https://arxiv.org/abs/2608.21156) 6.4: tasks, agents and states as typed, versioned graph objects |
| R2 | Every structural change is one atomic, validated transaction with a stored inverse and a record of who, why and on what evidence | Survey 8.4: safe structural transactions, validators, persistent provenance |
| R3 | All structure is versioned, including what nodes create for themselves | In a swarm most structure is created at runtime; [Mollick's worlds](https://www.oneusefulthing.org/p/fable-52-and-jagged-agi) reached 28 teams |
| R4 | A change needs only the affected part of the system to pause | An always-on system has no moment when everything is idle |
| R5 | A change can be checked for what it breaks elsewhere | Survey 6.3: replacing an agent can break communication, permissions and assumptions |
| R6 | A structure outlives the run that produced it and can start the next one | Survey 6.3: runtime adaptation changes one path; evolution must persist |
|  | **Gap 2: comparing structures fairly** |  |
| R7 | Everything that affects behaviour is recorded, so any moment can be restored | [Chen et al.](https://arxiv.org/abs/2603.06859): credit is exact only when the trace is the complete state |
| R8 | The same recorded work can be rerun from any point under a different structure | Survey 7.4: controlled structural perturbations; the same paper's executed counterfactuals |
| R9 | Every activation is tied to the structure version it ran under and to the message that caused it | Survey 8.3: tools rarely record causal links between decisions, structural changes and failures |
| R10 | Success is scored by something outside the agents being scored, on recorded budgets | Survey 7.4: matched budgets; in Mollick's run, teams gamed their own judges |
|  | **Gap 3: the long-running regime** |  |
| R11 | Many pieces of work run at once, and a slow one never blocks the rest | PCBPnR test, 18 Nov: one call froze the daemon for 14 minutes |
| R12 | The system survives a crash and resumes without redoing finished effects | Multi-day runs: Mollick's ran at least twelve days |
| R13 | Approval and judging steps are parts of the structure, with a visible capacity and queue | Mollick: output fell from hundreds a day to about a dozen behind approvals |
| R14 | Spend is tracked and can be capped per node and per group: tokens, time, context | Mollick: reading the rulebook used much of each agent's context |
| R15 | It is always possible to see where each piece of work is and who holds it | Mollick: three teams built the same scene without knowing |
|  | **Enforcement** |  |
| R16 | Messages travel only along directed, typed edges, and blocked attempts are recorded | [Kahani and Bagherzadeh, via Democratize Quality](https://democratizequality.substack.com/p/graph-engineering): 23 of 248 forbidden actions got through |

## Principles

Five ideas carry the design, and each one removes a problem instead of managing it.

1. **One log is the truth.** Every message, every activation, every effect result and every structural change is a record in one ordered log. The live graph and every node's state are rebuilt from it. There is no second kind of state that the log does not see.
2. **Structure is roles and relations; work is activations.** A reviewer role, a team, a reporting line and an approval step are structure, and changing them makes a new version. The ten thousand times a worker role runs are work, and they are log records, not nodes. A role can have a capacity, so a pool of fifty workers is one node with capacity fifty.
3. **A node does nothing until a message arrives.** Adding a node is only a record. It has no start-up code that runs on being added, so there is nothing to undo if the change is taken back. Its first act is an ordinary activation caused by an ordinary message.
4. **Every change goes through one door.** A person, a tool, or a node that wants a new teammate all submit the same thing: a changeset. It is checked the same way and recorded the same way. Policy decides who needs approval, not a separate mechanism.
5. **The judge stands outside.** Whatever scores the work is a node the scored nodes cannot write to, and the edges enforce that.

Principle 2 is what lets all structure be versioned without drowning in versions. Principle 3 is what makes a structural change atomic without any staging step.

## At a glance

The log sits in the middle, and nothing else holds state of its own.

![Everything is rebuilt from one log](img/overview.png)

Changes to structure enter through the change door and work enters through the scheduler, and both end up as records in the same log. The bottom row is rebuilt from the log and can be thrown away and rebuilt again.

## The parts

Twelve parts, and every requirement is met by at least one of them.

| Part | What it does | Meets |
| --- | --- | --- |
| **The log** | Append-only and ordered. Holds structural changes, messages, activations, effect requests and results, gate decisions, spend and scores. | R2, R6, R7, R9, R12 |
| **Structure model** | Nodes have a kind (agent, tool, human, gate, judge, source), a contract of message types they accept and emit, a capacity and a budget. Edges have a direction and a user-defined kind. The structure has its own digest, separate from the digest of each node's behaviour. | R1, R5, R16 |
| **Change door** | Takes a changeset from anyone, plans it, validates it, and commits it as one log record with its inverse. Policy rules say which changes need approval. | R2, R3, R5 |
| **Regional pause** | Committing a change holds the mailboxes of only the nodes it touches, lets their current activation finish, appends the record, and releases them. | R4 |
| **Scheduler** | A mailbox per node. One activation at a time per node, up to its capacity; many nodes at once on a pool of workers. | R11 |
| **Activation** | The unit of work: one message in; state writes, messages, effect requests and change requests out; committed to the log as one record. | R7, R9, R12 |
| **Effects** | A model call or tool call is requested in one record and its result arrives later as a message. The node is free in between. Each effect has a replay rule: reuse the recorded result, run it again, or stub it. | R7, R8, R11, R12 |
| **Fork** | Branches the log at any sequence number, with a changeset applied, sharing everything before that point. The branch runs onward on its own. | R8 |
| **Causality** | Every message carries the task it belongs to and the activation that produced it. Splitting a task and joining results are recorded. | R9, R15 |
| **Gates** | Approval and judging are nodes with a capacity and a queue, so waiting time and backlog are measured, not inferred. | R13 |
| **Budgets** | Tokens, time and context are counted per node and per group in the log, with limits that refuse work when reached. | R14 |
| **Scoreboard and views** | Judge nodes write outcome records. Views are rebuilt from the log: current structure, version history, where each task is, queue depth per gate. | R10, R15 |

Two parts were narrowed by decisions on 19 November, recorded in README.md under "How the kernel behaves", and built. Budgets: spend is metered but not capped, and the enforced limits are a count of nodes a holder may create and a cap on work per run, so R14 is met only as measurement. Edges: their number is not limited; an edge lists the message types it carries, and each of its ends needs either the requester's authority or its own consent, which its contract declares per type. Validation: an emitted type with no recipient is a warning, not a refusal; a required input with no source is still refused.

Validation has something to check here because edges and contracts carry meaning. A change is rejected if a message type some node emits would have no legal recipient, if a required input would have no source, or if it breaks a stated policy such as "nothing ships without passing a review gate".

## What you'd probably want on top

A small library of ready-made adapters, a model adapter first, shipped beside the runtime and not inside it. That's the same layering we talked about for the org chart on the 13th: general core, opinionated library above it. It would also be the natural home for token counting, since the model adapter is the thing that knows how many tokens a call used.

## Three walkthroughs

One invented example per gap, to show the parts working together. The numbers in them are illustrations, not measurements.

### A structural change: putting a reviewer between a builder and shipping

1. A changeset is submitted: add a `reviewer` gate with capacity 2 (in the first slice, an ordinary node; gates and capacity come later), add edges builder to reviewer and reviewer to shipper, remove the edge builder to shipper.
2. The door plans it against the current version. The validator confirms the reviewer accepts what the builder emits, and that no policy is broken.
3. The mailboxes of the builder and the shipper are held. The builder's current activation finishes.
4. One record is appended: the new version, with its inverse. The mailboxes are released.
5. Nothing ran when the reviewer was added. Its first activation happens when the first draft reaches it.
6. Taking it back later means submitting the inverse, which makes a further version. Anything waiting in the reviewer's mailbox at that moment is dead-lettered with a record, so it is visible and can be re-sent.

### A comparison: does the reviewer help?

1. Take a recorded run of some tasks under the version without a reviewer, already scored by the judge.
2. Fork the log at the point those tasks entered, with the reviewer changeset applied.
3. On the branch, outside inputs are replayed from the record. An effect whose request is identical to a recorded one reuses that result; any other runs fresh.
4. The judge scores the branch, and spend is recorded.
5. Compare the two on score, tokens, time, and waiting time at the gate. Model output varies, so the branch is run several times and the spread is reported with the difference.

### A swarm run: three hundred scenes

1. A lead node receives the job and splits it into three hundred tasks for a `builder` role with capacity 40. The split is a record.
2. Forty tasks run at once. Each requests a model call and yields; the results come back as messages.
3. Finished scenes go to a `judge` gate with capacity 3, and its queue depth is visible as it grows.
4. The view of where each task is shows a pile waiting at the judge, and two builders holding tasks with near-identical descriptions.
5. The lead submits a changeset raising the judge's capacity. That is a new version, and throughput before and after can be compared.
6. The process crashes overnight. On restart the state is rebuilt from the log and finished effects are not run again.

## What it costs

The target is large, and six parts of it are harder or weaker in practice than they sound.

| Hard part | Why |
| --- | --- |
| A rerun is never exact | Models give different output each time, so a comparison is a statistical claim that needs repeated runs. In [Chen et al.](https://arxiv.org/abs/2603.06859), reliability of replay-based credit fell from 0.64 on a two-agent chain to 0.01 on a ten-agent chain. |
| The outside world is not in the log | A fork cannot un-send an email or restore a file another system changed. Effects that touch the world must be marked as not replayable and stubbed on a branch. The same paper says its guarantee is void for hidden state. |
| Durability costs speed | Every activation is a log write. That is negligible beside a model call that takes seconds, and heavy for anything that reacts thousands of times a second. |
| The log grows without limit | Long runs need snapshots and a rule for trimming what is behind them, without losing the ability to fork from old points. |
| Nodes that change structure need policy | If any node can submit a changeset, something must stop runaway growth and decide what needs approval. |
| It is several systems in one | A durable execution engine, a concurrent scheduler, a typed graph with validation, and log forking are each a substantial project. |

What this design gives up, compared with a runtime where nodes re-run their code to react:

- **Start-up behaviour.** A node cannot do something merely because it was added. A timer or a start signal has to be a message from a source node.
- **Instant in-memory reactivity.** Values that recompute the moment an input changes do not fit a model where every step is a logged activation. That style would live inside one node, or in a separate library.
- **A global round.** There is no moment when the whole system has settled. Order is guaranteed per node only.
- **State you do not have to think about.** All state is explicit and logged; none of it is rebuilt by re-running a node's code.

The second item matters for the project's own history. Instant recompute was the part of GraphReact that fit PCBPnR best.

## Prior art

Most parts of this target exist somewhere; the open question is whether anything combines them around a versioned structure. This list is from memory and from reading on 17 November, not checked since, so treat it as approximate.

| Existing work | Which part it already does | What I believe it lacks |
| --- | --- | --- |
| Durable execution engines (Temporal, Restate, DBOS) | The log, effects with recorded results, crash recovery | Structure as an object; forking under a changed structure |
| LangGraph | Graphs of agents, checkpoints, resuming or branching from a checkpoint, runtime fan-out | A versioned structure that changes and persists; gates and capacity as structure |
| Shepherd | Forking and reverting a run together with its files | Topology as a first-class object, on what was read on 17 November |
| Erlang/OTP and virtual-actor systems (Orleans, Dapr) | Mailboxes, concurrency, supervision, dynamic children | A log that is the state; typed edges; comparison |
| Chen et al., "The Trace Is the State" | Rerunning from a recorded point with one message changed | Changing structure instead of a message; long-running systems |

Each row still needs a real check, because one of them may already cover most of this.

## Appendix: changeset operations and the change record

Carried over from an earlier, provisional design that kept the current foundations. Treat it as a starting sketch, not a specification.

| Operation | Carries | Inverse, captured at apply time |
| --- | --- | --- |
| Add node | id, component, props, parent, body source | Remove node |
| Remove node | id | Add node with the captured definition, props and edges |
| Add edge | source, target, kind, attributes | Remove edge |
| Remove edge | source, target | Add edge with the captured kind and attributes |
| Change edge attributes | source, target, new attributes | The same with the old attributes |
| Replace node code | id, new body | The same with the old body |
| Change node props | id, new props | The same with the old props |

Operations apply in one fixed order whatever order they were listed in: remove edges; remove nodes, children before parents; replace code and props; add nodes, parents before children; add edges.

A plan is the result of checking a changeset against the current version without touching anything: base version, target digest, operations in apply order, anything a cascade added, and validation errors. A plan with errors cannot be applied, and a plan made against a version that has since changed is rejected.

The change record holds: the new version number; the digests before and after; the changeset in apply order; its inverse; author and reason; the version it reverts, if any; the ids of messages it dead-letters; and a timestamp. Because every log record has a sequence number, an activation between two change records ran under the earlier one's version, so activation records need no extra field for it. This holds because the door waits for the nodes a change touches to finish their current activation before it appends the record; an activation on an untouched node that straddles the record is unaffected by the change.

A version is a number plus a digest. The number counts up by one per change and never repeats, so going from A to B and back to A gives versions 1, 2 and 3, where 1 and 3 share a digest.
