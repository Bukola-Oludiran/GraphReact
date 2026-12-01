# Lab design notes

A lab for running experiments with real models, on top of the kernel. Begun on 1 December 2026 from the design Bukola gave that day. This file is the record: the design as given, how it sits on the kernel, where it contradicts the kernel or itself, what it does not state, what is built, and the limits.

Nothing of the lab goes into `graphreact-kernel`. The same is taken to hold for `graphreact-persistence`, which holds the kernel's store, its records and the adapter trait. If the kernel lacks something the lab needs, it is listed here and the build stops: a change to the kernel is a separate decision.

## Where things stand

| Question | Answer | Source |
| --- | --- | --- |
| Branch | `lab/slice-1`, off `kernel/slice-7` at 6218af7 | Bukola, 1 Dec |
| Crate | `graphreact-lab`, new. Not yet created | Bukola, 1 Dec |
| What is built | See "What is built" | |
| Rulings | The 24 points were ruled on by Bukola on 1 December: 18 as proposed, 4 changed, and 9, 14, 17, 18 and 22 added to. See "Rulings" | Bukola, 1 Dec |
| What is waited for | Rulings on what was read into those rulings and settled while building, listed under "Read into the rulings, not ruled on" | |
| Real models | Six priced, none downloaded. Runs with a real model are experiments and start only on Bukola's word | Bukola, 1 Dec |

## This machine

Read on 1 December 2026.

- **Processor and memory.** Apple M2: eight cores, four fast and four slow, and ten graphics cores. 24 GiB of memory, shared between the processor and the graphics cores, so a model's weights and everything else come out of the same 24.
- **Disk.** 30 GiB free of 926. This is the tight limit: weights, container images and experiment stores all come out of it.
- **Model runtimes.** Ollama 0.40.16 is installed and its server answers on port 11434. It holds no models. Not installed: the llama.cpp server, LM Studio, MLX-LM, vLLM. PyTorch is in one project's Python environment, which is not a runtime that serves a model.
- **Container runtime.** Docker Desktop, engine 29.1.3, running. Its Linux machine has eight processors and 7.65 GiB of memory, with cgroup v2, so memory limits on a container are enforced. Not installed: Podman, Colima, OrbStack, Apple's `container`.
- **Weights on disk.** None, in Ollama's store or in the Hugging Face cache.
- **Images on disk.** None with Python or Node in it. The judge and the Pi node each need one.
- **Other tools.** Node 26.3.0 and npm 11.16.0 on the host. Rust 1.93.0.

## The design, as given

### Build order

1. **Stub model server**, for tests only. An OpenAI-compatible chat endpoint whose answers are a fixed function of the request, and which can be told to return errors, garbage, or nothing.
2. **Model adapter** for OpenAI-compatible chat endpoints.
   - The request carries the model's exact identity, the seed and every sampling setting, so identical requests are reused on a branch.
   - It reports prompt tokens, completion tokens and wall time as counters.
   - A 4xx is a final failure. A 5xx or a dropped connection is not.
   - It declares a default deadline. It is safe to repeat and safe on a branch.
   - One limit on calls in flight across all nodes, set by the host.
3. **Seeds.** A handler never chooses one. The seed is derived from the message id and a repeat offset the host sets per store.
4. **Agent components**, one model call per activation: the solver first. Each prompt is a component version. An answer that cannot be parsed is an ordinary typed outcome, "unusable", and never a failed handler.
5. **Tasks and the code judge.** A task is a prompt plus a checker, loaded from files. The judge runs the checker in a container with no network and with time and memory limits, and scores with named measures. It is a host judge. With no container runtime the build stops: model-written code is not run on this machine directly.
6. **Runner.** It sets up a store and a structure, sends tasks as outside messages, waits, scores, and writes one results file plus a manifest: code version, model identities, seeds, settings. Rerunning skips tasks already finished. Two experiments to start with:
   - **Experiment 0.** Each model alone on each task set, giving the rate of usable answers, the success rate, tokens and time.
   - **Experiment 1.** One structure repeated with different offsets, and once with the same offset twice.
7. **Pi node.** Pi is vendored from source at a pinned commit under `vendor/pi`, with its licence, and built from there. The adapter runs it as a subprocess in print mode with JSON output and no saved session, inside a container with the workspace always mounted at the same path. A small extension reads the seed from an environment variable and adds it to each request with the `before_provider_request` hook. Usage events become counters. The event stream is saved as an artifact. The deadline kills the process.

### Acceptance tests

All against the stub server.

1. A solver node answers a task; tokens are on the meter; the request shows model identity, seed and settings.
2. The same offset twice gives identical records. A different offset gives a different seed.
3. Twenty unusable answers in a row leave the node unsuspended.
4. A 400 is never retried. A 500 is retried as the request asks. A call that never returns times out at its deadline.
5. The limit on calls in flight holds across several nodes.
6. A recorded run replayed on a branch makes no call to the server.
7. The judge scores a passing and a failing answer, kills an endless loop at its limit, and the checker cannot reach the network.
8. Experiment 0 over two stub models and a small task set writes results and a manifest, and a rerun reproduces them.
9. A kill part-way through an experiment, then a rerun, finishes without redoing completed tasks.
10. A Pi node runs against the stub; the stub sees the seed in the request; usage is counted; the event stream is saved; the deadline kills it; file changes stay in the container; on a branch, reuse means Pi is not started.

### Rules

- Tests never need a real model. Real-model runs are experiments, started only when Bukola says.
- No model weights are downloaded without asking first, with the list and the sizes.
- Anything unstated is settled the narrowest way and listed for a ruling.
- Each new check is broken once to confirm that its test fails.
- Small commits.
- This file is kept current and ends with an honest list of limits.

## How the lab sits on the kernel

Each thing the design names is one the kernel already has. This is the reading the points below rest on.

| The lab's word | The kernel's |
| --- | --- |
| A task sent in | A message from outside. It starts one run, and the run id is how a task is followed |
| A model call | An effect. The handler asks with `ctx.effect_with`; the result comes back as a message in a later activation |
| The model adapter | A `DurableEffectAdapter`, registered under a name |
| "The request" | The effect's input, as recorded in the activation's commit. Reuse on a branch goes by it: the same run, node, adapter, operation and input |
| Tokens and wall time | Named counters in the adapter's `EffectReport`. The kernel stores them in `EffectCompleted` and sums them on the meter, by node and by run |
| A final failure | `EffectReport::err_final` |
| A default deadline | `default_deadline` on the adapter |
| Safe to repeat | `ReplayPolicy::Idempotent`. Only such an effect is tried again, and it is called again after a crash |
| Safe on a branch | `safe_on_branch`. A call on a branch that is not reused is then made for real |
| A prompt | A version of a component. The version is in the structure and its digest |
| "Unusable" | A message type the solver emits. The handler returns `Ok`, so nothing counts toward suspension |
| The judge | The host, scoring with `Kernel::score` under a label. A host's score is a `ScoreRecorded` record |
| A repeat | A branch: "five repeats are five branches from one parent with one changeset and one label" |
| The Pi node | A Rust component whose handler asks for one effect. Pi runs behind the adapter. It is not a node's body, and it is handed nothing of the kernel |

A `ChangeDoor` is host authority and is never among the things offered to a model. The Pi adapter gives Pi a workspace and a model endpoint and nothing else.

## Rulings

Bukola ruled on the 24 points below on 1 December 2026, by number.

- **Agreed as proposed:** 1, 2, 3, 5, 6, 7, 8, 10, 11, 12, 13, 15, 16, 19, 20, 21, 23, 24.
- **4, changed.** The adapter declares a long deadline to the kernel, to cover queueing, and itself enforces the limit on each call from the moment the request is sent. A call must never time out while waiting for a place. `queued_ms` is still reported. Five minutes for a call, twenty for Pi.
- **9, agreed, and** the result of a Pi call carries its final message and the files it changed.
- **14, agreed, and** the manifest records the runtime and its version.
- **17, agreed, and** each unusable answer records why: no block, several blocks, or cut off.
- **18, agreed, and** a checker may also print named measures.
- **22, agreed;** install from the lock file only, and record the image's digest in the manifest.

So every point below stands as its proposal says, except where one of those six lines changes or adds to it. Where point 4's proposal says the wait counts toward the deadline, the ruling replaces it. Where point 22 speaks of a second artifact for what Pi changed, ruling 9 replaces it: the changed files are in the result.

## The 24 points, as they were put

Each point says what was found and what was proposed. Points 1 to 7 are where the design contradicts the kernel, 8 to 12 where it contradicts itself, and 13 to 24 what it does not state, with the narrowest way to settle each.

### Against the kernel

**1. A seed made from a message id cannot repeat from one store to the next.**
The kernel gives a message from outside a fresh id at every send: `Kernel::send` makes one from the time and from chance and takes none from the host. Every id below it is derived from it. So two stores that were sent the same tasks hold different ids, and seeds made from those ids differ whatever the offset. Ids agree only where one store replays another, because a replay sends the recorded messages again under their recorded ids. This bears on test 2, on experiment 1 and on test 8.

*Proposal.* The seed is made as designed, from the id of the message the handler is given. A repeat is a branch of the experiment's first store, which is what the kernel already says a repeat is. Each branch is a store, with an offset of its own. Test 2 is then a store and branches of it. An experiment run again from nothing gets new ids and new seeds, and does not reproduce the last one. Test 8 is read as point 11 has it.

*The other way* is a change to the kernel: let the host give an outside message its id. It is not proposed here.

**2. No store holds a value of the host's that a handler can read.**
The offset has to reach the handler, because the seed has to be in the request the handler makes: that is what makes identical requests reused. A node's props are in the structure and its digest, and changing them is not an operation. A node's state is written only by its own activations.

*Proposal.* The host gives the offset to the lab's components when it builds them for a store, and gives the same one every time it opens that store. A handler asks the lab for its seed and has no way to supply one. The offset is written into every request beside the seed, and into a file beside the store, and the runner refuses to open a store under an offset other than the one that file names. The structure and its digest are then the same for every repeat, as "one structure repeated" needs.

*What it costs.* The kernel's rule is that a handler depends only on its state and its message. This adds one more thing, fixed for the life of the store, which the digest does not cover.

**3. Wall time in a counter makes two calls that are the same differ.**
Counters are stored in `EffectCompleted`. A replay compares that record whole, setting aside only clock stamps and how the call was settled. Wall time is not a function of the request. So two stores that each made the same call never hold identical records, and the kernel's reproduction check names the first call made afresh as a difference though the answer is the same.

*Proposal.* Wall time is a counter, `wall_ms`, as asked: that is how it reaches the meter. "Identical records", in the lab's tests and in experiment 1, means identical by the kernel's rule with one thing more set aside: counters whose names end in `_ms`. The kernel's own check is left as it is and will report a difference at such a call. A reused call carries its recorded counters, so a replay that reuses everything still reproduces exactly.

**4. A call waiting for a place is already on the kernel's clock.**
The kernel counts an effect's deadline from its dispatch, and dispatches when the handler has asked. A call held in the adapter by the limit on calls in flight is being timed. One that waits longer than its deadline is timed out without having been sent, and tried again if the request allows.

*Proposal.* The wait counts, and the default deadline is declared with that in mind. A call timed out while waiting is never sent. The time spent waiting is a counter of its own, `queued_ms`, so `wall_ms` is the call alone.

*The other way* is a change to the kernel: a deadline counted from when the adapter says the call began.

**5. "A 4xx is a final failure", and the kernel's meaning of final.**
The kernel's word is that a failure is final when making the call again would fail the same way. 408, 425 and 429 are 4xx codes that say to try again later, and a runtime that is loading or busy may send one.

*Proposal.* 408, 425 and 429 are not final. Every other 4xx is.

**6. A lone solver's outcome has nowhere to go.**
In the kernel a message emitted with no recipient is blocked. The handler gets an error, and the commit records that an emit was blocked, without its payload. So "each model alone" cannot be one node if the answer is to be an ordinary typed outcome that the judge can read.

*Proposal.* Every lab structure ends in a collector: a node that accepts the outcome types and does nothing with them. The host reads outcomes from the log, as the collector's inputs. The structure for experiment 0 is a solver and a collector. That is one more step for each task.

**7. An adapter has no way to put an artifact in the store.**
The store has a place for artifacts, and the kernel does not hand it to an adapter: `execute` is given an effect's id, an operation and an input. Apart from that, Pi's event stream holds times and a session id Pi makes up, so an artifact named in the effect's result by its content would make every run's record differ.

*Proposal.* The lab keeps a directory of artifacts beside each store. An artifact is filed under the effect's id, and the effect's result does not mention it: whoever wants it finds it by the id. A branch or a migration does not carry that directory, and the limits say so.

### Against itself

**8. The same offset twice is asked for in two ways that cannot be one.**
Test 6 wants a replay on a branch to make no call. Experiment 1 wants "once with the same offset twice", which is read here as asking whether a model gives the same answer to the same request. On a branch an identical request is reused, so a branch at its parent's offset makes no call and matches by construction. The kernel's comparison warns of exactly that.

*Proposal.* Both, as two things. A branch at the parent's offset with reuse on is test 6 and the first half of test 2. Experiment 1's repeat at the same offset is a branch at the parent's offset with reuse off: every call is made again, with an identical request. Against the stub it gives the same records but for point 3. Against a real model it measures what the runtime's seed is worth.

**9. Pi's workspace is "always mounted at the same path", and its "file changes stay in the container".**
A directory of the host mounted into a container is changed on the host when Pi writes to it.

*Proposal.* The task's files are mounted read-only at another path and copied to `/workspace` inside the container as it starts. `/workspace` is always that path, belongs to the container, and goes when the container goes. The fixed path is what keeps Pi's requests the same from run to run, since Pi puts its working directory in its prompt.

**10. Pi runs in a container but has to reach the model server.**
The judge's container has no network. For Pi's the design says nothing, and Pi has a shell and is driven by a model. A container that can reach the host can reach more than the chat endpoint: on Ollama's port it could delete a model or pull one.

*Proposal.* Pi's container can reach one address: a forwarder the adapter runs, which passes chat-completion requests to the model endpoint and passes nothing else. It reaches no other address, on the internet or on this machine. If Docker Desktop cannot be made to hold that, the build of step 7 stops and says so. Pi is not given an open network in its place.

**11. "Rerunning skips tasks already finished", and "a rerun reproduces them".**
By point 1 an experiment run again from nothing cannot reproduce the last.

*Proposal.* The stores are the record of progress and of results. The results file and the manifest are worked out from the stores and the experiment's settings, and hold nothing read off the clock as they are written. A rerun of a finished experiment sends nothing, calls nothing, and writes the same two files byte for byte. That is what test 8 checks. Which task a run is for is in its outside message, so after a kill a rerun finds its place from the log.

**12. "Each prompt is a component version", and a version is a name its author gives.**
The kernel takes a version as declared. A prompt that is edited under the same version is then other code under the same digest, and a digest is meant to say exactly which code every node runs.

*Proposal.* The lab makes the version: the author's label, and a short hash of the prompt's text. An edited prompt cannot keep its version.

### Unstated

**13. How a seed is made.** `1 + ((h + offset) mod (2^31 - 1))`, where `h` is the first eight bytes of the SHA-256 of the message id. Seeds run from 1 to 2^31 - 1: nought and the all-ones value are read by some runtimes as "choose one". Two offsets less than 2^31 - 1 apart always give two seeds for one message. Every attempt at one call has the same seed, and so has every request of one Pi run.

**14. What a model's exact identity is, and what a request carries.** The request names the model by an identity the host declares: the name the endpoint knows it by, and a digest of its weights where the runtime gives one, as Ollama does. The endpoint's address is not in the request. The host maps identity to address when it builds the adapter, so a recorded answer is reused though the server has moved, and is not reused once the weights under a name have changed. Where the runtime can be asked, the runner checks the digest before an experiment. The request carries every setting an OpenAI-compatible request can: temperature, top-p, the token limit, the seed, the stop strings and the two penalties, each sent every time and none left to the server.

**15. The wire.** Plain `http` only: no TLS and no keys, which is enough for a runtime on this machine. Built on `hyper`, which the workspace already has. A 200 whose body is not a chat completion is a failed attempt and not a final one, like a dropped connection.

**16. Deadlines and the limit.** The model adapter declares five minutes and the Pi adapter twenty, each to be set by the host. Both are guesses. The limit on calls in flight is one number for a kernel, one unless the host says otherwise. It is counted over model calls and Pi runs together, and a Pi run holds one place for as long as it runs.

**17. The solver.** The model's identity, the sampling settings and how often a call is tried are the node's props, so the digest says which model a structure ran. The solver has three outcomes, each a message type: `answer`, `unusable`, and `no_answer` for a call that failed for good. An answer is usable if the reply ended of its own accord and holds exactly one fenced block that is not empty. Only the solver is built in this slice.

**18. Tasks and the judge.** A task is a directory: the prompt, the checker's files, and a small file with the command and the limits. A set of tasks names its image, pinned by digest. Python only, to begin with. The checker passes by leaving with status nought. The judge always gives `usable`, `passed`, `timed_out` and `out_of_memory`, and the checker may add named numbers of its own. Limits unless the task says: ten seconds, 256 MB, one processor, 64 processes; no network, a read-only file system, no privileges, not root. The judge never pulls an image: one that is missing is an error that names it. An unusable answer and a call that failed are scored without running the checker. One score for each run, under a label that carries the judge's version.

**19. What "finished" means.** A task is finished when its run has ended and the judge's score for it is in the store, whatever the outcome, a call that failed included. A rerun does not try it again.

**20. The runner.** Experiment 0 is one store for each model, holding every task set. Tasks are sent as fast as the nodes take them: the kernel refuses the host at a full node, and the runner asks again. A node has one seat unless the experiment says otherwise. The results file and the manifest are JSON with their keys in order. The code version is the commit, and whether the sources of the lab, the kernel and the store differ from it.

**21. The stub, and tests that need Docker.** The stub is a module of the lab crate behind a cargo feature that is off by default, as the kernel's test clock is. Its answer is a function the test supplies, of the request alone. Faults are told to it through a handle: a status, a body that is not a chat completion, a connection dropped, or no answer at all, for the next so many requests that match. It keeps every request it was sent, and the most it had in hand at once. The tests of the judge and of Pi need Docker running and their images present, and fail without them. They do not skip.

**22. Pi.** Pi is `earendil-works/pi`, MIT; its head on 1 December was 8dfd53c. The commit to pin, and whether to vendor the whole tree or only the eleven packages the agent is built from, wait on the size, which will be reported before anything is committed. Its npm dependencies are fetched from its lock file when the image is built, and are not vendored. It is built inside the image, on Node 22.19 or later. It runs with `--mode json --no-session --offline`, no extension but the lab's, and its default tools. The adapter is safe to repeat and safe on a branch, because nothing Pi does leaves the container. The container has limits on memory, processors and processes, and stops itself at the adapter's own deadline, because an adapter is never told an effect's deadline and a container outlives the process that started it. What Pi changed in the workspace is saved as a second artifact, since nothing else of its work but its last message outlives the run.

**23. `graphreact-persistence`.** Treated as the kernel is: nothing goes into it.

**24. A cancel does not say which attempt it is for.** Every attempt at an effect has the same id, and the kernel's cancel after a time-out can arrive when the next attempt has begun. The adapter keeps one call for each effect id. A new attempt under an id that still has a call out ends the old call itself, and the cancel that then arrives for the old one is not applied to the new.

## What the kernel lacks

Nothing here stops the build if the proposals above stand. Each is something the lab does without.

| The kernel has no | The lab does without it by | Point |
| --- | --- | --- |
| Way for the host to give an outside message its id | Making repeats branches, where ids are the recorded ones | 1 |
| Value of the host's, kept with a store, that a handler can read | Giving the offset to the components, and checking it against a file beside the store | 2 |
| Deadline counted from when a call begins, or word to the adapter of the deadline | Declaring a long deadline to the kernel and keeping the limit on each call in the adapter, counted from when the request is sent | 4, 22 |
| Word to the adapter of which attempt is being cancelled | One call for each effect id | 24 |
| Way for an adapter to file an artifact in the store | A directory beside the store | 7 |
| Wait for room for the host | Asking again. This was put out of scope for the kernel | 20 |
| Operation that changes a node's props | Nothing in this slice needs one. Changing a node's model on a branch is a remove and an add | |

Under the other way of point 1 the kernel would have to change, and the build would stop there.

## Downloads

Priced on 1 December from what the registries say of each file, with nothing pulled or fetched. Sizes are what goes over the wire. `df` showed 57 GiB free on the day.

### Models

Priced, not pulled. None is to be pulled without asking.

| Model | Tag to pull | Size | Licence |
| --- | --- | --- | --- |
| Qwen3.5 0.8B | `qwen3.5:0.8b-q8_0` | 1,019,201,423 B (1.02 GB) | Apache-2.0 |
| Qwen3.5 2B | `qwen3.5:2b-q4_K_M` | 1,945,781,358 B (1.95 GB) | Apache-2.0 |
| Qwen3.5 4B | `qwen3.5:4b-q4_K_M` | 3,324,173,934 B (3.32 GB) | Apache-2.0 |
| SmolLM3-3B | `hf.co/ggml-org/SmolLM3-3B-GGUF:Q4_K_M` | 1,915,305,312 B (1.92 GB) | Apache-2.0 |
| Phi-4-mini | `phi4-mini:3.8b-q4_K_M` | 2,491,876,774 B (2.49 GB) | MIT |
| Gemma 4 E4B | `gemma4:e4b-it-q4_K_M` | 6,583,656,505 B (6.58 GB) | Apache-2.0 |
| All six | | 17,279,995,306 B (17.28 GB) | |

- **Ollama has five of the six.** SmolLM3 is not in its library. Ollama can pull it from Hugging Face by the name above; the same file is 3.28 GB at eight bits.
- **The plain tags do not name one build.** `qwen3.5:0.8b` served 1.32 GB with a draft model beside the weights, `qwen3.5:2b` served the eight-bit build at 2.68 GB, and the site lists each plain tag under an id of its own. So the table names a quantisation for each, which is also what an exact identity needs. At the plain tags the six came to 18.32 GB.
- **There is no four-bit build of Qwen3.5 0.8B** in Ollama's library: eight bits is the smallest.
- **Qwen3.5 and Gemma 4 take pictures too.** Each build carries a part for that which the lab does not use: 207 MB, 671 MB, 676 MB and 992 MB of the sizes above.
- The licences are as each model's page on Hugging Face gives them.

### Task sets

Priced, not fetched.

| Set | File | Size | Licence |
| --- | --- | --- | --- |
| HumanEval | `data/HumanEval.jsonl.gz` in `openai/human-eval` | 44,877 B | MIT |
| MBPP | `mbpp/mbpp.jsonl` in `google-research/google-research` | 563,743 B | CC BY 4.0 by its dataset card. The copy on GitHub sits in a repository under Apache-2.0 and states no licence of its own |
| MBPP, the hand-checked part | `mbpp/sanitized-mbpp.json`, same place | 255,053 B | as MBPP |

Neither is in the lab's task format. Each would need its problems turned into a prompt and a checker.

### For the build

| What | Size | Used by |
| --- | --- | --- |
| `python:3.12-alpine`, linux/arm64 | 18,527,232 B (18.5 MB) | The judge |
| `node:22-bookworm-slim`, linux/arm64 | 79,905,451 B (79.9 MB) | Pi's image |
| Pi's dependencies, from its lock file | At most 197 MB. The lock file names 434 packages, 981 MB over every platform, most of it tools for other machines | Pi's image |
| Pi's source at v1.7.0, commit fb0fe82 | 61.8 MB for the whole tree of 5,244 files. 40.6 MB for the eleven packages the agent is built from, with the root files and the build scripts | `vendor/pi` |

On disk an image takes about three times what it took over the wire, and building Pi leaves its dependencies in Docker's build cache: about 1 GB while it is built.

### Total

| | Over the wire |
| --- | --- |
| The build: two images, Pi's dependencies, Pi's source | about 357 MB |
| The two task sets | 0.9 MB |
| The six models | 17.28 GB |
| Everything | about 17.64 GB |

## Limits

Nothing is built, so these are limits of the design as it would be built under the proposals.

- An experiment run again from nothing has other ids and other seeds. Only a branch repeats a seed.
- The offset is not in the structure or its digest. A store opened by hand, without the runner, under the wrong offset would mix seeds, and nothing in the store would say so.
- The kernel's reproduction check reports a difference at the first call a replay makes afresh, because of the time counters. The lab's own comparison sets them aside.
- A call waiting for a place can time out without being sent.
- What a server sets for itself is outside the request: in Ollama the context length, top-k and the repeat penalty. The digest of the weights covers them only where the runtime puts them under it.
- The lab's artifacts are beside the store, not in it. A branch, a migration and an archive do not carry them.
- A checker that runs the answer inside its own process can be made to leave with status nought by the answer. A checker must run the answer as a process of its own and judge what it prints.
- The judge runs again for every store. A score is not reused on a branch.
- Plain `http` only.
- Docker Desktop is the only container runtime this has been read against.
