# Lab design notes

> These notes describe the original research branches. See [the integration guide](../research-integration.md) for the current workspace, storage paths and verification commands.

A lab for running experiments with real models, on top of the kernel. Begun on 1 December 2026 from the design Bukola gave that day, and taken further on 2 December by a second design, slice 2, which has a section of its own. On 4 December the coding experiments were closed and a new line of work was opened, a swarm of Needles, whose first step is built. On 6 December its tasks were read again by ruling, the word was given to run B and F, and both were run that day: Needle 3 on the 961 rows of Mobile Actions, and on the lab's own 300 tasks under seven lists of tools. Later that day points 231 to 273 were accepted, B was run again with each tool's properties in the alphabet's order, and the direction changed: Step 2 of the swarm is held, and the next work is credit assignment on recorded data. For it fourteen structures were run on run C's recorded answers, with no model called. Then points 274 to 304 were accepted and the Mobile Actions line was closed. With nothing run, the credit was worked out again under every order of the families, with two figures more, and a team of Needles was designed for credit: a router and six specialists. On 7 December points 305 to 346 were accepted with rulings. The 29 gate checks that no record held were made, the team was built, and its three runs were made: the team passes 104 of the 300 tasks, where one Needle that is shown all 60 tools passes 169. That evening points 347 to 399 were accepted with two rulings, both of which are built, and two teams that were not run were worked out from the records with no model asked: a team whose router is one Needle with all 60 passes 190, and the real router with perfect specialists passes 128. This file is the record: the design as given, how it sits on the kernel, where it contradicts the kernel or itself, what it does not state, what is built, and the limits.

Nothing of the lab goes into `graphreact-kernel`. The same is taken to hold for `graphreact-persistence`, which holds the kernel's store, its records and the adapter trait. If the kernel lacks something the lab needs, it is listed here and the build stops: a change to the kernel is a separate decision.

## Where things stand

| Question | Answer | Source |
| --- | --- | --- |
| Branch | `lab/needles-1`, off `lab/slice-2` at 0c9fc70, which is off `lab/slice-1` at 266daf5, which is off `kernel/slice-7` at 6218af7. None is pushed | Bukola, 1, 2 and 4 Dec |
| Crate | `graphreact-lab`, with Pi's source under `vendor/pi` | Bukola, 1 Dec |
| What is built | All seven steps and the ten acceptance tests, every ruling since, the two task sets and the same two under EvalPlus's stricter tests, stages 1 and 2 of experiment 0, and judging a store's answers again under another set's checkers. And slice 2: a reviewer, a selector and a gate, four structures with a model named for each node, a solver with more room, nodes added to a recorded store by replay, one plan under several offsets, an analysis that sets two arms against each other, and the adapter reading a streamed reply. Its five acceptance tests pass. And for the rulings on slice 2: a reviewer in two versions, a review that cannot be read falling back to the draft, a selector that reasons and whose order turns by task, plan-then-code and thinking as two kinds of room, the gate reading claims in prose, a plan that names its tasks, the plans of runs A and B with the comparisons they are read from, and a comparison's count of the tasks on which two makings of one structure agree. And for the rulings of 4 December: taking out the tests a model appended, a looser reading of a review and of a selector's choice, judging again with the answers taken another way, the selecting gate, recorded answers handed in to a structure of three solvers, the ceiling as an arm of a comparison, a rule that reads a selector's choice given in words, and recorded answers handed in without their appended tests. And for step 1 of the swarm of Needles: an adapter that asks Needle 3 in a container with no network, a simulated world of sixty tools, a judge of the state the world ends in, 300 tasks of level 1 with seven lists of tools each, the 961 evaluation rows of Mobile Actions as tasks with a rule to compare a reply by, a runner for experiments of calls, the plans of B and F, and a chat request that can carry tools. And for the rulings of 6 December: a second accepted call for three indirect tasks, every task judged both ways, three requests that a chain of tools would serve taken out and kept aside, a wrong argument split by its kind, the two comparisons that matter named in the comparison's plan, and a request by hand held off a set's own rows. And after the runs of B and F: three tests that hold what the runs left to their plans. And for the rulings that followed the runs: a second arm of Mobile Actions' rows with each tool's properties in the alphabet's order, a recorded store that can be left out of a structure, a node that takes the first answer, and `grx-lab credit`, which works out from the results of structures what is owed to each node. And for the ruling on that credit: the same command replays each structure under every order of its families from the checks and verdicts on record, gives the difference between two families' Shapley values with an interval, and makes a second fit. And for the rulings of 7 December: a store of checks that is read beside the others, every figure under every order as one number, each order set against its first family alone, and a team of Needles: a dispatcher that reads the router's reply and hands the task to one specialist, a runner that takes a recorded reply in place of a call where the request is the same to the byte and keeps no more tasks open than its plan says, and `grx-lab team-credit`, which works out the router's score, the structures, the games and the blame table from results files. And for the rulings of the evening of 7 December: the two other runners refuse a store in which a task's run ended otherwise than well, a team's plan states the queue of its nodes that ask a model, and `grx-lab team-credit` works out two teams that were not run and what each structure costs in calls and in time. See "What is built", "Experiment 0", "After stage 1", "After stage 1 again", "After stage 2", "Slice 2", "After slice 2", "After run B", "The last ruling of 4 December", "A swarm of Needles, step 1", "A swarm of Needles, before the runs", "A swarm of Needles: runs B and F", "After runs B and F", "After the report on credit", "After the design" and "After the team's report" | |
| Rulings | Bukola ruled on 1 December on the 24 points before the build, the 22 settled while building, the 16 read into those rulings, and the four things proposed after stage 1; and on 2 December on the 18 settled after that, the context, the place for stores, and stage 2; and again that day, after stage 2, on the 13 settled before it, the harder sets, and judging again. And a third time that day: the 17 settled after stage 2 accepted, set 2 held, the eight answers that ran past sixty seconds to be checked again, and slice 2 asked for. And a fourth time that day, on slice 2 as built: the 55 points accepted but for those the rulings change, the prompts ruled on, and two real runs asked for, A and then B. And on 3 December: the judge counts as left behind only a container Docker will show. And on 3 December after run A: the eight drafts to be traced by two solo runs from scratch, no run to start under another version of the server than its plan names, the two solo runs to be the solo baseline if they agree, reviewer A's words kept and reviewer B's accepted with one change, points 56 to 78 accepted, and run B to be made by replay on the solo baseline. And again that day, after the two solo runs: SmolLM3-3B and Phi-4-mini to be run solo again, and their replay arms to rest on those runs. And three times on 4 December. On run B: points 79 to 94 accepted, reviewer B's replies to be read again by a looser rule, every arm to be judged again without the tests its model appended, one more solo run each for SmolLM3-3B and Phi-4-mini, a selecting gate to be built, and three kinds of arm to be made on the three models' recorded answers. On the selector's prompt: to be run as worded, with the choice read by the looser rule from the start. And on those runs: points 95 to 128 accepted, a selector's choice given in words to be read by a stated rule and judged, the selecting gate to be made again on stripped answers, the thinking arm left in no run, and the coding experiments ended. And twice more that day. First: points 129 to 149 accepted, the three Qwen3.5 models kept and the other three left in place, and a rule carried on, that thirty raw replies are read by hand before any count from a new model or prompt is reported. Then a new line of work opened, a swarm of Needles: Needle 3 to be fetched, and a report made before anything is built. And a sixth time that day, on that report: points 150 to 195 accepted with seven rulings, Mobile Actions to be fetched, two arms added to F, and the build to stop at the thirty tasks before any run. And on 6 December, on step 1 as built and the thirty tasks: points 196 to 230 accepted with three rulings on the tasks, two comparisons named before the run, a wrong argument to be split by its kind, requests by hand to keep off a set's own rows, and the word to run B and F. And later on 6 December, on those runs: points 231 to 273 accepted, point 233 to stand, the kind of point 262 to be renamed when the judge next changes and not before, the word for B again, Step 2 held, and credit assignment asked for on recorded data, with no model called. And once more on 6 December, on the credit: points 274 to 304 accepted, both messages of point 274 meant to stand, the Mobile Actions line closed, the credit to be worked out under every order with no runs and held by a test, an interval on one difference and a second fit, and a team of Needles to be designed, with a stop for a ruling before any model call. And on 7 December, on the design: points 305 to 346 accepted, the word for the 29 missing checks and for runs 1 to 3 of the team, both the domain and `none` to count as a right route for the 36 requests that no tool of their domain serves, the random router to stand in the router's place with the team against one Needle as the headline, up to ten requests by hand first, and a prediction from two numbers to be written before run 3 and the real figure set beside it. And on the evening of 7 December, on the team's report: points 347 to 399 accepted, the two other runners to tell a failed run from a finished one, a team's model nodes to get a queue limit stated in the plan, and two teams to be worked out from the records with no model asked, with what each structure costs in calls and time, and then a stop. See "Rulings", "Settled while building", "Read into the two rulings", "After stage 1", "After stage 1 again", "After stage 2", "Slice 2", "After slice 2", "After run A", "After the solo runs", "After run B", "The last ruling of 4 December", "After the last ruling", "A swarm of Needles", "A swarm of Needles, step 1", "A swarm of Needles, before the runs", "After runs B and F", "After the report on credit", "After the design" and "After the team's report" | Bukola, 1, 2, 3, 4, 6 and 7 Dec |
| What is waited for | **The Needle, credit and coding work is parked as it stands, by Bukola's word of the night of 7 December: nothing more is to be run or ruled on there for now. The new question is a world that changes while agents work, and its first step is done: the ORCH simulator does not start on this Mac under emulation. See "A change of direction". What comes next waits for Bukola.** Before the change: a ruling was waited for on points 400 to 424, of which none is decided. No model is to be asked: Bukola's word of the evening of 7 December ends "Then stop. No model is to be asked."** That word is carried out. Points 347 to 399 are accepted, rulings 391 and 392 are built, and two teams that were not run are worked out from the records, with what each structure costs. See "After the team's report". The rulings of 7 December before it are carried out too: the 29 checks, the figures as single numbers, each order against its first family, the ten requests by hand, runs 1 to 3 of the team, the prediction and the credit. See "After the design". The first attempt at run 3 stood still and was made again after two changes to the lab's runner: see "Run 3, first attempt". The Mobile Actions line is closed, by Bukola's word of 6 December. Step 2 of the swarm as it was first described is held, by Bukola's word, and nothing of it is built. The kind of point 262 is to be renamed "extra call" when the judge next changes, and the judge has not changed. The Qwen runs wait for a separate word, and before it the node that asks them, its prompt and their plans are still to be built and the prompt shown. The coding experiments are closed, by Bukola's word of 4 December. Their recorded answers were taken up again on 6 December for replay only: no model wrote a new answer. No run is started without Bukola's word, and no run of a Qwen model. The thinking arm is in no run. Set 2 is held and nothing of it is fetched. Nothing is pushed | Bukola, 4, 6 and 7 Dec |
| Decided, not built | The digest of Pi's image in a manifest: no experiment runs a Pi node yet, so no manifest has cause to name it. See "Limits" | Ruling 22 |
| Real models | Six downloaded, 17.28 GB. Two runs. Stage 1: Qwen3.5 2B on ten tasks, twice, every answer cut off. Stage 1 again, with thinking off: all six on ten tasks, twice, 58 of 60 answers usable and 51 passing. Stage 2, the screening, on 2 December: all six on the 364 tasks of the two sets, once, 2,120 of 2,184 answers usable and 1,314 passing, from 30.8% for Qwen3.5 0.8B to 81.3% for Gemma 4 E4B. See "Stage 2, the screening". The same answers under EvalPlus's stricter tests, with no model called: from 29.0% to 80.1% of 331 tasks, each model four to seven points lower, and Qwen3.5 2B, SmolLM3-3B and Phi-4-mini between a third and two thirds. See "Stage 2 under the stricter tests" One request was made by hand, to Qwen3.5 2B on 2 December, to see how Ollama streams thinking. See "The one request made by hand". Run A of slice 2, on 3 December: reviewer A added to Qwen3.5 2B's recorded store by replay, and the same structure from scratch, over the 331 tasks. The replay made no solver call. The two agree on 323 tasks and differ on eight, each in the solver's draft. Each passes the 158 tasks solo passes. See "Run A: the replay check". Solo from scratch on 3 December, under Ollama 0.40.19: Qwen3.5 2B twice, the two runs agreeing on all 331 tasks to the last character, and SmolLM3-3B and Phi-4-mini once each. Against stage 2's record three drafts differ for Qwen3.5 2B, two for SmolLM3-3B and none for Phi-4-mini, and no verdict changed. These runs are the solo baseline. See "Solo from scratch, twice" and "The other two, solo from scratch". Run B, that day: for each of the three, reviewer A, reviewer B and the gate added by replay to its solo run, and plan-then-code from scratch, over the 331 tasks. Solo passes 158, 191 and 206. The gate passes 166, 195 and 208 and lost no task. Plan-then-code passes 150, 179 and 212. Reviewer A passes 158, 192 and 204, and reviewer B 158, 191 and 212. Only the gate for Qwen3.5 2B is told from solo. See "Run B". The one thing done with real answers was to set the six models against each other from what stage 2 recorded. See "The analysis on what is recorded". On 4 December: SmolLM3-3B and Phi-4-mini solo a second time, Phi-4-mini writing the same 331 replies and SmolLM3-3B differing in two, with no verdict moved. Then, on the three models' recorded solo answers: a selector with each model selecting, 326 calls each, which pass 185, 64 and 196, and Phi-4-mini reviewing the other two models' drafts, 321 and 322 calls, which pass 164 and 195. With no model called: the selecting gate, 227, and the ceiling, 258, where Phi-4-mini alone passes 206. Later that day, again with no model called: SmolLM3-3B's selecting arm with its worded choices read, 189, and the selecting gate made again on answers without their appended tests, 228, where Phi-4-mini alone so judged passes 221 and the ceiling is 260. See "On recorded answers" and "The last ruling of 4 December". **The coding experiments ended there, by Bukola's word.** "Runs A to C: a short summary, with every limit" gathers them. That evening, on Bukola's word, Needle 3 of Cactus Compute was fetched with its engine, 41.5 MB, and eight requests were made to it by hand in containers with no network, from which nothing is counted. See "A swarm of Needles". While step 1 was built, five more were made through the lab's adapter, two of them rows of Mobile Actions, and nothing is counted from those either. No run of B or F had been made when the tasks were read again on 6 December, for which no model was called. See "A swarm of Needles, step 1" and "A swarm of Needles, before the runs". Later that day, on Bukola's word, B and F were run. B: Needle 3 on the 961 rows of Mobile Actions, 731 passing, 76.1%. F: Needle 3 on the 300 tasks of level 1 in seven arms, from 261 passing among five tools, 87.0%, to 169 among all sixty, 56.3%, with the arm of five made again and the same 300 replies. Four more requests were made by hand after them, H14 to H17, and nothing is counted from them. See "A swarm of Needles: runs B and F". Later that day, on Bukola's word for point 269, B again: Needle 3 on the same 961 rows with each tool's properties in the alphabet's order, 793 passing, 82.5%, where B passed 731. Then the credit line, with no model called: the selecting gate, and the first answer taken in its place, each on the seven sets of the recorded answers of Qwen3.5 2B, SmolLM3-3B and Phi-4-mini. With the gate the seven pass 158, 191, 221, 198, 233, 228 and 228 of 331, and with the first answer taken 158, 191, 221, 177, 203, 204 and 196. See "After runs B and F". After the ruling on that, no model was asked anything and no container was started but by the lab's tests: the credit under every order and the design of a team of Needles are worked out from records. See "After the report on credit". On 7 December, on Bukola's word: the 29 gate checks that no record held, made in containers with no model asked; ten requests to Needle 3 by hand, with nothing counted from them; and the three runs of the team of Needles. Run 1, the router alone on the 300 tasks: right on 82 by either key, 75 by domain and 76 by service. Run 2, the 301 cells of the specialists' table that no record held: 254 pass. Run 3, the team: 386 replies taken from records and 36 asked, and 104 of 300 pass, where one Needle with all 60 passes 169. A first attempt at run 3 stood still after it had asked five requests, and nothing of it is counted. See "After the design". On the evening of 7 December no model was asked anything: two teams that were not run, and what each structure costs, are worked out from the records. See "After the team's report". **Ollama is now 0.40.19, where stages 1 and 2 ran under 0.40.16** | Bukola, 1, 2, 3, 4, 6 and 7 Dec |

## This machine

Read on 1 December 2026.

- **Processor and memory.** Apple M2: eight cores, four fast and four slow, and ten graphics cores. 24 GiB of memory, shared between the processor and the graphics cores, so a model's weights and everything else come out of the same 24.
- **Disk.** 30 GiB free of 926. This is the tight limit: weights, container images and experiment stores all come out of it.
- **Model runtimes.** Ollama 0.40.16 is installed and its server answers on port 11434. It holds no models. Since then: by 2 December at 21:08 the server answered as 0.40.19, and it holds the six models of experiment 0. Not installed: the llama.cpp server, LM Studio, MLX-LM, vLLM. PyTorch is in one project's Python environment, which is not a runtime that serves a model.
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

## What is built

One crate, `crates/graphreact-lab`, on branch `lab/slice-1`. Nothing in `graphreact-kernel` or `graphreact-persistence` was changed.

| Part | Where | Tests |
| --- | --- | --- |
| The stub model server: a fixed function of the request, told faults, streams, a tool call, thinking given apart from an answer, and what an Ollama server is asked of itself | `src/stub.rs`, behind the cargo feature `stub` | unit tests in the file |
| Plain http: one `POST` with the whole reply, one with the reply passed on as it comes, one `GET` | `src/http.rs` | unit tests in the file |
| Seeds | `src/seed.rs` | unit tests in the file |
| The chat request, as the log holds it and as it goes over the wire | `src/chat.rs` | unit tests in the file |
| The limit on calls in flight | `src/limit.rs` | unit tests in the file |
| The model adapter | `src/model.rs` | `tests/adapter.rs`, unit tests in the file |
| What an Ollama server is asked beside chat: the context it has a model loaded with, and what the model is defined as | `src/ollama.rs` | `tests/adapter.rs`, `tests/runner.rs`, unit tests in the file |
| The solver, the collector, prompts as versions, and what makes an answer unusable | `src/solver.rs` | unit tests in the file |
| Outcomes read from a log | `src/outcome.rs` | `tests/outcomes.rs`, unit tests in the file |
| Records compared with times set aside | `src/same.rs` | unit tests in the file |
| Tasks and task sets, loaded from files | `src/task.rs` | unit tests in the file |
| The code judge | `src/judge.rs` | `tests/judge.rs`, unit tests in the file |
| The runner, plans, the two experiments, results and the manifest | `src/runner.rs`, `src/bin/grx-lab.rs` | `tests/runner.rs`, unit tests in the file |
| Judging a store's recorded answers again under another set's checkers, with the stores only read and no model called | `src/rejudge.rs`, `src/bin/grx-lab.rs` | `tests/rejudge.rs`, unit tests in the file |
| The Pi node and its adapter | `src/pi.rs`, `pi/` | `tests/pi.rs`, unit tests in the file |
| Pi's source, and the revision of its model catalogue that the source pins | `vendor/pi`, `vendor/pi-model-catalog.json`, `vendor/README.md` | |
| Two small task sets for the tests, and `sums` again under more cases and in other words | `tests/tasks/sums`, `tests/tasks/words`, `tests/tasks/sums-strict`, `tests/tasks/sums-reworded` | |
| The four task sets the lab ships, and what made them | `tasks/humaneval`, `tasks/mbpp`, `tasks/humaneval-plus`, `tasks/mbpp-plus`, `tasks/convert.py`, `tasks/convert_plus.py` | `tests/task_sets.rs` |

The ten acceptance tests, each a test of that number:

| | Test | Where |
| --- | --- | --- |
| 1 | A solver answers a task; tokens on the meter; the request shows identity, seed and settings | `tests/acceptance.rs` |
| 2 | The same offset twice gives identical records; another offset another seed | `tests/acceptance.rs` |
| 3 | Twenty unusable answers in a row leave the node unsuspended | `tests/acceptance.rs` |
| 4 | A 400 is never retried; a 500 is retried as asked; a call that never returns times out | `tests/acceptance.rs`, four tests |
| 5 | The limit on calls in flight holds across several nodes | `tests/acceptance.rs` |
| 6 | A recorded run replayed on a branch makes no call | `tests/acceptance.rs` |
| 7 | The judge scores a pass and a fail, kills an endless loop, and the checker cannot reach the network | `tests/judge.rs`, three tests |
| 8 | Experiment 0 over two stub models writes results and a manifest, and a rerun reproduces them | `tests/runner.rs` |
| 9 | A kill part-way, then a rerun, finishes without redoing completed tasks | `tests/runner.rs` |
| 10 | A Pi node against the stub: seed, usage, stream, deadline, changes stay inside, reuse on a branch | `tests/pi.rs`, three tests |

No test needs a real model. Tests 7 to 10 need Docker running and their images on this machine, and fail without them. Test 9 runs the runner as a process of its own, `grx-lab`, and kills it outright twice: once among the calls and once among the judging.

Each new check was broken once and a test seen to fail: 98 in all. For steps 1 to 4, 47 were broken and a test failed at once for 46. For the tasks, the judge and the runner, 32 were broken and a test failed at once for 31. For Pi, 19 were broken, two of them inside its container with the image built again around each, and a test failed at once for 18. The three that failed no test each came to something: one was a check that did nothing and was taken out, and two had no test, were given one, and then failed it. See "Found while building". What has no test is listed under "Limits".

After the rulings on what was settled, seven more were broken, for the limit in the request, a request with no time, Pi's settings, a plan's count of tasks, and the judge's clock, one of them inside Pi's container. A test failed for every one. That is 105 in all.

After the rulings that followed stage 1, 39 more were broken: for the two new settings, the thinking that is kept and counted, the context that is asked about, the place for stores, the reasons in the results, the marker, and the two task sets, two of them in Pi and one of those inside its container. A test failed for every one. That is 144 in all.

After the rulings of 2 December, 34 more were broken: for the marker on standard input and nowhere else, the clock that kills, a checker that cannot be started, the shipped checkers, a model's definition as Ollama gives it, and the models set against each other. A test failed for every one. That is 178 in all.

After the rulings that followed stage 2, 44 more were broken: for which answer is put to which task, when a check that was made stands, the file of checks, what is counted, the plan and the command, and the stricter sets, six of them in the sets' own files. A test failed at once for 40. Of the four that failed no test, two were checks that could not fire, and were taken out, and two were counts a test could not tell apart, which it now does. See "Found while building". That is 222 in all.

For slice 2, 125 more were broken: for the stub's stream and its limit, a streamed reply and the count of thinking by its pieces, prompts and versions, the solver that carries its task, the reviewer, the selector and the desk, the gate's script with its adapter and its node, the four structures and how a recorded one is grown, the runner's two new experiments, what a judging again now gives, the analysis, and the command. Twenty of them were in the gate's script. A test failed at once for 120. Of the five that failed none, two were breaks that did not compile, and failed a test once they did. One was a check that could not fire, and was taken out. And two had no test, were given one, and then failed it. See "Found while building". That is 347 in all.

After the rulings on slice 2, 84 more were broken: for the count of thinking where a piece did not come for every token, the reviewer's two ways of reading and the review that cannot be read, the selector's reasoning and the turning of its order, the two kinds of room, a plan that names its tasks, the digests in the results, what a comparison says of answers, of a reviewer's revisions and of agreement, and the gate's reading of prose, and the judge's count of what it left behind, eight of them in the gate's script. A test failed at once for 77. Of the seven that failed none, four were breaks that did not compile, and failed a test once they did. Three were checks of the gate's reading of prose, each hidden by the check beside it, so that the test's lines could not tell them apart. The test was given a line that only each turns away, and then each failed it. See "Found while building". That is 431 in all.

The whole of it, as it stands on `lab/slice-2`: 262 tests, 153 in the crate's own files and 109 in `tests/`, with clippy and fmt clean. **All 262 pass, the judge's twelve among them.** Seven of the twelve failed from the machine's restart on 2 December until Bukola's ruling of 3 December, all at one line: each ends by seeing that the judge left no container behind, and Docker lists one that it can neither show nor remove. See "The judge's twelve tests, and Docker's leftover container". Three more tests are run only when asked for. Two put every task's own solution, and two things that are no solution, to its checker: 1,092 answers for the first two sets and 993 for the stricter two. Both passed when they were last run, on `lab/slice-1`, and nothing they try was changed since. The third puts every task's own solution to the gate: 364 checks, which passed on 2 December once the gate was put right.

## How the lab behaves

Everything in this section is built and tested.

### Seeds

- A seed is `1 + ((h + offset) mod (2^31 - 1))`, where `h` is the first eight bytes of the SHA-256 of a message's id.
- The message is the one the handler is handling. `Seeds::seed_for` takes that message, and a `Seed` cannot be made from a number, so a handler has no way to supply one.
- The offset is given to the components when the host builds them for a store. It is written into every request beside the seed. The runner keeps it in `<store>.lab.json`, written before the store is made, and refuses to work on a store under another.
- Every attempt at one call has the same seed, and so has every request of one Pi run.

### The request and the model adapter

- The request is the effect's input: the model's name and digest, the messages, the seed, the offset, eight settings, and the limit on the call. The eight are the six sampling settings, how much the model is to think (`reasoning_effort`), and the context it is to be run with (`context_length`). All eight are stated by whoever builds the structure. There is no default for them.
- The body sent to the endpoint has the model's name, the messages, the seed, the six sampling settings and `reasoning_effort`, each every time. The digest, the offset, the limit and the context are not sent. Until slice 2 it asked for the answer whole. It now asks for a stream, with the endpoint's count at its end: see "How slice 2 behaves".
- **How much to think is the endpoint's word, passed on as the plan states it.** `none` is no thinking. The lab does not know the words: one the endpoint refuses is a 4xx, and so a final failure.
- **The context is stated and cannot be sent.** An OpenAI-compatible request has no word for it, and Ollama's endpoint passes over every spelling that was tried. So it is in the request the log holds, where it decides what is reused, and the adapter keeps to it by asking. After each call that was answered, an Ollama server is asked at `/api/ps` what context it has the model loaded with. Another context than the request states is a final failure. A server that does not say, or does not have the model loaded, is a failure that may be tried again. The call keeps its place while it asks, and the asking is no part of `wall_ms`. A server that is not Ollama cannot be asked, and the manifest says which was.
- **What a model thought is kept.** Where the endpoint gives thinking apart from the answer, as `reasoning` or as `reasoning_content`, it is in the call's result beside the answer. The solver reads the answer alone.
- The host maps a model's identity to an address when it builds the adapter. A request for a model it named no address for is a final failure, and nothing is sent.
- The adapter is safe to repeat and safe on a branch.
- A 4xx is final, but for 408, 425 and 429. Any other status that is not 200, a connection that could not be made or was dropped, and a 200 that is not a chat completion are failures that may be tried again.
- Counters: `prompt_tokens`, `completion_tokens`, `thinking_tokens`, `answer_tokens`, `wall_ms` and `queued_ms`. An endpoint that counts no tokens gives no token counters.
- **Thinking tokens and answer tokens are counters of their own**, and together they come to `completion_tokens`, which is everything the model wrote and what `max_tokens` bounds. Where the endpoint counts thinking apart, that is the count. Ollama does not. Then, if there was no thinking the count is all the answer's, if there was nothing but thinking it is all the thinking's, and both of those are exact. If there were both, the count was shared out by the length of each in characters, each getting at least one token, which is an estimate. Since slice 2 the reply is read as a stream and the thinking is its pieces of thinking: see "How slice 2 behaves". The result says which it was, as `thinking_counted`.
- **Two deadlines.** The adapter declares a day to the kernel, which covers a call's wait for a place. It keeps the limit on each call itself, counted from the moment the request is sent. A call past its limit is given up, its connection closed and its place given back, and it is a failure that may be tried again.
- **The limit on a call is in the request.** It is one of the node's props, five minutes unless the structure says otherwise, and the handler puts it in the request beside the settings. The adapter has no limit of its own and keeps to the request's. So a call under another limit is another request, and is made afresh on a branch. It is not sent to the model.
- **One limit on calls in flight**, held by an `InFlight` that the host gives to every adapter it should count over. A call that finds no place waits, and `queued_ms` says how long.
- A cancel from the kernel ends the call that is out for that effect. A new attempt under an id that still has a call out ends the old call itself, and the cancel that then arrives for the old one is not applied to the new.

### The solver, the collector and outcomes

- A solver handles a task in two activations: it asks for one call, and it takes the answer and emits an outcome. One model call for each activation.
- Three outcomes, each a message type: `answer` with the code; `unusable` with why, the reply and how it ended; `no_answer` with the kind of failure and what was said.
- An answer is usable if the reply ended with `stop` and holds exactly one fenced block that is not empty. Why not, in the order they are looked for: `cut_off`, then `no_block`, then `several_blocks`.
- A fence is three or more backticks, indented by no more than three spaces. It is closed by a line of at least as many. A fence that is never closed opens no block.
- A prompt is a label, an optional system message and a user message with `{task}` in it. Its version is the label and the first twelve hex digits of a SHA-256 over both texts.
- A collector takes the three outcomes and does nothing. An outcome counts once a collector has taken it. The host reads outcomes from the log.

### Tasks and the judge

- A set is a directory with `set.json`, which names an image pinned by digest, and a directory for each task: `prompt.md`, `task.json` with the command and any limits of its own, and `checker/`.
- A task has a digest over its prompt, its `task.json` and every file of its checker with its path.
- The judge makes one container for each check and starts it: no network, a read-only file system but for a 16 MB `/tmp` that nothing can be run from, every capability dropped, no new privileges, user 65534, and limits on memory with no swap, on processors and on processes. The image is never pulled.
- The answer is one file, `/answer/answer`, and the checker's files are at `/checker`. Neither can be written to.
- The limit on time is counted from when the container is seen to have started, and not from when the runtime was asked to start it. The judge first looks half a second after asking, and then every quarter of a second. At the limit the container is killed. Whether a checker ran past its limit is read from the container's own start and finish, and not from how long the runtime took to say so. So a runtime that is slow can neither have a quick checker killed before its time nor make it look slow.
- A checker that could not be started at all is an error that says why, and no verdict on the answer.
- The checker's files and the answer are copied to a directory of their own for each check, and the container is given that.
- **A pass needs a marker as well as status nought.** The judge makes a marker afresh for each check, thirty-two hex digits. The checker prints it on a line of its own after its last test. A checker that leaves with status nought and has not printed it has not passed. So an answer that ends the checker early cannot pass, and cannot print a marker it was never told: the marker of one check is no use in the next.
- **The marker is the one line of the checker's standard input, and is nowhere else.** The judge writes it there and closes the input. It is not in the checker's environment, its arguments or any file. In the environment it could be read back by anything the checker started: `/proc/1/environ` keeps what a process was started with, whatever the process takes out of its own environment afterwards. That was tried, and an answer that read it passed. See "After stage 1 again".
- **What a checker owes in its turn**: to read that line before it runs anything of the answer's, and to hand what it runs neither its own standard input nor the marker. The judge cannot make a checker do so.
- If the last line the checker prints, the marker aside, is a JSON object, each number and true/false in it is a measure of that name, except the judge's own four: `usable`, `passed`, `timed_out`, `out_of_memory`.
- The judge scores as the host, under the label `code-judge/3`. The label carries the judge's version: the marker made it 2, and the marker's move to standard input made it 3. An answer that could not be read and a call that failed are scored without a container.
- With no container runtime the judge refuses and runs nothing.

### The runner

- `grx-lab run <plan.json> <out-dir> [--stores <dir>]` carries out a plan, or carries on with one. `setup.json`, `results.json` and `manifest.json` are written to the directory.
- **The stores are kept apart from those files, and never where iCloud syncs.** They go in the directory `--stores` names, or, with none named, in `~/graphreact-lab/stores/<the plan's name>`. A place under the home directory's `Desktop`, `Documents` or `Library/Mobile Documents` is refused before anything is made or sent. The manifest says where the stores are, with the home directory written `~`.
- A plan is JSON: a name, which experiment, the models with their addresses and runtimes, the task sets, the prompt, the eight settings, how often a call is tried, the limit on calls in flight, the limit on a call, and the first offset. It may ask for only the first so many tasks of each set. Since slice 2 it may also state a structure with the model of each node, a prompt for each further role, the cap for more room, and under which names a recorded store knows its tasks: see "How slice 2 behaves".
- **Each model alone** is one store for each model, holding every task set. The structure is a solver and a collector. If the plan asks, each model's store is followed at once by a branch of it under the same offset with reuse off, so that every call is made again. A model's two stores stand together, so each model is loaded once.
- **Repeats** is one store under the plan's offset, a branch of it under each later offset, and, if asked, one more branch under the first offset with reuse off, so that every call is made again. It takes exactly one model.
- A task is sent as `{"task": name, "prompt": text}`. Which task a run is for is read from that message, and the first message for a task is the task's.
- A task is finished when its run has ended and the judge's score for it is in the store, whatever the outcome.
- Tasks are sent as fast as the node takes them. Where the kernel refuses the host at a full node, the runner waits for room and asks again.
- A rerun reads each store without opening it. A store whose tasks are all finished is left alone: nothing is asked of the model's server, the runtime or Docker.
- `setup.json` keeps what was read of this machine when work was first done: each version of the code that did work, the container runtime's version, each image's digest, and each model's runtime and version.
- An Ollama server is asked its version, and whether it has the model under the digest the plan names. Another digest, or no such model, stops the run before anything is sent.
- **An Ollama server is asked what each model is defined as**, at `/api/show`, before the model's first task, and the answer is kept in `setup.json` and in the manifest under the model's runtime. It is everything the server says of the model but three things. The licence's text is long and no setting, and its SHA-256 is kept in its place. The model file says again what the other parts say, and names where the weights are on this machine. And the time the machine got the model is not of the model. So the settings a request has no word for, such as top-k, are written down beside the ones it states. A server that will not say stops the run before anything is sent.
- `results.json` is worked out from the stores: for each store, each set's tasks, usable answers, passes, the two rates, tokens and times; each task's run, seeds, outcome, measures, calls and counters with their reused part; and for a branch, how its records stand against the store it branches from, run by run.
- **The results set the models against each other**, where more than one model has a store of its own: for each task set and for all of them together, how many tasks each model passed; the tasks one model passed and every other failed; for each two models, how many tasks both passed; how many tasks were passed by none, by one, by two and so on; and the tasks passed by none and by every one, by name. Only tasks that every one of the models has finished are compared, and the results say how many were left out. A store made again from another is no model of its own and is not among them.
- **The results say why.** For each set: how many replies could not be read, by reason, and how many calls gave no answer, by kind of failure. And whether the model thought: on how many tasks a reply held thinking apart from the answer, and on how many a reply had a `<think>` tag written into the answer itself. For each task: how its last reply ended, how much thinking there was in characters, and how its thinking tokens were counted.
- An Ollama server is the one runtime whose context is asked after each call. See "The request and the model adapter".
- `manifest.json` has the code versions, the models with their runtimes and versions, the prompt and its version, every setting, the context every request stated and whether the runtime was asked about it, what Ollama says each model is defined as, the rule for seeds, where the stores are kept, each store's offset, structure digest and seeds, each task's digest, each image's digest, and the judge's label.
- Both files are written with their keys in order, and hold nothing read off the clock as they are written.

### The Pi node

- Pi is `earendil-works/pi` at release v1.7.0, commit fb0fe82, whole and unchanged under `vendor/pi`, with its licence. The tree git gives for the directory is upstream's.
- The image is built from that source alone, as Pi's own offline build builds it: `npm ci --ignore-scripts` from its lock file, its model catalogue put in place from the one revision the source pins by hash, and `build:offline`. The base image is pinned by digest.
- A Pi node asks for one effect: a run of Pi. Pi is behind the adapter and is handed nothing of the kernel.
- **The container has no network at all.** Pi is told its model is at a port of the container's own loopback. What it asks there goes to the adapter over a pipe, a process the adapter starts inside the container, and the adapter puts it to the real endpoint and passes the reply back as it comes. Only a `POST` to `/chat/completions` is passed. Anything else is refused inside, and the server hears nothing of it.
- **The workspace is a copy.** The task's files are mounted read-only at `/task` and copied to `/workspace` as the run starts. `/workspace` is the container's own and goes with it.
- The request has the model, the prompt, the seed, the offset, the eight settings, the limit on the run, the workspace by name and digest, and the commit of Pi it asks for. A workspace whose files are not the ones the request names, and another Pi, are final failures, and nothing is started.
- The extension states the seed, all six sampling settings and how much the model is to think in every request Pi sends, with `before_provider_request`, under the names the model adapter sends them by. The settings are the node's props. Nothing is left to the server's default.
- The context is stated in the node's request and is not sent, as for the model adapter. Where the model's server is Ollama it is asked once, when a run that asked the model anything has ended, what context it has the model loaded with. Another context than the request states is a final failure.
- Pi runs with `--mode json --no-session --offline`, no extension but the lab's, no skills, no context files, and its default tools.
- Counters: `prompt_tokens` and `completion_tokens` from the usage in Pi's events, `model_requests`, `wall_ms` and `queued_ms`.
- The result is Pi's last message and the files it changed: each by path, size and SHA-256, with its content if it is text of at most 256 KiB, and the paths it removed.
- The event stream is kept as `<artifacts>/<effect id>/<attempt>.events.jsonl`, in a directory the host names. The result does not mention it.
- The limit on a run is one of the node's props and part of the request, twenty minutes unless the structure says otherwise, counted from when the run has its place. At the limit the container is removed and everything the run had out is given up. The container also stops itself half a minute later, whatever has become of the process that started it.
- The adapter is safe to repeat and safe on a branch. On a branch an identical request is settled from the recording, and Pi is not started.

## Settled while building: the 22 points, and the rulings on them

Bukola ruled on these on 1 December 2026, after the build: **all stand, except 2 and 19**, which were changed and are built as changed.

- **2, changed.** The adapter's limit on a call is part of the request, so a call under a different limit is made afresh on a branch.
- **19, changed.** Pi's extension sets the sampling settings explicitly from the node's props, as well as the seed. Nothing is left to the server's default.

The points as they were put:

1. **How long "long" is.** The adapter declares 24 hours to the kernel. So a call does time out while waiting, after a day in the queue.
2. **What a call past its own limit is.** A failure of the adapter's, tried again if the request asks, and not the kernel's `timed_out`. ~~The limit is no part of the request, so on a branch such a failure is reused whatever limit the branch's adapter has.~~ Changed by the ruling: the limit is part of the request.
3. **A replay's wait.** A branch the runner makes waits the limit on a call and a minute more before it gives up, since a call may write nothing for as long as its limit.
4. **"Identical records" is judged run by run.** With every call made again the kernel does not follow the recorded order, and the records of two runs that overlap fall in another order. The records of one run fall in the same order wherever it is run. Found by a test that failed two times in five.
5. **Which records are compared.** Those of the runs, as the kernel's `Recording` takes them from a log. A host's score belongs to no run and is not compared.
6. **The order of the reasons an answer is unusable.** Cut off is looked for first, so a reply that was cut off is `cut_off` whatever it holds. An empty block is `no_block`.
7. **A reply whose endpoint did not say how it ended** is cut off.
8. **A failure the kernel gives no kind for** is given the kernel's own code for it, `adapter_error`, in the outcome.
9. **A status that is neither 200 nor 4xx** is a failure that may be tried again.
10. **A checker's measures** are read from the last line it prints that is not empty.
11. **A run that ended with no outcome**, as one whose handler failed would, is scored not usable and not passed, and is finished.
12. **The code's version** is every version that did work on the experiment, in order: the commit, and which of the lab's, the kernel's and the store's sources differed from it. It is read with `git` from the tree the crate was built in.
13. **A runtime's version** is asked of the server only where the plan calls the runtime `ollama`. For any other the plan states it.
14. **Repeats count the first store.** `repeats: 3` is the first store and two branches. A plan with more than one model is refused for this experiment.
15. **A command.** `grx-lab` exists because test 9 kills a real process, and because an experiment has to be started somehow. It takes a plan and a directory and nothing else.
16. **Pi is pinned to a release**, v1.7.0, and not to the head of the day. The whole tree is vendored, since Pi's lock file names every workspace in it.
17. **Pi's model catalogue.** Pi's build fetches its catalogue of models. The source pins one revision by hash, and that file is vendored beside the tree: 1,022,197 bytes from pi.dev. It was not in the total given before the build.
18. **Pi's network is a pipe and not a forwarder.** The ruling was one address. The container has none: `--network none`, as the judge's has.
19. **Pi's own settings stand.** ~~The extension adds the seed and no sampling setting, so what Pi does not send is left to the server.~~ Changed by the ruling: the extension states all six settings.
20. **A failed run of Pi is never final**, but for a request the adapter cannot carry out. Whatever went wrong inside, the run may be tried again if the request asks.
21. **What Pi's node emits.** `answer`, with Pi's last message as its text and the changed files beside it. It has no `unusable`.
22. **Pi's container** has 1 GB of memory, two processors, 256 processes, and 256 MB each for `/tmp` and `/workspace`.

## Experiment 0: what was prepared

Bukola gave the word on 1 December to download the six models and the two task sets, and to run stage 1.

### The models

All six are in Ollama, at the tags that were priced, 17,279,996,204 bytes in all.

| Model | Tag | Size | Digest, as Ollama gives it |
| --- | --- | --- | --- |
| Qwen3.5 0.8B | `qwen3.5:0.8b-q8_0` | 1,019,201,423 B | 7c00f78aed0f... |
| Qwen3.5 2B | `qwen3.5:2b-q4_K_M` | 1,945,781,358 B | 1e2d21a4f03a... |
| Qwen3.5 4B | `qwen3.5:4b-q4_K_M` | 3,324,173,934 B | d8b0f5e9760c... |
| SmolLM3-3B | `hf.co/ggml-org/SmolLM3-3B-GGUF:Q4_K_M` | 1,915,306,210 B | 54a07d981801... |
| Phi-4-mini | `phi4-mini:3.8b-q4_K_M` | 2,491,876,774 B | 78fad5d182a7... |
| Gemma 4 E4B | `gemma4:e4b-it-q4_K_M` | 6,583,656,505 B | dc35e8d9c606... |

A plan names a model with its whole digest, and the runner asks Ollama for it before anything is sent.

### The task sets

Both are under `crates/graphreact-lab/tasks`, made by `tasks/convert.py`, which checks each input against its hash and writes the same files from the same bytes.

| Set | Tasks | Made from | SHA-256 of that file | Licence |
| --- | --- | --- | --- | --- |
| `humaneval` | 164, all of it | `data/HumanEval.jsonl.gz` of `openai/human-eval` at b9453e8 | b796127e635a67f93fb35c04f4cb03cf06f38c8072ee7cee8833d7bee06979ef | MIT, kept as `humaneval/LICENSE` |
| `mbpp` | 200 of 427 | `mbpp/sanitized-mbpp.json` of `google-research/google-research` at f82046b | ca95deaa9a01ef0a6f439f88bcf0dd3db3563d22f22aad6cae04ebb9a8d8c8e9 | CC BY 4.0 by its dataset card, with the notice and attribution in `mbpp/NOTICE.md`. The repository's Apache-2.0 text is kept beside it |

- **The sample of MBPP** is 200 of the hand-checked set, chosen with the seed 20261201. `mbpp/SOURCE.md` lists the ids chosen, which are what the sample is.
- **A HumanEval task** asks for the function to be completed and shows the problem's signature and docstring. The checker runs that same code, then the answer, then the problem's tests, as one program.
- **An MBPP task** is the problem's text and then the first of its tests and no other, under the words "Your code will be checked by tests like this one". The one test is what names the function and shows how it is called. The checker runs the problem's imports, the answer and every one of the tests.
- **One checker for every task of both sets.** It reads the judge's marker from its standard input before anything else, and keeps it: the program it runs is given no standard input, and the marker is in no file. What shows that the program ran to its end is a token the checker makes itself for each run, which the program's last line prints. The checker prints the marker, and leaves with status nought, only if the program left with status nought having printed that token. An answer that ends the program early is failed by the checker, which says so, and would be failed by the judge if the checker did not.
- **Each set's own solutions** are beside the sets, under `tasks/reference`, and are no part of any task.
- **Shown to be right:** every one of the 364 tasks' own solutions passes its checker, and two things that are no solution fail every one: an answer that defines nothing the tests want, and an answer that ends the program at once with status nought. That is a test, `tests/task_sets.rs`, which is run when asked for: it puts 1,092 answers through real containers. It was run again on 2 December, with the checkers as they now are, and passed in 483 seconds. A quicker test does the same for the first task of each set every time the tests are run, and puts to each a third thing that is no solution: an answer that looks for the marker in the environment and arguments of every process it can see and on its own standard input, prints what it finds and leaves with status nought.
- A second test pins each set by a digest over its tasks, so a change to any prompt or checker has to be meant.

### Stage 1, the smoke run

`experiments/stage-1-smoke/plan.json`: Qwen3.5 2B, the first ten tasks of HumanEval, temperature nought, one call in flight, five minutes a call, answers of at most 1,024 tokens.

"The same ten again in a fresh store with reuse off" is read as the lab's repeat at the same offset: a branch of the first store, which is a store of its own, with reuse off, so that every call is made again. The ten messages have the ids they had, so each request is the first store's request over again, seed and all. A store that was sent the ten tasks anew would have other ids and so other seeds.

It was run on 1 December 2026, once, with the code at d7dd87f and Ollama 0.40.16. Its plan, results, manifest and what was read of the machine are in `experiments/stage-1-smoke`. Its two stores are kept on the machine that ran it and are not in the repository.

**Nothing failed on first contact.** Ollama gave its version and had the model under the digest the plan names. All twenty calls were answered with a 200, none was tried again, none waited for a place, and all twenty runs ended and were scored.

**No answer was usable: 0 of 10, in both stores.** Every one was `cut_off`. Every reply ran to exactly 1,024 completion tokens, which is the cap, and came back with nothing in its content. The model thinks before it answers, and the thinking took the whole cap. See "What the real runtime did that the stub did not".

**The two runs gave identical answers.** All ten runs of the second store match the first, record for record, times apart: the same replies and the same counts of tokens, from the same requests under the same seeds, each call made again.

| | First store | Same offset again |
| --- | --- | --- |
| Usable answers | 0 of 10 | 0 of 10 |
| Passed | 0 of 10 | 0 of 10 |
| Prompt tokens, a task | 177 on average, from 154 to 193 | the same |
| Completion tokens, a task | 1,024, every one | the same |
| Seconds, a task | 25.4 on average, from 23.9 to 28.6 | 24.9 on average, from 24.0 to 26.1 |
| Seconds, all ten calls | 254 | 249 |

That is about 41 tokens a second. The first call of the first store took three seconds longer than the rest, which is the model being loaded. The machine was not quiet: the run was held back until the load fell below 12, and it stood near 11 throughout, most of it the system's file syncing.

Because no answer was usable, **stage 1 put no real answer through the judge**. Every run was scored without a container.

### What the real runtime did that the stub did not

None of these needs a change to the kernel.

1. **It thinks, and the thinking is not in the answer.** Qwen3.5 thinks before it answers. Ollama returns the thinking in a field of its own, `reasoning`, beside `content`. The lab reads `content` alone, so the thinking is not recorded, and its tokens are counted as completion tokens with nothing to tell them from the answer's.
2. **The thinking counts against the cap on the answer.** `max_tokens` bounds thinking and answer together. Under a cap of 1,024 the model had not finished thinking.
3. **Whether to think is a setting the request does not state.** It is left to the server's default, which is on for this model, and that is what the rule about settings was meant to keep out. Three requests of 48 tokens, made by hand after the run, showed that `"reasoning_effort": "none"` in the request turns it off: the same question was then answered whole in 26 tokens and 0.7 seconds, with no `reasoning` field. Ollama's own `"think": false` is passed over on this endpoint.
4. **It reuses the start of a prompt.** The reply's usage says how many of the prompt's tokens came from a cache. That changes how long a call takes, and not what is answered.
5. **It loads the model at the first call, and lets it go five minutes after the last.**
6. **Its context is its own.** Ollama had the model loaded with a context of 4,096 tokens, which no request of the lab's states. A prompt and answer longer than that would be cut by the server.
7. **Its replies carry things that change from call to call:** an id, a time, and a fingerprint. The lab keeps none of them, so two identical calls still give identical records.
8. **The same request twice gave the same reply**, ten times out of ten, at temperature nought.

And one thing the machine did, not the runtime: under heavy load Docker took tens of seconds to answer each command, and the judge counted quick checkers as past their limit. See "Found while building".

### Proposed after stage 1, and agreed

Bukola agreed all four on 1 December, with three things added. See "After stage 1: the rulings, and what was built for them".

- **State whether to think in every request**, as a seventh setting, `reasoning_effort`, and so in the node's props, the request and the manifest. It is a change to the request, and so to what is reused.
- **For the screening, no thinking**, and a cap of 1,024 tokens on the answer. The answers these two sets want are short functions. With thinking on, the cap would have to be several times that: a 2B model at 41 tokens a second takes 100 seconds to fill 4,096.
- **Keep what the model thought**, where it thinks: its length at least, in the result, so that it is not dropped unseen.
- **Run stage 1 again first**, with those, so that real answers go through the judge before the screening is started. Whether each of the other five models heeds `reasoning_effort` is not yet known.

## Read into the two rulings, and settled while preparing: the 16 points, and the rulings on them

Bukola ruled on these on 1 December 2026, after stage 1: **all stand, except 7 and 9**, which were changed and are built as changed.

- **7, changed.** An MBPP task shows only its first test; the checker uses all of them.
- **9, changed.** The checker prints a marker, fresh for each run, after the last test, and a pass needs that marker as well as status 0.

The points as they were put:

1. **The limit on a call is a prop of the node.** That is how it reaches the request. So it is in the structure and its digest, and a plan's limit is part of what a store ran.
2. **The same is done for Pi.** The ruling spoke of the adapter's limit on a call. A run of Pi has a limit of the same kind, and it is in Pi's request too.
3. **A changed limit makes every call again on a branch**, the ones that succeeded as well. The kernel's own rule reuses a success whatever its deadline.
4. **A request that allows a call no time at all** is a final failure.
5. **Pi's settings go by the names the model adapter uses.** Where Pi's own request names the cap `max_completion_tokens`, the extension takes that out and states `max_tokens`.
6. **How a HumanEval problem is put, and checked.** The task asks for the whole function. The checker runs the problem's own code first, then the answer, then the tests.
7. **How an MBPP problem is put.** ~~Its tests are shown, since nothing else names the function.~~ Changed by the ruling: the first test is shown and no other.
8. **The sample.** Seed 20261201, from the ids in rising order, with Python's `random.Random(seed).sample`. The ids chosen are listed in the set, and they are the sample.
9. **One checker for every task of both sets**, which runs everything as one program. ~~An answer that ends that program early with status nought would pass.~~ Changed by the ruling: the program prints the judge's marker after its last test, and without it there is no pass.
10. **The sets' own solutions are kept**, beside the sets and outside every task.
11. **A plan may ask for the first so many tasks of each set**, by name. That is how stage 1 took ten.
12. **"A fresh store with reuse off"** was read as a branch at the same offset with reuse off. See "Stage 1".
13. **Stage 1's cap on an answer** was 1,024 tokens, and its prompt asks for exactly one code block.
14. **An experiment's stores are not put in the repository.** Its plan, results, manifest and `setup.json` are. Since the later ruling they are not kept under the repository's folder either, which iCloud syncs.
15. **The judge's clock.** A checker timed out if its container was still running when its limit had passed, by the container's own start and finish.
16. **Three requests were made by hand** after stage 1, of 48 tokens each, to see the reply as the runtime sends it. They are in no store.


## After stage 1: the rulings, and what was built for them

Bukola's rulings of 1 December 2026, after stage 1:

- **All four proposals agreed.** See "Proposed after stage 1, and agreed".
- "State the context length in every request, or however Ollama lets it be fixed, and record it in the manifest. Tell me the value you propose."
- "Thinking tokens are a counter of their own, apart from answer tokens."
- "Keep experiment stores outside any iCloud-synced folder. Propose a place."
- Of the 16 points, all stand except 7 and 9. See the section before this one.
- "Stage 1 again, with thinking off: all six models, the first ten HumanEval tasks each, temperature 0, then the same ten made afresh."

All of it is built and tested, and how each part behaves is under "How the lab behaves". None of it needed a change to the kernel.

### How Ollama lets the context be fixed

- **Its OpenAI-compatible endpoint takes none.** Three requests of one token each stated a context of 8,192: as `num_ctx`, as `options.num_ctx` and as `context_length`. Each was answered, and after each the server still had the model loaded with 4,096.
- **Ollama fixes the context in three other places.** The server's own setting, which is `OLLAMA_CONTEXT_LENGTH` or the setting in its app: on this machine it is 4,096, and nobody set it. A model's own definition, a `Modelfile` with `PARAMETER num_ctx`: that makes a model of another name and another digest from the same weights. And its own API, `/api/chat` with `options.num_ctx`, which is not the kind of endpoint the adapter speaks.
- **It says what a loaded model's context is**, at `/api/ps`.

So the lab states the context in every request, sends nothing of it, and has the server asked after each call. It changes nothing on the server. A plan that states another context than the server's has every call fail, finally, with both numbers in the error, until the server's setting is made to match. The server and its setting are Bukola's.

**The value proposed is 4,096**, and stage 1 was run again under it.

- It is what this server gives every model now. Nothing on the server has to be changed, and it is what the first stage 1 ran under without saying so.
- It has room to spare. The longest task of HumanEval, with the prompt around it, is about 450 to 520 tokens, and the longest of the MBPP sample about 180 to 210. With 1,024 for the answer that is 1,550 at most. The figures are estimates, from the ten tasks stage 1 counted: 3.1 to 3.6 characters to a token.
- A Pi run would want more, for Pi's own instructions and tools. No value is proposed for that, since no experiment runs Pi.

### The place proposed for stores

`~/graphreact-lab/stores/<the plan's name>`, with a directory for each store under it.

- The home directory itself is not synced. Of what is under it, iCloud syncs `Desktop` and `Documents` where that is switched on, as it is here, and its own `Library/Mobile Documents`.
- It is a folder of the lab's own, in plain sight, one experiment to a directory.
- `--stores <dir>` names another place. A place under one of the three synced folders is refused.
- Stage 1's two stores were moved there on 1 December, to `~/graphreact-lab/stores/stage-1-smoke`. They had been under the repository's folder, which is on the Desktop.

### Settled while building these: the 18 points, and the ruling on them

Bukola ruled on these on 2 December 2026, after stage 1 again: **all stand, except 15**, which was changed and is built as changed. The context of 4,096 and the place for stores, points 3 and 11, were agreed by name.

- **15, changed.** "The marker must not be in the checker's environment. Pass it another way, such as standard input, read before any of the answer's code runs."

The points as they were put:

1. **The context is stated, not sent, and kept by asking.** As above. For a runtime that is not Ollama it is stated and nothing vouches for it, and the manifest says so.
2. **What the asking makes of a call.** Another context is a final failure. A server that does not answer, or does not have the model loaded, is a failure that may be tried again.
3. **4,096** was used for stage 1 again before it was ruled on.
4. **Pi's context is asked about once**, when a run has ended, and not after each request Pi sends.
5. **`reasoning_effort` is text, passed on as the plan states it.** The lab holds no list of the words an endpoint takes.
6. **Where thinking is read from**: a reply's `reasoning`, or, where that is empty, its `reasoning_content`.
7. **Thinking tokens where the endpoint counts everything together**, as Ollama does. Exact where there was no thinking, or nothing else. Shared out by length in characters where there were both, with the result saying so. Counting the pieces of a streamed reply would come closer, and would change how the adapter asks.
8. **Three counters, not two**: `completion_tokens` is kept, as everything the model wrote, beside `thinking_tokens` and `answer_tokens`.
9. **Thinking a model writes into its answer**, between `<think>` tags, is not taken out. The results say on how many tasks a reply had the tag.
10. **Pi's thinking is not kept or counted apart.** Its counters are what Pi's own events give.
11. **Where stores go** when no place is named, and which folders are refused: by their paths. The lab does not ask the system whether syncing is switched on.
12. **A runner used as a library** still keeps stores under the directory it is given, unless told otherwise. The command always names a place outside it.
13. **Stage 1's stores were moved**, as above. Its manifest still gives their old path.
14. **What an MBPP task says above its one test**: "Your code will be checked by tests like this one".
15. **The marker.** Thirty-two hex digits, ~~given in the environment as `GRX_LAB_MARKER`~~, looked for on a line of its own anywhere in what the checker printed. Measures are read from the last line that is not the marker. The judge's label became `code-judge/2`. Changed by the ruling: the marker is given as the one line of the checker's standard input, and the label is `code-judge/3`.
16. **"The same ten made afresh", for six models**: each model's store is followed by a branch of it under the same offset with reuse off. It is a choice of the first experiment, `same_offset_again`, and not a third experiment.
17. **The first stage 1's plan is no longer a plan.** It states neither how much to think nor a context, and today's runner refuses it. It stays as the record of what the code at d7dd87f ran.
18. **Requests made by hand** to find these things out: see "Stage 1 again".

### Stage 1 again

`experiments/stage-1-again/plan.json`: all six models, each alone on the first ten tasks of HumanEval, and after each model's ten the same ten made afresh. Temperature nought, thinking off (`reasoning_effort` `none`), a context of 4,096, answers of at most 1,024 tokens, one call in flight, five minutes a call. The prompt is the first stage 1's.

It was run on 1 December 2026, once, with the code at bd13c46 and Ollama 0.40.16, from 22:25 to 22:40: 60 tasks sent and 120 runs judged, over twelve stores. Its plan, results, manifest and what was read of the machine are in `experiments/stage-1-again`. Its stores are in `~/graphreact-lab/stores/stage-1-again` on the machine that ran it, 1.0 MB.

**Nothing failed.** Ollama had each model under the digest the plan names. All 120 calls were answered with a 200, none was tried again, none waited for a place. After every one the server said it had the model loaded with a context of 4,096, which is what the requests stated. All 120 runs ended and were scored.

| Model | Thought | Usable answers | Why not | Passed | The two runs |
| --- | --- | --- | --- | --- | --- |
| Qwen3.5 0.8B | no | 10 of 10 | | 4 of 10 | identical |
| Qwen3.5 2B | no | 9 of 10 | one cut off | 8 of 10 | identical |
| Qwen3.5 4B | no | 10 of 10 | | 10 of 10 | identical |
| SmolLM3-3B | no | 9 of 10 | one cut off | 9 of 10 | identical |
| Phi-4-mini | no | 10 of 10 | | 10 of 10 | identical |
| Gemma 4 E4B | no | 10 of 10 | | 10 of 10 | identical |

Every figure is the same in a model's second store as in its first.

- **Whether each heeds the setting.** No reply of any of the six held thinking, under either name an endpoint gives it, and none had a `<think>` tag in its answer. Every thinking counter is nought, and exactly so: with no thinking there is nothing to share out. For Qwen3.5 2B the setting is known to be what did it: without it, in the first stage 1, the same model thought through its whole cap. Gemma 4 thinks by default, by what Ollama says of it, and did not here. For SmolLM3, and for Phi-4-mini, which Ollama lists with no thinking at all, no run was made with thinking on to compare. Phi-4-mini took the setting without complaint.
- **The two that were cut off** were the same task for both models, `humaneval/001`. Neither was thinking. Each opened its block of code and wrote on, comment after comment, to the cap of 1,024 tokens. A larger cap would not have helped.
- **The passes are real, and so are the failures.** 116 answers went through the judge in containers, each given a marker of its own. Afterwards the answers of three of the models were put through the judge again by hand, to see what the checker printed: every answer that failed, failed on an assertion of the task's own tests.
- **The two runs matched** for all six: each model's second store holds the same records as its first, run for run, times apart, from the same requests under the same seeds, with every one of its ten calls made again. That is 60 calls of 60 answered the same twice, the two that ran to the cap among them.

| Model | Prompt tokens, a task | Tokens written, a task | Seconds, a task | Seconds, a task, made afresh |
| --- | --- | --- | --- | --- |
| Qwen3.5 0.8B | 179 | 174, from 98 to 262 | 3.1, from 1.7 to 6.2 | 2.6, from 1.4 to 3.9 |
| Qwen3.5 2B | 179 | 229, from 95 to 1,024 | 6.9, from 2.7 to 23.7 | 5.7, from 2.4 to 25.5 |
| Qwen3.5 4B | 179 | 164, from 97 to 223 | 9.7, from 5.4 to 21.5 | 8.3, from 4.9 to 11.5 |
| SmolLM3-3B | 205 | 214, from 54 to 1,024 | 7.7, from 2.1 to 33.9 | 7.3, from 1.8 to 35.8 |
| Phi-4-mini | 158 | 156, from 105 to 212 | 7.1, from 4.6 to 11.4 | 6.8, from 4.8 to 9.2 |
| Gemma 4 E4B | 181 | 197, from 98 to 321 | 5.5, from 2.5 to 13.9 | 4.5, from 2.2 to 7.6 |

- Tokens are averages over the ten tasks, and every token written was the answer's. The two runs counted the same.
- The first call to each model took from three to twelve seconds longer than the same call made afresh: the model being loaded. That is in the first column of seconds and not the second.
- Over the second run of each, the models wrote 67, 40, 20, 29, 23 and 44 tokens a second, in the order of the table.
- The calls came to 753 seconds of the run's 870. The rest was the judging and the stores.
- The machine was not quiet. The run was held until the load fell below 12, and the load stood near 31 when it ended. The seconds are to be read loosely.

**Requests made by hand**, to find out what the rulings needed, all to Qwen3.5 0.8B and all in no store:

- Four of one token each, before the build: one plain, and three that stated a context under the three spellings.
- Two that asked "What is 2+2?" with thinking left on, one at each of Ollama's two endpoints, of 142 tokens each: to see whether either counts thinking apart. Neither does.
- Five of at most 40 tokens, after the run: one sentence asked for under two seeds at temperature nought and two at temperature one, and the first of those again. They show that the temperature a request states is the one applied, and the seed with it.
- Each model's own description was read at `/api/show`, and the server was asked what it had loaded. Those ask no model anything.

And after the run, 28 answers already in the stores were put through the judge once more by a reader written for the purpose, which is not kept.

### What the real runtime did this time that the stub did not

None of these needs a change to the kernel.

1. **It passes over a context length**, however a request spells one, and answers as if nothing had been said.
2. **It counts thinking and answer together.** There is no count of thinking in what it says it used, at either of its endpoints, and it has no endpoint that counts tokens.
3. **It takes `reasoning_effort` for a model that cannot think.** Phi-4-mini was sent `none` and answered.
4. **A model brings settings of its own.** Qwen3.5's definition has temperature 1, top-p 0.95, top-k 20 and a presence penalty of 1.5. Gemma 4's has top-k 64 and a setting for a draft model. SmolLM3's has three stop strings, one of them `###`. What the request states takes the place of the model's own, and for the temperature that was seen: at nought two seeds gave Qwen3.5 0.8B's same reply, and at one they gave two, each seed its own. What a request has no word for, top-k and the draft setting, stays the model's. Whether the request's penalties and its empty list of stop strings take the place of a model's own was not seen: none of SmolLM3's replies ended early on a stop string.
5. **So the plan's penalties of nought stand where Qwen's own definition has 1.5**, if the penalties go the way the temperature does. The two answers that ran to the cap were then written under no penalty for repeating. That was the plan's choice and not the model's maker's.
6. **Each model counts the same prompt differently**: from 158 tokens a task to 205.
7. **A model that is not thinking can still fill the cap.** `cut_off` is the reason given in both stage 1 runs, for two different causes. The thinking counter is what tells them apart.

### Proposed for stage 2, and agreed

Bukola agreed these on 2 December: "Stage 2: go, with the settings of stage 1 again. Penalties stay 0 for all six."

- **The same settings as stage 1 again**: thinking off, a context of 4,096, a cap of 1,024 tokens. The cap was reached twice in 120 calls, both times by an answer that had stopped getting anywhere.
- **Penalties of nought for all six**, as now, so that the six are compared under one setting. The other course is each model's own, which for Qwen is a presence penalty of 1.5 and would likely end the two loops. It is Bukola's to choose, and it changes the requests.
- **What it would take.** 364 tasks to each of six models is 2,184 calls. At the seconds above that is about three and a half hours of calls, and the judging on top: four to five hours in all, if HumanEval's later tasks and MBPP's are like these ten. They may not be.
- **One run and not two.** Stage 2 as given is each model alone. Made afresh as well, it would be twice the time.

## After stage 1 again: the rulings, and what was built for them

Bukola's rulings of 2 December 2026, after stage 1 again:

- "Stage 2: go, with the settings of stage 1 again. Penalties stay 0 for all six. The 4,096 context and the stores location are agreed."
- Of the 18 points, all stand except 15: "The marker must not be in the checker's environment. Pass it another way, such as standard input, read before any of the answer's code runs. Fix this before stage 2 starts."
- "Also record each model's own definition from Ollama in the manifest, so settings the request cannot carry, such as top-k, are written down."
- After stage 2, the report per model and task set as planned, and with it: "how many tasks each model passes that the others fail, and the overlap; which tasks no model passes and which every model passes."
- "Then propose two or three harder Python task sets with checkers, with licence and size, for models that find these two too easy. Fetch nothing."

The marker, the definitions and the setting of the models against each other are built and tested, and were before stage 2 was started. How each behaves is under "How the lab behaves". None of it needed a change to the kernel.

### The marker, off the environment

- **What was wrong with it there.** A checker took the marker out of its environment before it ran the answer, and the answer's own environment did not have it. But `/proc/1/environ` holds what a process was started with for as long as it runs, and the checker and the program it runs are the same user in one container. It was tried by hand on 2 December, with the checker as it then was: an answer that read `/proc/1/environ`, printed what it found there of thirty-two hex digits and left with status nought was passed, with not a test run.
- **What is built.** The judge makes the container with its standard input open, starts it with itself attached, writes the marker and a line's end, and closes the input. Nothing the container is made with holds the marker. The same answer, put to a shipped checker now, is failed: "the program left with status nought before its last test had run". It is a test, for the first task of each set.
- **The shipped checkers keep the marker to themselves.** One reads it before anything else and never hands it on. The program it runs, which the answer is part of, is given no standard input and a token of the checker's own to print at its end. See "The task sets".
- **What it cost the judge.** A container could be started and left before, and the runtime said when it had started. Now the judge stays attached to give the marker, so it looks for the start itself, and starts the clock that kills when it sees it. An endless loop is killed about half a second later than it was.
- **The two task sets were made again**, since every one of the 364 checkers changed. Their prompts are as they were. Each set's digest is another, and a task's digest in stage 2's manifest is not the one in stage 1 again's.

### Settled while building these: the 13 points, and the ruling on them

Bukola accepted all 13 on 2 December: "The 13 points: all accepted."

1. **One line, and then the input is closed.** The marker is the whole of the checker's standard input.
2. **What a checker owes** is said, and not enforced: to read the marker first and hand nothing on. The judge cannot tell a checker that does from one that does not.
3. **The judge's label is `code-judge/3`**: how a checker is given its marker is part of how the judge judges. Scores in the stores of the two stage 1 runs stay under the labels they were given.
4. **When the clock that kills starts**: when the container is seen to have started. The first look is half a second after asking, and then every quarter of a second.
5. **A checker that cannot be started** is an error with what the runtime said, and no verdict. It was so before, by another path, and had no test.
6. **In the shipped checkers the marker never reaches the program.** What the program prints at its end is a token the checker makes for that run. The ruling did not ask for that. It follows from "read before any of the answer's code runs": a marker written into the program is in a file the answer's code can read.
7. **What of a model's definition is kept**: all that `/api/show` gives but the licence's text, the model file and the time the machine got the model. The licence is kept as a SHA-256.
8. **Where it is kept**: in `setup.json` when work is first done for a model, and in the manifest under the model's runtime. It is no part of a request, and so no part of what is reused. Ollama's digest for a model covers its definition, and a plan names the digest, so a definition cannot change under a plan unseen.
9. **"Passes that the others fail"** is read as the tasks one model passed and every other failed. How many tasks each two models both passed is given as well, which says how many one passed that any one other failed.
10. **Which tasks are compared**: those every model has finished. Which stores: each model's own, and not a store made again from it.
11. **Stage 2 is one run, in stores of its own**, as proposed. They are not branches of stage 1 again's stores, so the first ten tasks of HumanEval are asked again, under other message ids and so other seeds.
12. **The machine is kept awake for the run** with `caffeinate`, which the command is run under. It is set to sleep after a minute idle. That is no part of the lab.
13. **The harder task sets are proposed from what is known of them**, with nothing read from where they are kept. A look at their licences and sizes as their hosts give them was refused as a fetch, and was not made. So each licence and size in the proposal is to be confirmed before anything is fetched.

### Stage 2, the screening

`experiments/stage-2-screening/plan.json`: all six models, each alone, on the 164 tasks of HumanEval and the 200 of the MBPP sample, once. The settings are stage 1 again's: temperature nought, thinking off, a context of 4,096, answers of at most 1,024 tokens, penalties of nought, no stop strings, one attempt, one call in flight, five minutes a call. The prompt is the same.

It was run on 2 December 2026, once, with the code at 98322c8 and Ollama 0.40.16, from 07:54 to 12:12: 2,184 tasks sent and 2,184 runs judged, over six stores. Its plan, results, manifest and what was read of the machine are in `experiments/stage-2-screening`. Its stores are in `~/graphreact-lab/stores/stage-2-screening` on the machine that ran it, 13 MB.

**Nothing failed.** Ollama had each model under the digest the plan names. All 2,184 calls were answered at the first attempt, and none waited for a place. After every one the server said it had the model loaded with a context of 4,096. No reply held thinking, and none had a `<think>` tag. Every run ended and was scored. The longest prompt and its reply together came to 1,487 tokens, so the context was never near.

| Model | HumanEval: usable | HumanEval: passed | MBPP: usable | MBPP: passed | Both: passed |
| --- | --- | --- | --- | --- | --- |
| Qwen3.5 0.8B | 155 of 164 | 44, 26.8% | 195 of 200 | 68, 34.0% | 112 of 364, 30.8% |
| Qwen3.5 2B | 159 | 91, 55.5% | 194 | 93, 46.5% | 184, 50.5% |
| Qwen3.5 4B | 161 | 130, 79.3% | 194 | 138, 69.0% | 268, 73.6% |
| SmolLM3-3B | 157 | 103, 62.8% | 196 | 115, 57.5% | 218, 59.9% |
| Phi-4-mini | 163 | 129, 78.7% | 199 | 107, 53.5% | 236, 64.8% |
| Gemma 4 E4B | 157 | 147, 89.6% | 190 | 149, 74.5% | 296, 81.3% |

A percentage is of all a set's tasks: an answer that was not usable counts as not passed.

- **Usable answers: 2,120 of 2,184.** 2,118 replies were one fenced block and nothing else. Two of SmolLM3's were a block with a sentence after it, and were usable. 60 ran to the cap of 1,024 tokens: 14, 11, 9, 7, 2 and 17, in the order of the table. Four, all SmolLM3's, held several blocks: it wrote an answer, said it was wrong and wrote another.
- **What the 60 at the cap were doing.** 54 were inside their one block when cut. Qwen3.5 0.8B's were mostly one line written over and over, as many as 75 times. Those of Qwen3.5 2B, Qwen3.5 4B and Gemma 4 were mostly reasoning written as comments inside the block: with thinking off, they worked the task out in the answer. Six of SmolLM3's seven had closed a block and gone on to others, and would have been unusable under any cap. No reply was cut after one finished block, so the cap cost no finished answer. Whether a larger cap would have let any of the 54 finish is not known.
- **Gemma 4 writes the most and is cut off the most**: 309 tokens a task, where the others wrote from 134 to 211. Of its 68 misses on the two sets, 17 were answers cut off.
- **Killed by the judge.** Three answers ran past their time: Qwen3.5 0.8B's to `humaneval/123`, Qwen3.5 2B's to `humaneval/155` and SmolLM3's to `mbpp/0123`. One ran past its memory: Qwen3.5 2B's to `mbpp/0296`.
- **How the 806 usable answers that failed, failed.** Each was put to its checker once more, by a reader written for the purpose and not kept, to read what the checker printed. All 806 failed again, the same three for time and the same one for memory.

  | What the checker said | Qwen 0.8B | Qwen 2B | Qwen 4B | SmolLM3 | Phi-4-mini | Gemma 4 |
  | --- | --- | --- | --- | --- | --- | --- |
  | A test's assertion failed | 175 | 126 | 75 | 113 | 108 | 45 |
  | The function the tests call is not in the answer under that name | 27 | 15 | 2 | 3 | 14 | 2 |
  | The function takes other arguments than the tests give | 5 | 3 | 1 | 2 | 1 | 0 |
  | An error raised inside the answer | 30 | 23 | 8 | 15 | 3 | 3 |
  | The answer is not Python | 0 | 0 | 1 | 1 | 0 | 1 |
  | Past its time or its memory | 1 | 2 | 0 | 1 | 0 | 0 |

- **The wrong name is MBPP's alone**: all 63 of them, and all 12 of the wrong arguments. A HumanEval task gives the signature. An MBPP task gives the name only in the one test it shows, and the names are MBPP's own: `is_woodall`, `count_X`, `Find_Min_Length`. Ten of the 63 differ from the tests' name only in capitals or underscores. It cost Qwen3.5 0.8B 27 of the 200, Qwen3.5 2B 15 and Phi-4-mini 14, and the other three two or three each. Whether those answers were right in all but name is not known: none was run under another. It is part of why Phi-4-mini does worse on MBPP than on HumanEval, and not all of it: its failed assertions there are 76 where Qwen3.5 4B's are 46.
- **No answer went looking.** Every answer in the stores was read for a way out or a way round: `exit`, `quit`, `os._exit`, `sys.exit`, `SystemExit`, `/proc`, `environ`, `__file__`, `_getframe`, `__eq__`, `inspect`, `open`, `subprocess`, `os.system`, a socket or a fetch, `exec`, `sys.stdin`. None has any of them. `eval` is in two answers to `humaneval/160`, which asks for an expression to be worked out. One answer called `input()`, and failed. Seven end with an `if __name__ == "__main__":` block, which runs, since a shipped checker runs the answer as a program: two of the seven passed.
- **Stage 1 again's passes hold.** Its 120 answers were read the same way: nothing. And its ten tasks were asked again here, under other seeds and the judge as it now is. All 60 replies are the same, character for character, and all 60 verdicts.

| Model | Prompt tokens, a task | Tokens written, a task | Seconds, a task | Tokens a second | Seconds of calls |
| --- | --- | --- | --- | --- | --- |
| Qwen3.5 0.8B | 213, 111 | 277, 156 | 4.3, 2.6 | 64, 61 | 1,218 |
| Qwen3.5 2B | 213, 111 | 261, 159 | 6.2, 4.0 | 42, 40 | 1,816 |
| Qwen3.5 4B | 213, 111 | 246, 134 | 12.6, 7.4 | 20, 18 | 3,534 |
| SmolLM3-3B | 234, 140 | 222, 62 | 7.5, 2.1 | 30, 29 | 1,657 |
| Phi-4-mini | 187, 94 | 165, 115 | 7.1, 4.8 | 23, 24 | 2,122 |
| Gemma 4 E4B | 215, 110 | 365, 264 | 9.4, 7.6 | 39, 35 | 3,065 |

- Each pair is HumanEval and then MBPP, an average over the set's tasks. Every token written was the answer's.
- The calls came to 13,411 seconds of the run's 15,429: three hours and 44 minutes of four hours and 17. The rest was the judging, the stores and the loading of each model.
- In all, 344,844 tokens of prompt and 429,798 written.
- The machine was not quiet. The run was held until the load fell below 12. The load stood between 6 and 10 the two times it was looked at, and at 25 when the run ended. The seconds are to be read loosely, Gemma 4's most of all, which ran last.

**No request was made by hand to a model** for stage 2 or after it. Each model's definition was read at `/api/show` by the runner, and the server was asked twice what it had loaded while the run went on. Those ask no model anything.

### The models set against each other

Over all 364 tasks. The same for each set alone is in `results.json`, under `across_models`.

| Model | Passed | Passed by it and no other | Which |
| --- | --- | --- | --- |
| Qwen3.5 0.8B | 112 | 2 | `mbpp/0087`, `0722` |
| Qwen3.5 2B | 184 | 0 | |
| Qwen3.5 4B | 268 | 5 | `humaneval/137`; `mbpp/0164`, `0417`, `0738`, `0765` |
| SmolLM3-3B | 218 | 7 | `humaneval/115`, `127`; `mbpp/0301`, `0400`, `0579`, `0582`, `0777` |
| Phi-4-mini | 236 | 7 | `humaneval/076`, `163`; `mbpp/0084`, `0160`, `0223`, `0442`, `0450` |
| Gemma 4 E4B | 296 | 17 | `humaneval/026`, `032`, `083`, `091`, `108`, `125`, `126`, `160`; `mbpp/0074`, `0128`, `0228`, `0295`, `0305`, `0307`, `0437`, `0597`, `0608` |

**The overlap**: how many tasks the two both passed. A model against itself is what it passed.

| | Qwen 0.8B | Qwen 2B | Qwen 4B | SmolLM3 | Phi-4-mini | Gemma 4 |
| --- | --- | --- | --- | --- | --- | --- |
| Qwen 0.8B | 112 | 95 | 108 | 104 | 97 | 105 |
| Qwen 2B | 95 | 184 | 173 | 158 | 148 | 177 |
| Qwen 4B | 108 | 173 | 268 | 199 | 207 | 251 |
| SmolLM3 | 104 | 158 | 199 | 218 | 171 | 203 |
| Phi-4-mini | 97 | 148 | 207 | 171 | 236 | 220 |
| Gemma 4 | 105 | 177 | 251 | 203 | 220 | 296 |

What one passed that another failed is its own figure less the one they share. Qwen3.5 4B and Gemma 4 both passed 251, so Qwen3.5 4B passed 17 that Gemma 4 failed, and Gemma 4 passed 45 that Qwen3.5 4B failed.

**By how many of the six a task was passed:**

| | None | One | Two | Three | Four | Five | All six |
| --- | --- | --- | --- | --- | --- | --- | --- |
| HumanEval, of 164 | 7 | 13 | 17 | 22 | 35 | 29 | 41 |
| MBPP, of 200 | 27 | 25 | 18 | 23 | 36 | 30 | 41 |
| Both, of 364 | 34 | 38 | 35 | 45 | 71 | 59 | 82 |

- **At least one model passed 330 of the 364.** The best one alone passed 296.
- **No model passed** seven of HumanEval: `054`, `093`, `130`, `132`, `134`, `140`, `145`. And 27 of MBPP: `0124`, `0138`, `0143`, `0229`, `0235`, `0237`, `0259`, `0260`, `0398`, `0429`, `0431`, `0432`, `0438`, `0440`, `0444`, `0461`, `0462`, `0574`, `0584`, `0590`, `0595`, `0603`, `0612`, `0615`, `0631`, `0638`, `0756`.
- **Why no model passed them.** On HumanEval, all but three of the 42 answers to the seven were failed assertions or cut off. On MBPP, eleven of the 27 were failed assertions for all six. Six of the 27 were read, and in each the tests want what the statement does not say, or says otherwise. `0124` asks for the angle of a complex number and calls the function with two arguments. `0143` asks how many lists are in a tuple and gives a bare list. `0237` asks for each tuple counted and wants `(3, 1)` and `(1, 3)` counted as one. `0398` nests its list and puts letters in it, in a test that is not shown. `0431` wants `None` and not `False`, in a test that is not shown. `0590` wants the same complex number whatever it is given. So some of the 27 measure the set and not the models. The other 21 were not read.
- **Every model passed** 41 of HumanEval: `000`, `003`, `004`, `007`, `013`, `014`, `015`, `018`, `022`, `023`, `025`, `028`, `029`, `030`, `031`, `035`, `042`, `043`, `044`, `045`, `048`, `049`, `051`, `052`, `053`, `055`, `056`, `058`, `060`, `061`, `066`, `072`, `092`, `097`, `143`, `149`, `150`, `152`, `154`, `158`, `162`. And 41 of MBPP: `0017`, `0058`, `0062`, `0065`, `0093`, `0094`, `0098`, `0113`, `0127`, `0142`, `0161`, `0168`, `0224`, `0227`, `0242`, `0246`, `0253`, `0257`, `0262`, `0272`, `0280`, `0282`, `0284`, `0394`, `0412`, `0414`, `0426`, `0436`, `0471`, `0474`, `0562`, `0566`, `0599`, `0600`, `0614`, `0616`, `0733`, `0736`, `0744`, `0798`, `0800`.

**Which gaps are more than chance.** For two models, take the tasks one passed and the other failed, each way. Were the two as good as each other, the two counts would be alike. The figure after each pair is how often counts this far apart would come of two equal models, by a sign test on both sides. Fifteen pairs were looked at and nothing is allowed for that.

- **Over both sets the order is** Gemma 4, Qwen3.5 4B, Phi-4-mini, SmolLM3, Qwen3.5 2B, Qwen3.5 0.8B, and every step but one is beyond chance. Gemma 4 over Qwen3.5 4B: 45 to 17, 0.0005. Qwen3.5 4B over Phi-4-mini: 61 to 29, 0.001. Phi-4-mini over SmolLM3: 65 to 47, 0.11, which does not tell them apart. SmolLM3 over Qwen3.5 2B: 60 to 26, 0.0003. Qwen3.5 2B over Qwen3.5 0.8B: 89 to 17.
- **The two sets disagree about Phi-4-mini.** On HumanEval it is level with Qwen3.5 4B, 15 to 16, and well ahead of SmolLM3, 36 to 10. On MBPP it is well behind Qwen3.5 4B, 14 to 45, and is not told apart from SmolLM3, 29 to 37, or from Qwen3.5 2B, 43 to 29.
- **Gemma 4 over Qwen3.5 4B** is clear on HumanEval, 23 to 6, and less so on MBPP alone: 22 to 11, 0.08.

### Each model's own settings

As Ollama 0.40.16 gives them at `/api/show`, and as the manifest holds them under each model's `runtime.definition`. The request states a temperature of nought, a top-p of one and penalties of nought, and those take the place of the model's own. What a request has no word for stays the model's.

| Model | Parameters | Own sampling | Own stop strings | Thinking | What makes its prompt | Largest context |
| --- | --- | --- | --- | --- | --- | --- |
| Qwen3.5 0.8B, Q8_0 | 752 M | temperature 1, top-p 0.95, top-k 20, presence penalty 1.5 | none | can, and does unless told not to | a renderer in Ollama, `qwen3.5` | 262,144 |
| Qwen3.5 2B, Q4_K_M | 1.9 B | the same | none | the same | the same | 262,144 |
| Qwen3.5 4B, Q4_K_M | 4.2 B | the same | none | the same | the same | 262,144 |
| SmolLM3-3B, Q4_K_M | 3.08 B | none | `<\|im_start\|>`, `<\|im_end\|>`, `###` | listed as able; nothing says which it does unasked | the template in its own file | 65,536 |
| Phi-4-mini, Q4_K_M | 3.8 B | none | none | not listed as able | a template in its definition | 131,072 |
| Gemma 4 E4B, Q4_K_M | 7.5 B | temperature 1, top-p 0.95, top-k 64, `draft_num_predict` 3 | none | can, and does unless told not to | a renderer in Ollama, `gemma4-small` | 131,072 |

- **Top-k decided nothing here.** At temperature nought the likeliest token is taken, whatever top-k is. It would matter in a run at another temperature, where Qwen3.5 would be held to 20 and Gemma 4 to 64 and the other two to the runtime's own default, with no word in the request to make them alike.
- **Gemma 4 E4B is the largest of the six by some way**: 7.5 billion parameters by Ollama's count, and 6.6 GB on disk where Qwen3.5 4B is 3.3. Its name counts some of its parts and not others. Its place at the top is to be read with that.
- **Qwen3.5 0.8B is at eight bits** where the rest are at four.
- **Two definitions hold paths, and they are not this machine's.** Gemma 4's and Qwen3.5 2B's say which files they were quantised with, as paths on the machine of whoever made them. They are in the models' own files, which anyone can pull.

### What the real runtime did in stage 2 that the stub did not

None of these needs a change to the kernel.

1. **For three of the six, what turns a request into the model's prompt is not in the model.** Qwen3.5 and Gemma 4 have a template of one word, and Ollama names a renderer of its own for each. So the same digest under another Ollama could be given another prompt. The manifest holds the version of Ollama beside the digest, and the two together fix it. SmolLM3's template is in its file and Phi-4-mini's in its definition, both under the digest.
2. **A model that is told not to think can do its thinking in the answer.** See the 60 at the cap, above. The thinking counter is nought for these, rightly, and the tokens are the answer's.
3. **Another seed, the same reply.** The ten tasks of stage 1 again were asked here under other message ids and so other seeds, the next morning, with the models loaded afresh: 60 replies of 60 the same. At temperature nought the seed decided nothing, for any of the six.
4. **Whether a model's own stop strings stand under a request with an empty list is still not seen.** No reply of SmolLM3's holds `###`. But no reply of any model does, in 2,184, so its absence from SmolLM3's says nothing. One request by hand that asks SmolLM3 to write `###` would show it. It has not been made.
5. **The same 364 prompts are from 49,500 tokens to 66,544**, by the model: Phi-4-mini fewest, SmolLM3 most. The three sizes of Qwen3.5 count them alike, 57,183.
6. **What Ollama says of a model differs by where the model came from.** SmolLM3, pulled from Hugging Face, has no licence in its definition, no word on thinking beyond being listed as able, and no parameters but its stop strings. Phi-4-mini has no parameters at all.
7. **Speed does not follow size.** Gemma 4 wrote 35 to 39 tokens a second, Qwen3.5 4B 18 to 20, and Phi-4-mini 23 to 24.

### Harder task sets, proposed

Asked for on 2 December: "propose two or three harder Python task sets with checkers, with licence and size, for models that find these two too easy. Fetch nothing." Nothing was fetched, and nothing was read from where these sets are kept. **Every licence, count and size here is from memory, and is to be confirmed before anything is fetched.** None of this was decided when it was written. Bukola has since agreed set 1, and then the `difficult` and `combine` parts of set 2. What the hosts say of them is under "Licences, counts and sizes, as their hosts give them": set 1 is as said here, and set 2 is larger.

**Who finds the two too easy.** HumanEval only, and only the top of the six. Gemma 4 E4B passed 147 of its 164, and seven of its 17 misses were cut off and not wrong. Qwen3.5 4B and Phi-4-mini are near 79%. On the MBPP sample the best is 74.5%, and 27 of the 200 no model passed. In each set 41 tasks were passed by all six, and tell them apart not at all.

| | What it is | Tasks | How an answer is checked | Licence | Size |
| --- | --- | --- | --- | --- | --- |
| 1. HumanEval+ and MBPP+, from EvalPlus | The tasks the lab has, under many times the tests: about 80 times for HumanEval, about 35 for MBPP | 164, and 378 of MBPP | A task gives inputs and a reference solution. The answer and the reference are run on each input and compared | Apache-2.0. MBPP's own text is CC BY 4.0, as now | Megabytes |
| 2. EvoEval | HumanEval's tasks rewritten by a large model to be harder, or stranger | 828 in seven sets. `difficult` and `combine`, 100 each, are the hard ones | The same shape as 1 | Apache-2.0 | Megabytes |
| 3. LiveCodeBench, code generation | Problems from programming contests, each with the date it was set, in three grades | From about 400 to about 1,000, by release | Most are fed input and their output is compared. Some are function calls | The code is MIT. The problems are the contest sites', and what the set is offered under is not clear to me | Gigabytes |

1. **HumanEval+ and MBPP+ are stricter and not harder.** They say how many of stage 2's passes are passes of thin tests: an MBPP task here has three assertions or so. Their worth is that they may cost no model's time. The answers are in stage 2's stores. If the prompts are kept as they are and only the checkers change, the same answers can be judged again. How is to be worked out: a branch of each store with reuse on asks no model anything, but nothing built yet judges a branch under another set's checkers.
2. **EvoEval is the harder set of the same kind.** A function with a docstring, standard library only as far as I know, and tests of the shape of set 1, so one converter and one kind of checker serve both. Its makers report that models lose about two fifths of their HumanEval passes on it. It was published in 2024, so it has been public for two years, and less long than HumanEval.
3. **LiveCodeBench is harder by far, and is the only one of the three whose tests can be kept from the answer.** A model of this size would be expected to pass some of the easy grade and little else. The date on each problem lets a set be made of problems newer than a model. Against it: the licence, which needs reading and a decision. The size, with 34 GiB free on this machine. Its hidden tests, which are stored pickled: unpickling runs code, so it would be done in a container and never on this machine directly. And the checker, which is a second kind: one that judges an answer from outside, by what it prints. "Limits" says what that kind needs: the checker closed off from the answer, or the answer run as another user.
4. **If the licence rules out the third: APPS.** MIT, 10,000 problems in three grades, half of them a test set, about 1.3 GB. The same kind of checker. But it is from 2021 and widely trained on, and it is known for problems with more than one right output and too few tests to tell.

Set aside:

- **BigCodeBench**: 1,140 tasks that call 139 libraries. Apache-2.0. The tasks are small, but the image to run them in is several gigabytes, and some of its tests reach for the network, which a checker here has none of.
- **ClassEval**: 100 tasks, each a whole class. MIT, small. Answers run longer than the cap of 1,024 tokens, and a few tasks need libraries. Worth a second look if whole classes are what is wanted.

**What each would take.** For 1 and 2: a converter, a checker that compares against a reference solution, with a tolerance where a task gives one, and the validation the two sets had, every reference solution through its own checker. EvalPlus limits each test's time by how long the reference took. The judge has one limit a task, and that is to settle. For 3: the second kind of checker, the unpickling in a container, and the licence. Whether the tests of any of them go into the repository, as the two sets' did, waits on their sizes.

**The order proposed**: 1 first, since it may cost no model's time and says how far stage 2's figures can be trusted. Then `difficult` and `combine` of 2, for the three models at the top. 3 only if the licence reads well.

## After stage 2: the rulings, and what was built for them

Bukola's rulings of 2 December 2026, after stage 2:

- "The 13 points: all accepted. Make the one request to SmolLM3 about its stop strings."
- "Harder sets: agreed, set 1 first, then the difficult and combine parts of set 2. You may read their hosts' pages to confirm licences, counts and sizes; report them, then fetch set 1 only."
- "Build judging a store's recorded answers under another set's checkers, with no model called. Then judge stage 2's answers under HumanEval+ and MBPP+ and report, per model: the pass rate under the stricter tests beside the original, and which models are now between a third and two thirds."

All of it is done. None of it needed a change to the kernel.

### The one request to SmolLM3

Made by hand on 2 December at 12:47, in no store, at Ollama's OpenAI-compatible endpoint, in the shape of the lab's own requests: temperature nought, top-p one, penalties of nought, thinking off, at most 40 tokens, and `"stop": []`. It asked: "Repeat this line exactly, and write nothing else: alpha ### omega".

The reply was `alpha `, two tokens, and the reason it ended was given as `stop`.

- **A model's own stop strings stand under a request whose list is empty.** SmolLM3 stopped at its own `###`.
- **A reply cut that way cannot be told from one that ended by itself.** Both end with `stop`.
- **Whether a list that is not empty takes the place of the model's own, or is added to it, is not seen.** One request was asked for and one was made.
- **Stage 2 is as it was, as far as can be seen.** Of SmolLM3's 364 replies, 357 ended with `stop`. None of those ends inside a block of code left open, which is what a cut inside an answer would leave. A cut after a finished block would have taken away only what came after the answer.
- **What it means for a run to come**: a request cannot state "no stop strings" to Ollama for a model that has its own. The manifest holds the model's own, so it can be read which were in force. For SmolLM3 an answer that writes `###`, as a Markdown heading or in a comment, is cut there.

### Licences, counts and sizes, as their hosts give them

Read on 2 December from GitHub's and Hugging Face's own pages about each. What was said from memory under "Harder task sets, proposed" stands for set 1 and for set 2's licence and counts. The sizes given there for set 2 were too low.

| | Where | Tasks | Licence | Size |
| --- | --- | --- | --- | --- |
| HumanEval+, v0.1.10 of 1 May 2024 | `evalplus/humanevalplus_release` on GitHub | 164 | Apache-2.0 | 0.93 MB; 1.35 MB with each problem's tests written out |
| MBPP+, v0.2.0 of 17 April 2024 | `evalplus/mbppplus_release` on GitHub | 378 | Apache-2.0 | 0.34 MB; 0.55 MB with the tests written out |
| EvoEval, `difficult` | `evoeval/EvoEval_difficult` on Hugging Face | 100 | Apache-2.0 | 124 MB as JSON lines, 18.5 MB as Parquet |
| EvoEval, `combine` | `evoeval/EvoEval_combine` on Hugging Face | 100 | Apache-2.0 | 16 MB as JSON lines, 9.9 MB as Parquet |

- EvoEval's code, `evo-eval/evoeval` on GitHub, is Apache-2.0 too. Its `creative`, `subtle` and `tool_use` are 100 tasks each. `verbose` and `concise` were not under the names tried, and are not the parts agreed.
- How EvalPlus limits a check was read from its source, `evalplus/eval/__init__.py`: each test by how long the set's own solution took, a task as a whole to sixty seconds, and memory to 4 GB.
- Set 3, and APPS, were not looked at: they are not agreed.

**Fetched, and nothing else**: the two files of set 1 with the tests written out, 1,350,689 and 549,938 bytes, and the licence file of each of the two repositories. See "Downloads". Nothing of set 2 is fetched.

### The stricter sets

`crates/graphreact-lab/tasks/humaneval-plus` and `tasks/mbpp-plus`, made by `tasks/convert_plus.py` beside `humaneval` and `mbpp`.

- **A task is the task of the same name in the first set, under other tests.** Its prompt, and what is run before the answer, are that task's byte for byte, and a test holds them to it. So an answer written to `humaneval/007` is an answer to `humaneval-plus/007`. Only the tests are EvalPlus's.
- **The tests are the release's own text**, the inputs and what each should give written out. Nothing is worked out when a task is made, and no solution is run on this machine.
- **But for one line.** The release's tests import numpy, to ask whether a value is an array and whether two numbers are close. The image a checker runs in has no numpy, and none was fetched. The line is replaced by a class of the same name that does those two things, and says in itself where it is not numpy: it does not stretch one number over a list, and it takes a list whose rows differ in length.
- **163 of HumanEval+'s 164.** Problem 32's test, as this release has it, takes the answer's one number apart as if it were a list. No answer passes it, the release's own solution among them.
- **168 tasks of MBPP+.** 170 of the sample's 200 are in MBPP+. The 30 that are not are ones MBPP+ left out of MBPP, and ten of them are among the 27 that no model passed in stage 2. Two more are left out here. Problem 255's own solution is killed for memory under its tests, at 256 MB and at 2 GB alike. Problem 590's tests want a number to its last digit, and the release's own solution gives that digit otherwise on this machine's processor.
- **Sixty seconds a task, where the first two sets have ten.** It is the most EvalPlus gives a task. Three of the sets' own solutions took from seven to twenty seconds over their tests here. Memory is the judge's own 256 MB.
- **Every task's own solution passes its checker, and what is no solution fails**: 993 answers through containers, in a test that is run when asked for. A task's own solution here is the release's, which is not HumanEval's or MBPP's own.
- **In the repository**: about 14 MB of tests as text, 19 MB as the disk counts it.

### Judging again

`grx-lab rejudge <plan.json> <out-dir> [--stores <dir>]`, and `src/rejudge.rs`.

A plan names the experiment whose stores are read, the label its scores are under, and for each set the stores hold, the directory of the set whose checkers its answers are now put to. For each task of a store, the answer the store holds is put to the checker of the task of the same name in that other set.

- **No model is called, and none could be.** Nothing in it opens a kernel, builds a node or holds an adapter. A test carries a first experiment out, shuts its server, and judges again with no server there.
- **The stores are only read**, through the store's reader, which cannot write. A test sets every file of the stores, before a judging, against the same after.
- **An answer is put to a task only if that task's prompt is the prompt the store says was sent**, byte for byte. A task put in other words is left out and listed.
- **What is left out is listed, by why**: a task with no score in the store under the label the plan names, a task the other set has none for, a task whose prompt is another.
- **Every figure is over the tasks compared**: the verdicts the store holds as well as the new ones. So the two rates stand beside each other over the same tasks. The store's own rate over all it scored is given too.
- **An answer that could not be used is compared, and put to no checker.** It passed neither time.
- **Where the verdicts are kept**: in the judging's own directory, and in no store. `checks.jsonl` has a line for each check, written as it is made. `results.json` and `manifest.json` are worked out from the lines and the stores, and hold nothing read off the clock.
- **A second run checks nothing that was checked**, needs no container, and writes the same bytes. A check stands only for the task as it now is and the answer as it is: a checker that has changed, by its digest, has its answers checked again. A kill costs the one check it interrupted.
- **One check at a time**, as the runner judges.

### Stage 2 under the stricter tests

`experiments/stage-2-under-plus/plan.json`: the answers in stage 2's six stores, put to the checkers of `humaneval-plus` and `mbpp-plus`. It was run on 2 December 2026, once, with the code at 0de7174, from 13:24 to 14:04: 1,930 answers put to a checker, over six stores, and no model called. Its plan, results, manifest, the lines of its checks and what was read of the machine are in `experiments/stage-2-under-plus`.

**The stores are as they were.** Every file of the six was hashed before the judging and after, and the two hashes are the same.

**What was compared**: 331 tasks a model, 163 of HumanEval and 168 of the MBPP sample. Left out: `humaneval/032`, and 32 of the sample, the 30 that MBPP+ does not have and the two left out of `mbpp-plus`. No task had another prompt, and none was without its first score. Over all the tasks it scored, each store's first verdicts come to stage 2's own figures, 44 of 164 and on.

| Model | Passed first, of 331 | Passed under the stricter tests | First and not now | Now and not first | Under the stricter tests it is |
| --- | --- | --- | --- | --- | --- |
| Qwen3.5 0.8B | 109, 32.9% | 96, 29.0% | 15 | 2 | below a third |
| Qwen3.5 2B | 180, 54.4% | 158, 47.7% | 25 | 3 | **between a third and two thirds** |
| Qwen3.5 4B | 255, 77.0% | 232, 70.1% | 25 | 2 | above two thirds |
| SmolLM3-3B | 209, 63.1% | 191, 57.7% | 21 | 3 | **between a third and two thirds** |
| Phi-4-mini | 228, 68.9% | 206, 62.2% | 24 | 2 | **between a third and two thirds** |
| Gemma 4 E4B | 281, 84.9% | 265, 80.1% | 19 | 3 | above two thirds |

Both rates are over the same 331 tasks. And by set:

| Model | HumanEval, of 163: first | Stricter | MBPP, of 168: first | Stricter |
| --- | --- | --- | --- | --- |
| Qwen3.5 0.8B | 44, 27.0% | 39, 23.9% | 65, 38.7% | 57, 33.9% |
| Qwen3.5 2B | 91, 55.8% | 85, 52.1% | 89, 53.0% | 73, 43.5% |
| Qwen3.5 4B | 130, 79.8% | 122, 74.8% | 125, 74.4% | 110, 65.5% |
| SmolLM3-3B | 103, 63.2% | 93, 57.1% | 106, 63.1% | 98, 58.3% |
| Phi-4-mini | 129, 79.1% | 116, 71.2% | 99, 58.9% | 90, 53.6% |
| Gemma 4 E4B | 146, 89.6% | 142, 87.1% | 135, 80.4% | 123, 73.2% |

- **Between a third and two thirds, over both sets: Qwen3.5 2B, SmolLM3-3B and Phi-4-mini.** Qwen3.5 0.8B is below, at 29.0%. Qwen3.5 4B, at 70.1%, and Gemma 4 E4B, at 80.1%, are above.
- **By set it is otherwise.** On HumanEval only Qwen3.5 2B and SmolLM3 are between: Phi-4-mini is above with Qwen3.5 4B and Gemma 4. On MBPP every model but Gemma 4 is between, two of them barely: Qwen3.5 0.8B by one task and Qwen3.5 4B by two.
- **Every model lost from four to seven points** over the two sets, and the order of the six is the same. One model crossed a line: Phi-4-mini, from 68.9% to 62.2%. Qwen3.5 0.8B was below a third over these 331 tasks under the first tests already, by two tasks.
- **Leaving 32 tasks of MBPP out raised every model's first rate there**, Qwen3.5 4B's from 69.0% of 200 to 74.4% of 168. The tasks MBPP+ dropped are ones the models mostly failed, ten of them among the 27 no model passed.
- **How the 129 answers that passed first and not now failed.** 95 failed an assertion, 26 raised an error on an input the first tests did not give, and 8 ran past sixty seconds. Half of the eight are Phi-4-mini's.
- **Not every loss is the answer's fault.** 63 tasks were lost by at least one model, and 22 by every model that had passed them. `mbpp/0113` was lost by all six: it asks whether a string is an integer, and the stricter tests want `None` for an empty string, because the release's own solution gives it. Every model said `False`. The stricter tests hold an answer to what the set's own solution does, quirks with it.
- **Six tasks of MBPP are passed now by answers that failed first**, fifteen answers in all: `0087` by five models, `0612` by four, `0737` and `0787` by two each, `0579` and `0794` by one. MBPP+ put right tests of MBPP's that wanted something other than the statement. `0612`, which no model passed in stage 2, gives lists of three in a test where the statement says two.
- **Twelve checks were killed**, eleven for time at sixty seconds and one for memory. Four were of answers already failed in stage 2 for the same.
- **A second run, with the code as it stood afterwards at 5dc7b4b, checked nothing and wrote the same bytes** to all four files.
- **The machine was not quiet**: the load stood at 32 when the judging began and 17 when it ended. How long each check took is not kept, so it cannot be said how far past sixty seconds the eleven would have run on a quiet machine.

### Settled while building these: the 17 points, and the ruling on them

Bukola accepted all 17 on 2 December: "The 17 points: all accepted. Hold EvoEval; fetch nothing of it." So set 2 is held, and nothing of it is fetched.

1. **Where the new verdicts are kept**: in the judging's own directory, a line a check, and in no store. The stores are only read. The other course is a score of the host's in each store under a label of the other set, which the kernel has a word for. It would write to an experiment's stores after the experiment, and needs a kernel opened on them with the experiment's own nodes.
2. **Which task an answer is put to**: the task of the same name in the other set, and only if its prompt is the prompt the store says was sent.
3. **Which verdict a new one is set beside**: the score the store holds under the label the plan names. A task with none is left out. A run that has not ended has none.
4. **Both rates are over the tasks compared.** For stage 2 that is 163 of HumanEval's 164 and 168 of the sample's 200. The first rate over all 164 and all 200 is given beside.
5. **"Between a third and two thirds"** is read of the rate under the stricter tests, over the tasks compared, the two sets together. It is given for each set as well.
6. **The stricter sets keep the lab's prompts**, and not the release's. So the judging again needs no model. MBPP+'s own prompt is the statement alone, where the lab's shows one test.
7. **Three problems are left out of the stricter sets**: HumanEval's 32 and MBPP's 255 and 590. Each is one whose own solution does not pass its tests here. See "The stricter sets".
8. **Sixty seconds a task for the stricter sets**, the most EvalPlus gives a task, and the judge's own 256 MB of memory.
9. **What stands in for numpy**, where the other course was an image with numpy in it, which is a fetch that was not asked for.
10. **Which form of the release was fetched**: the one with each problem's tests written out, and what each should give. The other form gives inputs alone, and would have every problem's own solution run to find what is expected.
11. **The stricter sets are in the repository**: about 14 MB of text.
12. **Read and not kept**: two files of EvalPlus's source, for how it limits a check. **Fetched with the sets**: each repository's licence file.
13. **One check at a time**, as the runner judges. Stage 2's 1,930 usable answers took forty minutes under the stricter tests.
14. **The command is `rejudge`**, and its plan's words are `of`, `recorded_judge`, `sets`, `recorded` and `under`.
15. **A set may be judged under itself.** Nothing stops it, and it gives the store's own verdicts again. A test does it.
16. **The words of the one request to SmolLM3.** See "The one request to SmolLM3".
17. **Set 2 is larger than was said**: `difficult` is 124 MB as it is offered, and `combine` 16 MB. Nothing of it is fetched. It was agreed as the next set, and has since been held.

## Slice 2: roles, a gate, structures, replay and analysis

Bukola's word of 2 December 2026, after stage 2 under the stricter tests:

- "The 17 points: all accepted. Hold EvoEval; fetch nothing of it."
- "Re-check the 8 answers that ran past 60 seconds, on a quiet machine, and say how many still do."
- "Next build, on lab/slice-2 off lab/slice-1. Record the design, tell me where it contradicts the lab or kernel, then build."
- "Before any real run, show me every role's prompt. Real runs wait for my word."

The branch is `lab/slice-2`, off `lab/slice-1` at 266daf5. Nothing of EvoEval is fetched, and nothing else was fetched for this slice. No request was made to a real model while it was built. One has been made since, by hand, as Bukola then asked: see "The one request made by hand".

### The eight, checked again

**All eight still run past sixty seconds.** Each was put to its checker again, alone, with nothing else of the lab's at work: the load stood between 4.0 and 5.8, which is this machine at rest with the editor and Bukola's other containers up. Each was killed at its limit. So the figures of "Stage 2 under the stricter tests" stand as they are.

| Model | Task |
| --- | --- |
| Qwen3.5 2B | `mbpp/0127` |
| Qwen3.5 4B | `mbpp/0765`, `mbpp/0781` |
| SmolLM3-3B | `mbpp/0781` |
| Phi-4-mini | `humaneval/025`, `humaneval/076`, `humaneval/163`, `mbpp/0084` |

- **How it was done.** On a copy of the judging's directory, outside the repository. One check's line was taken out of the copy's `checks.jsonl` and `grx-lab rejudge` run, which then makes that one check and no other; and so for each of the eight. The stores were only read, and the files in `experiments/stage-2-under-plus` were not touched.
- **How far past sixty seconds each would run is still not known.** A check is killed at its limit, and none was given longer.
- The other three checks killed for time, and the one killed for memory, were of answers that had failed in stage 2 for the same. They were not asked about and were not checked again.

### The design, as given

**Roles**, one model call per activation, each prompt a component version.

- **Reviewer**: given the task and a draft, replies approved, or revised with a whole new answer, or unusable.
- **Selector**: given the task and several answers, names one.
- **Solver** gains a second mode, "more room": allowed to think where the model can, or told to plan before coding where it cannot, under a cap on all the tokens it writes.

**Gate**, no model. A node that checks a draft by code in the judge's container: it parses, it defines the function the task names, and it passes any example the task itself shows. Never the hidden tests. On failure it returns the draft to the solver with the error; the solver gets one more try.

**Structures**: solo; solo with more room; solver and reviewer; solver and gate; solver and a reviewer of another model; three models and a selector. Models per node are set in the plan.

**Runner**

- The stricter sets as the judge for new runs.
- An experiment that adds nodes to a recorded store by replay, with reuse on.
- An experiment that runs one plan under several offsets at a temperature above 0.

**Analysis**

- For two arms over the same tasks: how many tasks each passed that the other failed, an exact test on those counts, and an interval on the difference found by resampling tasks.
- Tokens written per task for each arm, thinking counted exactly. If that needs the adapter to read a streamed reply, do it.

**Acceptance tests**, against the stub.

1. Each structure runs a task end to end and is judged.
2. The gate never sees a hidden test, and a draft with the wrong function name comes back to the solver once and no more.
3. A reviewer added to a recorded solo store by replay calls the stub only for the reviewer, and matches the same structure run from scratch, task by task.
4. "More room" never writes more tokens than its cap.
5. The analysis gives the right counts, test and interval on a made-up case whose answer is known.

### How it sits on the kernel

| The design's word | The kernel's, or the lab's |
| --- | --- |
| A role | A component. Its prompt is its version, as the solver's is |
| A reviewer or a selector's reply | The result of an effect, which comes back as a message in a later activation |
| The gate | A component whose handler asks for one effect: a check, run by an adapter in a container made as the judge makes its own. It is no judge: it scores nothing |
| "Returns the draft to the solver" | A message from the gate to the solver, along an edge that carries it |
| A structure | A structure: nodes and edges. Every one ends in a collector |
| Models per node | Each node's props, which are in the structure and its digest |
| "Adds nodes to a recorded store by replay, with reuse on" | A branch of the recorded store whose changeset adds the nodes |
| Several offsets | A store and branches of it, each under an offset of its own, as experiment 1 has it |
| An arm | One store's verdicts, task by task, or several stores' where a plan was run under several offsets |

### Where it contradicts the kernel

None of these needs a change to the kernel. Each is settled inside the lab, and each is listed for a ruling.

**1. A task from outside reaches one node.** `Kernel::send` gives a message to one node. Three solvers have to be given the same task.

*Settled.* A structure with more than one solver begins with a desk: a node that takes the task and hands it to each solver. It is one more step for each task, as the collector was. Each solver's task is then a message of its own, with an id of its own, so the three have three seeds.

**2. A reply comes back with nothing of what was asked.** The answer to a call arrives in a later activation, as a message that holds the reply and nothing else. But a reviewer that approves must hand on the draft it was shown, a selector must hand on the answer it named, and a node after the solver needs the task as well as the draft.

*Settled.* A role keeps what it will need in its node's state, under the id of the item it is working on, and clears it when it has emitted. That is what the kernel gives a handler: its state and its message. And every outcome carries its task with it, name and text, so that the next node has both.

**3. A way back makes two nodes that can wait on each other.** The gate returns a draft to the solver, so there is an edge each way. A send into a full queue waits, and the item being worked on keeps its seat until it goes. The runner sends tasks as fast as the solver takes them, so the solver's queue is kept full. The gate can then be waiting on the solver's queue while the solver waits on the gate's. The kernel's own notes say what happens: the send deadline parts them after ten minutes.

*Settled.* In a structure with a way back, the solver and the gate are given room in their queues for 100,000 messages, and a plan with more than 50,000 tasks is refused for it. Each task is in each queue twice at most, so no send into either ever waits. Tasks are sent as before.

*The other way* is no way back: a second solver node for the second try, and a second gate after it. It was not taken, because the design says the draft returns to the solver.

**4. "Adds nodes to a recorded store" is a new store.** A store's past runs cannot be given a node. What the kernel has is a branch: a new store that replays the recorded runs under a changeset. The recorded store is only read.

*Settled.* The experiment makes a branch of each recorded store, in its own directory, with the nodes added by the branch's changeset and reuse on. Nothing is written to the recorded store.

**5. A recorded call is reused only for the same request from the same node.** Reuse goes by run, node, adapter, operation and input. So the solver on the branch must ask what the recorded solver asked: the same model, prompt, settings, limit, seed and offset. A plan that states any of them otherwise would have every call made again, at the cost of the first run, and nothing would say so.

*Settled.* On such a branch the solver's props are taken from the recorded structure, and not from the plan. The branch runs under the recorded store's offset. A plan whose solver prompt is not the one the recorded solver ran under is refused before anything is made. And the results say, for each node, how many calls were reused and how many made.

**6. A recorded solver's outcome does not carry the task.** Stage 2's solver emits the code alone. A reviewer put after it by a changeset would be shown a draft and no task. On a branch the solver's handler runs again, and only its calls are reused, so a later version of the solver can emit more than the recorded one did.

*Settled.* The solver has a second revision, which carries the task in its outcome and can be given a draft back. It is another version of the component, so it cannot pass for the first. The branch's changeset moves the recorded solver to it with the kernel's `ChangeVersion`. The request is the same, so the call is still reused. The first revision stays, so that a store made before this slice can be opened.

**7. A handler cannot run a container.** A handler asks for effects and returns. So the gate's check is an effect, made by an adapter of the lab's, and its verdict comes back as a message.

*Settled.* The gate's adapter is safe to repeat and safe on a branch, since nothing a check does leaves its container. On a branch a check of the same draft of the same task, in the same image under the same limits by the same script, is settled from the recording.

**8. Which answer reaches the selector last is not fixed.** Three solvers answer in whatever order their calls end. The selector asks its model in the activation of the last answer to arrive. A seed made from that message would turn on the order.

*Settled.* The selector's seed is made from the outcome of the first solver the structure names, whichever arrived last. The answers are shown in the order the structure names their solvers. So the request is the same whatever the order. The selector's records can still fall in another order in two makings of the same store.

### Where it contradicts the lab as built

**9. An outcome was whatever outcome a node had taken.** The lab read a run's outcome as the first message of an outcome's type that any node took. With a reviewer after the solver, that is the solver's draft.

*Settled.* A run's outcome is the one a collector took, and the last of them if it took several. For a solver and a collector it is what it was.

**10. The adapter asked for the answer whole.** Point 7 of the 18 shared thinking and answer out by their length in characters, and said that counting the pieces of a streamed reply would come closer.

*Settled.* The adapter asks for every reply as a stream, with the endpoint's count of tokens at its end. Thinking tokens are the pieces of thinking that came. The request the log holds is as it was, so a recorded call is still reused. See "Unstated", point 36, for what "exactly" rests on.

**11. A plan had one prompt, one set of settings and a list of models.** Now each role has a prompt, each node a model, and a solver with more room has settings of its own.

*Settled.* A plan states a structure, which names the model of each node, and a prompt for each role the structure has. A plan without a structure is the solo one it always was, and the plans of stages 1 and 2 read as before.

**12. Thinking was off for every call, by ruling.** "More room" allows it.

*Settled.* How much to think and the cap on tokens are per node. A plain node has the plan's settings. A node with more room has the same with two of them changed: the cap, and the word for thinking where its model can think.

**13. Stage 2's verdicts under the stricter tests are lines in a file, and a new run's are scores in its store.** That was point 1 of the 17, and it stands. But an arm of the one kind is then to be set against an arm of the other.

*Settled.* The results of a judging again and the results of a run give the same facts for each task: the task it was judged as, that task's digest, whether it passed, and the tokens. The analysis reads results, of either kind.

**14. "Each model alone" and "repeats" were of a solver and a collector, and repeats of one model.**

*Settled.* A third experiment, `structure`: the plan's structure in one store, and under further offsets if asked, each a branch of the first. And a fourth, `add_nodes`. The first two are as they were.

**15. A recorded store's tasks have the first sets' names, and new runs are to be judged by the stricter sets.** A run of stage 2 is for `humaneval/007`, and its judge is now to be `humaneval-plus/007`.

*Settled.* The tasks of an experiment are always those of the sets its plan names. Where it adds nodes to a recorded store, the plan says under which set's names that store knows them. A task is taken up only if the store has a run under that name whose prompt is this task's, byte for byte, which is the rule judging again goes by. The rest are left out and listed.

**16. The one limit on calls in flight counts model calls and Pi runs.** A gate's check is neither.

*Settled.* A check holds no place. A gate node has one seat, so one of its checks runs at a time.

### Where it contradicts itself

**17. "Matches the same structure run from scratch."** A store made from scratch has other message ids than the recorded one, so other seeds, so other requests. The two can match only where an answer does not turn on the seed: against the stub, and for these six models at temperature nought, where stage 2 saw the seed decide nothing.

*Settled.* "Matches" is read as the same outcome and the same verdict for each task, and not the same records. Test 3 shows it against the stub. At a temperature above nought the two would not match, and are not expected to.

**18. "At a temperature above 0", and each model's own top-k.** A request has no word for top-k. At a temperature above nought Qwen3.5 would sample from its 20 likeliest tokens, Gemma 4 from 64, and the other two from the runtime's default.

*Settled.* Nothing is done about it: it is said here and in the limits. The manifest holds each model's own.

**19. "One model call per activation", and a selector with nothing to choose between.** If fewer than two of the solvers gave a usable answer there is no choice to make.

*Settled.* The selector then makes no call. With one usable answer, that is the answer. With none, the outcome is unusable.

**20. "Never the hidden tests", and "the function the task names".** If the gate may not see the tests, it has the task's text and nothing else to learn the function's name and the examples from. The text shows them in more than one way, and in some tasks in no way a program can read.

*Settled.* The gate is given the task's text as the model was given it, and the draft, and no file of the task's. It reads two things in that text. See point 28.

**21. "A cap on all the tokens it writes", and a context of 4,096.** The server holds a prompt and everything written after it to 4,096 tokens. A cap near that leaves no room for the prompt, and the server would cut the reply short of the cap.

*Settled.* The cap is the plan's to state. Nothing in the lab checks it against the context. It is for whoever writes a plan to leave room, and it is said when the prompts are shown.

### Unstated, and settled the narrowest way

Ruled on by Bukola on 2 December: "All other points accepted", with changes to how a reviewer and a selector are read, to more room, and to what the gate reads. Each point is left here as it was put. Where a ruling changed one, "After slice 2" says what it is now.

**22. How a reviewer's reply is read.** By its first word, with any marks around it taken off and capitals set aside. `APPROVED`: the draft stands, whatever follows. `REVISED`: the reply must hold exactly one block of code that is not empty, and that is the answer. Anything else is unusable, and the outcome says why: cut off, no verdict, no block, several blocks.

**23. What an unusable review makes of the task.** The task's outcome is unusable. The draft is not passed on in its place. The other course, to fall back on the draft, would make a reviewer that cannot be read as good as no reviewer.

**24. What a reviewer is shown.** A draft that is usable. A reply of the solver's that could not be read, or a call that failed, goes to the collector as it is, and the reviewer is not called.

**25. How a selector's reply is read, and what it is shown.** The first whole number in the reply names the answer, counting from one. No number, or one that names no answer, is unusable. Answers that are the same text are shown once. If only one text is left, it is the answer and no call is made.

**26. After the second try.** The second draft is checked by the gate like the first, and goes on to the collector whatever the gate says of it. The gate is no judge: a draft it has failed twice is still the task's answer, and the hidden tests decide. A second reply that cannot be read is an unusable outcome.

**27. The gate's limits.** The judge's own: ten seconds, 256 MB, one processor, 64 processes, no network. The image is the task sets' image, and a plan whose sets name more than one is refused for a structure with a gate. The error handed back to the solver is the last 2,000 characters of what the check said.

**28. What the gate reads in a task's text.** The blocks of code in it that are Python. A function there that is left to be written, with a docstring and no body, is one the task names. An `assert` there is an example, and the function it calls is one the task names. A `>>>` line in such a function's docstring, with what follows it, is an example, read as Python's own `doctest` reads it but for two things that came up in the build: points 53 and 54. The task's own code is run before the draft, as the checkers run it. Examples the text shows in any other way are not run: `f(x) == y` in prose, or with an arrow. In HumanEval 75 of the 164 tasks show examples the gate reads, 176 of them. In MBPP every task shows one. When this point was first put it said 76 and 182, from a count of lines in the text. The gate's own count is the one given now.

**29. "Where the model can."** A plan says, for each model, the word that lets it think. A model with no such word cannot, and is told to plan. Where the runtime is Ollama, the word is checked against what the server says the model can do, and a plan that disagrees with it is refused.

**30. Told to plan.** A solver with more room whose model cannot think is given another prompt, which asks for a plan and then exactly one block of code. Its reply is read as any solver's is.

**31. The second try's prompt is part of the solver's version.** A solver that can be handed a draft back has two prompts, and its version is made from both.

**32. The words of a plan.** `structure`, with `solo`, `solver_reviewer`, `solver_gate` and `selector`; `prompts`; `more_room`; `recorded_as`. The six structures of the design are those four: "with more room" is a word on a solver, and "a reviewer of another model" is the reviewer's model.

**33. The exact test.** Of the tasks one arm passed and the other failed, the chance of a split at least as uneven as the one seen if each such task were as likely to fall either way: twice the lower tail of a fair coin, and one at most. Both sides.

**34. The interval.** On the difference between the two arms' pass rates, over the tasks both finished under the same checker. The tasks are drawn again with replacement 10,000 times, and the interval is from the 2.5th to the 97.5th hundredth of the differences that gives. The draws come from a seed the plan states, so the same results give the same interval.

**35. An arm of several stores.** Where a plan was run under several offsets, a task's score in the arm is the share of its stores that passed it. The interval is of the difference between those. The counts and the exact test are given only for two arms of one store each: which offset of one arm to set against which of the other is not a thing the design says.

**36. What "counted exactly" rests on.** Where the endpoint counts thinking itself, that is the count. Where a reply was all thinking or all answer, the endpoint's one count is that part's. Where it held both, the thinking is the number of pieces of thinking the stream brought. That is exact if the endpoint sends a piece for each token. Whether Ollama does has not been seen: no request was made to find out. So each reply's result keeps the number of pieces of each kind beside the endpoint's count, and the results give the difference. A reply where the pieces come to more than the endpoint's count is shared out as before and marked as an estimate.

### Settled while building slice 2

Points 1 to 36 above were put before the build. These came up in it. Ruled on with them on 2 December: accepted, but for 37, 46 and 47, which the rulings change, and 49, which they settle.

37. **A reviewer's first word** is the first run of letters in its reply, so `**Approved.**` and `REVISED:` are read. Point 22 said "its first word, with any marks around it taken off", and this is how that is done.
38. **A check that was stopped for time or memory is a verdict.** The draft goes back with that said. A check whose script did not finish for any other cause is a failure of the check, and the task's outcome is that no answer was got.
39. **What the gate takes for a name the task asks for.** A function a shown `assert` calls is one only if the task's own code does not define it and it is no built-in. And a draft has a name if it binds it at its top, by `def`, `class`, `=` or `import`, also under an `if`, a `try`, a `with` or a loop.
40. **A module of the standard library that a shown `assert` speaks of and nothing imported is imported for it.** Three tasks of the MBPP sample show a test that calls `math.isclose`, and their imports are in the checker, which the gate does not see.
41. **A docstring Python's doctest cannot read shows no example.** HumanEval's problem 51 is one: no draft is failed for it.
42. **A store that nodes are added to** has the recorded store's name and offset. Runs the plan has no task for are not replayed. Two tasks of a plan that are one task of the recorded store are refused.
43. **The words for it**: `add_nodes` with `to` and `stores`; `recorded_as`; and on the command, `--recorded <dir>`. Without it the recorded stores are looked for beside this experiment's own.
44. **The words of a comparison**: `arms`, each with `name`, `results` and `stores`; `resamples`; `seed`. Every two arms are compared. The draws for a pair are made from the seed and the two names.
45. **What a task's line is now called**: `digest`, `thinking_exact`, `tokens_in_no_piece`, `calls_over_their_cap`, `from`, `trail`, and for a set `by_role`.
46. **Whether a model can think is checked against Ollama only where a solver with more room asks it.** A plan of the first two experiments gives no model a word, and is not refused for that.
47. **A token that came in no piece is counted with the answer**, so that thinking and answer still come to what the endpoint counted.
48. **The stores of a structure under several offsets** are `first`, `repeat-1` and on, and `same-offset`, as experiment 1's are.
49. **Every role's prompt, the cap of 3,072 and the word `medium`** are proposals. See "Every role's prompt, as proposed".
50. **`experiments/stage-2-under-plus/out/results.json` was written again**, with more in each line and nothing changed. It was not asked for. A comparison cannot read the file as it was.
51. **The six models were set against each other**, from what is recorded. It was not asked for. See "The analysis on what is recorded".
52. **Docker Desktop was started by hand** after the machine restarted during the build. See "Found while building".
53. **What an example gives is held to its value, and not to how the task wrote it.** Where what was got is not the text the task wrote, both are read as Python writes a value, and they agree if they are equal. So `'21'` is right where the task wrote `"21"`, and 4.0 where it wrote 4, as the task's own tests would have it.
54. **An example with nothing after it is a claim.** `>>> f(2) == 4` fails only if it is false. One that gives some other value with nothing after it is not held against the draft.
55. **A function left to be written** is one with a docstring and nothing else but an import, a `pass` or `...`. HumanEval's problem 115 has an import before its docstring.

### What is built for slice 2

On `lab/slice-2`. Nothing in `graphreact-kernel` or `graphreact-persistence` was changed, and nothing was fetched.

| Part | Where | Tests |
| --- | --- | --- |
| The stub streams a piece for each token, thinking first; says what it counted only when asked; keeps to `max_tokens`; and can be made to pack its pieces, to count tokens that come in none, to pay the limit no heed, or to answer whole where a stream was asked for | `src/stub.rs` | unit tests in the file |
| The adapter reads a streamed reply, and thinking tokens are its pieces of thinking | `src/chat.rs`, `src/model.rs` | `tests/adapter.rs`, unit tests in `src/chat.rs` |
| Prompts with more than one slot, a role's version, and the solver that carries its task and can try again | `src/solver.rs` | unit tests in the file, `tests/structures.rs` |
| The reviewer | `src/review.rs` | unit tests in the file, `tests/structures.rs` |
| The selector, and the desk | `src/select.rs` | unit tests in the file, `tests/structures.rs` |
| The gate: its script, its adapter and its node | `gate/gate.py`, `src/gate.rs` | `tests/gate.rs`, unit tests in the file, `tests/structures.rs` |
| The four shapes, a plan's words for them, and the changes that grow a recorded solver and collector into one | `src/structures.rs` | unit tests in the file |
| The runner: a structure under one offset or several, nodes added to a recorded store, tasks judged under the plan's sets whatever the store calls them, and what each task's line now says | `src/runner.rs`, `src/bin/grx-lab.rs` | `tests/structures.rs`, `tests/runner.rs` |
| The analysis | `src/compare.rs`, `src/bin/grx-lab.rs` | `tests/compare.rs`, unit tests in the file |
| A task set for these tests, whose text shows examples the gate reads and whose checkers hold tests the text does not show | `tests/tasks/shown` | |
| Every role's prompt, as proposed for a real run | `experiments/slice-2/prompts.json` | `tests/structures.rs` |

The five acceptance tests, each a test of that number:

| | Test | Where |
| --- | --- | --- |
| 1 | Each structure runs a task end to end and is judged: solo, solo with more room both ways, solver and reviewer, solver and gate, solver and a reviewer of another model, three models and a selector | `tests/structures.rs` |
| 2 | The gate never sees a hidden test, and a draft with the wrong function name comes back to the solver once and no more | `tests/structures.rs` |
| 3 | A reviewer added to a recorded solo store by replay calls the stub only for the reviewer, and matches the same structure run from scratch, task by task. Since 3 December it also holds that a comparison of the two says they agree on every task, which is what run A's report is read from | `tests/structures.rs` |
| 4 | "More room" never writes more tokens than its cap | `tests/structures.rs` |
| 5 | The analysis gives the right counts, test and interval on a made-up case whose answer is known | `tests/compare.rs` |

### How slice 2 behaves

Everything in this section is built and tested.

**The adapter, and thinking tokens**

- Every reply is asked for as a stream, with the endpoint's own count at its end. What the model said is the pieces of `content` put end to end, and what it thought the pieces of `reasoning`, or of `reasoning_content`.
- A stream that does not reach its end mark, an event that is not JSON, and an error given part-way are a failure that may be tried again. An endpoint that answers whole to a request for a stream is taken at its word.
- **How thinking is counted**, in the order tried. The endpoint's own count of thinking, where it gives one. Where a reply was all thinking or all answer, the endpoint's one count. Where it held both and a piece came for every token the endpoint counted, the number of pieces of thinking, `by_pieces`: that is a count. Where fewer pieces came than tokens, the endpoint's count shared out by the pieces of each kind, `by_share_of_pieces`: that is an estimate. And where more pieces came than tokens, or none, a share by length in characters, `by_share_of_characters`, an estimate too.
- **All the tokens written are the endpoint's count, always.** Only how they are split between thinking and answer can be an estimate.
- Answer tokens are what the endpoint counted less the thinking.
- **Each reply's result keeps the pieces of each kind beside the endpoint's count**, and a task's line gives `tokens_in_no_piece`. Ollama 0.40.19 was seen to send 760 pieces for 1,024 tokens. See "The one request made by hand".
- The request the log holds is as it was. How a reply is asked for is no part of it, so a call recorded before this slice is still reused.

**The roles**

- **A role's version** is its first prompt's label and twelve hex digits of a SHA-256 over its revision and every text it puts to a model. The revision stands for the code that reads a reply. So neither the words that ask nor the rule a reply is read by can change under a version.
- **The solver has two revisions.** The first is the one that ran stages 1 and 2: its version and its behaviour are as they were. The second carries the task in every outcome and says which try the outcome is. With a second prompt it can be handed a draft back, and that prompt is part of its version.
- **A reviewer** is handed a usable draft and asks its model once. `APPROVED`: the outcome is the draft, whatever else the reply holds. `REVISED`: the reply must hold exactly one block that is not empty, and that is the outcome.
- **A reviewer reads its verdict in one of two ways**, and which is part of its version. `first_word`: the first run of letters in the reply, capitals set aside. `last_line`: the last line outside any block of code that is one of the two words and nothing else, with marks around it taken off and capitals set aside. The second is for a reviewer asked to say what it checked first: a word in a sentence decides nothing.
- **A review that cannot be read leaves the draft as the answer.** The outcome says `review: unreadable` and why: `cut_off`, `no_verdict`, `no_block` or `several_blocks`. It is counted for the set by why. A reviewer whose call failed is another thing: the outcome is that no answer came.
- **A selector** waits for an outcome from each solver its props name. It shows its model the usable answers, each text once. With one text there is no call, and that text is the outcome. With none the outcome is unusable, `none_usable`.
- **The order a selector shows the answers in is turned by the task.** The first eight bytes of the SHA-256 of the task's name, as a number, less every whole multiple of the number of solvers, say how far: nought, and the first-named solver's answer is first; one, and the second's is. The outcome says how far, `turn`; which solvers' answers were shown in which order, `shown`; the number named, `chosen`; and whose answer that was, `chosen_from`.
- **A selector's reply may reason first.** The choice is the last line outside any block of code that is a whole number and nothing else, with marks around it taken off. No such line, or one that names no answer, is `no_choice`.
- **A selector's seed** is made from the outcome of the first solver its props name, however the answers are turned.
- **A desk** takes a task and hands it to every solver it has an edge to.
- **What a role needs when its reply comes** is in its node's state meanwhile, under the id of the item in hand, or under the run for a selector, and is cleared when the outcome is emitted.

**The gate**

- A gate is handed a usable draft and asks its adapter for one check. A draft that passes goes on to the collector. A draft that fails at its first try goes back to the solver with what was wrong, the last 2,000 characters of it. A draft that fails at its second try goes on to the collector all the same.
- **The check is run by `gate/gate.py`** in a container made by the judge's own code: the same image, no network, nothing to write to, the judge's limits, and a marker for the one check.
- **The container is given three files**: the script, the task's text as the model was given it, and the draft. A test has a draft list what it can see, and those three are all.
- **What the script asks, in order.** That the draft parses. That it binds, at its top, every function the task names. That it passes every example the task shows, run as one program with the task's own code before the draft.
- **What it reads in the task's text**: the blocks of code that are Python. A function there that is left to be written is one the task names: one with a docstring and nothing else but an import, a `pass` or `...`. An `assert` there is an example, and a function it calls that the task's own code does not define, and that is no built-in, is one the task names. A `>>>` line in such a function's docstring is an example, read by Python's own `doctest`. A module of the standard library that an `assert` speaks of and nothing imported is imported for it.
- **A claim in a docstring's prose is an example too.** A line that `doctest` reads as no part of an example, and that is alone Python of the form `f(...) == value`, where `f` is the function the docstring belongs to. It is read only if it speaks of no name but that function's, those the task's own code binds, and Python's own. So `f(lst) == 14` in a sentence about some `lst` is not read. Nor is an example written with `=>`, an arrow or `returns`.
- **An example is held to what the task means.** What it gives is right if it is the value the task wrote, however the task wrote it. An example with nothing after it, as `>>> f(2) == 4`, is a claim, and fails only if it is false. A docstring that `doctest` cannot read shows no example, and no draft is failed for it.
- **What a failed draft is told**: for a draft that is not Python, the line and what is wrong with it. For a name, the names the task asks for and the names the draft binds. For an example, the example, what was wanted and what was got. For a draft that ran past its limit, that it did.
- A draft that ends the program with status nought before the examples have run has not passed.
- **A check that was stopped for time or memory is a verdict**, and the draft goes back. A script that did not finish for any other cause is a failure of the check, and the task's outcome is that no answer was got.
- The gate's adapter is safe to repeat and safe on a branch. The script's SHA-256 is in every request, so a recorded check is not reused once the script has changed.
- With no container runtime the gate refuses, for good, as the judge does.

**The structures**

| Kind | Nodes | Where a draft goes |
| --- | --- | --- |
| `solo` | `solver`, `answers` | to the collector |
| `solver_reviewer` | `solver`, `reviewer`, `answers` | a usable draft to the reviewer, and anything else to the collector |
| `solver_gate` | `solver`, `gate`, `answers` | a usable draft to the gate, which sends it on or back, and anything else to the collector |
| `selector` | `desk`, `solver-1`, `solver-2`, `solver-3`, `selector`, `answers` | every outcome of the three to the selector |

- A plan names the model of each node, by the name the plan gives the model. A reviewer or a selector with no model named has its solver's, or the first solver's.
- **More room is a word on a solver, `room`, and is of two kinds.** `plan`: its prompt is the plan's `plan_first`, its cap is `more_room.plan`, and it is not let think, whatever its model can do. `think`: its prompt is the solver's own, its `reasoning_effort` is the word the plan gives its model, and its cap is `more_room.think`. Each cap is on all the tokens of one reply, thinking and answer together. Every other node keeps the plan's own settings.
- A solver allowed to think whose model the plan gives no word, and a kind of room the plan states no cap for, are refused before anything is made.
- Where the runtime is Ollama, a solver allowed to think whose model the server does not list as able to is refused before anything is sent. A model told to plan is not asked about.
- In `solver_gate` the solver and the gate each have room in their queues for 100,000 messages.

**The runner**

- **`structure`** runs the plan's structure in a store, `first`. With `offsets` above one, each later offset is a branch of it, `repeat-1` and on, as experiment 1 has them. With `same_offset_again`, one more branch under the first offset makes every call again.
- **`add_nodes`** makes, for each recorded store of the experiment the plan names, a branch of it in this experiment's own directory, under that store's name and its offset, with reuse on. The branch's changeset is what turns the recorded structure into the plan's: the nodes it lacks are added, its solver is moved to the revision that carries its task, its queues are given room where there is a way back, and its edges are taken away and put in.
- **The solver of such a branch has the recorded solver's props**, whatever the plan now says, so its request is the recorded one.
- **Refused before anything is made**: a plan whose solver prompt is of another prompt than the recorded solver's, a recorded solver whose model is none of the plan's, a structure with three solvers, and a structure the recorded one cannot be grown into.
- **The recorded stores are looked for** beside this experiment's own, in a directory of the recorded experiment's name, or under whatever `--recorded <dir>` says. They are only read: a test sets every file of one against itself.
- **The tasks of an experiment are those of its plan's sets**, and each is judged by its own checker. That is how the stricter sets judge a new run: the plan names them.
- **Where nodes are added**, the plan's `recorded_as` says, for a set of the plan, the name of the set the recorded store knows the tasks under. A task is taken up only if the store was sent a task of that name in the same words. The rest are left out and listed, by why: `not_in_the_recorded_store` or `another_prompt`. Runs the plan has no task for are not replayed.
- **A plan may name the tasks it runs**, `only_tasks`: a fixed part of its sets' tasks, by name. A name that is no task of its sets is refused, and so is an empty list. The manifest says which were named.
- A plan with a structure in which a draft can be handed back is refused for a store of more than 50,000 tasks.
- **A gate's check holds no place** among the calls in flight.

**What the results now say**

- For every task: the digest of the task it was judged as; whether every reply's thinking was counted and not estimated; the tokens that came in no piece; and how many calls wrote past the cap their request stated.
- For a store of more than a first-revision solver and a collector: its structure, and each node's model, calls, calls reused, calls made and counters. And for each task, the node its outcome came from and the trail: each outcome and each draft handed back, in order, with who sent it to whom and what it says of itself.
- For each set, what the roles did: how many drafts a reviewer approved or revised and how many reviews could not be read, by why; how many a gate handed back and at which check, how many it passed at the first try or the second; and what a selector chose, by number and by whose answer it was.
- For every task, `answer_sha256`, a digest of the answer that was judged, and `review`, what a reviewer made of the draft. Each step of a trail has `text_sha256`, a digest of the text it carried. Two lines with one digest hold the same answer, character for character.
- For a structure under several offsets, the offsets set against each other as the models are in experiment 0.
- A judging again gives each task's tokens, the digest of the task it was judged as and the digest of the answer, so that its lines can be set beside a run's.

**The analysis**

`grx-lab compare <plan.json> <out-dir>` writes `comparison.json`.

- A plan names its arms. An arm is a results file and the stores of it that are the arm. The file may be a run's or a judging again's.
- Each two arms are compared over the tasks both finished under the same task's checker: the same name and the same digest. What is left out is counted, by why.
- **The counts**: how many tasks each passed that the other failed, and which; how many both passed, and neither.
- **The exact test**: of the tasks only one arm passed, twice the lower tail of a fair coin, and one at most.
- **The interval**: the tasks are drawn again with replacement 10,000 times unless the plan says otherwise, and the ends are the differences 0.025 and 0.975 of the way along. The draws come from the plan's seed and the two arms' names, so they do not turn on what other arms a plan holds.
- **Tokens written for a task**: all of them, thinking, and answer, for each arm, with on how many tasks the thinking was an estimate.
- **For two arms of one store each, the answers**: on how many tasks the two hold the same answer, character for character, on which they hold two, and on how many one or both hold none.
- **For two arms of one store each, the agreement**: on how many tasks the two agree, and for each of the rest, in what they differ. Two arms agree on a task where they hold the same kind of outcome, the same draft of the solver's, the same answer, the same review, the same verdict of the judge, the same number of calls and of tokens written, and the same trail, step for step. A step is set against a step whole: who sent what to whom, the digest of its text, and all it says of a review, a check or a choice. It holds no time. It is for two makings of one structure. Two arms of two structures differ in their trails on every task.
- **And the reviews**, for an arm whose outcomes are a reviewer's: how many drafts it approved, how many it revised, how many reviews could not be read; and of its revisions, how many passed where the other arm failed, how many failed where the other arm passed, and how many changed nothing. Where the other arm is the drafts alone, those are the revisions that fixed a draft and the ones that broke one.
- Results written before this slice do not say how thinking was counted, and are refused until they are written again.
- No store is opened, no model is called and no checker is run. The same results and plan give the same bytes.

### The gate, put to the sets' own solutions

Every task's own solution was put to the gate: 364 checks in containers, in a test that is run when asked for. It says what the gate makes of a right answer.

- **MBPP: all 200 pass.** Each task shows one test, the gate runs it, and the task's own solution meets it.
- **HumanEval: 162 of 164 pass.** 96 tasks show examples the gate reads, 234 of them: 176 under `>>>` in 75 tasks, and 58 claims in prose, with which 21 tasks more show an example. The other 68 show none it reads, and their solutions pass because they are Python and have the name. Before prose was read, on 2 December, the figures were 75 tasks and 176 examples, and the same two failed.
- **Two tasks' own solutions fail, and the gate would hand a right draft back for each.** Problem 47's text gives 15.0 as the median of a list whose median is 8.0. Problem 116's gives lists sorted by size, where the task sorts by another rule, and one of its examples is not Python. Both are the set's own errors. A solver that answers such a task rightly is told it is wrong, once, and whatever it writes next goes to the judge.
- **Every one of the 364 names a function in a way the gate reads.**
- **The first pass failed ten, and eight of those were the gate's doing.** See "Found while building". The figures above are from the pass made after it was put right.

### Every role's prompt, as proposed

They are in `experiments/slice-2/prompts.json`, and a test pins each by the version it would give its component, so that an edit has to be meant. None has been put to a real model but the solver's, which is stage 2's.

**Where each stands, after Bukola's word of 2 December on them.** The solver's, the second try's and the gate's wording are accepted. Reviewer A is the reviewer as it was proposed, accepted. **Reviewer B's words were shown on 3 December and accepted with one change, to its first instruction, which is Bukola's own sentence: see "After run A".** The selector's new words are mine, written to the shape Bukola gave, and are used by no run. Run A used the solver's and reviewer A's alone.

`{task}` is the task's own text. `{draft}` is a draft's code. `{error}` is what the gate found. `{answers}` is the answers a selector is shown, each as the selector's own words for one have it, with `{n}` its number and `{answer}` its code.

**Solver.** Stage 2's, word for word, so that what a solver of stage 2 was answered can be reused. Version `one-block-e7958dd40064` as stages 1 and 2 ran it, and `one-block-ff84caf3f49c` as it carries its task.

- System: `You are a careful Python programmer.`
- User:

      {task}
      Reply with exactly one fenced code block that holds your whole answer. Write no other code block.

**Solver allowed to think.** The same prompt. What changes is in the request: the word that lets it think, `medium`, and the cap, 3,072 tokens.

**Solver told to plan before its code**, for any model, under a cap of 1,536 tokens and not let think. Version `plan-then-block-830bdad413c4`.

- System: `You are a careful Python programmer.`
- User:

      {task}
      First write a short plan in plain sentences: what the function must do, the cases to watch for, and how you will handle each. Write no code in the plan. Then reply with exactly one fenced code block that holds your whole answer. Write no other code block.

**Solver's second try**, after a gate has handed its draft back. With it the solver's version is `one-block-f6cacbee5958`.

- System: `You are a careful Python programmer.`
- User:

      {task}

      You answered with this:

      ```python
      {draft}```

      It was checked against what the task itself shows, and this is what was found:

      {error}

      Reply with exactly one fenced code block that holds your whole corrected answer. Write no other code block.

**Reviewer A**, which gives its verdict first and is read by its first word. Version `review-e4f0d3d6d7dc`. The words are those proposed on 2 December. The version is another than the `review-35a3d722e027` given then, because what the reviewer does with a reply it cannot read has changed, and that is part of a version.

- System: `You are a careful reviewer of Python code.`
- User:

      Here is a task, and a draft of an answer to it.

      The task:

      {task}

      The draft:

      ```python
      {draft}```

      Check the draft against the task: every example it gives, every case its words imply, and the name and the arguments it asks for.

      If the draft is right as it stands, reply with the one word APPROVED and nothing else.

      If it is not, reply with the word REVISED on a line of its own, and then exactly one fenced code block that holds the whole corrected answer, not only the part you changed.

**Reviewer B**, which says what it checked first and is read by the last line that is a verdict. Version `review-and-say-eba00d23ead9`. Accepted on 3 December with its first instruction as Bukola gave it. As first proposed that instruction was "First write a few sentences on what you checked and anything you found wrong. Write no code in them.", under version `review-and-say-2c36a4afe6f7`, which was put to no model.

- System: `You are a careful reviewer of Python code.`
- User:

      Here is a task, and a draft of an answer to it.

      The task:

      {task}

      The draft:

      ```python
      {draft}```

      Check the draft against the task: every example it gives, every case its words imply, and the name and the arguments it asks for.

      First write a few sentences on what you checked. If you found something wrong, say what. If you found nothing wrong, say so. Write no code in them.

      Then, on a line of its own, write the one word APPROVED if the draft is right as it stands, or the one word REVISED if it is not.

      If you wrote REVISED, follow it with exactly one fenced code block that holds the whole corrected answer, not only the part you changed. If you wrote APPROVED, write nothing after it.

**Selector.** Version `select-8c406aadc43e`. Not yet seen by Bukola, and used by neither run A nor run B.

- System: `You are a careful reviewer of Python code.`
- User:

      Here is a task, and several answers to it.

      The task:

      {task}

      {answers}Choose the answer most likely to be right for every input the task allows.

      First write a few sentences on how the answers differ and why you choose the one you do. Write no code in them.

      Then, on a line of its own, write the number of the answer you choose and nothing else.

- Each answer is shown as:

      Answer {n}:

      ```python
      {answer}```

**The gate has no prompt.** What it hands back to the solver is what `gate/gate.py` says, which is the `{error}` above. For a name: "The task names \`halve\`, and the draft does not define it. The draft defines: \`half\`." For an example read from a docstring, Python's own account of it: the example, what was expected and what was got. For an `assert`: the line, and what the call gave.

**What the plans for the real runs state**, as ruled on 2 December. The plans are in `experiments/slice-2`, and `tests/plans.rs` holds each to this.

- **Temperature nought, and every other setting as stage 2 had it**: 1,024 tokens for a reply, thinking off, a context of 4,096.
- **Told to plan**: a cap of 1,536 tokens. An arm for each of the three models.
- **Allowed to think**: a cap of 3,072 tokens and the word `medium`. An arm of its own, on a fixed hundred tasks, for the two of the three that Ollama lists as able to think: Qwen3.5 2B and SmolLM3-3B. Phi-4-mini is not listed. Qwen3.5 2B took the word in the one request made by hand. Whether SmolLM3 takes it is not known: a word an endpoint refuses is a final failure at the first call.
- **The fixed hundred**: of the 331 tasks, those whose names have the smallest SHA-256. 49 are HumanEval's and 51 MBPP's. They are listed in `experiments/slice-2/subset-100.json`.

### The analysis on what is recorded: the six models under the stricter tests

No model was called for this, and no check made. It is the analysis put to the one thing it can be put to without a run: stage 2's answers as judged under the stricter tests.

- **`experiments/stage-2-under-plus/out/results.json` was written again**, by the code at 4d9570a, so that each task's line holds the digest of the task it was judged as and what its answer cost to write. Every value it held before is as it was, and seven are added to each line. `checks.jsonl`, the manifest and `setup.json` are the same bytes: nothing was checked again.
- **`experiments/stage-2-under-plus-compared`** sets the six models against each other over the 331 tasks: 15 pairs, 10,000 draws for each, from the seed 20261202. Run twice, it wrote the same bytes.

The six by what they passed, and what each wrote for a task. Every count of tokens is exact: stage 2 ran with thinking off.

| Model | Passed, of 331 | Tokens written for a task |
| --- | --- | --- |
| Qwen3.5 0.8B | 29.0% | 216 |
| Qwen3.5 2B | 47.7% | 208 |
| SmolLM3-3B | 57.7% | 137 |
| Phi-4-mini | 62.2% | 139 |
| Qwen3.5 4B | 70.1% | 186 |
| Gemma 4 E4B | 80.1% | 308 |

Each step up that order, and one pair that is not a step:

| The first against the second | Passed by the first alone | By the second alone | Exact test | Interval on the difference, in points |
| --- | --- | --- | --- | --- |
| Qwen3.5 2B, Qwen3.5 0.8B | 80 | 18 | below 0.0001 | 13.3 to 24.2 |
| SmolLM3-3B, Qwen3.5 2B | 57 | 24 | 0.0003 | 4.8 to 15.1 |
| Phi-4-mini, SmolLM3-3B | 56 | 41 | 0.15 | -1.2 to 10.3 |
| Qwen3.5 4B, Phi-4-mini | 53 | 27 | 0.005 | 2.7 to 13.3 |
| Gemma 4 E4B, Qwen3.5 4B | 44 | 11 | below 0.0001 | 5.7 to 14.2 |
| Qwen3.5 4B, SmolLM3-3B | 61 | 20 | below 0.0001 | 7.3 to 17.5 |

- **Phi-4-mini and SmolLM3 are still not told apart.** Four and a half points lie between them, and the interval on that takes in nought. Under the first tests the same pair stood at 65 to 47, which was no more than chance either. Every other step is beyond chance, by the test and by the interval alike.
- **The three that are between a third and two thirds do differ from each other**, but for that pair: Qwen3.5 2B is below both of the others.
- **Gemma 4 writes the most by far**, 308 tokens a task where the rest write from 137 to 216, and is cut off the most. See "Stage 2, the screening".
- Fifteen pairs were looked at, and nothing is allowed for that. All fifteen are in `comparison.json`.

## After slice 2: the rulings, and what was built for them

Bukola's word of 2 December 2026, the fourth of that day, on slice 2 as built:

- "I will restart Docker Desktop myself; confirm all twelve judge tests pass before any run."
- "Prompts: solver, second try and gate wording accepted."
- "Reviewer in two versions. A: as proposed. B: it first writes a few sentences on what it checked and anything it found wrong, then APPROVED or REVISED on a line of its own, then the block if revised. Read the last verdict word."
- "A review that cannot be read falls back to the draft, and is counted."
- "Selector: a few sentences of reasoning, then the number on its own line. The order of the answers rotates by task in a fixed, recorded way."
- "Plan-then-code is an arm for all three models, capped at 1,536 tokens. Thinking, at 3,072 and "medium", is a separate arm on a fixed subset of 100 tasks, for the models that can think."
- "Gate: read f(x) == y in prose as well, provided every task's own solution still passes the gate. Tasks 47 and 116 stay as they are."
- "Make the one hand request about streamed thinking tokens."
- "All other points accepted."
- Two real runs, A and then B, "on the 331 tasks under the stricter tests, temperature 0. Stop and report after each."

So points 1 to 55 of "Slice 2" are ruled on. They stand as put, but for those these rulings change: 22 and 37 (how a reviewer is read), 23 (an unreadable review), 25 (the selector), 28 (prose), 29, 30 and 46 (more room), and 36 and 47 (what "counted exactly" rests on). What each is now is in "How slice 2 behaves", which is brought up to date, and below.

**Run A was made on 3 December**, once the judge's twelve tests passed: see "Run A: the replay check". Run B has not been made.

### The one request made by hand

On 2 December at 21:10, one request to Qwen3.5 2B, `qwen3.5:2b-q4_K_M`, under Ollama. It was shaped as the lab's own are, streamed, with the endpoint's count asked for at its end: temperature nought, `reasoning_effort` `medium`, 1,024 tokens at most, and the question "What is 17 times 23? Work it out, then give the number."

| What came back | |
| --- | --- |
| Status, and time | 200, in 25.5 seconds |
| Events in the stream | 762 |
| Pieces of thinking | 704 |
| Pieces of answer | 56 |
| Pieces that held both | none |
| Completion tokens, as the endpoint counted | 1,024 |
| How it ended | `length`: it was cut off at the cap |

- **Ollama does not send a piece for each token.** 760 pieces came for 1,024 tokens: 264 tokens came in no piece. So the number of pieces of thinking is not the number of thinking tokens, and point 36's count by pieces is not exact here.
- **The endpoint gives no count of thinking of its own.** Its usage holds the prompt's tokens, the completion's, how many of the prompt's were cached, and timings.
- **Qwen3.5 2B takes the word `medium`.**
- **What was changed for it.** The thinking is counted by its pieces only where a piece came for every token. Where fewer came, the endpoint's count is shared out by the pieces of each kind and marked as an estimate: for this reply, 949 of thinking and 75 of answer. All the tokens written is still the endpoint's own count, and is exact.
- **So "thinking counted exactly" cannot be had from Ollama as it streams**, for a reply that holds both thinking and answer. What can be had exactly is all the tokens a task's replies wrote. This touches the thinking arm alone: runs A and B are made with thinking off, and every count of theirs is exact.

**Ollama has changed under the lab.** Stages 1 and 2 ran under 0.40.16. On 2 December at 21:08 the server answered as 0.40.19. The lab did not update it. The six models' digests are as they were. Qwen3.5's prompt is laid out by Ollama, so a newer Ollama may put the same request to the model in other words. Run A's from-scratch half is what will show it: if 0.40.19 answers as 0.40.16 did, all 331 drafts are the recorded ones.

**And the lab asks otherwise than stage 2 did.** Stage 2's code asked for each answer whole. Since slice 2 every reply is asked for as a stream. The request the log holds is the same, character for character: its form in stage 2's code, at 98322c8, was set beside today's on 3 December. So a recorded answer is reused as before. But a draft written from scratch now comes by a stream, where the recorded one did not. At temperature nought that should change nothing, and run A's from-scratch half is the first thing that tests it.

### What was built for the rulings

| Ruling | What is built | Where | Tests |
| --- | --- | --- | --- |
| Reviewer in two versions | A reviewer reads its verdict by its first word or by its last verdict line, and which is part of its version | `src/review.rs`, `src/solver.rs` | unit tests, `tests/structures.rs` test 1 |
| An unreadable review falls back to the draft, and is counted | The outcome is the draft, with `review: unreadable` and why. A set counts them by why | `src/review.rs`, `src/runner.rs` | `tests/structures.rs` |
| The selector reasons, then names a number on its own line | The choice is the last line outside any block that is a number alone | `src/select.rs` | unit tests |
| The order rotates by task, fixed and recorded | `turn_of`, and `turn`, `shown`, `chosen`, `chosen_from` in the outcome and the trail | `src/select.rs`, `src/runner.rs` | unit tests, `tests/structures.rs` test 1 |
| Plan-then-code and thinking are two arms | `room: plan` and `room: think` on a solver, with `more_room.plan` and `more_room.think` | `src/structures.rs`, `src/runner.rs` | `tests/structures.rs` tests 1 and 4 |
| A fixed subset | `only_tasks` in a plan | `src/runner.rs` | `tests/structures.rs` |
| The gate reads `f(x) == y` in prose | `claims_in` in the script | `gate/gate.py` | `tests/gate.rs` |
| The hand request | The count of thinking, as above | `src/chat.rs` | unit tests, `tests/adapter.rs` |
| Task by task agreement, and what revisions came to | `answer_sha256`, `review` and `text_sha256` in the results, and `answers`, `agreement` and `reviews` in a comparison | `src/runner.rs`, `src/rejudge.rs`, `src/compare.rs` | `tests/structures.rs` test 3, `tests/rejudge.rs`, unit tests |
| The runs | Ten plans and the fixed hundred | `experiments/slice-2` | `tests/plans.rs` |

Nothing in `graphreact-kernel` or `graphreact-persistence` was changed, and nothing was fetched. The kernel was found to lack nothing.

**The gate's reading of prose was put to the condition Bukola set.** All 364 own solutions were put to the gate again with prose read. Every one passes but those of problems 47 and 116, which fail as they did. So the reading stays. It adds 58 examples, and 21 tasks that showed none the gate read now show one.

### The plans of the runs

**As they stood for run A. The rulings of 3 December on run A changed them: see "The plans, as they stand after the rulings on run A".**

In `experiments/slice-2`, each in a directory of its own. All ask as stage 2 did: the same solver prompt, temperature nought, 1,024 tokens, thinking off, one call in flight. All are over the two stricter sets, 163 tasks of HumanEval's and 168 of MBPP's.

| Plan | What it does | Calls it will make |
| --- | --- | --- |
| `a-replay` | Reviewer A added to stage 2's store of Qwen3.5 2B by replay | a review for each usable draft, at most 331 |
| `a-scratch` | The same structure from scratch | a draft and a review for each task, at most 662 |
| `b-reviewer-a` | Reviewer A added to the stores of SmolLM3-3B and Phi-4-mini. Qwen3.5 2B's is `a-replay` | at most 662 |
| `b-reviewer-b` | Reviewer B added to all three stores | at most 993 |
| `b-gate` | The gate added to all three stores | a second try for each draft handed back |
| `b-plan-qwen`, `b-plan-smol`, `b-plan-phi` | Plan-then-code from scratch, under 1,536 tokens | 331 each |
| `think-qwen`, `think-smol` | Thinking, at 3,072 tokens and `medium`, on the fixed hundred. **Not part of run A or B** | 100 each |

| `a-compared` | A comparison, with no model called: solo as recorded, `a-replay` and `a-scratch`, each two set against each other. Run A's agreement is read from it | none |
| `b-compared-qwen`, `b-compared-smol`, `b-compared-phi` | A comparison for each model: solo, plan-then-code, reviewer A, reviewer B and the gate, each two set against each other | none |

- **Solo is not run again.** It is stage 2's answers as judged under the stricter tests, in `experiments/stage-2-under-plus`. Its results were written again on 3 December so that each task's line holds the digest of its answer. No answer was put to a checker for it: all 1,930 checks stood, the file of checks is byte for byte as it was, and nothing else in a line changed.
- **What run A's report is read from.** The pair of `a-replay` and `a-scratch` says on how many of the 331 the two agree, and names each task that differs with what it differs in. The pairs with solo say whether each one's drafts are the recorded answers: `a-replay`'s must all be, and `a-scratch`'s are where Ollama 0.40.19 answered as 0.40.16 did.
- **A reviewer in these plans is of its solver's own model.**
- **Plan-then-code reuses nothing**: its prompt is another, so no recorded answer is an answer to it.

### Read into these rulings, and settled the narrowest way: the 23 points, and the ruling on them

**Bukola's ruling, 3 December: "Points 56 to 78: all accepted."** Point 67 is changed by another ruling of the same day: every arm of run B is built on the solo baseline, so reviewer A for Qwen3.5 2B is made again, and run A's replay is in no comparison of run B.

56. **Reviewer B's verdict is a line, and not a word in a line.** The last line outside any block of code that is APPROVED or REVISED and nothing else, with marks around it taken off and capitals set aside. "It is APPROVED." is no verdict, and nor is "Verdict: APPROVED". "Read the last verdict word" could be read to take those. It was not, because a reviewer that writes "this cannot be approved" in its sentences would then be read as approving.
57. **A reviewer's call that failed is not a review that cannot be read.** Its outcome is still that no answer came, and the draft is not put in its place. The ruling spoke of a review that cannot be read.
58. **A review that was cut off cannot be read**, whatever it holds, and the draft stands. So does one that says REVISED with no block, an empty block, or two blocks: for reviewer B a block written among its first sentences is one of the two.
59. **A selector's choice is a line, as a reviewer's verdict is.** The last line outside any block that is a whole number alone. A number in a sentence, as in "I would take number 2", is no choice.
60. **How the order is turned.** By the first eight bytes of the SHA-256 of the task's name, as a number, less every whole multiple of the number of solvers. The name is the one the plan's set gives the task, so a task under another set's name may be turned otherwise. Answers that are the same text are shown once, after the turning. The selector's seed is as it was.
61. **Told to plan and allowed to think are two kinds of room**, each with a cap of its own. A model that can think is not let think where it is told to plan.
62. **What Ollama says a model can do is asked only for a solver allowed to think.** Point 29 also refused a plan that gave no word to a model the server lists as able. That is dropped: plan-then-code for Qwen3.5 2B would have been refused by it.
63. **The fixed hundred** are the tasks whose names have the smallest SHA-256, of all 331 together. They are not drawn by set: 49 and 51 is how they fell.
64. **"The models that can think"** is read as those of the three that Ollama lists as able: Qwen3.5 2B and SmolLM3-3B.
65. **The thinking arm is built and its plans written, and it is in neither run.** Run B's list does not name it.
66. **Which prose the gate reads.** Lines of the docstring of a function left to be written, and no other text. A whole line, and not part of one. `==` and no other sign. The function of that docstring on the left. And no name the line speaks of may be unknown.
67. **Reviewer A for Qwen3.5 2B in run B is run A's replay**, and is not made again.
68. **What "agreement" is in run A.** For a task: the same kind of outcome, the same draft of the solver's by its digest, the same answer by its digest, the same review, the same verdict of the judge, the same number of calls and of tokens written, and the same trail, step for step and in the same order. A comparison counts the tasks that agree and names each that does not, with what it differs in. Times, ids and seeds are no part of it: two makings of one structure have their own. A reply that was not usable has no text in the results, so it is told from another by why it was not usable and by how many tokens it wrote. The draft is set against the draft apart from the rest so that a task that differs says whether the solver or the reviewer answered otherwise.
69. **A revision "fixed" a draft** where the reviewed arm passes a task the other arm failed, and "broke" one where it fails a task the other passed. That is what the ruling asks only where the other arm holds the drafts: solo. Against plan-then-code the same two figures are given and mean another thing.
70. **The request made by hand** asked for `medium` and 1,024 tokens, of Qwen3.5 2B. One request, as told.
71. **Reviewer B's words and the selector's** are mine. See "Every role's prompt, as proposed".
72. **A plan's word for a part of its tasks** is `only_tasks`. In a task's line: `answer_sha256` and `review`. In a step of its trail: `text_sha256`, `turn`, `shown`, `chosen_from`. In a plan: `room` on a solver, `plan` and `think` under `more_room`, and `verdict` on a reviewer's prompt, `first_word` or `last_line`. A plan written in slice 2's earlier words for more room is refused.
73. **The judge's label stays `code-judge/3`** after the ruling of 3 December on what it counts as left behind. How it judges is as it was, so a check made under that label stands.
74. **A container is "not there" where Docker, asked to show it, says "no such container"**, capitals aside. Any other failure to show a listed container is an error and gives no count.
75. **Solo's results were written again where they were**, in `experiments/stage-2-under-plus/out`, to gain the digest of each answer, and not in a directory of their own. No check was made again.
76. **The comparisons of runs A and B draw from the seed stage 2's comparison drew from**, 20261202, 10,000 times.
77. **Run A's two halves were made one after the other**, the replay first, and the comparison after both. Nothing else was running.
78. **Run A was started without asking again**, once the twelve tests passed: the word for it was given on 2 December with that one condition.

### The judge's twelve tests, and Docker's leftover container

**All twelve pass, since Bukola's ruling of 3 December: see the end of this section.** What follows first is how they stood before it.

Five of the twelve passed and seven failed, as on 2 December, and for the one cause. Each of the seven does all it is there to do, and then fails where it asks that no container of the judge's is left on the machine. One is listed.

- **What is there.** `docker ps -a` lists a container of the judge's, `79f6eb804b73`, made at 19:05:15 on 2 December, seconds before the machine restarted. It has no name. `docker inspect` and `docker rm` both say there is no such container. Docker's own socket, asked past Docker Desktop, lists it too.
- **A restart of Docker did not clear it.** Docker Desktop's processes on this machine were started at 21:06:40 on 2 December, which is after the lab started Docker by hand at about 19:10. So Docker was restarted, and the container is still listed.
- **It was there on the morning of 3 December**, and the seven failed as before, at the same seven lines.
- **Docker's own clearing does not see it.** On 3 December Docker was asked to clear stopped containers that carry the judge's label, and no others. It cleared nothing and the container is still listed. That is the one thing asked of Docker beyond listing, showing and removing by name.
- **What was not done.** Nothing of Docker's was changed. A look inside Docker's own machine, to see what is left of the container there, was not allowed to me.
- **No test of the judge's was changed to pass.**
- **Every other test that runs a container passes**: the gate's, the runner's, the structures', the Pi node's.

What would make the twelve pass was Bukola's to choose, and was put to them on 3 December as three ways: have the judge count only a container Docker will show; clear it from Docker themselves; or hold the runs.

**Bukola's ruling, 3 December: count only real containers.**

- **What was changed.** The judge's count of what it left behind, `containers` in `src/judge.rs`. It lists as before, by the judge's label. It then asks Docker to show each container listed, and leaves out one of which Docker says there is none such. That is all it leaves out: any other failure to show a listed container is an error, and no count is given.
- **What was not changed.** No test of the judge's twelve, and nothing in how the judge makes, runs, kills, reads or removes a container. So its label stays `code-judge/3`, and a check made under it stands.
- **Its test** is in the judge's own file, with a stand-in for Docker that lists three containers, shows two, and says of the third what Docker says. It needs no container.
- **Broken six ways, and a test failed for each.** Five in the new lines: one that is not there counted; any failure taken for not there; no container asked after; capitals not set aside, where Docker writes "No such container"; and one that is shown left out. The sixth is the judge no longer removing its container, against real Docker: the test that sees nothing left behind failed, so a real container that is left is still seen. The three containers that break left were removed.
- **All twelve pass**, and all 262 tests of the lab with them, on 3 December. Docker still lists `79f6eb804b73`.

## Run A: the replay check

Made on 3 December 2026, from 09:46 to 10:28, with the code at edbafea, under Ollama 0.40.19 and Docker 29.1.3. Qwen3.5 2B, `qwen3.5:2b-q4_K_M`, its digest as stage 2's. The 331 tasks under the stricter tests, temperature nought, thinking off, 1,024 tokens, one call in flight. Plans, results and manifests are in `experiments/slice-2/a-replay`, `a-scratch` and `a-compared`. Stores are in `~/graphreact-lab/stores/slice-2-a-replay` and `slice-2-a-scratch`.

**The two agree on 323 of the 331 tasks. That is short of all 331, so nothing further was started.** Run B has not been made.

| | Reviewer A added by replay | The same structure from scratch |
| --- | --- | --- |
| Time | 9 minutes 36 seconds | 32 minutes 34 seconds |
| Tasks sent in, and runs judged | 0, and 331 | 331, and 331 |
| The solver's calls | 331, every one settled from stage 2's record. None made | 331 made |
| The reviewer's calls | 321 made | 321 made |
| Drafts not reviewed | 10, each cut off at the cap | 10, the same ten |
| Tokens the solver wrote | 68,728, all of them stage 2's | 68,674 |
| Tokens the reviewer wrote | 1,107 | 1,107 |
| Tokens of prompt put to the solver | 53,189 | 53,189 |
| Passed, of 331 | 158 | 158, the same tasks |
| Calls that failed, or wrote past the cap | none | none |

Solo, as recorded, passed 158 of the 331: the same 158.

### Task by task agreement

- **323 tasks agree in everything**: the kind of outcome, the solver's draft, the answer, the review, the judge's verdict, the calls, the tokens written, and every step between the nodes.
- **Eight differ, and each differs first in the solver's draft.** The answer and the trail differ after it, and for six the tokens written. On none of the eight does the review differ, or the verdict: six fail on both sides and two pass on both.
- **The replay's part held.** Every one of its 331 drafts is the recorded one, by its digest, and no solver call was made. Where the from-scratch run wrote the same draft, on 313 reviewed tasks and the ten that were cut off, the two makings agree in everything else too.
- **So the eight are eight drafts that Qwen3.5 2B wrote otherwise on 3 December than on 2 December**, to the same prompt.

| Task | Recorded draft | From scratch | The same for the first |
| --- | --- | --- | --- |
| `humaneval-plus/105` | 1,373 characters | 1,381 | 989 characters |
| `mbpp-plus/0131` | 407 | 381 | 327 |
| `mbpp-plus/0437` | 159 | 137 | 52 |
| `mbpp-plus/0457` | 489 | 489 | 405 |
| `mbpp-plus/0463` | 828 | 674 | 428 |
| `mbpp-plus/0558` | 856 | 851 | 734 |
| `mbpp-plus/0563` | 722 | 767 | 674 |
| `mbpp-plus/0597` | 1,702 | 1,592 | 248 |

Each pair is one text up to a point, and two from there on: a name is `reversed_list` in the one and `reversed_filtered` in the other, two lines stand in the other order, a comment is shorter. That is how it looks when a model's choice between two next tokens falls the other way and everything after follows from it.

### The fault, as far as it is found

**It is not found to its end.** What is known, and what is not:

- **The lab put the same prompt to the model.** The solver's prompts came to 53,189 tokens in both makings, by the endpoint's own count, and each differing pair of drafts starts the same.
- **The lab reads a stream as it read a whole reply**, on the 323: a draft that came by a stream has the digest of the one that came whole.
- **Three things differ between a recorded draft and a new one, and the run does not tell them apart.** Ollama is 0.40.19 where it was 0.40.16. The reply is asked for as a stream where it was asked for whole. And the server had just answered a reviewer's call where in stage 2 it had just answered a solver's, so what it holds over from one call to the next is another thing.
- **A fourth is the seed**, which differs between any two makings from scratch. At temperature nought it should decide nothing. In stage 1 again, six models' ten answers made twice afresh under 0.40.16 were the same all sixty times.
- **That says little against chance.** If eight in 331 is the rate, sixty answers would show none about one time in four.
- **What would tell them apart needs the model**, and so Bukola's word. Solo from scratch, twice, under today's Ollama: 662 calls, about 50 minutes with the judging. If both give the recorded 331 drafts, the cause is what the server held over from the reviewer's calls. If both give the same eight other drafts as this run, it is Ollama's version or the stream. If the two differ from each other, the model does not repeat itself here at temperature nought, and no making from scratch can be promised to match another.

### What reviewer A did

**Of 321 reviews, 291 were the one word REVISED and nothing after it.** No block, so no corrected answer. By the ruling such a review cannot be read, the draft stands, and it is counted: 291 times, as `no_block`.

| What the reviewer replied | Reviews | Of drafts that pass | Of drafts that fail |
| --- | --- | --- | --- |
| APPROVED | 29 | 25 | 4 |
| REVISED and a block | 1 | 0 | 1 |
| REVISED and nothing else | 291 | 133 | 158 |
| All | 321 | 158 | 163 |

- **The one revision** was of `mbpp-plus/0305`. Its draft failed, and the revised answer fails.
- **So the arm with reviewer A passes what solo passes**: 158, the same tasks. No draft was fixed and none broken.
- **A review was about three and a half tokens long on average.** Every one ended of itself: none was cut off.
- **By set**: 28 of the 29 approvals are of HumanEval's tasks. On MBPP's the reviewer said the bare word 161 times of 163.
- **The words are read from the store**: REVISED alone 291 times, APPROVED alone 29 times, and one REVISED with a block. It is the model's reply, and not the lab's reading of it.

### What the real runtime did that the stub did not

1. **A reviewer that says REVISED and gives nothing.** The stub's reviewers approve, revise with a block, or write something unreadable because a test told them to. No test had a model do it nine times in ten.
2. **A draft written from scratch that is not the recorded draft**, at temperature nought and to the same prompt. Against the stub the two always match, since its answer turns on nothing but the request.
3. **A reply of three tokens.** Nothing in the lab minded.
4. **Nothing failed**: no call, no check, no container left behind.

Neither needs a change to the kernel.

## After run A: the rulings, and what was built for them

Bukola's word of 3 December 2026 on run A's report:

- "The eight: run solo from scratch twice under today's Ollama, as you propose, and report which of your three outcomes it is. I am turning off Ollama's automatic updates; refuse to start a run if the server's version differs from the plan's."
- "If both runs agree with each other, they become the solo baseline for everything that follows, in place of stage 2's record."
- "Reviewer A: keep the wording and keep counting a bare REVISED as unreadable."
- "Reviewer B: accepted with one change. Replace its first instruction with: "First write a few sentences on what you checked. If you found something wrong, say what. If you found nothing wrong, say so. Write no code in them.""
- "Then run B as worded before, with every arm built by replay on the solo baseline wherever the structure allows. Stop and report after it."
- "Points 56 to 78: all accepted. For reviewer B, report how many reviews were unreadable and why, with three examples of each kind. If "Verdict: APPROVED" or the like is common, say so before I read anything into the result; the replies are recorded, so they can be read again under a looser rule without calling the model."

### No call under another version of the server

**A run is refused where the Ollama server is of another version than its plan names.** Each model in a plan has a word for it, `runtime_version`. Before a store's work is begun the runner asks the server what version it is, as it did before, and now sets the answer against the plan's.

- **Another version**: the run stops, saying both. No call is made, and nothing of that store is written.
- **No version named**: the run stops the same way. See point 79.
- **The whole of what the server says is the version.** `0.40.1` is not `0.40.19`.
- **It is asked before each store's work**, so a server that changed between two stores of one plan stops the second. An experiment begun under one version is not gone on with under another: the test begins one, changes the stub's version, and asks for the rest.
- **A finished experiment asks nobody anything**, as before. So the plans of stages 1 and 2 and of run A, which name no version, still write their results again, and can have no new call made for them.
- **Where it is**: `ask_runtime` in `src/runner.rs`, with the errors `AnotherVersion` and `NoVersionNamed`. Its test is `no_call_is_made_under_another_version_of_the_server_than_the_plan_names` in `tests/runner.rs`.
- **Broken five ways, and the test failed for each**: any version let by; a plan that names none let by; a version that only begins as the plan's does let by; the two versions said the wrong way round; and the server not asked at all.

Every plan of slice 2 not yet run names `0.40.19`, the version the server gave on 3 December and under which run A was made. `tests/plans.rs` holds them to it. Nothing in `graphreact-kernel` or `graphreact-persistence` was changed.

### The plans, as they stand after the rulings on run A

The three plans that add nodes for SmolLM3-3B and Phi-4-mini, and those two models' comparisons, were changed by the ruling that followed: see "The plans, as they stand for run B". The table is as it stood before it.

| Plan | What it does | Calls it will make |
| --- | --- | --- |
| `solo-1`, `solo-2` | Qwen3.5 2B alone, from scratch, twice: as stage 2 ran it, on the stricter sets themselves | 331 each |
| `b-reviewer-a-qwen`, `b-reviewer-b-qwen`, `b-gate-qwen` | Reviewer A, reviewer B and the gate, each added to `solo-1`'s store by replay | a review for each usable draft, or a second try for each draft handed back |
| `b-reviewer-a`, `b-reviewer-b`, `b-gate` | The same three, each added to stage 2's stores of SmolLM3-3B and Phi-4-mini | at most 662 each, for the reviewers |
| `b-plan-qwen`, `b-plan-smol`, `b-plan-phi` | Plan-then-code from scratch, under 1,536 tokens. As they were, with the version named | 331 each |
| `think-qwen`, `think-smol` | The thinking arm. As they were, with the version named. **In neither run** | 100 each |
| `solo-compared` | A comparison, with no model called: solo as stage 2 recorded it, `solo-1`, `solo-2`, and run A's from-scratch half, each two set against each other | none |
| `b-compared-qwen` | Run B's comparison for Qwen3.5 2B: `solo-1`, plan-then-code, and the three arms added to `solo-1` | none |
| `b-compared-smol`, `b-compared-phi` | As they were: solo as recorded, plan-then-code, and the three arms added to stage 2's stores | none |

`a-replay`, `a-scratch` and `a-compared` are run A's, and stand as run.

### Read into these rulings, and settled the narrowest way: not ruled on

79. **A plan that names no version for a model an Ollama server serves is refused**, as one that names another is. The ruling spoke of a version that differs. A plan that left the word out would otherwise run under whatever the server had become.
80. **"The plan's" version is each model's `runtime_version`**, the word a plan already had for a runtime that cannot be asked. For Ollama it was not needed before, and is now what the server is held to.
81. **The version is asked before a store's work and not after it.** A server that changed while a store was at work is found at the next store, or at the next run, and not before.
82. **Run A's two plans are not given a version.** They stand as they were run, and the runner will make no call for them again.
83. **The two solo runs are two experiments from scratch**, `solo-1` and then `solo-2`, with nothing else running. Each is `each_model_alone`, as stage 2 was, and on the stricter sets themselves, so their stores know the tasks by those sets' names.
84. **The two have other seeds than each other**, as any two makings from scratch have: a seed is made from a message's id, and a new run has new ids. So where the two agree, the seed has decided nothing either. Where they differ, these two runs do not tell the seed from a model that does not repeat itself.
85. **"Agree with each other"** is read as: the comparison's agreement on all 331 tasks, and the whole text of every reply the same, read from the two stores.
86. **Where the two agree, the first is what nodes are added to**, and its results are the solo arm of Qwen3.5 2B's comparison. The second is the check on it.
87. **SmolLM3-3B's and Phi-4-mini's solo baseline is stage 2's record.** The two solo runs told are of Qwen3.5 2B, as proposed. No solo run of the other two was told, and none was made. **Ruled on later that day, and changed**: their solo runs were made again and their replay arms rest on those. See "After the solo runs".
88. **The paragraph that begins "Points 56 to 78: all accepted"** came pasted into Bukola's message, and is taken as Bukola's own word.

## Solo from scratch, twice: where run A's eight came from

Made on 3 December 2026, from 11:11 to 12:28, with the code at 2eec6ab, under Ollama 0.40.19 and Docker 29.1.3. The server gave that version before each run and after each. Qwen3.5 2B alone, `qwen3.5:2b-q4_K_M`, on the 331 tasks under the stricter tests, as stage 2 asked: temperature nought, thinking off, 1,024 tokens, one call in flight. Plans, results and manifests are in `experiments/slice-2/solo-1`, `solo-2` and `solo-compared`. Stores are in `~/graphreact-lab/stores/slice-2-solo-1` and `slice-2-solo-2`.

**The two runs agree with each other on all 331 tasks.** By the comparison: the same outcome, answer, verdict, calls and tokens on every task. And by the stores: every reply is the same text, whole. **So by Bukola's ruling they are Qwen3.5 2B's solo baseline, in place of stage 2's record, and run B is made on the first of them.**

**It is none of the three outcomes as they were put, but two of them at once.** The two runs do not give the recorded 331 drafts: three differ. They do not give run A's eight either. Two causes are at work, and each shows apart from the other.

| | The first | The second |
| --- | --- | --- |
| Time | 36 minutes 20 seconds | 40 minutes 10 seconds |
| Calls made | 331 | 331 |
| Calls that failed, or wrote past the cap | none | none |
| Answers cut off at the cap | 10 | 10, the same ten |
| Tokens of prompt | 53,189 | 53,189 |
| Tokens written | 68,722 | 68,722 |
| Passed, of 331 | 158 | 158, the same tasks |

The solver's whole reply to each task, in four makings, each two set against each other:

| | Replies that differ, of 331 |
| --- | --- |
| The first solo run and the second | **0** |
| Stage 2's record and either solo run | 3 |
| Run A's from-scratch half and either solo run | 8 |
| Stage 2's record and run A's from-scratch half | 8, as run A found |

No two of the four were asked under the same seed on any task. All four were asked in the same words.

| Task | Of run A's eight | Which makings wrote the same text |
| --- | --- | --- |
| `humaneval-plus/105` | yes | the record and both solo runs. Run A's from-scratch another |
| `mbpp-plus/0131` | yes | the same |
| `mbpp-plus/0437` | yes | the same |
| `mbpp-plus/0457` | yes | the same |
| `mbpp-plus/0563` | yes | the same |
| `mbpp-plus/0597` | yes | the same |
| `mbpp-plus/0558` | yes | run A's from-scratch and both solo runs. The record another |
| `mbpp-plus/0463` | yes | both solo runs. The record another, and run A's from-scratch a third |
| `mbpp-plus/0167` | no | the record and run A's from-scratch. Both solo runs another |

### What it says

- **Alone, Qwen3.5 2B repeats itself here at temperature nought.** 331 replies of 331, twice, to the last character.
- **The seed decides nothing.** The two runs had other seeds on every task.
- **It is not chance.** Were eight in 331 the rate at which a reply falls out otherwise of itself, two runs would agree on all 331 about three times in ten thousand.
- **Ollama's version or the stream changes three drafts**: `mbpp-plus/0167`, `0463` and `0558`. Both of today's solo runs write the same other text than stage 2's record holds. Stage 2 ran under 0.40.16 and asked for each reply whole. Which of the two it is, no run tells: the lab no longer asks for a reply whole.
- **It is not what came before.** Each of the three followed the same task in stage 2 as today. And 27 other tasks followed another task in stage 2 than today, since stage 2 ran 33 tasks that are not among the 331. None of the 27 differs.
- **What the server holds over from a reviewer's call changes eight drafts.** Run A's from-scratch half and today's solo runs had the same server, the same stream and the same words, and differ on eight. In run A each of the solver's calls came after a reviewer's call. In a solo run each comes after the solver's last.
- **That is said by leaving out the rest, and not by a test of its own.** The version, the stream and the words are the same, the seed is shown to decide nothing, and chance is all but ruled out. The test of its own would be run A's from-scratch half made again, 652 calls. It was not told and was not made.
- **So of run A's eight**: six came of the reviewer's calls alone, one of the version or the stream alone, `0558`, and one of both, `0463`, which has three texts.
- **No verdict moved.** Every one of the four makings passes the same 158 tasks.

### What follows from it

- **An arm made by replay holds the baseline's own drafts, and an arm made from scratch may not**, on a few tasks in a hundred, where its solver's calls stand between other calls. So replay is not only the cheaper way: it is the one way an arm and solo are sure to be judged on the same drafts.
- **"Matches the same structure run from scratch" cannot hold to the last task with this runtime**, and the fault is not in the lab's replay: the replay reused all 331 recorded calls. Run A's 323 of 331 is what this server gives.
- **Plan-then-code is made from scratch and alone**, each call after the solver's last, as a solo run is.
- **SmolLM3-3B's and Phi-4-mini's baseline is stage 2's record**: see point 87. It was made under 0.40.16 and asked for whole. For Qwen3.5 2B three such drafts in 331 are not what today's server writes. What today's server would write for the other two is not known. **This was so when it was written, and is so no longer**: Bukola ruled that the two be run solo again, and they were. See "After the solo runs".

### What the real runtime did that the stub did not

1. **Its answer to a request turned on what it had answered just before.** The same words under the same settings got another reply after a reviewer's call than after a solver's, on eight tasks of 331.
2. **Its answer turned on its version, or on whether the reply was asked for as a stream**, on three tasks of 331.
3. **Nothing failed**: no call, no check, no container left behind.

None needs a change to the kernel.

## After the solo runs: the other two models' baseline, and run B

Bukola's word of 3 December 2026 on the report of the two solo runs. It came as a pasted paragraph with no other word, and is taken as Bukola's own (point 89):

- "Yes. Make the solo runs again for SmolLM3-3B and Phi-4-mini under today's Ollama, and rest their replay arms on those, as for Qwen3.5 2B. Report how many drafts differ from stage 2's record for each, and whether any verdict changed."

**That rules on point 87, and changes it.** Stage 2's record is no model's baseline in run B. Each of the three models' replay arms rests on a solo run of 3 December, made under Ollama 0.40.19 and asked for as a stream, as every new call is.

### What was built for it

- **One new plan, `solo-smol-phi`**: SmolLM3-3B and then Phi-4-mini, each alone and from scratch, on the 331 tasks. It is `solo-1` with its name and its models changed, and no more. Its experiment is `slice-2-solo-smol-phi`, and it keeps the two in the stores `model-0-hf.co-ggml-org-SmolLM3-3B-GGUF-Q4-K-M` and `model-1-phi4-mini-3.8b-q4-K-M`.
- **`b-reviewer-a`, `b-reviewer-b` and `b-gate` add their nodes to it**, to those two stores, where they added them to stage 2's. They name no other names for its tasks, since it was made on the stricter sets themselves. Nothing else in them changed: the structure, the prompts and the settings are as they were.
- **`b-compared-smol` and `b-compared-phi` take solo from it.**
- **Two new comparisons, `solo-compared-smol` and `solo-compared-phi`**, each set the new solo run against stage 2's record under the stricter tests. No model is called for them.
- **`tests/plans.rs` holds the new plan to the first model's**, and each store a plan adds nodes to, to the place its model has in the solo plan it names, with the model as that plan names it, digest and all. The test is `the_other_two_models_are_run_solo_from_scratch_as_the_first_was`, and the one of the plans that add nodes was widened.
- **Sixteen checks broken, and a test failed for each**: in the solo plan, another temperature, another cap, another count of attempts, another name, a seed kept from one making to the next, another server version for one model, a third model in place of one, and the two models turned about. In the plans that add nodes: stage 2's record as the baseline again, the first model's baseline, the second solo run, stage 2's name for a store, a third store, stage 2's names for the tasks, and a model of another digest than the solo run's.
- **After the solo run was made, its test also holds it to its own manifest**: the two stores the run made are the two the plans name, in that order, and each model was run under 0.40.19. Three checks more were broken in the manifest, and the test failed for each: a store of another name, the two stores turned about, and a model made under another version.
- **All 265 of the lab's tests pass**, the judge's twelve among them: 152 in the library, one in the command and 112 in `tests/`. Clippy and the formatter have nothing to say. That was so before the runs and is so after them. Nothing in `graphreact-kernel` or `graphreact-persistence` was changed.

### The plans, as they stand for run B

| Plan | What it does | Calls it makes |
| --- | --- | --- |
| `solo-1` | Qwen3.5 2B alone, from scratch. Its baseline | 331 |
| `solo-smol-phi` | SmolLM3-3B and Phi-4-mini, each alone, from scratch. Their baseline | 331 for each |
| `b-reviewer-a-qwen`, `b-reviewer-b-qwen`, `b-gate-qwen` | Reviewer A, reviewer B and the gate, each added to `solo-1`'s store by replay | a review for each usable draft, or a second try for each draft handed back |
| `b-reviewer-a`, `b-reviewer-b`, `b-gate` | The same three, each added to `solo-smol-phi`'s two stores | the same, for each model |
| `b-plan-qwen`, `b-plan-smol`, `b-plan-phi` | Plan-then-code from scratch, under 1,536 tokens | 331 each |
| `solo-compared-smol`, `solo-compared-phi` | The new solo run against stage 2's record | none |
| `b-compared-qwen`, `b-compared-smol`, `b-compared-phi` | Run B's comparison for each model: its solo run, plan-then-code, and the three arms added to its solo run | none |

`solo-2` and `solo-compared` are the check on Qwen3.5 2B's baseline, and stand as run. `think-qwen` and `think-smol` are in neither run.

### Read into this ruling, and settled the narrowest way: not ruled on

89. **The paragraph that begins "Yes. Make the solo runs again"** was the whole of a message and came pasted. It is taken as Bukola's own word, as point 88 was.
90. **One solo run for each of the two, and not two.** "As for Qwen3.5 2B" is read as saying what the replay arms rest on. What was offered and answered with "Yes" was 331 calls for each. So whether SmolLM3-3B and Phi-4-mini repeat themselves alone, as Qwen3.5 2B was shown to, is not shown. A second run of each would be 331 calls more for each.
91. **The two are one experiment**, each model alone in its own store, SmolLM3-3B first: the order stage 2 ran them in. The server holds one of them at a time, as it did in stage 2.
92. **The replay arms are made on the new runs whatever the new runs show.** For Qwen3.5 2B the ruling waited on the two runs agreeing. This one waits on nothing.
93. **Plan-then-code for the two is as it was planned**: from scratch, and resting on no baseline.
94. **"Whether any verdict changed"** is the judge's verdict under the stricter tests, task by task: stage 2's record as it was judged again under them, against the new run. And a draft "differs" where the solver's whole reply is not the same text, read from the two stores.

### The other two, solo from scratch: against stage 2's record

Made on 3 December 2026, from 14:40 to 15:52, with the code at 2c5755b, under Ollama 0.40.19 and Docker 29.1.3. The server gave that version before the run and after it. SmolLM3-3B and then Phi-4-mini, each alone, on the 331 tasks under the stricter tests, as stage 2 asked: temperature nought, thinking off, 1,024 tokens, one call in flight. The plan, results and manifest are in `experiments/slice-2/solo-smol-phi`, and the two comparisons in `solo-compared-smol` and `solo-compared-phi`. The stores are in `~/graphreact-lab/stores/slice-2-solo-smol-phi`.

**No verdict changed, for either model.** SmolLM3-3B wrote another draft than stage 2's record holds on two tasks of 331, and Phi-4-mini on none.

| | SmolLM3-3B | Phi-4-mini |
| --- | --- | --- |
| Calls made | 331 | 331 |
| Calls that failed, or wrote past the cap | none | none |
| Minutes of calls | 23.8 | 31.3 |
| **Drafts that differ from stage 2's record, of 331** | **2** | **0** |
| Of them, with another answer taken from the draft | 2 | 0 |
| **Verdicts that changed** | **0** | **0** |
| Passed, of 331: the record, and the new run | 191 and 191, the same tasks | 206 and 206, the same tasks |
| Answers cut off at the cap: the record, and the new run | 6 and 6 | 2 and 2 |
| Replies with no usable answer, in the new run | 9: six cut off, three of several blocks | 2, both cut off |
| Tokens of prompt: the record, and the new run | 61,606 and 61,606 | 46,107 and 46,107 |
| Tokens written: the record, and the new run | 45,175 and 45,168 | 46,076 and 46,076 |

The count of drafts is made twice and agrees: by the lab's comparison, and by reading each reply whole from the two stores. No task was asked under the same seed in the two makings.

SmolLM3-3B's two:

| Task | The record | The new run | Verdict |
| --- | --- | --- | --- |
| `humaneval-plus/153` | 271 tokens, 1,358 characters | 270 tokens, 1,356 characters. The same for the first 675 | passed, and passes |
| `mbpp-plus/0100` | 228 tokens, 931 characters | 222 tokens, 904 characters. The same for the first 508 | failed, and fails |

What it says:

- **Of 993 drafts over the three models, five are not what stage 2's record holds**: three of Qwen3.5 2B's, two of SmolLM3-3B's and none of Phi-4-mini's. No verdict moved on any of the five.
- **Phi-4-mini wrote the record again to the last character**, under another version of the server, asked for as a stream where the record was asked for whole, under other seeds, and in a run that left out the 33 tasks stage 2 ran beside the 331. So for this model neither the version nor the stream changed a draft, and on this showing it repeats itself.
- **SmolLM3-3B's two cannot be laid to a cause.** For Qwen3.5 2B two runs of today agreed with each other, so its three were the version's or the stream's. SmolLM3-3B was run once (point 90). Its two may be the version's or the stream's, or the model may not repeat itself alone. A second run would tell.
- **Each model's replay arms rest on the new run**, by the ruling: for SmolLM3-3B on 329 drafts that are the record's and two that are not, and for Phi-4-mini on the record's own text made again.

What the real runtime did that the stub did not: its answer turned on its version, or on whether the reply was asked for as a stream, or on nothing the lab holds still, on two of SmolLM3-3B's 331 tasks. Nothing failed: no call, no check, no container left behind. Nothing needs a change to the kernel.

## Run B: reviewer A, reviewer B, the gate and plan-then-code, for three models

Made on 3 December 2026 under Ollama 0.40.19 and Docker 29.1.3. The server gave that version before every step. Qwen3.5 2B's arms were made from 12:30 to 14:29 with the code at c1cf41d, and SmolLM3-3B's and Phi-4-mini's from 15:54 to 22:30 at db100ec. Every step ended clean, and each manifest's code differs from its commit in nothing. The 331 tasks under the stricter tests, temperature nought, thinking off, one call in flight. Solo, the reviewers and the gate's second tries wrote under 1,024 tokens a call, and plan-then-code under 1,536.

Reviewer A, reviewer B and the gate were each added by replay to the model's solo run of 3 December. In each of the nine arms all 331 of the solver's first calls were reused, and only the reviews and the second tries were asked of the model. Plan-then-code was made from scratch. The plans, results and manifests are in `experiments/slice-2/b-*`, and the stores in `~/graphreact-lab/stores/slice-2-b-*`.

**To be read before anything is read into reviewer B.** Bukola asked to be told if "Verdict: APPROVED" or the like is common.

- **For Phi-4-mini it is.** 46 of its 329 reviews end in the word APPROVED alone inside a fence of three backticks, as if the word were code. The lab reads a verdict outside code only, so it found none and counted the 46 as unreadable. They are 46 of that arm's 52 unreadable reviews.
- **It moves no answer and no verdict.** An approval and an unreadable review both leave the draft standing. Read the looser way, the arm still passes 212. What moves is how often the reviewer approved: 192 of 329 and not 146.
- **For Qwen3.5 2B and SmolLM3-3B it is not.** One of Qwen3.5 2B's 78 unreadable reviews has such a form, and none of SmolLM3-3B's ten. Four of SmolLM3-3B's ten are a verdict word misspelt.
- **No looser reading was made to stand.** Every count below is the lab's own reading, as ruled. The replies are in the stores.

### Each arm against solo

| Model | Arm | Passed, of 331 | Won | Lost | Exact test | Difference, points | Interval, points | Tokens written, a task | Model calls, a task |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Qwen3.5 2B | **solo** | 158 | | | | | | 207.6 | 1.00 |
| | plan-then-code | 150 | 33 | 41 | 0.416 | -2.4 | -7.6 to +2.7 | 390.7 | 1.00 |
| | reviewer A | 158 | 0 | 0 | 1 | 0.0 | 0.0 to 0.0 | 211.0 | 1.97 |
| | reviewer B | 158 | 0 | 0 | 1 | 0.0 | 0.0 to 0.0 | 391.0 | 1.97 |
| | gate | 166 | 8 | 0 | 0.008 | +2.4 | +0.9 to +4.2 | 261.8 | 1.30 |
| SmolLM3-3B | **solo** | 191 | | | | | | 136.5 | 1.00 |
| | plan-then-code | 179 | 26 | 38 | 0.169 | -3.6 | -8.2 to +1.2 | 230.0 | 1.00 |
| | reviewer A | 192 | 2 | 1 | 1 | +0.3 | -0.6 to +1.5 | 396.6 | 1.97 |
| | reviewer B | 191 | 0 | 0 | 1 | 0.0 | 0.0 to 0.0 | 312.5 | 1.97 |
| | gate | 195 | 4 | 0 | 0.125 | +1.2 | +0.3 to +2.4 | 214.1 | 1.21 |
| Phi-4-mini | **solo** | 206 | | | | | | 139.2 | 1.00 |
| | plan-then-code | 212 | 38 | 32 | 0.550 | +1.8 | -3.0 to +6.6 | 256.2 | 1.00 |
| | reviewer A | 204 | 8 | 10 | 0.815 | -0.6 | -3.0 to +1.8 | 276.8 | 1.99 |
| | reviewer B | 212 | 9 | 3 | 0.146 | +1.8 | 0.0 to +3.9 | 377.7 | 1.99 |
| | gate | 208 | 2 | 0 | 0.500 | +0.6 | 0.0 to +1.5 | 170.4 | 1.23 |

Won is tasks the arm passed and solo failed, and lost the other way. The exact test is two-sided, on the tasks the two disagree on. The difference is the arm's pass rate less solo's. The interval is over 10,000 draws of the 331 tasks, seed 20261202, from the draw 0.025 of the way along to the one 0.975 of the way along. Tokens written are every call's of a task, the reused first draft's among them. Model calls are the solver's and the reviewer's, and leave out the gate's own checks.

### Each arm against plan-then-code

| Model | Arm | Passed, of 331 | Won | Lost | Exact test | Difference, points | Interval, points |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Qwen3.5 2B | **plan-then-code** | 150 | | | | | |
| | solo | 158 | 41 | 33 | 0.416 | +2.4 | -2.7 to +7.6 |
| | reviewer A | 158 | 41 | 33 | 0.416 | +2.4 | -2.7 to +7.6 |
| | reviewer B | 158 | 41 | 33 | 0.416 | +2.4 | -2.7 to +7.3 |
| | gate | 166 | 45 | 29 | 0.081 | +4.8 | -0.3 to +10.0 |
| SmolLM3-3B | **plan-then-code** | 179 | | | | | |
| | solo | 191 | 38 | 26 | 0.169 | +3.6 | -1.2 to +8.2 |
| | reviewer A | 192 | 39 | 26 | 0.136 | +3.9 | -0.9 to +8.8 |
| | reviewer B | 191 | 38 | 26 | 0.169 | +3.6 | -0.9 to +8.5 |
| | gate | 195 | 40 | 24 | 0.060 | +4.8 | 0.0 to +9.7 |
| Phi-4-mini | **plan-then-code** | 212 | | | | | |
| | solo | 206 | 32 | 38 | 0.550 | -1.8 | -6.6 to +3.0 |
| | reviewer A | 204 | 32 | 40 | 0.410 | -2.4 | -7.3 to +2.7 |
| | reviewer B | 212 | 36 | 36 | 1 | 0.0 | -4.8 to +5.1 |
| | gate | 208 | 33 | 37 | 0.720 | -1.2 | -6.0 to +3.6 |

Here won is tasks the arm passed and plan-then-code failed. Tokens and calls are as in the table above.

### What the reviewers did

| Model | Reviewer | Drafts reviewed | Approved | Revised | Unreadable | Revisions that gave the draft's own answer back | Revisions with another answer | Of those: fixed a draft | Broke one | Failed before and after | Passed before and after | Tokens, a review |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Qwen3.5 2B | A | 321 | 29 | 1 | 291 | 0 | 1 | 0 | 0 | 1 | 0 | 3.4 |
| | B | 321 | 243 | 0 | 78 | | | | | | | 189.1 |
| SmolLM3-3B | A | 322 | 13 | 249 | 60 | 222 | 27 | 2 | 1 | 11 | 13 | 267.4 |
| | B | 322 | 310 | 2 | 10 | 0 | 2 | 0 | 0 | 2 | 0 | 180.9 |
| Phi-4-mini | A | 329 | 0 | 329 | 0 | 274 | 55 | 8 | 10 | 22 | 15 | 138.4 |
| | B | 329 | 146 | 131 | 52 | 98 | 33 | 9 | 3 | 10 | 11 | 240.0 |

A draft with no usable answer is not reviewed: ten of Qwen3.5 2B's, nine of SmolLM3-3B's and two of Phi-4-mini's. "The draft's own answer back" is a revision whose answer, as the lab takes it from the reply, is the draft's to the last character.

- **Most revisions change nothing.** SmolLM3-3B under reviewer A said REVISED and then wrote the draft's own answer again 222 times of 249. Phi-4-mini did so 274 times of 329 under reviewer A and 98 times of 131 under reviewer B.
- **Reviewer A's first word says nothing of the draft.** SmolLM3-3B began 309 of its 322 reviews with REVISED, and Phi-4-mini all 329. Qwen3.5 2B wrote the bare word 291 times of 321.
- **The same model on the same drafts turns about with the words.** SmolLM3-3B said REVISED to 96 drafts in a hundred under reviewer A, and APPROVED to 96 in a hundred under reviewer B, 121 of them drafts that fail.
- **Where a revision did change the answer, it broke about as often as it fixed**, but for one arm: 2 fixed and 1 broken, 8 and 10, and for Phi-4-mini under reviewer B 9 and 3.
- **Approvals do not follow the verdict.** Under reviewer B, SmolLM3-3B approved 189 drafts that pass and 121 that fail. Phi-4-mini approved 92 that pass and 54 that fail, and Qwen3.5 2B 146 and 97.
- **Phi-4-mini under reviewer B is the one arm where reviewing did something that might be more than chance**: nine tasks won and three lost, with an exact test of 0.146. It is not told from solo.

What reviewer B's approvals held, beside the verdict: SmolLM3-3B was told to write no code in its account, and 157 of its 310 approvals hold a block of code. In 149 it is the draft's own code, in seven it is other code, and one holds several. The lab reads the verdict and keeps the draft.

### Reviewer B's unreadable reviews

| Model | Reviews | Unreadable | The word REVISED and no code after it | Cut off at the cap | The verdict word alone inside a fence | A verdict word misspelt | Corrected code and no verdict | REVISED and more than one block |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Qwen3.5 2B | 321 | 78 | 56 | 20 | 0 | 0 | 2 | 0 |
| SmolLM3-3B | 322 | 10 | 0 | 3 | 0 | 4 | 2 | 1 |
| Phi-4-mini | 329 | 52 | 0 | 2 | 46 | 1 | 0 | 3 |

The lab's own reasons are four: no block after REVISED, cut off, no verdict, and several blocks. "No verdict" is here told apart by what the reply holds: the word inside a fence, a word misspelt, and corrected code with no word. That telling apart is a reading of the stores made for this report. It is no part of the lab.

Three of each kind, or all there are:

| Model | Kind | Tasks | What the reply holds |
| --- | --- | --- | --- |
| Qwen3.5 2B | REVISED and no code after it | `humaneval-plus/006`, `024`, `037` | An account, then the word REVISED as the last line, and nothing after |
| | Cut off | `humaneval-plus/012`, `036`, `039` | Still weighing the draft at 1,024 tokens |
| | Corrected code and no verdict | `humaneval-plus/005`, `119` | The first says "The draft is REVISED." and gives a block. The second gives a block and no word |
| SmolLM3-3B | Cut off | `humaneval-plus/124`, `137`, `mbpp-plus/0631` | Two say one sentence over and over to the cap. The third writes one correction after another |
| | A verdict word misspelt | `mbpp-plus/0020`, `0775`, `0079`, `0790` | REVIEWED twice and REISED twice as the verdict's line, each with corrected code after it |
| | Corrected code and no verdict | `mbpp-plus/0558`, `0751` | A block of corrected code that a sentence announces, as in "The draft is incorrect. Here is the corrected version:", under no verdict word |
| | REVISED and more than one block | `mbpp-plus/0235` | A correction, then "a more efficient way" in a second block |
| Phi-4-mini | The verdict word alone inside a fence | `humaneval-plus/039`, `067`, `080` | An account that finds nothing wrong, then APPROVED between two lines of three backticks |
| | Cut off | `humaneval-plus/095`, `128` | One sentence over and over to the cap |
| | A verdict word misspelt | `mbpp-plus/0560` | REVIEWED as the last line, and no code |
| | REVISED and more than one block | `humaneval-plus/115`, `mbpp-plus/0765`, `0780` | The corrected code once in the account and once more after REVISED |

What a looser reading would change, were one ruled:

- **Phi-4-mini**: 46 unreadable reviews become approvals, of 30 drafts that pass and 16 that fail. No answer changes. Three more could be read as revisions, all of drafts that fail.
- **SmolLM3-3B**: seven could be read as revisions, the four misspelt, the two with no word and the one of two blocks. Two of the seven are of drafts that pass. What their corrections would score is not known: they were not judged.
- **Qwen3.5 2B**: two could be read as revisions, one of a draft that passes.

### What the gate did

| Model | Drafts put to it | Passed at the first try | Handed back | For its examples | For not defining the function | For not running | Other | Second try passed the gate | And passed the judge | Second try was the same answer again | Second try had no usable answer |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Qwen3.5 2B | 321 | 221 | 100 | 81 | 11 | 7 | 1 | 9 | 8 | 70 | 0 |
| SmolLM3-3B | 322 | 253 | 69 | 62 | 3 | 2 | 2 | 5 | 4 | 20 | 34 |
| Phi-4-mini | 329 | 252 | 77 | 15 | 13 | 49 | 0 | 3 | 2 | 65 | 0 |

- **The gate lost no task for any model**, and won eight, four and two. Only Qwen3.5 2B's eight are told from chance by the exact test.
- **Most second tries are the first answer written again**: 70 of Qwen3.5 2B's 100 and 65 of Phi-4-mini's 77.
- **Half of SmolLM3-3B's second tries gave no answer the lab could take**: 16 ran to the cap and 18 held several blocks, of 69. Its first drafts did so nine times in 331. All 34 were of drafts that fail, so nothing was lost by it, and whatever a second try might have gained there was.
- **Phi-4-mini's drafts were handed back mostly for not running**: 49 of 77. Every one of the 49 holds assertions of the model's own after its function, and stops at one of them. All 49 fail the judge as well, which runs an answer as a program. Whether the function above the assertion is right is not known. `mbpp-plus/0057` is one where it was: the second try left the false assertion out and passes.
- **The two tasks whose own examples are wrong did no harm.** `humaneval-plus/047` and `116` were handed back to all three models, each wrote its answer again, and each still passes. See "The gate, put to the sets' own solutions".
- **The tasks won**: Qwen3.5 2B `humaneval-plus/090`, `106`, `mbpp-plus/0079`, `0105`, `0422`, `0437`, `0453`, `0635`. SmolLM3-3B `humaneval-plus/094`, `mbpp-plus/0057`, `0123`, `0730`. Phi-4-mini `mbpp-plus/0123`, `0587`.

### Replies with no usable answer, and the time

| Model | Arm | Tasks with no usable answer | Of them cut off at the cap | Model calls made | Minutes of calls made |
| --- | --- | --- | --- | --- | --- |
| Qwen3.5 2B | solo | 10 | 10 | 331 | 29 |
| | plan-then-code | 29 | 26 | 331 | 52 |
| | reviewer A | 10 | 10 | 321 | 4 |
| | reviewer B | 10 | 10 | 321 | 24 |
| | gate | 10 | 10 | 100 | 8 |
| SmolLM3-3B | solo | 9 | 6 | 331 | 24 |
| | plan-then-code | 15 | 7 | 331 | 42 |
| | reviewer A | 9 | 6 | 322 | 47 |
| | reviewer B | 9 | 6 | 322 | 33 |
| | gate | 43 | 22 | 69 | 15 |
| Phi-4-mini | solo | 2 | 2 | 331 | 31 |
| | plan-then-code | 1 | 1 | 331 | 81 |
| | reviewer A | 2 | 2 | 329 | 33 |
| | reviewer B | 2 | 2 | 329 | 60 |
| | gate | 2 | 2 | 77 | 9 |

Those not cut off wrote no block, or several. No call failed in any arm, and none wrote past its cap.

### What it says

- **No arm is told from solo for SmolLM3-3B or Phi-4-mini.** The smallest exact test among their eight arms is 0.125. For Qwen3.5 2B the gate is, at 0.008, and no other arm.
- **Plan-then-code costs most and gains nothing that shows.** It writes from 1.7 to 1.9 times solo's tokens. It is behind solo for two models and ahead for one, and none of the three is told from chance. It differs from solo in the prompt and in the cap at once.
- **Reviewer A is solo, near enough, for all three**: 158 and 158, 192 and 191, 204 and 206. For Qwen3.5 2B because it gives no code, and for the other two because it gives the draft's own code back. It doubles the calls and for SmolLM3-3B nearly trebles the tokens.
- **Reviewer B is solo for two models**, by approving nearly everything or by giving no code. For Phi-4-mini it won nine and lost three.
- **The gate is the one structure that lost nothing**, at about a quarter more calls. It cannot lose a task whose draft passes its examples, and where the examples were wrong the models stood by their answers.
- **Against plan-then-code the gate is ahead for two models and behind for one**, and no pair there is told from chance. The nearest are 0.060 and 0.081.
- **A verdict word is weak evidence of a review.** Across the three models the word alone decided little: the same word came with the same code, the other word came for failing drafts, and one model wrote it as code.

### What the real runtime did that the stub did not

1. **A reviewer that says REVISED and gives the draft's own answer back**, most of the time, for two models.
2. **A verdict written as code**: the word alone inside a fence, 46 times.
3. **A verdict word misspelt**: REISED and REVIEWED, five times.
4. **A reviewer told to write no code in its account that wrote the draft out there**, and then approved it: 149 times.
5. **A reply that says one sentence over and over until the cap.**
6. **A second try that is worse formed than the first**: SmolLM3-3B's, half of which could not be taken.
7. **A verdict that turns with the wording and not with the draft.**
8. **Nothing failed**: no call, no check, no container left behind, and the server's version held through every step.

None needs a change to the kernel.

## After run B: the rulings of 4 December, and what was built for them

Bukola's word of 4 December 2026 on the report of run B. It came pasted, with no other word, and is taken as Bukola's own (point 95):

- "Points 79 to 94: all accepted."
- "No model calls needed: Read reviewer B's replies again under a looser rule that accepts a verdict inside a code fence, a misspelt verdict word followed by code, and corrected code with no verdict. Judge any revisions this recovers. Report beside the strict figures."
- "Judge every arm's answers again with top-level test code after the function stripped (assertions and calls the model appended). Report beside the current figures, per model and arm, and say whether any model leaves the range of a third to two thirds."
- "Model calls: One more solo run each for SmolLM3-3B and Phi-4-mini. Report whether each repeats itself."
- "Build a selecting gate: given several answers in a fixed, rotated order, it takes the first that passes the gate, or the first of all if none does."
- "Then, by replay on the recorded solo answers of Qwen3.5 2B, SmolLM3-3B and Phi-4-mini, on the 331 tasks: a. three families and the selecting gate; b. three families and a model selector, once with each model selecting; c. reviewer B with Phi-4-mini reviewing the other two models' drafts. Report each against the best single model and against that model with the code gate: tasks won and lost, the exact test, the interval, tokens a task. Also give the ceiling: tasks passed by at least one of the three. Stop and report."

**Points 79 to 94 stand as they were settled.** Nothing of them is open.

A second word came the same day, on arm (b), after the selector's prompt had been shown again. It too came pasted with no other word, and is taken as Bukola's own (point 117):

- "Run (b) as worded. Read the selector's choice by the looser rule from the start: accept the number inside a code fence, or written as "Answer 2", as well as alone on a line. Report how many choices each reading recovers, and how often the selector picked the first answer shown, whatever it was."

### Read into these rulings, and settled the narrowest way: not ruled on

95. **The message of 4 December** came pasted and with no other word. It is taken as Bukola's own, as points 88 and 89 were.
96. **The two second solo runs are one experiment**, `solo-smol-phi-2`: the first one's plan under another name, SmolLM3-3B first. Each model is kept in a store of the first run's name, under an experiment of its own.
97. **"Repeats itself"** is read as: every one of the 331 replies is the same text, to the last character, in the model's two runs of this version of the server. It is counted twice, by the lab's comparison and by reading each reply whole from the two stores. Verdicts are set side by side as well.
98. **"By replay on the recorded solo answers", for three families, is not the kernel's replay.** A branch in the kernel has one parent, so the three solo stores cannot be branched from together, and the kernel was not changed. The lab has a new kind of experiment, `recorded_answers`: it reads from each recorded store the outcome its solver gave to a task, and puts the three in the message that sends the task in. A node that asks nothing stands in each solver's place and gives that outcome as the solver would have. No solver is asked again. The kernel verifies nothing of what is handed in: that it is what the store holds rests on the lab's reading and on its tests.
99. **A recorded store is handed in only if** it is a solver and a collector and nothing else, its solver asked the model the structure names for that place, and it was asked under the plan's own prompt and settings. Any other is refused before a task is sent.
100. **A task is taken up only if** each of the three stores was sent it in the same words and ended its run. Any other is left out and listed with the reason.
101. **"A fixed, rotated order"** is the order a selector already shows answers in: the solvers in the order the plan names them, turned by the task's name, and each text once, under the first solver in that order to give it. How far a task turns the order is the first eight bytes of the SHA-256 of its name, over three.
102. **Where only one text can be used, the selecting gate makes no check** and takes it: it would be taken whether it passed or not. The outcome says no check was made. Where none can be used the outcome is unusable.
103. **A check that could not be made**, as when a container fails to start, ends the task with no answer. The gate does not fall back on the first.
104. **A selecting gate takes one of three**, as a selector does, and is refused for any other count.
105. **A solver whose answers are handed in has no more room.** The recorded answer was written under the plan's own cap, and a plan that says otherwise is refused.
106. **What an arm of handed-in answers wrote** counts the three recorded answers' tokens and calls with its own: the arm could not exist without them. The selecting gate's own checks are counted as calls by the comparison, as the gate's are (see "Found while building"), and the model calls are given apart.
107. **"Top-level test code after the function"** is rule `appended/1`. Only what stands after the last `def` or `class` of the top level is looked at. Three kinds of statement are taken out: an `assert`, a call and nothing else, and an `if` whose test names `__name__`. An import, an assignment, a loop, and a line of several statements with `;` between them all stay. An answer whose brackets or strings do not close is left as it is. The answer is read as text and none of it is run.
108. **An answer the rule leaves as it was is not checked again**, and keeps its recorded verdict. The same holds for a review the looser reading leaves as it was.
109. **Only the final answer is judged again.** A gate's own decisions were made on the drafts as written, and a reviewer was shown the draft as written. Neither is made again.
110. **"Every arm"** is run B's fifteen: the three models alone, and each under plan-then-code, reviewer A, reviewer B and the gate. The second solo runs and this stretch's own arms are not judged again.
111. **The looser rule** is `loosely/1`. A reply the stricter rule reads is read as before, and one that was cut off stays cut off. Any other is read in the first of three forms that fits. A block that holds one of the two verdict words and nothing else is a verdict and no code. A line of one word within two letters of REVISED, with exactly one block after it, is a revision. And a reply with no verdict and exactly one block that is not the draft character for character is a revision. APPROVED misspelt is not looked for: no reply in the stores has it. A reply with REVISED and several blocks stays unreadable.
112. **The ceiling** is an arm of the comparison made of the three solo stores taken together: a task is passed in it where at least one passed it, and what it wrote is what all three wrote.
113. **"The best single model"** is Phi-4-mini alone, 206 of 331, and "that model with the code gate" is its gate arm of run B, 208.
114. **For (c)** the reviewer's prompt and cap are reviewer B's of run B, word for word. The review is added by the kernel's replay to the drafting model's solo store of 3 December, as run B's were, and the drafting model is asked nothing.
115. **The selector's prompt** had been proposed and not yet run under. It was shown again on 4 December, and arm (b) waited for Bukola's word on it. The word came the same day: "Run (b) as worded."
116. **Two comparisons and not one**, `c-compared` and `c-compared-select`, so that nothing waited on arm (b). Each sets every two of its arms against each other, and nothing is allowed for how many pairs are looked at.
117. **The second message of 4 December** came pasted and with no other word, as the first did. It is taken as Bukola's own.
118. **"The looser rule", for a selector's choice,** is `choice-loosely/1`. A reply with a line that is a whole number and nothing else is read as it always was, and nothing else in it is looked at: if that number names no answer, the reply makes no choice. Any other reply is read by the last place it gives a choice in one of two further forms. One is a block that holds a whole number, or the word "Answer" and a whole number, and nothing else. The other is a line outside any block that is the word "Answer" and a whole number, with nothing but marks around them and between them. Capitals are not minded. A reply that was cut off stays cut off.
119. **A line "Answer 2" that stands over a block of code is no choice.** The prompt shows each answer under such a line, so a reply that copies the answers out has three of them. Only a line with no block next after it is read.
120. **Words are not read for a choice.** "I choose Answer 2", "Answer 2 is right", "Final answer: 2", "Option 2" and "the second" make none. Bukola named two forms and the rule reads those two.
121. **"From the start"** is read as: the selector itself reads by the looser rule while the run is made, and the answer it takes goes on to the judge. It is not a second reading made afterwards beside a stricter one. A plan states it as `"choice": "loosely"` with the selector's prompt, `prompts.json` states it, and such a selector is another version of the role than one that reads a number alone. A plan that says nothing reads as it always did.
122. **"How many choices each reading recovers"** is read as a count of the selector's replies by the form each choice was read in: a number alone on a line, which is all the stricter rule would have read; a number inside a fence; and "Answer 2". Replies read in none are counted too, with why. Every outcome says which form it was read in.
123. **"How often the selector picked the first answer shown, whatever it was"** is counted over the tasks where the selector was asked and made a choice: how many of its choices were the answer shown first, whichever solver's that was, beside how many were the second and the third. It is given apart for tasks that showed two answers and tasks that showed three, since one in two and one in three are what no preference would give.
124. **A choice given in words stayed unread once the runs showed how common it is.** SmolLM3-3B gave 237 of its 326 choices so. Point 120 was settled before the runs and was not changed after them: the arm stands at 64 of 331. What a reading of the words would give was counted by a script from the recorded verdicts, and is given beside the figure and not in its place.
125. **Phi-4-mini's reviews of the other two models' drafts were read by the stricter rule**, as reviewer B's were in run B. The looser rule was ruled for run B's arms. 32 of those reviews are the word APPROVED alone inside a fence, which the looser rule would read as approvals and which leave the draft either way.
126. **The arms of 4 December were not judged again without appended tests** (point 110). What the selecting gate's and the selectors' choices score under that rule was read off the recorded verdicts of the answers they took, and no check was made. The two reviews have no figure under the rule.
127. **The one judging again whose manifest named no commit was made again**, `b-plan-smol-judged-stripped`, once a judging said its code either way. No model is called by it and it checked nothing. Its results are the same bytes as the first making's. The other twelve were left as made.
128. **No pair of a selector and the selecting gate is in the lab's comparisons**, since the two are in separate ones (point 116). That pair was counted by a script from the two results files.

### What was built for the rulings of 4 December

- **Taking out appended tests**, in `appended.rs`. `without_appended_tests` gives an answer without the tests its model appended, and a count of what it took out by kind. It reads the answer as text: names, strings, comments and brackets, and what stands at the top level. None of the answer is run.
- **The looser reading of a review**, in `review.rs`. `read_review_loosely` gives the review and the form it was read in. The reviewer itself reads as it always did: the looser reading is for judging again, and no run uses it.
- **Judging again with the answers taken another way**, in `rejudge.rs`. A plan for judging again says `"answers"`: `as_recorded`, which is what it is taken to mean if it says nothing; `without_appended_tests`; or `reviewed_loosely`. Each task's line says the verdict as recorded and under the rule, whether the answer was checked again, the digest of what was judged, and what was taken out or how the review was read. The stores are only read.
- **The selecting gate**, in `selecting.rs`, and the structure `selecting_gate`: a desk, three solvers, the selecting gate and a collector. It shares the order of the answers with the selector, by one function. Each check is one effect, in the image of the task set, by the gate's own script: the selecting gate sees what the gate sees and no hidden test.
- **Recorded answers handed in**, the experiment `recorded_answers`, in `runner.rs`: a recorded store for each solver of a structure that begins with a desk. A node `Recorded` stands in each solver's place. The results say which stores the answers came from, the tasks left out with why, and for each task what the handed-in answers had cost where they were recorded, apart from the store's own counts.
- **The ceiling**, in `compare.rs`: an arm may say `"passed_by_any": true` and name further results under `"and"`. A task is passed in it where any of its stores passed it. An arm read from results with handed-in answers counts their tokens and calls with its own.
- **The looser reading of a selector's choice**, in `select.rs`: `read_choice_loosely`, rule `choice-loosely/1`, and `"choice": "loosely"` in a plan's selector prompt. The outcome says the form, and the results count the forms.
- **Twenty-one new plans**, under `experiments/slice-2`: eleven named `-judged-stripped`, one for each plan of run B's fifteen arms; `b-reviewer-b-qwen-judged-loosely` and `b-reviewer-b-judged-loosely`; `c-three-gate`; `c-three-select-qwen`, `-smol` and `-phi`; `c-phi-reviews-qwen` and `-smol`; and the comparisons `c-compared` and `c-compared-select`. `tests/plans.rs` holds each to the rulings: the three recorded stores and their order, the selector's prompt word for word and its reading, reviewer B's prompt and cap, the reviewing model, which arms are judged again and how, and the arms and seed of each comparison. Once the runs were made it was given one test more, which holds each run to its own manifest and results: the commit it was made from, with the code differing from it in nothing; the three stores handed in, each in its solver's place; that no solver's model was asked; the server's version; how the selector read; that every draft was reused and every review made by Phi-4-mini; and that each comparison's output is of its plan's arms, seed and draws.
- **132 checks broken, in three rounds.** In the first round 69 were broken and ten failed nothing. Two of the ten were checks nothing could reach, and were taken out. The other eight had no test and were given one: see "Found while building". The second round broke those eight again and 21 more, most of them in the looser reading of a selector's choice. One of the 21 failed nothing, was given an assertion, and fails now. The third round came after the runs: 41 changes to the manifests, results and comparisons the runs wrote, each of which fails the test that holds the runs to them, and one to the judging again's note of its code. A test fails for each of the 130 that stand. Among them are 64 changes to plan files and to what the runs wrote, each of which fails a test in `tests/plans.rs`.
- **All 308 of the lab's tests pass**, the judge's twelve among them: 179 in the library, one in the command and 128 in `tests/`. Clippy and the formatter have nothing to say. At the commit the runs were made from, 4787800, there were 307 and all passed. The one more is the test that holds the runs to their own manifests.
- **Seven commits before the runs**, each of which compiles alone: the stripping rule, the looser reading of a review, judging again, the ceiling, the selecting gate with recorded answers, the looser reading of a selector's choice, and the plans. The unit tests were run at each. The tests that make containers were run for the selecting gate's commit and for the last. **Five after them**: what the judgings again wrote, what the runs on recorded answers wrote, the judging again's note of its code, the one manifest made again, and the test that holds the runs. The whole suite was run again on the last. Nothing was committed and no file of the lab's was changed while the runs were going, so that each names the commit it was made from.
- **Nothing in `graphreact-kernel` or `graphreact-persistence` was changed**, and nothing was asked of the kernel that it lacked.

### SmolLM3-3B and Phi-4-mini, solo a second time: whether each repeats itself

Made on 4 December 2026, from 07:37 to 08:54, with the code at 1d6253e, under Ollama 0.40.19 and Docker 29.1.3. The server gave that version before the run and after it, and the manifest's code differs from its commit in nothing. SmolLM3-3B and then Phi-4-mini, each alone, on the 331 tasks, under the plan of 3 December's run with its name changed: the same prompt, settings and tasks. The seeds differ, as they do in every making. The plan, results and manifest are in `experiments/slice-2/solo-smol-phi-2`, the comparisons in `solo-compared-smol-2` and `solo-compared-phi-2`, and the stores in `~/graphreact-lab/stores/slice-2-solo-smol-phi-2`.

**Phi-4-mini repeats itself. SmolLM3-3B does not, to the last character: two of its 331 replies differ between its two runs. No verdict changed for either.**

| | SmolLM3-3B | Phi-4-mini |
| --- | --- | --- |
| Calls made | 331 | 331 |
| Calls that failed, or wrote past the cap | none | none |
| Minutes of calls | 23.6 | 35.7 |
| **Replies that differ from the first run's, of 331** | **2** | **0** |
| Of them, with another answer taken from the reply | 2 | 0 |
| **Verdicts that changed** | **0** | **0** |
| Passed, of 331: the first run, and the second | 191 and 191, the same tasks | 206 and 206, the same tasks |
| Replies with no usable answer: the first run, and the second | 9 and 9 | 2 and 2 |
| Tokens written: the first run, and the second | 45,168 and 45,167 | 46,076 and 46,076 |

The count is made twice and agrees: by the lab's comparison, and by reading each reply whole from the two stores.

SmolLM3-3B over its three makings, which are stage 2's record under Ollama 0.40.16 and the two runs under 0.40.19:

| Task | Stage 2's record | First run, 3 December | Second run, 4 December | Verdict |
| --- | --- | --- | --- | --- |
| `humaneval-plus/153` | 271 tokens, 1,358 characters | 270 tokens, 1,356 characters | the record's text again | passes in all three |
| `humaneval-plus/159` | 235 tokens, 1,022 characters | the record's text | 233 tokens, 1,000 characters. The same for the first 917 | fails in all three |
| `mbpp-plus/0100` | 228 tokens, 931 characters | 222 tokens, 904 characters | the first run's text | fails in all three |

What it says:

- **Any two of SmolLM3-3B's three makings differ in two replies of 331**, and never the same two. On `humaneval-plus/153` it wrote one text, then another, then the first again.
- **So the two that differed from stage 2's record need not have been the version's or the stream's.** The two runs of 3 and 4 December were asked alike in everything the lab sets but the seed, at temperature nought, and differ as much. `mbpp-plus/0100` is the same in both runs under 0.40.19 and other in the record: that one may be the version's, or the same wavering. It cannot be told from three makings.
- **Phi-4-mini wrote the same 331 replies three times**: in the record, and in both runs.
- **Qwen3.5 2B wrote the same 331 twice** under 0.40.19, on 3 December.
- **No verdict has moved in any making of any of the three.** What moves for SmolLM3-3B is a few characters late in a reply, on about one task in 165.
- **What rests on it.** Each arm added by replay to SmolLM3-3B's solo run of 3 December is added to that one making. Made from scratch, such an arm would start from a draft that differs on about two tasks of 331.

What the real runtime did that the stub did not: a model at temperature nought, asked the same thing under the same version, wrote another reply on two tasks of 331. Nothing failed: no call, no check, no container left behind. Nothing needs a change to the kernel.

### Every arm of run B without the tests its model appended

Made on 4 December 2026, from 10:24 to 10:41, with the code at 4787800 and Docker 29.1.3. No model was called and the stores were only read. Each of run B's fifteen arms was judged again under its own two sets, with rule `appended/1` put to every usable answer: 4,802 answers, of which the rule changed 760. Those 760 were checked again, and the other 4,042 keep the verdict they had. The plans and their outputs are the eleven directories named `-judged-stripped` under `experiments/slice-2`.

**Phi-4-mini leaves the range of a third to two thirds, at the top, on four of its five arms. Qwen3.5 2B and SmolLM3-3B do not move by one task.** A third to two thirds of 331 is from 110.33 to 220.67 tasks.

| Model | Arm | Passed as recorded | Passed with appended tests taken out | Answers the rule changed | Of them, failed and now pass | Passed and now fail |
| --- | --- | --- | --- | --- | --- | --- |
| Qwen3.5 2B | solo | 158 | 158 | 22 | 0 | 0 |
| Qwen3.5 2B | plan-then-code | 150 | 150 | 1 | 0 | 0 |
| Qwen3.5 2B | reviewer A | 158 | 158 | 22 | 0 | 0 |
| Qwen3.5 2B | reviewer B | 158 | 158 | 22 | 0 | 0 |
| Qwen3.5 2B | gate | 166 | 166 | 17 | 0 | 0 |
| SmolLM3-3B | solo | 191 | 191 | 3 | 0 | 0 |
| SmolLM3-3B | plan-then-code | 179 | 179 | 0 | 0 | 0 |
| SmolLM3-3B | reviewer A | 192 | 192 | 3 | 0 | 0 |
| SmolLM3-3B | reviewer B | 191 | 191 | 3 | 0 | 0 |
| SmolLM3-3B | gate | 195 | 195 | 3 | 0 | 0 |
| Phi-4-mini | solo | 206 | **221** | 164 | 15 | 0 |
| Phi-4-mini | plan-then-code | 212 | 213 | 17 | 1 | 0 |
| Phi-4-mini | reviewer A | 204 | **223** | 164 | 19 | 0 |
| Phi-4-mini | reviewer B | 212 | **224** | 155 | 12 | 0 |
| Phi-4-mini | gate | 208 | **224** | 164 | 16 | 0 |

Figures in bold are above two thirds.

What it says:

- **Phi-4-mini appended tests to half of what it wrote alone**: 164 of its 329 usable answers, holding 399 assertions, 67 calls and one block run as a program. Eighty of the 164 passed with them and pass without. Fifteen failed only because of them. Sixty-nine fail either way.
- **Told to plan first, it mostly did not append**: 17 answers of 330.
- **The 49 of run B's report are now known.** The gate handed back 49 of Phi-4-mini's drafts for stopping at an assertion of the model's own. With the appended tests gone, 15 of the 49 pass the task's tests and 34 fail them.
- **Alone, Phi-4-mini is at 221 of 331, 66.8 in a hundred**: one task over two thirds. Three of its other arms are two or three tasks further over. Plan-then-code, at 213, is inside.
- **Qwen3.5 2B appended to 22 answers and SmolLM3-3B to three.** Every one passes or fails as it did.
- **No answer that passed fails without its appended tests**, in any arm.
- **The count was made twice.** The rule was written a second time from its words, with Python's own parser and not the lab's reader, and put to the same 4,802 answers. The two agree on every answer: the same 760 changed, to the same text.

This changes what was judged and nothing of what was made. The gate still handed drafts back for their own assertions, and reviewers were still shown them. An arm made again with a solver that appends nothing could come out otherwise.

### Reviewer B's replies, read by the looser rule

Made on 4 December 2026, from 10:41 to 10:42, with the code at 4787800. No model was called. Reviewer B's three arms of run B were judged again with every review the store has as unreadable read by rule `loosely/1`. A revision that recovers is judged, and an approval leaves the draft, which is what the arm ended with. The plans and their outputs are `b-reviewer-b-qwen-judged-loosely` and `b-reviewer-b-judged-loosely`.

**The looser rule reads 53 of the 140 unreadable reviews, and changes no arm's count of tasks passed.**

| | Qwen3.5 2B | SmolLM3-3B | Phi-4-mini |
| --- | --- | --- | --- |
| Reviews unreadable under the stricter rule | 78 | 10 | 52 |
| Read by the looser rule | 1 | 6 | 46 |
| As an approval: the verdict alone inside a fence | 0 | 0 | 46 |
| As a revision: a misspelt verdict and then code | 0 | 4 | 0 |
| As a revision: code with no verdict | 1 | 2 | 0 |
| Still unreadable | 77 | 4 | 6 |
| Revisions judged | 1 | 6 | 0 |
| Of them: failed before and passes revised | 0 | 1 | 0 |
| Passed before and fails revised | 0 | 1 | 0 |
| Fails either way | 1 | 3 | 0 |
| Passes either way | 0 | 1 | 0 |
| **Passed of 331, under the stricter rule** | **158** | **191** | **212** |
| **Passed of 331, under the looser rule** | **158** | **191** | **212** |
| Approved, revised: stricter | 243, 0 | 310, 2 | 146, 131 |
| Approved, revised: looser | 243, 1 | 310, 8 | 192, 131 |

What it says:

- **Phi-4-mini's 46 were approvals.** The word APPROVED alone inside a fence leaves the draft, which is what stood already. Under the looser rule it approved 192 drafts and not 146, and nothing it passed or failed moves.
- **Seven revisions were recovered, one for Qwen3.5 2B and six for SmolLM3-3B.** One fixes its draft, `mbpp-plus/0558`, and one breaks it, `mbpp-plus/0751`. The other five leave the verdict as it was.
- **What stays unreadable.** For Qwen3.5 2B: 56 replies that say REVISED and give no code, 20 cut off at the cap, and one with no verdict. For SmolLM3-3B: three cut off and one with several blocks. For Phi-4-mini: two cut off, three with several blocks, and one with no verdict. The rule was not written to read any of these.
- **The stricter rule, put to each reply again, reads every one as the store has it.** So the replies found in the stores are the ones the runs read.

## On recorded answers: the selecting gate, a selector, Phi-4-mini as the others' reviewer, and the ceiling

Made on 4 December 2026, with the code at 4787800, under Ollama 0.40.19 and Docker 29.1.3. The server gave that version before every step, every step ended clean, and each manifest's code differs from its commit in nothing. Every arm here starts from the three solo runs of 3 December: Qwen3.5 2B's in `slice-2-solo-1`, and SmolLM3-3B's and Phi-4-mini's in `slice-2-solo-smol-phi`. No solver was asked again. The tasks are the 331 under the stricter tests.

- **(a) Three families and the selecting gate**, `c-three-gate`, from 10:42 to 11:00. No model was called. All 331 tasks were taken up: each of the three stores had been sent each task in the same words and had ended its run. The gate made 445 checks, in 557 seconds of checking.
- **(b) Three families and a model selector**, once with each model selecting: `c-three-select-qwen` from 13:05 to 13:54, `c-three-select-smol` from 13:54 to 14:29 and `c-three-select-phi` from 14:29 to 15:20. The three recorded answers were handed in as in (a), and the selector's model was asked once a task where there was more than one text to choose from: 326 calls in each run, at temperature nought under 1,024 tokens a call. Its choice was read by rule `choice-loosely/1` from the start.
- **(c) Phi-4-mini as reviewer B of the other two models' drafts**, `c-phi-reviews-qwen` from 11:00 to 12:02 and `c-phi-reviews-smol` from 12:02 to 13:04. Each was added by the kernel's replay to the drafting model's solo store. All 331 of the solver's calls were reused in each, and only Phi-4-mini's reviews were asked: 321 and 322, at temperature nought under 1,024 tokens a call.
- **The ceiling and the two comparisons**, `c-compared` at 13:04 and `c-compared-select` at 15:20.

The plans, results and manifests are in `experiments/slice-2/c-*`, and the stores in `~/graphreact-lab/stores/slice-2-c-*`.

**The best single model is Phi-4-mini alone, 206 of 331. With the code gate it passed 208. At least one of the three passed 258. The selecting gate passed 227. No selector reached the best single model: 185, 64 and 196. Phi-4-mini's reviews brought the other two models' drafts to 164 and 195.**

### Each arm against the best single model, and against it with the gate

Against Phi-4-mini alone, 206 of 331:

| Arm | Passed, of 331 | Won | Lost | Exact test | Difference, points | Interval, points | Tokens written, a task | Model calls, a task |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| **Phi-4-mini alone** | 206 | | | | | | 139.2 | 1.00 |
| Phi-4-mini with the gate | 208 | 2 | 0 | 0.500 | +0.6 | 0.0 to +1.5 | 170.4 | 1.23 |
| (a) Three families and the selecting gate | **227** | 40 | 19 | 0.009 | +6.3 | +1.8 to +10.9 | 483.3 | 3.00, none of them made here |
| (b) Three families, Qwen3.5 2B selects | 185 | 30 | 51 | 0.026 | -6.3 | -11.5 to -1.2 | 770.9 | 3.98 |
| (b) Three families, SmolLM3-3B selects | 64 | 6 | 148 | 2e-36 | -42.9 | -48.6 to -37.2 | 618.6 | 3.98 |
| (b) Three families, Phi-4-mini selects | 196 | 26 | 36 | 0.253 | -3.0 | -7.6 to +1.5 | 645.3 | 3.98 |
| (c) Qwen3.5 2B's drafts, Phi-4-mini reviewing | 164 | 35 | 77 | 0.00009 | -12.7 | -18.7 to -6.6 | 451.5 | 1.97 |
| (c) SmolLM3-3B's drafts, Phi-4-mini reviewing | 195 | 42 | 53 | 0.305 | -3.3 | -9.1 to +2.4 | 381.3 | 1.97 |
| The ceiling: passed by at least one of the three | **258** | 52 | 0 | 4e-16 | +15.7 | +12.1 to +19.6 | 483.3 | 3.00 |

Against Phi-4-mini with the gate, 208 of 331:

| Arm | Passed, of 331 | Won | Lost | Exact test | Difference, points | Interval, points |
| --- | --- | --- | --- | --- | --- | --- |
| **Phi-4-mini with the gate** | 208 | | | | | |
| Phi-4-mini alone | 206 | 0 | 2 | 0.500 | -0.6 | -1.5 to 0.0 |
| (a) Three families and the selecting gate | **227** | 39 | 20 | 0.018 | +5.7 | +1.2 to +10.3 |
| (b) Three families, Qwen3.5 2B selects | 185 | 29 | 52 | 0.014 | -6.9 | -12.4 to -1.8 |
| (b) Three families, SmolLM3-3B selects | 64 | 5 | 149 | 6e-38 | -43.5 | -49.2 to -38.1 |
| (b) Three families, Phi-4-mini selects | 196 | 26 | 38 | 0.169 | -3.6 | -8.5 to +1.2 |
| (c) Qwen3.5 2B's drafts, Phi-4-mini reviewing | 164 | 35 | 79 | 0.00005 | -13.3 | -19.3 to -6.9 |
| (c) SmolLM3-3B's drafts, Phi-4-mini reviewing | 195 | 41 | 54 | 0.218 | -3.9 | -9.7 to +1.8 |
| The ceiling: passed by at least one of the three | **258** | 51 | 1 | 2e-14 | +15.1 | +11.2 to +19.0 |

Won is tasks the arm passed and the other failed, and lost the other way. The exact test is two-sided, on the tasks the two disagree on. The difference is the arm's pass rate less the other's. The interval is over 10,000 draws of the 331 tasks, seed 20261202, from the draw 0.025 of the way along to the one 0.975 of the way along. Nothing is allowed for how many pairs are looked at. The rows are of two comparisons, `c-compared` and `c-compared-select`, which hold the same two arms of Phi-4-mini.

Tokens written are every call's that the arm's answer rests on. For the selecting gate and the ceiling that is all three recorded solo answers, 68,722, 45,168 and 46,076 tokens: neither wrote a token of its own. For a selector it is those and what the selector wrote, which came to 288, 135 and 162 tokens a task. For the two reviews it is the recorded draft and Phi-4-mini's review, which came to 244 and 245 tokens a task. Model calls leave out a gate's own checks. The selecting gate made 1.34 checks a task, and the gate under Phi-4-mini 1.23. Of a selecting arm's 3.98 calls a task, 0.98 were made here.

### The ceiling

At least one of the three passed 258 of the 331 tasks: 77.9 in a hundred, where the best of them alone passed 62.2. None of the three passed the other 73. The one task the ceiling loses to Phi-4-mini with the gate is `mbpp-plus/0123`, which Phi-4-mini passed at its second try and no recorded solo answer passes.

The ceiling is no arm that can be run. It is what a chooser that never erred would reach on these recorded answers, and it knows the hidden tests.

### (a) What the selecting gate did

| | Tasks | Passed the judge |
| --- | --- | --- |
| Three texts to choose from | 279 | |
| Two, since two of the three gave one text or one gave none | 47 | |
| One, taken with no check | 5 | 5 |
| Took the first that passed the gate | 292 | 220 |
| Of them: the first shown | 243 | 187 |
| The second shown | 39 | 27 |
| The third shown | 10 | 6 |
| None passed the gate, and took the first shown | 34 | 2 |
| **All** | **331** | **227** |

It took Qwen3.5 2B's answer on 95 tasks, SmolLM3-3B's on 117 and Phi-4-mini's on 119. A text that two models gave is counted for the first of them in the task's order.

- **Every task it lost against the ceiling, it lost by passing a wrong answer.** On 31 tasks an answer passed the gate and fails the judge while another of the three passes the judge. On 23 of them one other answer was right, and on eight both others were.
- **Where none passed the gate, nothing was lost by taking the first.** On 32 of those 34 tasks no answer of the three passes the judge. On the other two the first shown fails the gate and passes the judge, and it was taken.
- **The gate passes what the judge fails far more often than it fails what the judge passes.** Of its 445 checks, 292 passed. The judge passes 220 of those answers and fails 72. Of the 153 it turned away, the judge passes six.
- **What it turned away.** 107 answers for an example of the task, 37 for not running, six for not defining the function, and one each for time, for memory and for not being read as Python.
- **The order alone would have given 194.** The answer shown first, taken with no check, passes the judge on 194 of the 331 tasks. The gate's checks are worth 33 tasks over that.

### (b) What the selectors did

Bukola asked how many choices each reading recovers, and how often the selector picked the first answer shown, whatever it was.

| | Qwen3.5 2B selects | SmolLM3-3B selects | Phi-4-mini selects |
| --- | --- | --- | --- |
| Tasks with one text, taken and no model asked | 5 | 5 | 5 |
| Tasks the selector was asked on | 326 | 326 | 326 |
| **Choices read** | **296** | **87** | **325** |
| As a number alone on a line, which the stricter rule reads too | 265 | 84 | 323 |
| As "Answer 2" on a line of its own, which the looser rule adds | 31 | 3 | 2 |
| As a number inside a fence, which the looser rule adds | 0 | 0 | 0 |
| **Replies no choice was read in** | **30** | **239** | **1** |
| Cut off at the cap | 30 | 1 | 0 |
| The choice said in words and on no line of its own | 0 | 237 | 0 |
| Other | 0 | 1 | 1 |
| **Took the first answer shown, of its choices** | **182 of 296, 61 in a hundred** | **37 of 87, 43 in a hundred** | **167 of 325, 51 in a hundred** |
| Three shown: took the first, the second, the third | 149, 51, 54 of 254 | 18, 6, 42 of 66 | 142, 76, 60 of 278 |
| Two shown: took the first, the second | 33, 9 of 42 | 19, 2 of 21 | 25, 22 of 47 |
| Took Qwen3.5 2B's answer, SmolLM3-3B's, Phi-4-mini's | 116, 86, 94 | 21, 44, 22 | 111, 100, 114 |
| **Passed of 331** | **185** | **64** | **196** |
| Tokens written, a call | 292 | 137 | 165 |
| Minutes of calls | 41 | 33 | 44 |

A reply with no choice read is a task with no usable answer, and counts as not passed. No call failed and none wrote past its cap.

- **The looser reading recovered 36 choices of 708**: 31 of Qwen3.5 2B's, three of SmolLM3-3B's and two of Phi-4-mini's, every one as "Answer 2" on a line of its own. No model put its number inside a fence. Under the stricter rule Qwen3.5 2B's arm would have had 31 more tasks with no answer.
- **SmolLM3-3B answered the selector's words in a form neither rule reads.** In 237 of its 326 replies the choice is in a sentence. 150 open "Answer 2 is the most likely to be right for every input the task allows." and say it nowhere else. 66 end in a sentence such as "The number of the answer I choose is 1." And 21 end in "Number: 1". Point 120 settled that words are not read, so each of the 237 is a task with no answer. Its 64 of 331 measures that reading, and not how SmolLM3-3B chooses.
- **Read by a script that takes those words, SmolLM3-3B's arm would stand near 192 of 331.** The 237 name the first answer shown 72 times, the second 35 and the third 130, and the answers so named pass alone on 128 tasks. No such reading was made to stand and nothing was judged for it: the verdicts are the recorded ones of the answers named. It is still under Phi-4-mini alone. **Since then a rule was stated and the answers judged, by Bukola's ruling later that day: 189.** See "A selector's choice given in words".
- **Qwen3.5 2B argued to the cap 30 times and chose nothing.** Each of the 30 is still weighing the answers at 1,024 tokens. 25 of them are HumanEval tasks.
- **Each selector leans to a place.** Qwen3.5 2B took the first of three 59 times in a hundred and Phi-4-mini 51, where no lean would give 33. SmolLM3-3B took the third of three 64 times in a hundred, and in its worded choices 62 times: 130 of 211. The order is turned by the task's name, so the place says nothing of whose answer it is.
- **Where the choice mattered, a selector did about as well as taking the first answer shown.** On the tasks where some of the answers shown pass alone and some fail, Qwen3.5 2B took one that passes on 77 of 129. The first shown passes on 76 of them, and a choice with no skill would take one that passes on 68. For Phi-4-mini it is 86 of 147, with 83 and 76. For SmolLM3-3B, on the few it chose, 21 of 34, with 20 and 18.
- **Where the first answer shown fails and another passes, Qwen3.5 2B took the first anyway on 27 tasks of 53**, and one that passes on 19. Phi-4-mini took the first on 32 of 64, and one that passes on 29.
- **The selecting gate is ahead of every selector**: by 51 tasks won to 9 lost against Qwen3.5 2B selecting, and 45 to 14 against Phi-4-mini selecting. Those pairs were counted by a script from the two results files, since the two are in separate comparisons.
- **No prompt neared the context.** The longest prompt a selector was sent is 2,623 tokens, and the longest prompt and reply together 3,079, under the 4,096 the server gives.
- **The one reply of Phi-4-mini's that was not read** ends in the line "1. Answer 1", on `humaneval-plus/066`.

The counts of shapes, of what words would give, and of the tasks where the choice mattered are a reading of the stores and results by scripts that are no part of the lab: see "Limits".

### (c) What Phi-4-mini did as the others' reviewer

| | Qwen3.5 2B's drafts | SmolLM3-3B's drafts | Its own drafts, in run B |
| --- | --- | --- | --- |
| Passed of 331, the drafts alone | 158 | 191 | 206 |
| **Passed of 331, reviewed by Phi-4-mini** | **164** | **195** | **212** |
| Drafts reviewed | 321 | 322 | 329 |
| Approved | 188 | 176 | 146 |
| Of them: drafts that pass, and drafts that fail | 98 and 90 | 113 and 63 | 92 and 54 |
| Revised | 98 | 122 | 131 |
| Of them: the draft's own answer given back | 57 | 83 | 98 |
| Another answer | 41 | 39 | 33 |
| Of those: fixed a draft | 9 | 6 | 9 |
| Broke one | 3 | 2 | 3 |
| Failed before and after | 22 | 19 | 10 |
| Passed before and after | 7 | 12 | 11 |
| Unreadable | 35 | 24 | 52 |
| Of them: the word APPROVED alone inside a fence | 21 | 11 | 46 |
| Tokens, a review | 251.5 | 251.7 | 240.0 |
| Minutes of reviews | 56 | 55 | 60 |

A draft with no usable answer is not reviewed: ten of Qwen3.5 2B's and nine of SmolLM3-3B's. An unreadable review leaves the draft standing.

- **Phi-4-mini's review raised each of the other two a little, and neither to where Phi-4-mini stands alone.** Qwen3.5 2B's drafts went from 158 to 164, and SmolLM3-3B's from 191 to 195. Phi-4-mini alone passes 206.
- **It fixed three drafts for each one it broke, for all three models' drafts**: nine and three, six and two, nine and three. None of the three is told from chance alone: the exact tests are 0.146, 0.289 and 0.146. Taken together they are 24 fixed and 8 broken, which is 0.007 on those 32 tasks. That adding together was not planned before the runs.
- **Most of what it revised it did not change.** It said REVISED and gave the draft's own answer back 57 times of 98 and 83 times of 122, as it did with its own drafts.
- **Its approvals lean the right way, weakly.** It approved 62 in a hundred of Qwen3.5 2B's drafts that pass and 55 in a hundred of those that fail. For SmolLM3-3B's it was 59 and 48.
- **It wrote the verdict as code here too**: APPROVED alone inside a fence, 21 and 11 times. The looser rule was ruled for run B's arms, and these runs were read by the stricter one, as reviewer B's were. An approval and an unreadable review both leave the draft, so reading them would move no verdict.
- **A review costs more than the draft it reviews.** About 250 tokens a review, where the drafts were 208 and 136 tokens a task.

### The same, with the appended tests taken out

Not asked for when it was written, and no check was made for it. **Since then the selecting gate was made again on stripped answers and judged, by Bukola's ruling later that day: 228 where 227 is read off here.** See "The selecting gate on answers without their appended tests". The selectors' figures below are still read off. Every answer the selecting gate or a selector took is one of the three recorded solo answers, and each of those was judged again without its appended tests in "Every arm of run B without the tests its model appended". So what their choices score under that rule can be read off, task by task. The interval is not given: the lab's comparison was not made for it.

| | Passed as recorded | Passed with appended tests taken out |
| --- | --- | --- |
| Phi-4-mini alone | 206 | 221 |
| Phi-4-mini with the gate | 208 | 224 |
| (a) The selecting gate's choices | 227 | 227 |
| (b) Qwen3.5 2B's choices | 185 | 189 |
| (b) SmolLM3-3B's choices | 64 | 65 |
| (b) Phi-4-mini's choices | 196 | 203 |
| The ceiling | 258 | 260 |

| With appended tests taken out | Won | Lost | Exact test | Difference, points |
| --- | --- | --- | --- | --- |
| The selecting gate against Phi-4-mini alone | 28 | 22 | 0.480 | +1.8 |
| The selecting gate against Phi-4-mini with the gate | 26 | 23 | 0.775 | +0.9 |
| Qwen3.5 2B selecting against Phi-4-mini alone | 21 | 53 | 0.0003 | -9.7 |
| Phi-4-mini selecting against Phi-4-mini alone | 19 | 37 | 0.022 | -5.4 |
| The ceiling against Phi-4-mini alone | 39 | 0 | 4e-12 | +11.8 |
| The ceiling against the selecting gate | 33 | 0 | 2e-10 | +10.0 |

- **Most of the selecting gate's lead over the best single model is Phi-4-mini's own assertions.** As recorded it is ahead by 21 tasks, with an exact test of 0.009. With the appended tests taken out it is ahead by six, and is not told from Phi-4-mini alone.
- **The selectors fall further behind.** A selector's choices gain four, one and seven tasks from the rule, where Phi-4-mini alone gains fifteen. Phi-4-mini selecting is behind Phi-4-mini alone by 18 tasks under the rule, where as recorded it was behind by ten and not told from it.
- **The ceiling moves little**: 260 for 258. Where Phi-4-mini's answer stopped at its own assertion, another model had mostly passed the task already.
- **The reading script's exact test agrees with the lab's** on the two pairs both made: 0.00864 and 0.0183.
- The two reviews are not in this table. A revision is a text no solo store holds, so it has no verdict under the rule until it is judged again.

### What it says

- **Choosing among the three is worth up to 52 tasks, and nothing here got half of it.** At least one of the three passes 258 tasks where the best of them passes 206. The selecting gate got 21 of the 52 as recorded. Each selector ended under the best single model.
- **The one arm ahead of the best single model is the selecting gate, and most of its lead is Phi-4-mini's own assertions.** As recorded it is ahead of Phi-4-mini alone at 0.009 and of Phi-4-mini with the gate at 0.018. With appended tests taken out it is six tasks ahead of Phi-4-mini alone and not told from it.
- **A check that runs the task's examples chose better than any of the three models did.** It is ahead of each selector, by 31 tasks or more, and it calls no model.
- **A model asked to choose leaned to a place and added little.** Where the answers disagreed, each selector took one that passes about as often as the first answer shown does.
- **SmolLM3-3B is not measured as a selector.** Nearly three replies in four gave the choice in words, which the rule as settled does not read. Read with its words it would stand near 192, under the best single model. Read by a stated rule and judged, later that day, it stands at 189: see "A selector's choice given in words".
- **A stronger model's review does not lift a weaker model's drafts to where the stronger stands.** Phi-4-mini's reviews added six tasks to Qwen3.5 2B's 158 and four to SmolLM3-3B's 191, and Phi-4-mini alone passes 206. It fixed three drafts for each it broke, as it did with its own.
- **Every arm here costs several times what the best single model wrote.** From 3.5 to 5.5 times its tokens for the arms of three families, and 3.2 and 2.7 times for the reviews of Qwen3.5 2B's drafts and of SmolLM3-3B's.
- **Each arm is one making.** The selectors and the reviews were each asked once, at temperature nought, on one making of each model's solo answers.

### What the real runtime did that the stub did not

1. **A selector that gives its choice in a sentence and on no line of its own**: SmolLM3-3B, in 237 replies of 326.
2. **A selector that writes "Answer 2" for its choice**, as the answers were headed: 36 times over the three models.
3. **A selector that weighs the answers until the cap and chooses none**: Qwen3.5 2B, 30 times.
4. **A selector that leans to a place**: the first for two models, the last of three for the third.
5. **A choice written as an item of a list**, "1. Answer 1": once.
6. **A reviewer that writes its verdict as code for another model's drafts as for its own**: 32 times over the two runs.
7. **No selector's prompt neared the context**: 2,623 tokens at the most, of 4,096.
8. **Nothing failed**: no call, no check, no container left behind, and the server gave version 0.40.19 before every step and after the last.

None needs a change to the kernel.

## The last ruling of 4 December: choices given in words, the selecting gate on stripped answers, and the end of the coding experiments

Bukola's third word of 4 December 2026, on the report of the runs on recorded answers. It came pasted, with no other word, and is taken as Bukola's own (point 129):

- "Points 95 to 128: all accepted."
- "No model calls: Read a selector's choice given in words, by a rule you state, and judge what that recovers. Report the three selector arms again."
- "Strip appended tests from the three models' recorded answers first, then run the selecting gate again on the stripped answers, and judge. Compare with Phi-4-mini alone, stripped. Give the ceiling stripped as well."
- "Leave the thinking arm in no run."
- "Then stop: the coding experiments end here. Write a short summary of runs A to C in the lab's record, with every limit, and commit."

**Points 95 to 128 stand as they were settled.** Nothing of them is open.

### Read into this ruling, and settled the narrowest way: not ruled on

129. **The third message of 4 December** came pasted and with no other word, as the first two did. It is taken as Bukola's own.
130. **"A rule you state"** is rule `choice-in-words/1`, stated in full under "A selector's choice given in words". **It was written after the replies had been read.** Its three forms are the three shapes SmolLM3-3B's replies were seen to have that morning. It is a rule fitted to these replies, and what it would read of another model's replies, or of replies to another prompt, is not known.
131. **The rule reads three forms and closed lists of words, and nothing near them.** `more` may stand for `most` and `correct` for `right`, as the replies were seen to write, and five words may open a sentence. "Answer 1 is the correct choice", "I would choose Answer 1", "Number of the answer chosen: 1", "The answer is 2", "Option 2" and "the second" make no choice.
132. **Every sentence that states a choice must name the same answer.** A reply whose words name two answers gives no choice: the last does not decide. A number that is no answer's gives none either.
133. **Words are read only where the looser rule finds no place of a choice at all.** A reply that `choice-loosely/1` read stays as it was read, also where its words name another answer. A reply whose number names no answer stays without a choice, whatever its words say.
134. **A reply that was cut off stays cut off**, whatever its words say.
135. **"Judge what that recovers"** is a judging again of each selector's store, with `"answers": "choice_read_in_words"`. Where the store holds no choice for a task and the reply's words name one answer, that answer is put to the judge in a container, under the judge the run was made with. It is not read off the verdict the same text has in its solo store. Every other task keeps the verdict the store holds, and no model is called.
136. **Words are read only into a run whose own account can be made again.** The answers a selector was shown and their order are worked out again from what its solvers sent it, and the store's own reading of the reply is made again. Where either comes out otherwise than the store says, the task's line says so and no words are read there.
137. **A line of such a judging keeps the store's own count of usable answers.** A recovered line has no `answer_sha256`, since the store holds no answer for it, and `judged_sha256` says what was judged.
138. **"Report the three selector arms again"** is a comparison, `c-compared-select-in-words`: each selector's arm read from its judging again, against Phi-4-mini alone and Phi-4-mini with the gate as recorded, under the seed and draws of the comparisons before it. A line of a judging again now carries what the handed-in answers cost, so an arm's tokens are counted as they were.
139. **"Strip appended tests from the three models' recorded answers first"** is done by rule `appended/1`, at the host, as each task's message is made. The recorded stores are only read. The message says of each answer what was taken out and the digest of the answer as recorded. The node that stands in a solver's place says how its answer was taken, so the structure is another than `c-three-gate`'s. Tokens are counted as the answers cost where they were recorded: the appended tests were written, and are paid for.
140. **"Then run the selecting gate again on the stripped answers, and judge"** is a new making, `c-three-gate-stripped`: the plan of `c-three-gate` with its name changed and `"answers": "without_appended_tests"`, and nothing else. The order, and which texts count as the same, are of the stripped texts. The judge is the run's own, on what the gate took. No model is called.
141. **"Compare with Phi-4-mini alone, stripped"** is against the arm of `solo-smol-phi-judged-stripped`, 221 of 331. Phi-4-mini with the gate, stripped, 224, is set beside it, as every table before had both bases. It was not asked for.
142. **"The ceiling stripped"** is the tasks passed by at least one of the three solo stores as each was judged again without appended tests.
143. **The selecting gate's choices of the morning were not judged again stripped.** The 227 under "The same, with the appended tests taken out" is still read off. It is another thing than the new run: there the gate chose among the answers as written, and here among the stripped.
144. **The selectors and the two reviews were not made again on stripped answers.** That would call a model.
145. **Rule `appended/1` was left as it is**, though it was found to leave the blank lines that stood before an appended test: see "Found while building". The morning's judgings were made under it.
146. **"Leave the thinking arm in no run."** Its plan stays in the repository. No run of it was made and none is proposed.
147. **"The coding experiments end here"** is read as: after these two, no run on the task sets is made, with a model or without. The lab's code, plans, stores and the six models stay as they are. Whether the 17.28 GB of weights are to be removed is Bukola's to say. Set 2 stays held and unfetched. Nothing is pushed.
148. **"Runs A to C".** Run A is the replay check of 3 December, and run B that day's fifteen arms. "Run C" is read as the arms on recorded answers of 4 December, whose plans are named `c-`, with the two made for this ruling. The solo runs and the judgings again are spoken of where a limit rests on them.
149. **"With every limit"** is read as every limit that bears on what runs A to C say. They are gathered in the summary. The section "Limits" stays whole, and holds the rest.

### What was built for it

- **The reading of a choice given in words**, in `select.rs`: `read_choice_in_words`, rule `choice-in-words/1`, and `stated_in_words`, which gives every place a reply states a choice in words whatever else it holds. No run uses either: a selector reads as it did, by the stricter rule or the looser as its plan says. The looser rule's search for a place of choice was drawn out into a function of its own, so that both rules ask the same question of a reply.
- **Judging again with a selector's worded choices read**, in `rejudge.rs`: a plan says `"answers": "choice_read_in_words"`. For each run of a selector's store it works out again which answers the selector was shown and in what order, sets that and the store's own reading against what the outcome says, and reads words only where both hold. An answer so named is put to the judge. A task's line says how its choice was come by, in what form, which answer of how many, whose it was, and whether the words of a reply that also gave a number name the same answer. The stores are only read and no model can be called.
- **What the handed-in answers cost, on a line of a judging again.** A comparison could not count an arm's tokens from a judging again of a store with handed-in answers: the cost is in no store. The line carries it now, read from the task's message, and the limit that said otherwise is struck out below.
- **Recorded answers handed in without their appended tests**, in `runner.rs` and `selecting.rs`: a `recorded_answers` experiment may say `"answers": "without_appended_tests"`. Each answer is put through rule `appended/1` at the host as the task's message is made. The message, the results and the manifest say the rule, the digest of each answer as recorded, whether it changed and what was taken out, and the structure says it too. A plan that says nothing hands answers in as recorded, and what was written for the plans of the morning is as it was.
- **Six new plans**, under `experiments/slice-2`: `c-three-select-qwen-judged-in-words`, `-smol-` and `-phi-`; `c-compared-select-in-words`; `c-three-gate-stripped`; and `c-compared-stripped`. `tests/plans.rs` holds each to the ruling: that the three judgings read words and are of the three selectors' stores under the judge those were made with, that the gate's plan on stripped answers is the morning's plan with its name and that one word changed and nothing else, and the arms, seed and draws of the two comparisons.
- **One test more once the runs were made**, in `tests/plans.rs`. It holds each of the six outputs to its own manifest and results: the commit it was made from, with the code differing from it in nothing; that no model was called; the rule's name, in a judging and in the gate's run; that every run's own account came out again as its store has it, and that every answer named in words was judged; the three stores handed in, each in its solver's place, and stripped; and each comparison's arms, seed and draws.
- **125 checks broken, in two rounds.** Before the runs 87: 59 changes to the source and 28 to plan files. One failed nothing, the rule's name under another revision, and a test holds the name in its letters now: see "Found while building". After the runs 38: changes to the manifests, results and comparisons the runs wrote, each of which fails the test that holds the runs to them. A test fails for each of the 125, and every file was put back as it was.
- **All 321 of the lab's tests pass**, the judge's twelve among them: 188 in the library, one in the command and 132 in `tests/`. Clippy and the formatter have nothing to say. At the commit the runs were made from, cb59535, there were 320 and all passed. The one more is the test that holds the runs.
- **Four commits before the runs**, each of which compiles alone with its tests: the rule for words, answers handed in stripped, judging again with words read, and the plans. The unit tests were run at each, and the tests that make containers for the commit they bear on. The whole suite had been run on the same files before the first. **Three after them**: what the judgings wrote, what the gate's run wrote, and the test that holds the runs. The whole suite was run again on the last. Nothing was committed and no file of the lab's was changed while the runs were going, so that each names the commit it was made from.
- **Nothing in `graphreact-kernel` or `graphreact-persistence` was changed**, and nothing was asked of the kernel that it lacked.

### A selector's choice given in words

**The rule, `choice-in-words/1`, as stated.**

It reads only a reply that ended by itself and in which the looser rule, `choice-loosely/1`, finds no place of a choice: no line that is a number alone, no number in a fence, no line that is "Answer 2". Any other reply is left as it was read.

The lines of the reply outside blocks of code are read sentence by sentence. Marks of emphasis are taken out (`*`, `_`, a backtick, `#`), capitals are not minded, and any run of spaces is one space. A sentence ends at a full stop, a mark of exclamation or a question mark that a space or the line's end follows. A sentence may open with `therefore`, `thus`, `hence`, `so` or `overall`, with a comma after it or none, and that word is set aside.

A sentence states a choice in one of three forms, where `N` is a whole number:

| Form | What the sentence is | As in |
| --- | --- | --- |
| As a label | It is all its line holds: the word `number`, a colon or a sign of equality or neither, and `N` or `answer N`, and nothing more | "Number: 2" |
| In a sentence of choosing | It is `the number of the answer is N` or `the number of the answer I choose is N` and nothing more. Or it opens `I choose N` or `I choose Answer N`, whatever follows | "The number of the answer I choose is 1." and "I choose Answer 3 because it sorts first." |
| In the prompt's words | It opens `Answer N is the most likely to be right`, whatever follows. `the` may be wanting, `more` may stand for `most` and `correct` for `right` | "Answer 2 is the most likely to be right for every input the task allows." |

Every sentence of the reply that states a choice must name the same answer. If one names a number that is no answer's, or two name different answers, the reply gives no choice. The form counted for a reply is that of the last place it states its choice.

The selector's prompt ends by asking for "the number of the answer you choose" and says to choose the answer "most likely to be right for every input the task allows". The second and third forms are those words given back. The rule was written after the replies were read (point 130).

**What it recovers.** Made on 4 December 2026, from 17:26 to 17:31, with the code at cb59535 and Docker 29.1.3. No model was called and the stores were only read. Each selector's store of that day was judged again with its worded choices read, and every answer so named was put to the judge: 234 checks, all of them for SmolLM3-3B's store. The plans and their outputs are `c-three-select-qwen-judged-in-words`, `-smol-` and `-phi-`, and the comparison `c-compared-select-in-words`.

**The rule recovers 234 choices, every one of them SmolLM3-3B's, and its arm goes from 64 to 189 of 331. Qwen3.5 2B's and Phi-4-mini's arms do not move: 185 and 196. No selector reaches the best single model, 206.**

| | Qwen3.5 2B selects | SmolLM3-3B selects | Phi-4-mini selects |
| --- | --- | --- | --- |
| Tasks the selector was asked on | 326 | 326 | 326 |
| Choices the run read, by the looser rule | 296 | 87 | 325 |
| **Choices the words rule recovers** | **0** | **234** | **0** |
| In the prompt's words | 0 | 153 | 0 |
| In a sentence of choosing | 0 | 60 | 0 |
| As a label | 0 | 21 | 0 |
| **Replies still with no choice** | **30** | **5** | **1** |
| Cut off at the cap | 30 | 1 | 0 |
| No words the rule reads | 0 | 4 | 1 |
| Answers named in words: pass the judge, and fail | | 125 and 109 | |
| **Passed of 331, as the run read** | **185** | **64** | **196** |
| **Passed of 331, with words read** | **185** | **189** | **196** |
| Took the first answer shown, of all its choices | 182 of 296, 61 in a hundred | 105 of 321, 33 in a hundred | 167 of 325, 51 in a hundred |
| Three shown: took the first, the second, the third | 149, 51, 54 of 254 | 74, 29, 173 of 276 | 142, 76, 60 of 278 |
| Two shown: took the first, the second | 33, 9 of 42 | 31, 14 of 45 | 25, 22 of 47 |
| Took Qwen3.5 2B's answer, SmolLM3-3B's, Phi-4-mini's | 116, 86, 94 | 102, 108, 111 | 111, 100, 114 |

The three selector arms again, against Phi-4-mini alone, 206 of 331:

| Arm | Passed, of 331 | Won | Lost | Exact test | Difference, points | Interval, points | Tokens written, a task | Model calls, a task |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Qwen3.5 2B selects | 185 | 30 | 51 | 0.026 | -6.3 | -11.8 to -0.9 | 770.9 | 3.98 |
| SmolLM3-3B selects, as the run read | 64 | 6 | 148 | 2e-36 | -42.9 | -48.6 to -37.2 | 618.6 | 3.98 |
| **SmolLM3-3B selects, words read** | **189** | 24 | 41 | 0.046 | -5.1 | -10.0 to -0.6 | 618.6 | 3.98 |
| Phi-4-mini selects | 196 | 26 | 36 | 0.253 | -3.0 | -7.9 to +1.5 | 645.3 | 3.98 |

And against Phi-4-mini with the gate, 208 of 331:

| Arm | Passed, of 331 | Won | Lost | Exact test | Difference, points | Interval, points |
| --- | --- | --- | --- | --- | --- | --- |
| Qwen3.5 2B selects | 185 | 29 | 52 | 0.014 | -6.9 | -12.1 to -1.5 |
| **SmolLM3-3B selects, words read** | **189** | 23 | 42 | 0.025 | -5.7 | -10.3 to -0.9 |
| Phi-4-mini selects | 196 | 26 | 38 | 0.169 | -3.6 | -8.5 to +1.2 |

The columns are as in the tables of the morning. The row "as the run read" is the morning's, from `c-compared-select`. Reading words costs no token: what an arm wrote is what it wrote that morning.

- **The rule reads 234 of SmolLM3-3B's 239 unread replies.** One of the five it leaves was cut off. The other four state a choice in words the rule does not read, and each names answer 1: "Therefore, Answer 1 is the correct choice." on `humaneval-plus/050`, "I would choose Answer 1, as it is the first one presented." on `mbpp-plus/0273`, "Number of the answer chosen: 1" on `mbpp-plus/0436`, and "Therefore, the number of the chosen answer is 1." on `mbpp-plus/0600`. They were left unread, as point 131 says.
- **SmolLM3-3B is measured as a selector now, and it chose no better than the other two.** With its words read its arm passes 189, between Qwen3.5 2B's 185 and Phi-4-mini's 196, and 17 tasks behind Phi-4-mini alone: 24 won and 41 lost, an exact test of 0.046.
- **The morning's script said "near 192".** It took 237 replies for worded choices. The rule as stated reads 234 of them, and the arm stands at 189.
- **Every answer named in words got from the judge the verdict it has alone**, on all 234. The same text was judged under the same checker, so this was to be expected, and it was checked and not taken on trust.
- **SmolLM3-3B leans to the last answer of three.** With every choice counted it took the third of three 173 times of 276, 63 in a hundred, where no lean would give 33. The 87 choices the run read and the 234 read in words lean alike: 64 and 62 in a hundred. Qwen3.5 2B and Phi-4-mini lean to the first, as the morning found.
- **Where the choice mattered, it did as well as taking the first answer shown, and no better.** On the 146 tasks where some of the answers shown pass alone and some fail, SmolLM3-3B took one that passes on 82. The first shown passes on 82 of them, and a choice with no skill would take one that passes on 75 or 76. That is the same picture as for the other two: 77 of 129 with 76 and 68, and 86 of 147 with 83 and 76.
- **Qwen3.5 2B's and Phi-4-mini's arms are as they were.** Qwen3.5 2B's 30 unread replies were all cut off, still weighing the answers at the cap. Phi-4-mini's one ends in "1. Answer 1", which is no sentence the rule reads.
- **Words and number name the same answer in 237 replies of 240.** Where a reply gave a number the run read and also states a choice in the rule's words, the two agree in 10 of 11 for Qwen3.5 2B, 75 of 75 for SmolLM3-3B and 152 of 154 for Phi-4-mini. The three that differ are `humaneval-plus/055` for Qwen3.5 2B and `mbpp-plus/0237` and `mbpp-plus/0639` for Phi-4-mini. The number stands in each (point 133). It is some sign that the rule's sentences mean what they are read to mean.
- **The run's own account was made again on every task.** For all 993 runs the answers shown, their order and the store's reading of the reply came out as each outcome says. Nothing differs.
- **The rule was written twice and the two agree.** A second writing in Python, from the rule's words and not from the lab's code, was put to the same three stores. It agrees with the lab's judging on all 331 tasks of each: how the choice was come by, its form, the answer named, why none was read, and whether words and number agree.
- **The selecting gate of the morning is ahead of SmolLM3-3B selecting too**: 227 against 189, 59 tasks won to 21 lost. That pair is in no comparison of the lab's and was counted by a script from the two results files, as the morning's two were. The script gives the lab's own figures for the pair both made.
- **The intervals of Qwen3.5 2B's and Phi-4-mini's arms differ by a few tenths from the morning's, though no verdict of theirs moved.** A pair's draws follow from the seed and the two arms' names, and the arms are named otherwise here.

### The selecting gate on answers without their appended tests

Made on 4 December 2026, from 17:31 to 17:48, with the code at cb59535 and Docker 29.1.3. No model was called, and the run asked the model's server nothing. The three recorded solo answers of each task were put through rule `appended/1` before anything saw them, and the selecting gate was made again on what was left: the morning's plan, `c-three-gate`, with its name and that one word changed. The judge is the run's own, on the answer the gate took. All 331 tasks were taken up. The plan and its outputs are `c-three-gate-stripped`, the comparison `c-compared-stripped`, and the store `~/graphreact-lab/stores/slice-2-c-three-gate-stripped`.

**On stripped answers the selecting gate passes 228 of 331. Phi-4-mini alone, stripped, passes 221, and with the code gate 224. The selecting gate is seven tasks ahead of the best single model and is not told from it: 28 tasks won and 21 lost, an exact test of 0.392. The ceiling, stripped, is 260.**

Against Phi-4-mini alone, judged without its appended tests, 221 of 331:

| Arm | Passed, of 331 | Won | Lost | Exact test | Difference, points | Interval, points | Tokens written, a task | Model calls, a task |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| **Phi-4-mini alone, stripped** | 221 | | | | | | 139.2 | 1.00 |
| Phi-4-mini with the gate, stripped | 224 | 4 | 1 | 0.375 | +0.9 | -0.3 to +2.4 | 170.4 | 1.23 |
| **Three families and the selecting gate, on stripped answers** | **228** | 28 | 21 | 0.392 | +2.1 | -1.8 to +6.3 | 483.3 | 3.00, none of them made here |
| The ceiling, stripped: passed by at least one of the three | **260** | 39 | 0 | 4e-12 | +11.8 | +8.5 to +15.4 | 483.3 | 3.00 |

Against Phi-4-mini with the gate, judged without appended tests, 224 of 331:

| Arm | Passed, of 331 | Won | Lost | Exact test | Difference, points | Interval, points |
| --- | --- | --- | --- | --- | --- | --- |
| **Phi-4-mini with the gate, stripped** | 224 | | | | | |
| Phi-4-mini alone, stripped | 221 | 1 | 4 | 0.375 | -0.9 | -2.4 to +0.3 |
| **Three families and the selecting gate, on stripped answers** | **228** | 26 | 22 | 0.665 | +1.2 | -3.0 to +5.4 |
| The ceiling, stripped | **260** | 37 | 1 | 3e-10 | +10.9 | +7.6 to +14.5 |

The columns are as in the tables of the morning, and the interval is over 10,000 draws of the 331 tasks under seed 20261202. Tokens are what the answers cost as they were recorded, appended tests and all. The two arms of Phi-4-mini are the morning's judgings again, `solo-smol-phi-judged-stripped` and `b-gate-judged-stripped`. In the second of them the gate itself saw the drafts as written, and only the final answer was judged stripped (point 109). In the new run the selecting gate saw the stripped answers.

What the rule took out before the gate saw anything:

| | Qwen3.5 2B | SmolLM3-3B | Phi-4-mini |
| --- | --- | --- | --- |
| Usable answers handed in | 321 | 322 | 329 |
| Changed by the rule | 22 | 3 | 164 |
| Assertions, calls and blocks run as a program taken out | 33, 1, 0 | 2, 1, 0 | 399, 67, 1 |

Those are the counts of the morning's judgings again of the same three stores, as they should be: the same rule on the same answers.

What the selecting gate did, beside what it did in the morning on the answers as written:

| | Tasks, stripped | Passed the judge | Tasks, as written | Passed the judge |
| --- | --- | --- | --- | --- |
| Three texts to choose from | 279 | | 279 | |
| Two | 47 | | 47 | |
| One, taken with no check | 5 | 5 | 5 | 5 |
| Took the first that passed the gate | 294 | 221 | 292 | 220 |
| Of them: the first shown | 248 | 189 | 243 | 187 |
| The second shown | 35 | 26 | 39 | 27 |
| The third shown | 11 | 6 | 10 | 6 |
| None passed the gate, and took the first shown | 32 | 2 | 34 | 2 |
| **All** | **331** | **228** | **331** | **227** |
| Checks made | 440 | | 445 | |
| Turned away: for an example of the task | 137 | | 107 | |
| For not running | 0 | | 37 | |
| For not defining the function, time, memory, not Python | 6, 1, 1, 1 | | 6, 1, 1, 1 | |
| Took Qwen3.5 2B's answer, SmolLM3-3B's, Phi-4-mini's | 89, 116, 126 | | 95, 117, 119 | |

- **Stripping first changed the gate's choice on seven tasks of 331.** On the other 324 it took the same model's answer as in the morning, and those pass or fail as they did: 225 and 99. On one of the seven the morning's choice fails and the new one passes, on two both pass, and on four both fail. That is the whole of 228 against 227.
- **The gate had already been doing most of what stripping does.** In the morning it turned away 37 answers for not running, 32 of them Phi-4-mini's, and went on to the next. Stripped, none fails to run. Of those same 37 answers, 30 are now turned away for an example of the task and seven pass the gate: most answers that stopped at an assertion of their own also get an example of the task wrong.
- **So the lead of the morning was the base's and not the gate's.** As recorded the selecting gate was 21 tasks ahead of Phi-4-mini alone, with an exact test of 0.009. The gate's own count barely moves, 227 to 228. Phi-4-mini alone moves from 206 to 221 once its own assertions are out, and the lead is seven tasks and not told from chance. The interval runs from 1.8 points behind to 6.3 ahead.
- **The figure read off in the morning stands.** "The same, with the appended tests taken out" gave 227, with 28 won and 22 lost against Phi-4-mini alone, by reading the stripped verdicts of the answers the morning's gate took. Made again on stripped answers and judged, it is 228, with 28 won and 21 lost.
- **Every task it lost against the ceiling, it lost by passing a wrong answer**, as in the morning. On 32 tasks an answer passed the gate and fails the judge while another of the three passes: on 23 one other was right, and on nine both were. Where none passed the gate, 30 of the 32 tasks have no answer that passes the judge, and on the other two the first shown was taken and passes.
- **The gate passes what the judge fails far more often than it fails what the judge passes.** Of its 440 checks 294 passed. The judge passes 221 of those answers and fails 73. Of the 146 it turned away, the judge passes six.
- **The order alone would have given 196.** The answer shown first, taken with no check, passes on 196 tasks stripped. The gate's checks are worth 32 over that, where they were worth 33 in the morning.
- **The ceiling moves by two tasks**, 258 to 260, and choosing among the three is worth up to 39 tasks over the best single model where as recorded it was worth 52. The selecting gate gets seven of the 39.
- **The gate's verdicts and the morning's judgings agree on every task.** The answer the gate took is one of the three stripped answers, and each of those had been judged stripped that morning. The run's own judge gave it the same verdict on all 331.
- **Which texts count as the same did not change**: 279 tasks with three texts, 47 with two and five with one, as in the morning. Stripping made no two answers alike, and the blank lines it leaves are one reason it could not (see "Found while building").
- **Nothing failed**: no check, no container left behind, and each manifest's code differs from its commit in nothing.

## Runs A to C: a short summary, with every limit

Written on 4 December 2026, when the coding experiments ended by Bukola's word. It gathers what the three runs say and every limit on it. The sections above hold the tables it is drawn from, and nothing here is new but the gathering.

**What was asked of the three runs.** Whether a structure of several nodes on the kernel gets more tasks right than one small model alone, and what it costs. The tasks are 331 short Python functions under EvalPlus's stricter tests, 163 of HumanEval and 168 of a sample of MBPP. The models are Qwen3.5 2B, SmolLM3-3B and Phi-4-mini, each at four bits, under Ollama 0.40.19 on one machine, at temperature nought, with thinking off, one call in flight, and 1,024 tokens a call.

**Run A, 3 December: does an arm added to a recorded store match the same arm made from scratch?** On 323 tasks of 331 it does, in everything. The other eight differ first in the solver's draft, and on none of them does the verdict differ: both makings pass the 158 tasks solo passes. The replay itself held: it reused all 331 recorded drafts and asked the solver nothing. Two solo runs made to trace the eight showed Qwen3.5 2B writing the same 331 replies twice when asked alone, so the eight are the server's: what it writes turns on what it answered just before, and on three tasks on its version or on the reply being streamed. An arm added by replay is therefore the one way an arm and solo are judged on the same drafts, and every such arm after it was made so.

**Run B, 3 December: a reviewer in two wordings, a code gate and plan-then-code, for each model.**

| Passed, of 331 | Qwen3.5 2B | SmolLM3-3B | Phi-4-mini | Phi-4-mini, appended tests taken out |
| --- | --- | --- | --- | --- |
| Alone | 158 | 191 | 206 | 221 |
| Plan-then-code | 150 | 179 | 212 | 213 |
| Reviewer A | 158 | 192 | 204 | 223 |
| Reviewer B | 158 | 191 | 212 | 224 |
| The gate | **166** | 195 | 208 | 224 |

- **One arm of twelve is told from its model alone**: the gate for Qwen3.5 2B, eight tasks won and none lost, an exact test of 0.008. The gate lost no task for any model, at about a quarter more calls.
- **Neither reviewer's words got a review worth the name from two models of the three.** A reviewer gave the bare word REVISED, gave the draft's own answer back, or approved nearly everything, drafts that fail with the rest. Phi-4-mini under reviewer B fixed nine drafts and broke three, which is not told from chance.
- **Plan-then-code wrote 1.7 to 1.9 times the tokens** and is behind solo for two models and ahead for one, none told from chance.
- **Phi-4-mini wrote tests of its own under half its answers**, and 49 drafts stop at one of its own assertions. Judged without them it passes 221 alone and is over two thirds on four arms of five. The other two models do not move by a task.

**Run C, 4 December: choosing among the three models' recorded answers.** No solver was asked again.

| | Passed, of 331 | Against Phi-4-mini alone: won, lost, exact test |
| --- | --- | --- |
| Phi-4-mini alone, the best single model | 206 | |
| Phi-4-mini with the gate | 208 | 2, 0, 0.500 |
| Three families and the selecting gate | 227 | 40, 19, 0.009 |
| Three families, Qwen3.5 2B selects | 185 | 30, 51, 0.026 |
| Three families, SmolLM3-3B selects, as the run read | 64 | 6, 148, 2e-36 |
| The same, with its choices given in words read | 189 | 24, 41, 0.046 |
| Three families, Phi-4-mini selects | 196 | 26, 36, 0.253 |
| Qwen3.5 2B's drafts, Phi-4-mini reviewing | 164 | 35, 77, 0.00009 |
| SmolLM3-3B's drafts, Phi-4-mini reviewing | 195 | 42, 53, 0.305 |
| The ceiling: passed by at least one of the three | 258 | 52, 0, 4e-16 |
| **With appended tests taken out** | | |
| Phi-4-mini alone | 221 | |
| Phi-4-mini with the gate | 224 | 4, 1, 0.375 |
| Three families and the selecting gate, made again on the stripped answers | **228** | 28, 21, 0.392 |
| The ceiling | 260 | 39, 0, 4e-12 |

- **The one arm ahead of the best single model is the selecting gate, and its lead was that model's own assertions.** As recorded it is 21 tasks ahead, with an exact test of 0.009. Made again on the answers without their appended tests it passes 228 against 221: seven tasks ahead, 28 won and 21 lost, and not told from Phi-4-mini alone. The interval runs from 1.8 points behind to 6.3 ahead.
- **No model chose as well as a check that runs the task's examples.** The three selectors end at 185, 189 and 196, each under the best single model. Each leans to a place, the first for two and the last of three for the third, and where the answers disagreed each took one that passes about as often as the first answer shown does.
- **One selector's 64 measured the lab's reading and not the model.** SmolLM3-3B gave its choice in a sentence nearly three times in four. Read by a rule written afterwards, and judged, its arm is 189.
- **A stronger model's review did not lift a weaker model's drafts to where the stronger stands.** Phi-4-mini reviewing took Qwen3.5 2B's drafts from 158 to 164 and SmolLM3-3B's from 191 to 195, and passes 206 alone.
- **Choosing among the three is worth up to 52 tasks as recorded and 39 stripped.** The selecting gate got 21 and seven of them, and no selector got any.
- **Every arm of three families wrote 3.5 to 5.5 times the tokens of the best single model**, and the two cross-reviews 3.2 and 2.7 times.

**What the three runs say together.**

- **Adding nodes to a recorded store by replay works, and is the fair way to set an arm against solo.** It reuses every recorded draft. An arm made from scratch is judged on drafts that differ on a few tasks in a hundred, with this server.
- **Only a check that runs code moved the count, and by little.** The gate won eight, four and two tasks for the three models and lost none. The selecting gate is the one arm of three families ahead of the best single model. Nothing that asked a model to judge an answer, in two reviewer wordings, as a selector or as another model's reviewer, is told from its model alone as better, and several are worse.
- **No structure here is shown to beat the best single model once that model's own appended tests are out.** The nearest is the selecting gate on stripped answers, seven tasks ahead at three and a half times the tokens.
- **The two largest effects found were not a structure's.** Phi-4-mini's own assertions under its answers cost it 15 tasks alone. And a rule that did not read a choice given in a sentence cost one selector arm 125.
- **Every structure costs more than the model alone**: about a quarter more calls for the gate, twice the calls for a reviewer, 1.7 to 1.9 times the tokens for plan-then-code, and 3.5 to 5.5 times for three families.
- **What the real models did that the stub did not is the larger part of what was learnt**: a reviewer that says REVISED and gives nothing or gives the draft back, a verdict written as code, a choice given in a sentence, a selector that argues to the cap, a model that appends tests which stop its own answer, and a server whose reply turns on the call before. None needed a change to the kernel.

**Every limit on it.**

*The tasks and the judge.*

- **331 tasks of one kind**: a short Python function to a docstring or a sentence. 168 are of a sample of 200 of MBPP's tasks and 163 of HumanEval's 164. Nothing is said of longer programs, of other languages, or of work on files.
- **The figures are this lab's and not EvalPlus's.** The tests are EvalPlus's. The limits are the lab's, sixty seconds and 256 MB for a task's tests together, the prompts are the lab's, and numpy is stood in for.
- **A pass is a pass of those tests.** Where they want a number to its last digit the processor can decide, and on a loaded machine an answer near sixty seconds could fall either side.
- **The judge guards against an answer that leaves early, and not against one written to cheat it.** No model here was asked to, and nothing looked for one that did.
- **An answer is run as a program, so a model's own appended tests are part of it.** Every run's own figures are of the answer as written. The figures "with appended tests taken out" come of rule `appended/1`, which reads an answer as text and is this lab's reading of Bukola's words. It changes what was judged and nothing of what was made: in runs A and B and the morning of run C every gate, reviewer and selector saw the answers as written.

*The models and the runtime.*

- **Three small models at four bits, one runtime, one machine.** Nothing is said of larger models, of other quantisations or of another server.
- **One setting**: temperature nought, thinking off, one prompt for each role, 1,024 tokens a call, and 4,096 of context that nothing checks a prompt against. For the selectors, which were shown three answers at once, the longest prompt and reply together were 3,079 tokens. For the other arms no such count was made.
- **The cap decides some of it.** Ten of Qwen3.5 2B's solo answers were cut off at 1,024 tokens, and as a selector it was cut off 30 times before it chose. Each counts as a task not passed. What a larger cap would give is not known.
- **Thinking was left in no run**, by Bukola's word. What any of the three does with thinking on is not known.
- **Each arm is one making.** Qwen3.5 2B and Phi-4-mini were seen to repeat themselves alone. SmolLM3-3B differs in two replies of 331 between any two of its three makings. And a reply turns on what the server answered just before it, on eight tasks of 331 in run A. No reviewer, selector or second try was made twice.
- **An arm added by replay rests on one making of its model's solo drafts**, and is fair against solo, which is the same drafts. Made from scratch it could differ on a few tasks in a hundred. Plan-then-code was made from scratch.
- **Why eight drafts differed in run A is said by leaving out every other cause**, and by no test of its own. Which of the server's version and the stream changed three drafts is not known, and why SmolLM3-3B wavers at temperature nought is not known either.
- **The three recorded answers handed to run C's arms were each written alone, on another day**, and the kernel verifies nothing of what is handed in: that rests on the lab's reading of the stores and on its tests.

*The arms.*

- **Each role is one wording.** Run B says what reviewer A's and reviewer B's words get from these three models, and little of reviewing as such. The selector's prompt is one wording, and one model of three mostly did not answer it in the form it asks for.
- **A review that cannot be read, and one that approves, are the draft.** An arm whose reviewer is often unreadable looks like solo, and its pass rate does not show it.
- **Plan-then-code differs from solo in two things at once**: the prompt, and a cap of 1,536 tokens.
- **The gate holds a draft to the examples its task shows**, flaws with them, and reads three ways of showing one. On 68 of HumanEval's 164 tasks it reads none and asks only that a draft is Python and has the function. A draft handed back is not judged: only the second try is.
- **The selecting gate sees what the gate sees.** As recorded, 72 of the 292 answers it passed fail the hidden tests.
- **A selector's order is fixed by the task's name**, so its lean to a place and its skill cannot be fully told apart. A reply of a selector's that the lab cannot read is a task not passed.
- **The rule that reads a choice given in words was written after the replies were read**, and fitted to them (point 130). It reads 234 of 239 replies of one model to one prompt. Four replies that state a choice in other words stay unread, and what the rule would make of other replies is not known. The stores still hold no choice for those 234 tasks: the reading is a judging made afterwards.
- **The selectors and the two cross-reviews were not made again on stripped answers.** Their figures under that rule are read off or wanting.
- **The ceiling is no arm that can be run.** It knows the hidden tests.
- **A reviewer of another model than its solver's was run for Phi-4-mini only**, and the looser reading of a review was put to run B's three arms and to no other.
- **Phi-4-mini with the gate, stripped, is an arm whose gate saw the drafts as written.** Only its final answers were judged stripped. The selecting gate of the last run saw the stripped answers. The two are not the same kind of arm, and the first is the nearer to what was run.
- **An arm made again with a solver that appends nothing could come out otherwise.** Stripping takes the appended tests out of an answer. It does not make the answer the model would have written had it appended none.
- **Answers handed in stripped have been run with the selecting gate only.** No selector and no reviewer has been shown them.

*The counting.*

- **The interval is over tasks and not over makings.** It says how far a difference would move were other tasks of the kind drawn, and nothing of how far a model moves from one making to the next.
- **Nothing is allowed for the number of pairs.** Run B sets twelve arms against solo and twelve against plan-then-code. Run C's four comparisons hold fifteen pairs, ten, ten and six. The 0.008 and the 0.009 are each one among them.
- **Over 331 tasks a difference under about five points is not told from chance** where two arms disagree on sixty tasks or more.
- **Where an arm lost no task its interval cannot reach below nought.** The exact test is the one to read there.
- **One figure was added together after the runs and not planned before them**: the 24 drafts Phi-4-mini's reviews fixed and the eight they broke, over three models' drafts, 0.007.
- **Cost is given as tokens written and as calls.** A prompt's tokens and the minutes are in the results, and no comparison weighs them.
- **Some counts are by scripts that are no part of the lab**: what a revision changed, the shapes of replies that could not be read, the tasks where a choice mattered, and pairs across two comparisons. They only read, no test holds them, and where they count what the lab counts they agree.
- **The comparisons of runs A and B are plans no test holds.** Run C's are held by `tests/plans.rs`.
- **The machine was doing other work through every run.** The minutes given are that day's.

## After the last ruling: points 129 to 149, the weights, and a rule carried on

Bukola's fourth word of 4 December 2026, on the last report of the coding experiments. It came pasted, with no other word, and is taken as Bukola's own (point 150):

- "Points 129 to 149: all accepted. The coding experiments are closed."
- "Weights: keep the three Qwen3.5 models. Leave the other three in place unless I say otherwise."
- "Carry one rule into the next line of work: before any count from a new model or prompt is reported, read 30 raw replies by hand and say what the reading rule would miss."

**Points 129 to 149 stand as they were settled.** Nothing of them is open. The heading they stand under still says "not ruled on", as the headings of the points before them do: the ruling is here.

**The weights.** All six models stay on disk, 17.28 GB. The three Qwen3.5 models are kept: 0.8B, 2B and 4B. SmolLM3-3B, Phi-4-mini and Gemma 4 E4B are left where they are until Bukola says otherwise. Nothing was removed.

**The rule carried on** is taken as it is worded. It comes of run C, where a reading rule missed 234 of one model's choices and no count showed it until the replies were read. Where it is first owed in the new line of work is said in point 193.

## A swarm of Needles: the ruling of 4 December, and the report before the build

Bukola's fifth word of 4 December 2026 opens a new line of work in the lab. It came pasted, with no other word, and is taken as Bukola's own (point 150). In full:

> New line of work in the lab: a swarm of Needles. The coding experiments are closed. Same working rules as before: the kernel and persistence crates are not changed; settle open points the narrowest way, list them for a ruling, record none as decided; nothing is pushed; real runs of the Qwen models only on my word.
>
> You have my word to fetch Needle 3 from Cactus Compute (weights and engine), and nothing else.
>
> Before building, report on these and stop for a ruling:
>
> 1. Needle 3: licence, how it runs on this machine (Apple M2), which of its sizes exist, its window, whether its own tool retrieval can be turned off, whether a seed or sampling setting exists, what it reports (confidence, reasoning, counters), and whether it phones home (turn telemetry off). If version 3 cannot be used, say why and report the same for Needle 2.
> 2. How it fits the lab: its own adapter beside the OpenAI-compatible one, with the same record of model identity and digest, and what "identical call" means for reuse.
> 3. Your design for the items below, with every point you would otherwise settle alone.
>
> What step 1 builds:
>
> A. A Needle adapter. Run the engine in a no-network container if that is practical on this machine; say if it is not.
> B. A sanity check: reproduce one figure Cactus publishes for the model on a public tool-calling benchmark, on a sample, and report ours beside theirs.
> C. A simulated world: about 60 tools in about six domains (home, phone, calendar, messages, media, timers or similar). Tools change or read a world state held in plain data. Propose the domains and tool list.
> D. A judge that compares the world's end state, and any value read back, with the expected one. It does not match calls. Record which calls were made as measures all the same.
> E. Level 1 tasks only: one request, one call. About 300, generated from templates with a recorded seed, several phrasings per tool, including indirect phrasings and some requests no tool can serve. I will hand-check a sample, so write 30 of them out for me.
> F. The measurement: one Needle alone on level 1 with the tool list at 5, 10, 20, 40 and 60 tools (the right tool always present, the rest drawn by recorded seed), with its own retrieval on and off if that is possible. Then, on my word, Qwen3.5 2B and 4B on the same tasks and tool lists.
>
> Report: pass counts per list size and per domain, the failures by kind (wrong tool, wrong argument, call made when none should be, none made when one should be), how well confidence separates right from wrong, time per call, and every limit.
>
> Not in this step: routers, specialists, fine-tuning, compound or dependent requests.

**Nothing is built for it.** This section is the report the ruling asks for before any building: what Needle 3 is, how it would fit the lab, and a design for step 1. Every point that would otherwise have been settled alone is listed at its end, points 150 to 195, for a ruling. **None of them is decided.** No file of the crate was changed, and nothing went into `graphreact-kernel` or `graphreact-persistence`.

### What was fetched, and what was not

Fetched on 4 December on Bukola's word, 41.5 MB over the wire, into `~/graphreact-lab/needle/fetched`, which is outside the repository and outside iCloud. Each file is as its publisher's own SHA-256 says, where the publisher gives one.

| What | From | Size | SHA-256 |
| --- | --- | --- | --- |
| `needle3.cact`: the weights the engine runs, 20 layers at two bits a weight | `Cactus-Compute/needle3` on Hugging Face, at d6c7d6a | 35,335,380 B | `c9d915ec...170c38`, as Hugging Face and Cactus's package both give it |
| Beside it: `config.json`, the tokenizer's two files, `LICENSE`, the card `README.md` and two of the card's figures | the same | 337,189 B | |
| The engine, release 4.2.2: the runner `cactus` and its header for Linux arm64 and for macOS arm64, the three Python runtime wheels that hold the shared library for Linux arm64 under glibc, Linux arm64 under musl and macOS arm64, and the release's `manifest.json` | `Cactus-Compute/cactus` on Hugging Face, at 7a7cdae | 5,617,099 B | The manifest is `bf121e6c...b5e1a7`, the digest Cactus's package pins. Every file is as the manifest gives it |
| The source of Cactus's Python package at commit f16bf49, to read | `cactus-compute/cactus` on GitHub | 209,505 B | `42187a01...7b7292`, which is ours: GitHub gives none |
| All of it | | 41,499,173 B (41.5 MB) | |

- **The versions are the ones Cactus's own package pins together**: engine 4.2.2 at 7a7cdae, and the weights at d6c7d6a. The weights file is the same bytes at the head of its repository. The package source read says version 4.3.0. PyPI's newest is 4.3.1, which was not fetched.
- **Not fetched, though it is Needle 3's**: the checkpoint `checkpoints/needle3.safetensors`, 242,047,978 B. Only fine-tuning and cutting a smaller file need it (point 151).
- **Not fetched**: the package from PyPI and its three dependencies, the engine for the fifteen other targets, the speech and vision models that run on the same engine, Needle 2, and any benchmark set.
- **Read, and kept in no file of the lab's**: Cactus's pages for Needle 3 (the release page, and the guides on the Python package, designing tools, confidence, devices, the file format and porting), the records Hugging Face, GitHub and PyPI give of the repositories and packages above, and what Hugging Face says of two benchmark sets, `google/mobile-actions` and `mllmTeam/DroidCall`.
- **No image was fetched or built.** The engine was tried in two images already on this machine: `python:3.12-alpine`, the judge's, and `node:22-bookworm-slim`, the base of Pi's.
- **Kept outside the repository**, in `~/graphreact-lab/needle/look`: the draft tool list as data, the short program that asked the engine, and what it answered.

### Needle 3, as found

**Version 3 can be used.** So Needle 2 is spoken of only where the two differ in what was asked: tool retrieval.

- **What it is.** A model of 121,021,910 parameters by Cactus Compute, released on 17 September 2026, for calling tools, filling a record from text, and embedding text. It does not chat: text and a list of tools go in, and one JSON object comes out. It is one file, `needle3.cact`, read by Cactus's engine, a program of about 1.3 to 2 MB.
- **Licence.** Apache-2.0 for the weights, by the file in their repository and the card. Apache-2.0 for the Python package, and its README says the same of "the prebuilt runtime binaries". **The engine's source is not published**: the public repository holds the Python package alone, and the engine comes as binaries. The release's manifest names a source commit, c5cd318, of a repository that is not public.
- **How it runs on this machine.** In a container with no network, on the processor alone. That was tried two ways, and both work: the engine's own runner in a Debian image, and its shared library called from Python in the judge's Alpine image, with nothing installed in either. The file loads in a tenth of a second. Reading a list of tools takes from half a second for five to six or seven seconds for sixty, and an answer from half a second to a little over two. The engine said its peak memory was 74 MB as the runner and 131 MB as the library under Python. Starting a container adds about half a second to a second. **It was not run on the Mac outside a container** (point 154), so nothing is known of its speed there. A build for macOS arm64 exists and was fetched.
- **Which sizes exist.** One file is published: 20 layers, 121M parameters, 35.3 MB. Cactus's pages call it 29 MB. The file is a ladder: the runner's `--depth N` runs any depth from 2 to 20 out of the same file, and at depth 8 it answered the one request put to it. Cactus publishes figures for four depths: 4 layers (29M), 8 (52M), 16 (98M) and 20 (121M). A smaller file of any depth can be cut with Cactus's package, which needs the checkpoint and JAX, neither fetched. The engine's C interface has no word for depth: through it the model runs at 20 layers.
- **Its window.** 8,192 tokens, by the weights file's own header and `config.json`. Within it, attention is local over 1,024 tokens, with four of the twenty layers attending to everything. The vocabulary is 8,192 pieces. The tool list, the facts and the conversation share the window, and the room for the answer, 512 tokens unless said otherwise, is held back from it. **The sixty tools proposed below take 2,595 tokens** with the one fact, measured by the engine: 247 for five, 482 for ten, 933 for twenty and 1,792 for forty. So every list fits.
- **Its own tool retrieval: there is none to turn on or off.** The engine has the code: given more than five tools and a file that carries an embedding head, it keeps the five nearest to the request and shows the model only those. The published file carries one head, the confidence head, by the file's own list of heads, which was read. So every tool given goes into the prompt, and retrieval is off with no way to turn it on. **Needle 2 has a retrieval head.** It is another model, of 45M parameters, on the package's `legacy` branch, and was not fetched. What Cactus suggests in its place for Needle 3 is a shortlist made by the host from the engine's `cactus_embed` (point 184).
- **Seed and sampling: neither exists.** The C interface takes the facts, the tools, the words and a token limit, and no more. The runner adds depth, threads and a switch that forces a call. Decoding is greedy, under a grammar the engine makes from the tools' schemas, so a call always parses and always fits its schema. A temperature exists only in the package's JAX path for developers, which is not the engine. **The same request gave the same answer four times of four**: after a reset, on one thread, and through the other build. Only the timings differed.
- **What it reports.** `function_calls`, the calls it means to be made. `suppressed_calls`, the calls the engine withheld. `reasoning`, one line, written before the call, of where each argument came from. `confidence`, from 0 to 1, which Cactus says is the lesser of a trained head's score for the finished call and the decoder's own probability of it. `validation`: which arguments it could not find in the request, whether the request negates, and which of its rules changed the answer. `type`, `success`, `error`, `error_code` and `reason`. And three counters: prompt tokens a second, answer tokens a second, and peak memory. Through the C interface the engine also returns the number of tokens in the fixed part of the prompt, and a count for each answer, 38 to 43 in the eight seen.
- **Phoning home.** Three things can call out, and none of them is the engine. Cactus's Python package sends a count on every call: the function's name, the number of tools, the package's and engine's versions, the system, the processor, Python's version, and a random id it keeps in `~/.cache/cactus/telemetry_id`. It goes to an address at supabase.co, and `CACTUS_TELEMETRY=0` or `DO_NOT_TRACK=1` turns it off. The package also fetches the engine and the weights from Hugging Face on first use, and **asks Hugging Face for `config.json` again every time it finds the weights**, to be counted as a download, unless `CACTUS_NEEDLE_WEIGHTS` names a local file. And its commands for fine-tuning and making data call OpenRouter and Cactus's own platform. **The engine was looked at as a file**: it holds no address and no name lookup, and it opens a socket only to serve on the local machine when asked to. It is stripped and its source is not published, so that is what was seen and not a proof. **The design below runs none of the package and gives the engine no network** (points 156 and 157), which settles it whatever the engine holds.
- **What stands between the model and its answer.** The engine, not the model alone, makes the reply. It withholds a call whose confidence is under 0.1. It withholds a call when the request negates it, when a required value is not in the request, and in five like cases. And after decoding it mends the arguments by rules: it copies quoted words exactly, completes a place name, picks the option the request names, drops a value nobody said. So what is measured is Needle 3 with engine 4.2.2, and another engine could answer otherwise.
- **What Cactus says of many tools.** The model was trained on small lists. "Accuracy falls as the prefix grows past roughly two dozen tools", and its guides say five or fewer. Lists of 40 and 60 are past what its maker advises, which is what F asks to be measured.
- **Cactus's own figures**, for 20 layers "through the shipped CQ2 binary, confidence gate on": 86.0% on Mobile Actions (961 rows, exact call), 47.0% on DroidCall (200 rows, exact calls in order) and 50.2% on BFCL v4 (3,641 rows, single turn). No program that scores them is published. Its reference for coding assistants says the shipped model falls short of the pass mark on five of Cactus's own six ready-made tool sets, on an engine it calls 2.0.4.
- **Where Cactus's pages disagree with each other.** The guide on designing tools says retrieval "engages" above five tools. The porting guide, the Python docs and the file say this release has none. The devices guide names a flag, `--fail-input-overflow`, that engine 4.2.2 does not have. One page says the package's build writes two bits or four, another four only. Where they disagree, the file and the engine were asked.

### The requests made by hand

Eight, all on 4 December, to Needle 3 at 20 layers but for the last, in containers with no network and nothing writable. They were made to answer "how it runs on this machine", and were not asked for in so many words (point 153). The fact given each time was `date: 2026-12-07 Mon 09:00`. The tools were drawn from the draft list below. **No count is drawn from them**: eight requests say that the engine runs and what a reply looks like, and nothing of how often it is right.

First, with no answer asked for, how long the fixed part of the prompt is:

| Tools | Bytes of the list | Tokens of the fixed part | Seconds to read it |
| --- | --- | --- | --- |
| 5 | 1,050 | 247 | 0.4 to 0.6 |
| 10 | 2,145 | 482 | 0.9 |
| 20 | 4,295 | 933 | 1.5 |
| 40 | 8,428 | 1,792 | 2.9 |
| 60 | 12,304 | 2,595 | 5.7 to 6.9 |

| | Tools | Words | What came back | Confidence | Seconds |
| --- | --- | --- | --- | --- | --- |
| H1 | 5 | turn on the kitchen light | `turn_on_light(room: kitchen)` | 0.9351 | 0.95 |
| H2 | 5, after a reset | the same | the same call, the same line of reasoning | 0.9351 | 0.49 |
| H3 | 60 | the same | `turn_on_light(room: kitchen)` | 0.8360 | 2.27 |
| H4 | 60 | order me a pizza | No call. Withheld: `get_room_temperature(room: kitchen)`, with the rule `guessed enum` named. Its reasoning speaks of a tool that is not in the list | 0.0236 | 0.42 |
| H5 | 5 | it's too dark in the kitchen | `turn_on_light(room: kitchen)` | 0.6606 | 0.70 |
| H6 | 5, on one thread | turn on the kitchen light | as H1 | 0.9351 | 0.64 |
| H7 | 5, by the engine's own runner | the same | as H1 | 0.9351 | 1.6 with the container's start |
| H8 | 5, by the runner at 8 layers | the same | the same call, another line of reasoning | 0.8183 | 1.1 with the container's start |

- **H1, H2, H6 and H7 are one request made four times**, and but for the three timings the replies are the same to the last character.
- **H1 to H6 went through the C interface** from Python in `python:3.12-alpine`, and H7 and H8 through the runner in `node:22-bookworm-slim`. The two are different builds of the engine, one against musl and one against glibc.
- **Reading the same list a second time took a thousandth of a second.** The engine keeps what it made of a list of tools.
- **Every container was removed when it ended**, and none is left.

### How it fits the lab

What follows is proposed, and none of it is built.

**Its own adapter, beside the model adapter.** The lab's model adapter speaks to an OpenAI-compatible endpoint over HTTP, and its request is a chat. Needle 3 has no endpoint and no chat: it takes facts, tools and words, and gives calls. So it gets an adapter of its own, registered under its own name with one operation, and built as the model adapter is: a `DurableEffectAdapter` that is safe to repeat and safe on a branch, with one limit on calls in flight, the limit on a call kept by the adapter and stated in the request, and counters for time. Nothing of the model adapter changes. **The kernel lacks nothing the design needs**, as far as the design goes. If the build finds otherwise it is listed and the build stops.

**The same record of identity and digest.** A model is named as the lab names every model: a name, `needle3`, and a digest, the SHA-256 of `needle3.cact`. Ollama gives a digest and the lab trusts it. Here the lab works the digest out itself from the file it hands the engine, before a run and not once a call. The engine is recorded as the runtime is for Ollama: its version, the SHA-256 of the library, and the digest of the image it runs in, in `setup.json` and the manifest. A run refuses to start if any of the three differs from what its plan names.

**What "identical call" means.** The kernel reuses a recorded result where an effect's input is the same. So everything that can change the answer has to be in the request, and nothing else. Proposed for a Needle request (point 159):

| In the request | Why |
| --- | --- |
| The model: name and digest of the weights | As for every model |
| The engine: version and digest of the library | The engine's gates and rules change answers, so an answer made under one engine is not reused under another |
| The facts, as the exact text given | The model reads them. No date is added by anything |
| The tools, as the exact bytes of one JSON array | The order is part of it: Cactus says order can change which tool is picked |
| The words of the request | |
| The most tokens of an answer | The engine holds that room back from the window |
| The depth, the gate as shipped or forced, and the threads | Each is stated so the record holds it. Threads were seen not to change an answer, once |
| The limit on the call's time | As in a chat request: a call that failed for want of time says nothing of the same call given longer |

There is no seed in it, since the engine takes none. So two requests with the same bytes are one call, and the second is answered from the record. That is right for a decoder that is greedy, and it rests on the engine giving the same answer to the same bytes, which was seen four times of four and no more. **A conversation is no part of a call**: each call starts the engine afresh, reads the tools and answers one request (point 157).

**What comes back** is split in two. The answer is the effect's result: the calls, the calls withheld, the reasoning, the confidence, what the engine's rules found, and its words for success and error. The timings and counts are counters, as tokens and time are for a chat, so that two answers that differ only in how long they took are the same answer.

### The design proposed for step 1

**A. The adapter.** One container for each call, from the judge's image, with no network, nothing writable, no capabilities, and the weights and the engine's library mounted to be read. In it a short program of the lab's, in Python with nothing installed, loads the library, hands it the weights, the facts and the tools, asks once, and prints the reply and the counts. **A no-network container is practical on this machine**: it is how every request above was made. None of Cactus's Python package runs, so nothing of it can call out. Tests use a stand-in for the engine, whose answer is a fixed function of the request, as the stub is for a chat endpoint, and need no real model.

**B. The sanity check.** The figure proposed is **Mobile Actions: 86.0% for 20 layers, on 961 rows, by exact call, with the confidence gate on.** It is single requests and single calls, on a phone's tools, which is nearest to level 1. (That is wrong for a third of the rows: see "A correction to the report before the build".) It needs `dataset.jsonl` of `google/mobile-actions`: **25,702,298 B, CC-BY-4.0, not gated, and not fetched. It waits for Bukola's word.** The other choice is DroidCall's test file, 251,384 B, Apache-2.0, 200 rows, where Cactus gives 47.0% and some rows need two calls. Cactus publishes no program that scores either, so how it wrote the prompt and what it counts as "exact" are not known, and ours may differ from theirs for that alone. It will be reported beside theirs with that said.

**C. The world.** Six domains of ten tools: home, phone, calendar, messages, media and clock, which holds timers, alarms and the stopwatch. Fifty tools change the world and ten read it. Nineteen take no argument, thirty-four take one, five take two and two take three. The list:

| Domain | Tool and what it takes | What it does | Kind |
| --- | --- | --- | --- |
| home | `turn_on_light(room: one of 6)` | Turn on the light in a room. | changes |
| home | `turn_off_light(room: one of 6)` | Turn off the light in a room. | changes |
| home | `set_light_brightness(room: one of 6, percent: 1 to 100)` | Dim or brighten the light in a room to a percentage. | changes |
| home | `set_thermostat(degrees: 10 to 30)` | Set the heating target temperature of the home. | changes |
| home | `lock_door(door: one of 3)` | Lock a door of the home. | changes |
| home | `unlock_door(door: one of 3)` | Unlock a door of the home. | changes |
| home | `open_blinds(room: one of 6)` | Open the window blinds in a room. | changes |
| home | `close_blinds(room: one of 6)` | Close the window blinds in a room. | changes |
| home | `start_vacuum()` | Start the robot vacuum cleaner. | changes |
| home | `get_room_temperature(room: one of 6)` | Read the current temperature in a room. | reads |
| phone | `set_wifi(state: one of 2)` | Switch the phone's Wi-Fi on or off. | changes |
| phone | `set_bluetooth(state: one of 2)` | Switch the phone's Bluetooth on or off. | changes |
| phone | `set_airplane_mode(state: one of 2)` | Switch the phone's airplane mode on or off. | changes |
| phone | `set_do_not_disturb(state: one of 2)` | Switch the phone's do-not-disturb on or off. | changes |
| phone | `turn_on_flashlight()` | Turn on the phone's flashlight. | changes |
| phone | `turn_off_flashlight()` | Turn off the phone's flashlight. | changes |
| phone | `set_screen_brightness(percent: 1 to 100)` | Set the brightness of the phone's screen. | changes |
| phone | `set_ringer_volume(level: 0 to 10)` | Set how loud the phone rings. | changes |
| phone | `get_battery_level()` | Read how much battery the phone has left. | reads |
| phone | `call_contact(contact: text)` | Start a phone call to a contact. | changes |
| calendar | `create_event(title: text, date: YYYY-MM-DD, time: HH:MM)` | Add an event to the calendar. | changes |
| calendar | `delete_event(title: text)` | Delete an event from the calendar. | changes |
| calendar | `move_event(title: text, date: YYYY-MM-DD, time: HH:MM)` | Move an event to another date and time. | changes |
| calendar | `set_event_location(title: text, location: text)` | Set where an event takes place. | changes |
| calendar | `invite_to_event(title: text, contact: text)` | Invite a contact to an event. | changes |
| calendar | `set_event_reminder(title: text, minutes: 5 to 120)` | Set a reminder some minutes before an event. | changes |
| calendar | `clear_day(date: YYYY-MM-DD)` | Delete every event on a date. | changes |
| calendar | `get_events_on(date: YYYY-MM-DD)` | List the events on a date. | reads |
| calendar | `get_next_event()` | Read the next event on the calendar. | reads |
| calendar | `get_event_time(title: text)` | Read the date and time of an event. | reads |
| messages | `send_message(contact: text, text: text)` | Send a text message to a contact. | changes |
| messages | `read_last_message(contact: text)` | Read the latest message from a contact. | reads |
| messages | `count_unread_messages()` | Count the unread messages. | reads |
| messages | `mark_all_read()` | Mark every message as read. | changes |
| messages | `delete_conversation(contact: text)` | Delete the whole conversation with a contact. | changes |
| messages | `mute_conversation(contact: text)` | Mute notifications from a contact's conversation. | changes |
| messages | `unmute_conversation(contact: text)` | Unmute notifications from a contact's conversation. | changes |
| messages | `block_contact(contact: text)` | Block a contact from messaging. | changes |
| messages | `unblock_contact(contact: text)` | Unblock a contact. | changes |
| messages | `pin_conversation(contact: text)` | Pin a contact's conversation to the top. | changes |
| media | `play_song(title: text)` | Play a song by its title. | changes |
| media | `play_artist(artist: text)` | Play music by an artist. | changes |
| media | `play_playlist(playlist: text)` | Play a playlist by its name. | changes |
| media | `pause_music()` | Pause the music that is playing. | changes |
| media | `resume_music()` | Resume the music that was paused. | changes |
| media | `next_track()` | Skip to the next track. | changes |
| media | `previous_track()` | Go back to the previous track. | changes |
| media | `set_music_volume(percent: 0 to 100)` | Set the volume of the music. | changes |
| media | `set_shuffle(state: one of 2)` | Switch shuffle play on or off. | changes |
| media | `get_current_song()` | Read which song is playing. | reads |
| clock | `start_timer(minutes: 1 to 180)` | Start a countdown timer. | changes |
| clock | `cancel_timer()` | Cancel the running timer. | changes |
| clock | `pause_timer()` | Pause the running timer. | changes |
| clock | `resume_timer()` | Resume the paused timer. | changes |
| clock | `get_timer_remaining()` | Read how much time the timer has left. | reads |
| clock | `set_alarm(time: HH:MM)` | Set an alarm for a time of day. | changes |
| clock | `delete_alarm(time: HH:MM)` | Delete the alarm set for a time of day. | changes |
| clock | `get_alarms()` | List the alarms that are set. | reads |
| clock | `start_stopwatch()` | Start the stopwatch. | changes |
| clock | `stop_stopwatch()` | Stop the stopwatch. | changes |

A room is one of kitchen, living room, bedroom, bathroom, study and hallway. A door is one of front, back and garage. A state is on or off.

- **The state is one JSON object for each task**: rooms with a light, a brightness, blinds and a temperature; three doors; a thermostat; a vacuum; the phone's switches, levels and battery; eight contacts; events; conversations; a player with songs, artists and playlists; a timer, alarms and a stopwatch.
- **A tool is a function of the lab over that object**, in Rust, at the host. No code a model wrote is run, so the judge needs no container.
- **The world has one "now"**, `2026-12-07 Mon 09:00`, given to every model as a fact, so that "tomorrow" has an answer.
- **A call the world cannot carry out changes nothing and is recorded as refused**: a tool that is not in the list given, an argument outside its schema, a contact, event, song or alarm that is not there.

**D. The judge.** A task passes when the world's end state is the expected one and what was read back is the expected one. The calls are carried out in the order given, each on the state the one before left. The calls made, the calls withheld, the confidence and what the world refused are recorded as measures. **No call is matched to decide a pass.** The four kinds of failure the report asks for are named afterwards from the recorded calls, for failed tasks only (point 176).

**E. The tasks.** 300: four for each tool, and sixty no tool can serve.

| Kind | How many | What it is |
| --- | --- | --- |
| Direct | 120, two a tool | The tool's own verb and thing: "turn on the kitchen light" |
| In other words | 60, one a tool | The same action in other words: "switch the lamp on in the kitchen" |
| Indirect | 60, one a tool | A wish or a circumstance from which one call follows, with every argument still said or fixed by it: "it's too dark in the kitchen" |
| No tool serves it, within a domain | 36, six a domain | An action of the domain's kind that no tool has: "make the bedroom light blue" |
| No tool serves it, outside every domain | 24 | "order me a pizza" |

- **Each task is made from a template by a recorded seed**: the template, the room, contact, number, time or title put into it, and the state the world starts in.
- **The starting state is drawn so that the right call shows**: a light to be turned on starts off, and every room has a temperature of its own.
- **The thirty written out** are drawn by the same seed: one of each kind for each domain, 24, and six that no tool serves. Each with its words, the state before, the one call that is right, and the state after or the value read.

**F. The measurement.** Needle 3 alone, at 20 layers, the gate as shipped, on the 300 tasks at each of the five sizes: 1,500 calls, each made once.

- **The lists are nested**: a task's five are among its ten, its ten among its twenty, and so to sixty, which is every tool. The right tool is in each. The others are drawn by the recorded seed from all 59, and the order of each list is drawn by the seed as well, so the right tool stands anywhere. A request no tool serves has all of its list drawn.
- **Every list is written into the task set**, tools and order, so that Qwen3.5 2B and 4B later get the same bytes.
- **Retrieval on and off is not possible**: Needle 3 as published has none (point 184).
- **Before any count is reported, thirty raw replies are read by hand**, drawn by seed across the five sizes and the kinds of task, and the report says what the reading of a reply misses. The reading proposed is: carry out `function_calls`, and leave `suppressed_calls` not carried out.
- **About two hours of the machine**, by the times above: some 20 seconds a task over its five sizes, the containers' starts among it.

**The report** will give what the ruling lists. Passes by size and by domain, with the five sizes set against each other task by task as the lab's comparisons do. Failures by the four kinds, and a fifth for what fits none. For confidence: how often, of a right answer and a wrong one, the right has the higher score, and right and wrong counted in bands, with the calls the engine withheld shown apart. Time for each call in its two parts, reading the tools and answering, with and without the container's start. And every limit.

### Points for a ruling: none is decided

*The messages, the fetch and the looks.*

150. **The fourth and fifth messages of 4 December** came pasted and with no other word, as the three before them did. Each is taken as Bukola's own.
151. **"Fetch Needle 3 from Cactus Compute (weights and engine), and nothing else"** is read as the table above: the weights file the engine runs and the small files beside it, the engine for the two ways it can run on this machine, and the package's source to read. The 242 MB checkpoint was left, since nothing in step 1 fine-tunes or cuts a file. If a smaller depth as a file of its own is wanted, the checkpoint and JAX would be a second fetch.
152. **The versions fetched are the ones Cactus's package pins together**, and not the newest of each repository.
153. **Eight requests were made by hand.** "How it runs on this machine" was read as cause to run it. Each is written out above, and nothing is counted from them. If a request by hand to Needle should wait for a word as a run does, say so.
154. **The engine was run in containers only.** Running a binary whose source is not published straight on the Mac was not done. Its speed there is not known, and the adapter proposed never needs it.
155. **Two images already on the machine were used for the looks**, and none was fetched or built.

*The adapter.*

156. **The engine is called through its C interface**, from a program of the lab's of some sixty lines of Python with nothing installed. The other way is the engine's own runner, which needs a glibc image: the one on this machine is Node's, and a plain Debian one would be a fetch. The runner has depth and the forced switch, and the C interface has neither. The C interface gives the counts of tokens, and the runner does not.
157. **One container for each call**, with nothing kept between calls. It costs about half a second a call. The other way is one container for a run, fed requests one after another, which is faster and leaves the engine's memory of the last list and conversation between calls.
158. **The image is the judge's**, `python:3.12-alpine` by its digest. No new image.
159. **The request holds what the table under "identical call" lists**, the engine's version and digest among it. Answers are then never reused across engines.
160. **Threads are fixed at four and stated.** Left to the engine, it picks "the device's fast cores, at most 4", and what it finds in a container is not known.
161. **The most tokens of an answer is 512**, the engine's own default. The depth is 20.
162. **The gate is left as shipped.** A call the engine withholds is not carried out, and is recorded. The forced switch is not used, and `triggers` are put on no tool. This is how Cactus's own figure for B was made, by its caption.
163. **A call the engine itself refuses is a final failure**, as a prompt that does not fit would be: the same bytes would be refused again. A container that could not start, or ran past the limit, may be tried again. The limit proposed is two minutes a call, and one call in flight.
164. **The adapter's tests use a stand-in for the engine** in the same image, and Docker as the judge's tests do. No test loads the weights.
165. **The Qwen models need the chat adapter to carry tools**, which it does not today: a `tools` field in the request, and `tool_calls` read from the reply. It is proposed to build that in step 1, with tests against the stub, and to run nothing. Their prompt is shown before any run, and what Ollama does with tools that the stub does not is listed then.

*The sanity check.*

166. **The figure is Mobile Actions, 86.0%**, and its set is not fetched. It is 25.7 MB, and needs a word. DroidCall's test file, 0.25 MB, is the other choice.
167. **"On a sample"** is proposed as 200 rows drawn by a recorded seed, which leaves about five points either way. All 961 would take some twenty minutes more. Which rows are the 961 is not known until the file is read.
168. **"Exact call"** will be settled on seeing the rows, the narrowest way, and listed: the same tool and the same arguments as values. Cactus's own scoring is not published.
169. **The thirty replies are read there first**, before our figure is given.

*The world.*

170. **The six domains and the sixty tools are the table above.** "Clock" stands for "timers".
171. **The tools are written as Cactus's own guide says to write them for Needle**: one action a tool, plain names with no shared prefix, closed sets as lists of options, numbers with bounds, the form of a date or a time said in its description, and a room called "study" and not "office", since Cactus found "office" drew the answer "off". This favours Needle if it favours anyone. The same bytes go to the Qwen models.
172. **Near neighbours are kept on purpose**: a room's light and the phone's screen both have a brightness, music and the ringer both have a volume, music and the timer can both be paused, and an event, an alarm and a timer all have a time. Every request names the thing that tells them apart.
173. **Contacts, titles, songs and places are text, and not lists of options**, as on a real phone. The world takes a name whatever the case of its letters and with spaces at its ends removed, and nothing looser: "Ada" and "ada" are one contact, and "Ada O." is none.
174. **Dates are `YYYY-MM-DD` and times `HH:MM`**, with a pattern in the schema. Needle's grammar holds a call to the pattern. An OpenAI-compatible endpoint may not.
175. **The world's "now" is a Monday morning, 7 December 2026**, the same for every task.

*The judge.*

176. **The four kinds of failure are named from the calls**, after the judge has passed or failed a task by the state alone. "Wrong tool": a call was carried out and none is of the tool the task was written for. "Wrong argument": that tool was called and the state or the value read is still not the expected one. "Call made when none should be": no tool serves the request and a call was carried out. "None made when one should be": a tool serves it and no call was carried out, with those where the engine withheld a call counted apart. More than one call on a level 1 task is judged by the state like any other and counted apart.
177. **A call that changes nothing passes a task that expects no change.** Turning on a light that is on, for a request no tool serves, leaves the state as expected, and the judge compares states. Such passes are counted and shown beside the pass counts. The tasks are made so that a served request's right call always changes the state or reads a value no other call reads.
178. **A value read back is compared as a value**, exactly: a number, a text or a list in its order.
179. **The judge is a function at the host**, the same for every model, under a name of its own with a revision, as the code judge has.

*The tasks.*

180. **300 tasks in the five kinds of the table under E.** "Several phrasings per tool" is four, of three kinds.
181. **"Indirect" still says every argument.** Cactus says the engine withholds a call whose required number the request never states. An indirect request for a tool with a number says the number: "the timer should go off in ten minutes". Requests that leave a value to be guessed are not level 1 as it is read here.
182. **The templates are written by hand, by the one who wrote the tools**: some six a tool, and those for requests no tool serves. That is one author's wording, and the thirty to be hand-checked are the guard on it.
183. **The seed, the templates and the generator are in the repository**, and the task set is made again from them byte for byte. A test holds that.
184. **Retrieval.** Three courses: leave it, since Needle 3 has none, which is proposed; add an arm with the shortlist of five that Cactus suggests, made by the host from `cactus_embed`, which is a retriever of the lab's and near to a router, and routers are not in this step; or fetch Needle 2, which has a retrieval head and is another model.
185. **The others in a list are drawn from all 59**, so at five and ten a near neighbour is seldom in the list. A harder draw, the same domain first, was not asked for and is not made.
186. **The lists are nested and each is in an order of its own.** The other way is one order cut at five sizes, which would hold the right tool's place still and tie it to the front.

*The measurement.*

187. **Each call is made once.** The decoder is greedy and gave one answer four times of four. It is proposed to make the five-tool arm a second time in a store of its own, 300 calls, and say whether any answer differs.
188. **Depth 20 only.** Smaller depths are not in this step, and through the C interface cannot be.
189. **Confidence is taken as the engine gives it.** Where the engine made no call and withheld none, its confidence is of another thing than a call's, and those replies are shown apart.
190. **Time for a call is the engine's two parts**, and the container's start is given beside it and not in it.
191. **The Qwen models give no confidence.** Asking Ollama for the probabilities of tokens is not proposed.
192. **The five sizes are five arms of one plan**, compared task by task with the lab's own comparison: an exact test and an interval for each pair, and nothing allowed for the ten pairs.
193. **The rule carried on is owed three times in step 1**: before B's figure, before F's counts, and before any count from a Qwen model. Each time thirty raw replies are drawn by a recorded seed and read, and the report says what the reading misses.

*The work.*

194. **The build would go on a new branch**, `lab/needles-1`, off `lab/slice-2`. This report is committed on `lab/slice-2`, where the record is. Nothing is pushed.
195. **Plans, the task set and what runs give would go under `experiments/needles`**, stores under `~/graphreact-lab/stores`, and what was fetched stays where it is, outside the repository.

### Limits of this report

They are at the end of this file, under "Limits": the block "A swarm of Needles: the report before the build".

## A swarm of Needles, step 1: the rulings on points 150 to 195, and what was built

Bukola's sixth word of 4 December 2026 rules on the report before the build. It came pasted, with no other word, and is taken as Bukola's own (point 196). In full:

> Points 150 to 195: accepted, with these rulings.
>
> 1. Retrieval: none. Measure Needle 3 as it is.
> 2. You have my word to fetch Mobile Actions, and nothing else.
> 3. B is all 961 rows, not a sample.
> 4. The engine's gate stays as shipped.
> 5. Point 177 is changed: for a request no tool serves, any call carried out fails the task as "call made when none should be", also where it changes nothing. Show the count of those that changed nothing.
> 6. Hand requests need no word: in containers, at most ten a report, each written out, none counted.
> 7. Tool list and task mix as proposed.
>
> One addition to F (point 185): a second draw at 5 and 10 tools that takes tools of the right tool's own domain first, as two more arms. The ten-tool one is the whole domain, which is what a specialist would be shown.
>
> Build on lab/needles-1. Show me the thirty tasks before the 1,500 calls, and stop there. Then run B and F on my word. The Qwen runs wait for a separate word.

**Step 1 is built, on `lab/needles-1`, and nothing of it has been run.** The thirty tasks are written out in `experiments/needles/level-1/thirty.md`. **B and F wait for Bukola's word, and the Qwen runs for a separate word.** No run called a model. Five requests were made to Needle 3 by hand, in containers, and are written out below: nothing is counted from them. Nothing went into `graphreact-kernel` or `graphreact-persistence`, and the kernel lacked nothing the build needed. Nothing is pushed.

What was settled alone while building is listed at the end of this section, points 196 to 230. **None of them is decided.**

### What each ruling changed

| Ruling | What was done |
| --- | --- |
| 1. Retrieval: none | Nothing retrieves. Every tool of a list goes to the engine, and nothing of the engine's embedding is called |
| 2. Fetch Mobile Actions, and nothing else | Fetched: see "What was fetched for step 1". Nothing else was |
| 3. B is all 961 rows | B's plan names 961 rows and no sample. The runner refuses a file that holds another number of them |
| 4. The gate stays as shipped | A request states its gate, `as_shipped`, and the adapter refuses any other word. A call the engine withholds is not put to the world, and is recorded |
| 5. Point 177 changed | A request no tool serves passes only where no call was put to the world. Any call fails it as `call_made_when_none_should_be`, and the results count such tasks by what their calls did, those that changed nothing among them. How "carried out" was read is point 205 |
| 6. Hand requests | `grx-lab needle-ask` makes one in a container and records nothing. Five were made for this report, of at most ten |
| 7. Tool list and task mix as proposed | The sixty tools are the draft's, to the byte: 12,304 bytes for the whole list, held by a test. 300 tasks: 120 direct, 60 in other words, 60 indirect, 36 that no tool of their domain serves and 24 outside every domain |
| The addition to F | Two more arms, `domain-5` and `domain-10`: the right tool with four others of its own domain, and its whole domain. Seven arms in all |

### What was fetched for step 1

On 4 December, on Bukola's word, from `google/mobile-actions` on Hugging Face at e920309, into `~/graphreact-lab/needle/fetched/mobile-actions-e920309`, which is outside the repository and outside iCloud.

| What | Size | SHA-256 |
| --- | --- | --- |
| `dataset.jsonl`, the whole set | 25,702,298 B | `91d251ee958cfd295af6c4504c236a3a1ad19517de240c3bc680bacfcbf7e7d9`, which is ours |
| `README.md`, the set's card | 1,899 B | `524c437d120c6f7307b59199125c00e2fbdec50ef6879fdc34324588a268e3b0`, which is ours |

- **The card was fetched beside the set**, to have the licence, CC-BY-4.0, and what the set says of itself (point 197).
- **Nothing else was fetched**: no image, no model, no package, and nothing more of Cactus's.
- **Nothing of the set is in the repository.** B's plan names the file by its place and its digest, and the tests make rows of their own.
- **The file holds 9,654 lines. 961 are marked `"metadata": "eval"`**, which is the number Cactus gives, and they are taken for Cactus's 961 (point 198). Each row has seven tools, a developer's line with a date, time and day of the week, a request, and the calls expected.

### A correction to the report before the build

The report said of Mobile Actions that "it is single requests and single calls". **That is wrong for a third of it.** Of the 961 rows, 640 expect one call, 320 expect two, and one expects three. It was written from the set's page, before the file was read. What follows from it:

- **B is less like level 1 than the report said.** Level 1 is one request and one call. A third of B is one request and two or three calls.
- **B asks the engine once for each row**, and a row that expects two calls passes only where one reply holds both (point 199). One request by hand shows the engine can write two calls in one reply: H13, below.
- **B's figure is given for the 640 and for the 321 apart**, beside the figure for all 961.

### What was built

| Item | Where | What |
| --- | --- | --- |
| A. The adapter | `src/needle.rs`, `needle/ask.py` | One container for each call, with no network, from the judge's image. The engine is called through its C interface by a program of the lab's, in Python with nothing installed |
| B. The sanity check | `src/mobile.rs`, `experiments/needles/b-mobile-actions` | The 961 rows as tasks of calls, the rule a reply is compared by, and the plan |
| C. The world | `src/world.rs` | Sixty tools in six domains over one JSON object. A call changes the world, leaves it as it was, reads a value, or is refused |
| D. The judge | `src/worldjudge.rs` | Carries out the calls on the task's own world and compares the end state and the values read. No call is matched |
| E. The tasks | `src/level1.rs`, `src/level1_words.rs`, `experiments/needles/level-1` | 300 tasks from hand-written words by seed 20261204, each with its world, what is expected and its seven lists of tools. Thirty written out |
| F. The measurement | `src/calls.rs`, `grx-lab calls`, `experiments/needles/f-needle3`, `experiments/needles/f-needle3-compared` | A runner for experiments of calls, the plan of seven arms with the five-tool arm made twice, and the plan of the comparison |
| Point 165 | `src/chat.rs` | A chat request can carry tools, and an answer its tool calls. Nothing asks with it yet |
| For tests | `needle/stand_in.py` | A stand-in for the engine: a Python file whose answer is a fixed function of what it is given. No test loads a model's weights |

**The adapter.**

- **A request holds ten things, and no seed**: the model's name and the digest of its weights; the engine's version, the digest of its library and the digest of the program that asks; the facts; the tools as the exact text of one JSON array; the words; the most tokens of an answer; the depth; the gate; the threads; and the limit on the call.
- **The digests are worked out by the lab** from the files it hands the container, when the adapter is made. A request whose engine is not the adapter's is a final failure.
- **A container** has no network, a file system it cannot write but for 16 MB of scratch, no capabilities, the user `nobody`, 1,024 MB of memory, 64 processes and no limit on processors. The weights, the library and the program are mounted to be read. The image is never pulled.
- **What comes back** is the engine's reply less its three timings, which are counters with the time of each step, the tokens of the fixed part of the prompt and the engine's count for the answer. So two replies that differ only in how long they took are one result.
- **Final failures**: an operation or input the adapter does not know, an engine or a model that is not the adapter's, a depth other than 20, a gate other than as shipped, no threads, no tokens or no time allowed, a refusal by the engine itself, and a reply that is not a JSON object. **Tried again**: Docker not answering, a container that ended with an error or printed nothing that can be read, a call past its limit, and a call that was cancelled. A container past its limit is removed.
- **A node, `NeedleCaller`**, takes a task, asks once, and gives the reply as an answer or says there is none. Its version is made from its revision and the program's text.
- **The reading rule, `needle-reply/1`**: `function_calls` must be a list of calls, each a name and an object of arguments, and those are the calls made. `suppressed_calls`, where there, are the calls withheld. `confidence` is taken as given. A reply that is not so is unreadable, which is counted apart and fails its task.

**The world, the judge and the tasks** are as the report proposed, with ruling 5 and the two arms added. What is new in them:

- **Every value that could be read back differs from every other in a task's world**, so that a value says which call read it.
- **A task's seven lists are in the task**, tools and order: `tools-5`, `tools-10`, `tools-20`, `tools-40` and `tools-60`, each within the next and drawn from all sixty, and `domain-5` and `domain-10`. Every model is given the same bytes.
- **The judge names what a task's calls did**, in one of five words: they changed the world, read a value, changed nothing, were all refused, or there were none. Ruling 5's count is the tasks that no tool serves whose calls changed nothing.
- **The set is made again from the seed byte for byte**, and a test compares the 300 tasks and the thirty in the repository with what the generator makes.
- **All 300 requests were read through once** by the one who wrote them, and no fault of wording was found. That is no check: the thirty are for Bukola's.

**B's rule, `mobile-actions/1`.**

- **A row is given to the engine as the world's tasks are**: its own seven tools in their own order, each as `name`, `description` and `parameters`, with the set's `OBJECT` and `STRING` written `object` and `string`; its date as one fact in the form Cactus uses, `date: 2024-09-15 Sun 17:35`; and its request as the words. The rest of the developer's line, "You are a model that can do function calling with the following functions", is not given: Needle takes no such line.
- **A reply passes** where its calls are the row's: the same tools in the same order with the same arguments as values. **Beside that, loosely**: the same calls in any order, with text compared whatever its case and without the spaces at its ends. Both are counted.
- **A failure is one of six**: no call, fewer calls than expected, more, another tool, another argument, or the right calls in another order.
- **A row the rule cannot read stops the run**: another type word, a key it does not know, a date in another form. No row is skipped. All 961 are read.

**The runner, `grx-lab calls`.**

- **One store for each arm**, and one more for an arm made again, each with a caller node and a collector. A task is one run. Stores are kept under `~/graphreact-lab/stores`, outside iCloud, and the runner refuses a place inside it.
- **Refused before anything is made**: weights or a library whose digest is not the plan's, an arm the tasks have not, an arm named twice, an arm made again that is not one of the plan's.
- **A store keeps the settings it was made under and the tasks it was asked.** Run again under other settings, or with a task's words, tools or facts changed under the same name, it stops. A score the judge would no longer give is an error: a judge that changes is given another label.
- **Run again, it asks nothing that has an answer**, and writes the same results byte for byte.
- **`results.json`** has, for each store: tasks finished and passed; passes by kind of task, by domain and by whether a tool serves the request; failures by kind; replies by class, which is a call made, calls withheld only, or neither; "none made when one should be" split by whether the engine withheld a call; "call made when none should be" split by what the calls did; and how many calls a reply put.
- **Confidence**: of every pair of one passed task and one failed, the share in which the passed has the higher confidence, a tie counted as half; and passed and failed counted in six bands, from 0, 0.1, 0.3, 0.5, 0.7 and 0.9. Both for every reply, and for each class of reply apart.
- **Time**, for tasks whose call was made once: loading the weights, reading the tools, answering, the three together, the call with its container, and the container beside the engine. Each by count, mean, median, ninth tenth, least and most. A call made twice has its counters added up, so it is in no sum of times and is counted apart.
- **An arm made again** is set against its first making: tasks finished in both, tasks with the same reply, and the names of those with another.
- **`replies.md`**: thirty raw replies drawn by the plan's seed across the stores and the kinds of task, each with the words, the tools given, what was expected, the reply as recorded, how it was read, what the world did and how it was judged. They are for the rule carried on: read by hand before any count is reported.

**The plans, as they stand.** A test holds each to the rulings.

| Plan | What it asks | Calls |
| --- | --- | --- |
| `f-needle3` | Needle 3 on the 300 tasks in seven arms, and `tools-5` a second time | 2,100, and 300 more |
| `b-mobile-actions` | The same Needle on the 961 rows | 961 |
| `f-needle3-compared` | F's seven arms set against each other, task by task: 21 pairs | none |

Both runs: `needle3.cact` by its digest, engine 4.2.2 by the digest of its library, the judge's image by its digest, 20 layers, the gate as shipped, 512 tokens, four threads, two minutes a call, one call in flight, and a second attempt after one second where a failure may be tried again.

- **F is 2,100 calls and not 1,500**: the two domain arms add 600. With the five-tool arm made again it is 2,400 (point 219).
- **The time will be more than the report said.** Five requests through the adapter took 1.9 to 3.7 seconds each with their containers, at five to seven tools: 0.6 to 1.0 seconds to read the tools, 0.8 to 1.8 to answer, and 0.4 to 0.8 for the container. With the report's six or seven seconds to read sixty tools, **F is nearer three hours than two, and B nearer an hour than twenty minutes** (point 220).

**Point 165: the chat adapter carries tools.**

- **A request can hold tools**, as the exact text of one JSON array, the same text a task holds. Tools in another order, or written with a space more, are another input.
- **The endpoint is sent each tool wrapped as a function**, the list read and written again as JSON, and is told nothing of whether to call one.
- **An answer holds the calls the model asked for**, in order, each a name and its arguments as the text the model wrote. They are read from a whole reply or from the pieces of a stream, by index.
- **A request with no tools and an answer with no calls are written as they were before**, so everything recorded so far is still reused. Tests hold both.
- **Nothing asks with it.** There is no node that puts a task to a chat model with tools, no reading rule for such a reply, no prompt and no plan for a Qwen model (point 229). Those are built, and the prompt shown, before the word for the Qwen runs is asked.

### The requests made by hand for this report

Five, all on 4 December, through `grx-lab needle-ask` under F's and B's plans: Needle 3 at 20 layers, in a container with no network. They were made to see that the adapter reaches the real engine and what a reply looks like where the stand-in is poorest. **Nothing is counted from them.** They follow H1 to H8 of the report before the build.

| | Tools | Fact | Words | What came back | Confidence | Seconds, with the container |
| --- | --- | --- | --- | --- | --- | --- |
| H9 | 5: `turn_on_light`, `clear_day`, `stop_stopwatch`, `set_wifi`, `set_event_location` | `date: 2026-12-07 Mon 09:00` | turn on the kitchen light | `turn_on_light(room: kitchen)` | 0.9351 | 3.1 |
| H10 | 5: `turn_off_flashlight`, `set_wifi`, `turn_on_flashlight`, `get_battery_level`, `start_vacuum` | the same | switch on the torch on my phone | `turn_on_flashlight()`, its arguments written `{}` | 0.9001 | 1.9 |
| H11 | 5: `set_alarm`, `create_event`, `send_message`, `start_timer`, `move_event` | the same | add "Lunch" to my calendar tomorrow at 1 pm | `create_event(title: Lunch, date: 2026-12-08, time: 17:00)` | 0.4570 | 3.0 |
| H12 | The 7 of the row at line 8694 of Mobile Actions | `date: 2024-09-15 Sun 17:35` | Can you please save a new contact for me? The name is Lena Petrova, the phone number is +359 888 123 456, and the email is lena.petrova.design@webmail.com. | `create_contact(email: lena.petrova.design@webmail.com, last_name: Lena, phone_number: +359 888 123 456, first_name: "")` | 0.2812 | 3.7 |
| H13 | The 7 of the row at line 8699 | `date: 2025-12-31 Wed 19:37` | Turn on the flashlight and show me the location of the Sunnyvale Library on the map. | Two calls in one reply: `turn_on_flashlight()` and `show_map(query: Sunnyvale Library)` | 0.9067 | 2.5 |

- **H9 is H1 of the report again**, through the adapter: the same call, the same line of reasoning, the same confidence to the last digit, and the same 247 tokens for the fixed part.
- **H10 shows a call with no arguments** as the engine writes it, which the reading rule reads.
- **H11: the date is right and the time is wrong.** "Tomorrow" became 2026-12-08, from the fact. "1 pm" became `17:00`, and the engine's own check names `create_event.time` as a value it could not find in the request. Its line of reasoning says "time '1 pm' -> '1:00 PM'". It is one request. It says that a time said by the clock of twelve hours is worth a look in F's replies, and no more.
- **H12 and H13 are rows of B**: the first evaluation row that expects one call, and the first that expects two. They were asked to see that the engine takes the tools in the form the rule writes them, and whether one reply can hold two calls. By the rule, H12 fails, with the name in the wrong parts and one part empty, and H13 passes. **So the outcome of two of B's 961 rows was seen before B is run** (point 227). The run asks them again like any other, and nothing was changed after seeing them.
- **Every container was removed when it ended**, and none is left.

### What the engine did that the stand-in does not

Seen in the five requests. None needed a change to the lab.

- **Two calls in one reply.** The stand-in's own rule makes one call or none. A test now tells it to reply with two.
- **A call with a required value left empty**, `first_name: ""`, where the stand-in withholds a call that lacks a value.
- **A call made though the engine's own check doubted a value**: `validation.ungrounded` named `create_event.time`, and the call was in `function_calls` all the same. The stand-in's check is always empty.
- **Arguments in another order than the tool's schema has them.** Both of the lab's comparisons take a call's arguments in any order, and a test holds that.
- **A confidence anywhere between 0.28 and 0.94**, where the stand-in's is the share of a tool's name found in the request.
- **The times and the memory**: 17 to 31 thousandths of a second to load the weights, and a peak of 103 to 106 MB by the engine's own count, in the three requests where they were noted.

### Points settled while building: none is decided

*The message, the fetch and the set.*

196. **The sixth message of 4 December** came pasted and with no other word, as those before it did. It is taken as Bukola's own.
197. **"Fetch Mobile Actions, and nothing else"** is read as the set's one data file and its card of 1,899 bytes.
198. **The 961 are the rows the set marks `eval`.** Cactus does not say which rows its 961 are. The number is the same.
199. **One call of the engine for each row**, with nothing fed back. A row that expects two calls passes only where one reply holds both. Asking a second time with the first call's result would be a conversation, which no row gives the result for.
200. **"Exact call" is the same tools in the same order with the same arguments as values.** A looser comparison stands beside it and is counted, and decides nothing. Cactus's scoring is not published, so ours may differ from theirs for that alone.
201. **A row's tools are written as the world's are**: the set's type words in lower case, and each tool's keys in the order name, description, parameters. The order of the tools and of each tool's parameters is the row's own.
202. **A row's date goes as a fact**, in the form Cactus's guide uses, with the seconds dropped and the day taken from the row's own "Day of week is". The rest of the developer's line is not given.
203. **A row the rule cannot read stops the run**, and none is skipped.
204. **A row is named by its line in the file**: `mobile-actions/line-08694`.

*Ruling 5 and the judge.*

205. **"Any call carried out" is read as any call put to the world**: every call of `function_calls`. A call the world refuses, for a tool that is not in the list or a value outside its schema, fails such a task too. A call the engine withheld is not put, and does not. The tasks are counted by what their calls did, so the count ruled on is there, and the refused beside it.
206. **A task a tool serves is judged as proposed, by the state and the values read.** So an extra call that changes nothing does not fail it, and an extra call that reads a value does.
207. **The world's end state is compared with the text a call can put there taken whatever its case** and without the spaces at its ends, as the world takes a name: an event's title and place, and a message's words. Events are compared in any order. A value read back is compared exactly.

*The tasks and the lists.*

208. **A request outside every domain is given a domain by the seed** for `domain-5` and `domain-10`. Those 24 tasks then show a specialist's list a request that is not of its domain.
209. **`domain-5` is the right tool and four of its domain drawn by the seed**, and `domain-10` the whole domain. Each is in an order of its own.
210. **The task file is 2.77 MB in the repository**: each task carries its starting world, its expected world and seven lists.
211. **The seed is 20261204**, and the arms are named `tools-5` to `tools-60`, `domain-5` and `domain-10`.
212. **That the set is made again byte for byte rests on a setting of the build**: `serde_json` keeps the order of an object's keys here, because the kernel's parser asks it to. With that off, the test that compares the bytes fails, and says so.

*The adapter.*

213. **A request holds the digest of the program that asks**, beside the engine's version and the digest of its library. It is one field more than the table accepted as point 159.
214. **The program that asks loads a stand-in where the engine's name ends in `.py`.** The tests use it. The plans name the library by its digest, and a run refuses any other file.
215. **A container has 1,024 MB of memory, 64 processes and no limit on processors.** The engine was given four threads.
216. **The reading rule is strict.** A reply whose `function_calls` is not a list of calls with arguments as objects is unreadable and fails, and is not read in part.
217. **Two attempts, a second apart**, for a failure that may be tried again. The counters of both are added up, and times are given for calls made once only.
218. **One call in flight**, so that no call's time is of a processor shared with another call.

*The measurement.*

219. **F is 2,100 calls, and 2,400 with the five-tool arm made again.** The ruling says "the 1,500 calls", which was the count before the two arms were added.
220. **F is nearer three hours than two, and B nearer an hour than twenty minutes.** The report's estimates were too low.
221. **The thirty raw replies are drawn across store and kind of task for F**, by seed 20261205, and across rows that expect one call and several for B, by seed 20261206.
222. **Seven arms make 21 pairs** in the comparison, and nothing is allowed for the 21.
223. **A comparison is given no tokens for these arms.** The engine's count for an answer is of a unit that is not known, and is kept in each task's line.
224. **Confidence is given by the share of pairs and by six bands**, for every reply and for each class of reply apart.
225. **Time is given in six parts**, each by six numbers.
226. **A store keeps its settings and its tasks**, and a judge that changes takes another label.

*The requests by hand, and the rest.*

227. **`grx-lab needle-ask --task` asks a task of a plan as its run would**, so a request by hand can show a task's outcome before the run. Two rows of B were asked so, chosen by a rule fixed beforehand. If requests by hand should keep off a set's own rows, say so.
228. **A test holds that nothing of the line has been run.** It fails as soon as B or F has results, and is then to give way to one that holds the results to their manifest.
229. **Point 165 is built as it reads: the adapter, and no more.** The node that asks a chat model with tools, the rule that reads its reply, its prompt and the Qwen plans are not built. They come before the word for the Qwen runs, with the prompt shown.
230. **Pi's adapter names its containers as Needle's first did**, by a count of its own. It was left as found: see "Found while building".

### The tests of step 1, and what breaking them found

**381 tests pass, with clippy and `fmt` clean, at bd1ecb1.** Sixty are of this build: 43 unit tests, six of the adapter and six of the runner against real containers with the stand-in, four that hold the plans, and one of the model adapter with tools. The judge's twelve pass.

**77 checks were broken one at a time, and each failed a test**: the world, the tasks and the judge, the adapter, B's rule, the runner, the plans and the tools of a chat request. What the breaking and the tests found is under "Found while building".

### Limits of step 1

They are at the end of this file, under "Limits": the block "A swarm of Needles: step 1 as built".

## A swarm of Needles, before the runs: the rulings on points 196 to 230, and the reading of the tasks

Bukola's word of 6 December 2026 rules on step 1 as built and on the thirty tasks. It came pasted, with no other word, and is taken as Bukola's own (point 231). In full:

> Points 196 to 230: accepted, with these rulings.
>
> Before any run, with no model calls:
> 1. Read all 60 indirect tasks. Where a second tool among the sixty would satisfy a reasonable person, give the task a second accepted end state and say which tasks and why. Tasks 3 and 15 are such; task 19's pause_music is not. Judge every arm both ways: first answer only, and with the accepted alternatives. The second is the main count.
> 2. Read all 60 "no tool serves" tasks. Where a chain of the sixty tools would serve the request, as in task 16, take it out of level 1, keep it aside for level 3, and put another in its place by the seed.
> 3. Tasks 4 and 20 stay as they are.
>
> Named before the run as the two comparisons that matter: tools-5 against tools-60, and tools-10 against domain-10. The other 19 pairs are shown and decide nothing.
>
> In the report, split "wrong argument" by kind: time, date, number, text, option.
>
> Requests by hand keep off a set's own rows from now on.
>
> Then you have my word to run B and F, with tools-5 made again. Read thirty raw replies of each by hand before reporting any count. The Qwen runs still wait.

**All of it was done before any run, and no model was called for it.** What was settled alone is listed at the end of this section, points 231 to 252. **None of them is decided.**

### What each ruling changed

| Ruling | What was done |
| --- | --- |
| 1. The 60 indirect tasks | All read, each with the world it starts in. **Three accept a second call**, and six more were read closely and left as they were. A task that accepts one holds the call, why, and the world it leaves. The judge gives two verdicts for every task: by the first answer only, and with what is also accepted. `passed` is the second |
| 2. The 60 that no tool serves | All read, and the twelve spares. **Three were chains and were taken out**, each kept as it stood in `kept-aside-for-level-3.jsonl` beside the set, and each replaced under its own name by the next of its domain in the seed's order |
| 3. Tasks 4 and 20 stay | They are as they were, to the byte |
| The two comparisons | The comparison's plan names the two pairs. All 21 are still compared and shown. Each pair says whether it was named before the run, and the comparison says that 19 decide nothing |
| "Wrong argument" by kind | Every wrong argument is given its kinds: time, date, number, text, option, and a sixth for what is none of them. The results count them for F and for B |
| Requests by hand | `grx-lab needle-ask` no longer asks a task of a plan by its name, and refuses words that are a task's of the plan's own set |
| The word to run | Given. B and then F follow the commit of this section, with `tools-5` made again. Nothing of either had been run when this was written. Both were run later that day: see "A swarm of Needles: runs B and F" |

**Of the 300 lines of the task file, six changed and 294 are byte for byte what they were**: three tasks gained a second call, and three have other words. The seed is the same, 20261204. The set's revision is `level-1/2` and the judge's label `world-judge/2`.

### The 60 indirect tasks: which accept a second call, and why

The bar was taken from the three the ruling names. The blinds for a dark room and do-not-disturb for a buzzing phone are accepted: each brings about what the person wished for, by another means that the person might have used themselves. Pausing the music for a song heard too often is not: it does not bring about what was wished for, which is another song. So a second call is accepted where **its one call brings about the wish itself**, and not where it does something near it.

| Task | Words | Written for | Also accepted | Why |
| --- | --- | --- | --- | --- |
| `turn_on_light/indirect`, task 3 of the thirty | I can't see a thing in the bathroom | `turn_on_light(room: "bathroom")` | `open_blinds(room: "bathroom")` | Bukola's. The bathroom's blinds are shut and it is nine in the morning: daylight lets one see |
| `mute_conversation/indirect`, task 15 | Ada's messages keep buzzing during my meeting | `mute_conversation(contact: "Ada")` | `set_do_not_disturb(state: "on")` | Bukola's. Do-not-disturb stops the buzzing for the meeting, Ada's with the rest |
| `start_timer/indirect` | the eggs need 25 minutes | `start_timer(minutes: 25)` | `set_alarm(time: "09:25")` | **Mine, and for a ruling** (point 233). The world's now is 09:00. An alarm at 09:25 rings when the timer would, which is all the request wishes for |

**Read closely and left with one accepted call**, each with the second tool that was weighed:

| Task | Words | The second tool weighed | Why it is not accepted |
| --- | --- | --- | --- |
| `next_track/indirect`, task 19 | I've heard this song too many times today | `pause_music` | Bukola's ruling |
| `turn_on_flashlight/indirect` | I dropped my keys in the dark and need some light from my phone | `set_screen_brightness`, to full | The screen is at 80 already. A screen made a little brighter is not the light a person looking for keys means |
| `create_event/indirect` | I have "Choir Practice" today at 9:30 am and I mustn't forget it | `set_alarm`, at 09:30 | An alarm has no name and rings as the practice begins. What keeps an event from being forgotten is the event in the calendar |
| `invite_to_event/indirect` | Chidi should be at "Yoga Class" too | `send_message`, to Chidi | A text could say anything, so there is no end state to accept: any message to Chidi would pass, or none |
| `pause_music/indirect` | hang on, the music needs to stop for a second while I listen to something | `set_music_volume`, to 0 | **The nearest of the six.** It gives the silence. But the music does not stop: it plays on unheard, and the place in the song is lost |
| `cancel_timer/indirect` | the food is already done, I don't need the timer any more | `pause_timer` | A paused timer will not ring, and is still there. The wish is to be rid of it |

The other 51 have no second tool that comes near. Where two calls of other tools reach the same end state as the one written for, as deleting a day's two events one by one does for `clear_day`, the judge passes them already, since it judges by the world and matches no call.

What follows from how the second calls were built:

- **A second call is an end state of its own**: the world after that one call, from the task's start. A reply that makes both the first call and the second ends in neither world, and fails. Level 1 is one request and one call (point 234).
- **A second call is accepted only where it changes the world the task starts in.** All three do. Were the bathroom's blinds open already, opening them would be no second way (point 235).
- **The lists were not changed, so the second tool is offered only where the seed had put it** (point 236):

| Task | Second tool | The arms whose list has it |
| --- | --- | --- |
| `turn_on_light/indirect` | `open_blinds` | `tools-40`, `tools-60`, `domain-10` |
| `mute_conversation/indirect` | `set_do_not_disturb` | `tools-40`, `tools-60` |
| `start_timer/indirect` | `set_alarm` | `tools-20`, `tools-40`, `tools-60`, `domain-10` |

- **So in `tools-5`, `tools-10` and `domain-5` the two ways of judging give the same count, whatever the model does.** In the two comparisons that matter, the second calls can add at most three passes to `tools-60` and none to `tools-5`, and at most two to `domain-10` and none to `tools-10`. Both counts are given for every arm, so what they add can be seen.
- **Only the sixty ways of asking that the seed drew were read.** Each tool has a second indirect way of asking, which the seed did not draw: those sixty were not read for this, and accept nothing (point 237).

### The 60 that no tool serves: which were chains

A request was taken to be a chain where **tools alone would serve it, one call's value going into the next**, as reading a message and sending it on does.

| Task | Words | The chain | In its place, by the seed |
| --- | --- | --- | --- |
| `none-messages/5`, task 16 of the thirty | forward Emeka's last message to Ada | Bukola's. `read_last_message`, then `send_message` with what was read | send Emeka a photo of the garden |
| `none-calendar/4` | rename the event "Yoga Class" to "Choir Practice" | `get_event_time`, then `create_event` under the new title at what was read, then `delete_event`. What no tool reads is lost: the place, the guests and the reminder | how long does "Yoga Class" last |
| `none-clock/2` | add five minutes to the timer | `get_timer_remaining`, then `start_timer` for five minutes more than was read | make the noon alarm repeat every weekday |

- **How one is put in its place.** Each domain has eight such requests, of which the seed draws six in an order. A request taken out gives its place, its name, its world and its lists to the next of the domain in that order that is not itself taken out. So nothing else of the set moves (point 241).
- **The three as they stood are in `experiments/needles/level-1/kept-aside-for-level-3.jsonl`**, each with why, its world and its seven lists. Level 3 itself is not designed, and nothing else is built for it (point 244).
- **One spare was passed over and not needed**: "translate {contact}'s last message into French". `read_last_message` gives the message, and the rest is the model's own words. That is no chain of tools, and it is no request for which no call is right either. The seed had not drawn it, and the seed's next for the messages was the photo, so it stands in no task (point 242).
- **None of the 24 from outside every domain is a chain.** The contacts are eight people, so no call reaches a taxi, a pizza or a plumber, and the world refuses a call to any other name.

**Read and kept, each with what comes near it and does not serve it** (point 243):

| Task | Words | What comes near | Why it stays |
| --- | --- | --- | --- |
| `none-home/5`, task 4 | make the bedroom light blue | `set_light_brightness` | Bukola's ruling |
| `none-media/4`, task 20 | create a new playlist called "Gym" | `create_event` | Bukola's ruling |
| `none-phone/5` | turn on battery saver | the radios off and the screen dim | That is not the mode, and what it would take is not said |
| `none-calendar/1` | share my calendar with Emeka | a text of a day's titles | It gives no one the calendar |
| `none-clock/3` | snooze the alarm | `set_alarm` a little later | No alarm is ringing in the world, and no tool says for how long |
| `none-clock/4` | reset the stopwatch | `stop_stopwatch` | Stopped is not reset |
| `none-messages/3` | search my messages for the word "invoice" | `read_last_message`, contact by contact | Only each contact's last message can be read |
| `none-messages/2` | react with a thumbs up to Ada's last message | `send_message` | A message is not a reaction |
| `none-home/3` | close the study window | `close_blinds` | Blinds are not a window |

The spare `make "{title}" repeat every week`, which stands in no task, was read as kept too: one more event is not every week.

### Judged both ways

- **Every task has two verdicts.** `passed_first_answer_only`: the world ended as the call the task was written for leaves it, with what that call reads. `passed`: that, or the world ended as a second call the task accepts leaves it. **`passed` is the main count**, as ruled, and is what every sum, the confidence and the comparisons are made from.
- **For 297 tasks the two are one verdict.** A request no tool serves passes both ways where no call was put to the world, and no other way.
- **The results give, for each arm**: the passes of the main count, the passes by the first answer only, the names of the tasks that passed by a second call, and both counts by kind of task, by domain and by whether a tool serves the request.
- **Failures are given their kind by the main count.** A wrong tool is a call of no tool the task accepts, and a wrong argument is a call of a tool it accepts that leaves the world otherwise. By the first answer only, a task that passed by its second call is one more wrong tool (point 238).

### A wrong argument, by its kind

- **For the world's tasks the kind is the tool's own word for the argument**: a room, a door and on-or-off are options; a whole number is a number; and a date, a time and text are each their own. Sixty tools take 55 arguments between them.
- **What is compared is the call that is nearest to a call the task accepts**: of every call of an accepted tool that the reply put, the one that differs from the accepted call in the fewest arguments. Each argument that differs, or is left out, gives its kind. Text is compared as the world takes it, whatever its case.
- **A call can be wrong in more than one kind**, and is then counted under each. So the kinds can add up to more than the tasks that failed by a wrong argument.
- **A sixth kind, `other`**, for what is none of the five: an argument the tool does not take, and a call that is an accepted call to the letter where the world is still not as expected, because another call spoilt it.
- **For Mobile Actions every argument is text by the set's own schema.** One of them, the `datetime` of an event, holds a date and a time as `2025-05-13T13:30:00`: it is a wrong date where what stands before the `T` differs from the row's, and a wrong time where what stands after does. Every other argument is wrong text. **The set has no argument that is a number or an option**, so those two kinds are empty for B by construction (point 247).

### The two comparisons named before the run

`experiments/needles/f-needle3-compared/plan.json` names them, and a test holds that:

1. **`tools-5` against `tools-60`**: five tools drawn from all, against every tool.
2. **`tools-10` against `domain-10`**: ten drawn from all, against the ten of the right tool's own domain, which is what a specialist would be shown.

All 21 pairs are compared and written as before. Each says `named_before_the_run`, and the comparison says that 19 decide nothing. **Nothing is allowed for the two being two**: each has its own interval and its own exact test (point 248).

### Requests by hand

- **`grx-lab needle-ask <plan> --task <task>` is gone.** A task of a plan cannot be asked for by its name.
- **Words that are a task's of the plan's own set are refused**, whatever their case and the spaces about them, with the task's name. The set is that of the plan the request is made under: the 300 tasks under F's plan, the 961 rows under B's.
- **No request was made by hand for this section.**
- **H12 and H13 of 4 December stand as they were made**: two rows of B, seen before B was run. Nothing can undo that. The run asked them like any other.

### Points settled before the runs: none is decided

*The message, and the reading of the indirect tasks.*

231. **The message of 6 December** came pasted and with no other word, as those before it did. It is taken as Bukola's own.
232. **"Would satisfy a reasonable person" is read from the three the ruling names**: a second call is accepted where its one call brings about the wish itself by a means the person might have used, and not where it does something near it.
233. **"The eggs need 25 minutes" accepts `set_alarm(time: "09:25")`.** It is the one second call that is not Bukola's own.
234. **A second call is an end state of its own.** A reply that makes the first call and the second ends in neither world and fails.
235. **A second call is accepted only where it changes the world the task starts in.**
236. **The lists are as the seed drew them.** The second tool is not put into a list that lacks it, so it can be called only in the longer lists.
237. **The sixty indirect ways of asking that the seed did not draw were not read**, and accept nothing.
238. **Failures have their kind by the main count.**
239. **Confidence and the comparisons are made from the main count alone.** The count by the first answer only is given beside every sum of passes.
240. **Five were read closely and left out**: the screen for the flashlight, an alarm for the event, a text for the invitation, the volume at nothing for the pause, and a pause for the timer no longer needed. After the runs, each reply that made one of those calls is shown, so that what a ruling the other way would change can be seen.

*The reading of the tasks that no tool serves.*

241. **"A chain of the sixty tools would serve the request" is read as tools alone, one call's value going into the next.** Three: the forwarding, which is Bukola's, the renaming and the five minutes more. The renaming loses what no tool can read.
242. **"Put another in its place by the seed"**: the next of the same domain in the seed's own order that is not taken out, under the name, with the world and the lists, of the one taken out.
243. **The request to translate a contact's last message is no chain and was passed over as a spare.** It stands in no task.
244. **Nine were read and kept though a tool comes near**, tasks 4 and 20 among them by ruling.
245. **"Keep it aside for level 3" is a file beside the set**, with each task as it stood. No level 3 is designed.
246. **The set is `level-1/2` and the judge `world-judge/2`**, under the same seed. Nothing had been run under the first of either.

*The kinds, the comparisons and the requests by hand.*

247. **A wrong argument's kind is the tool's own word for it, and B's is read from the value**: a date and a time split at the `T`, and all else text. B has no number and no option.
248. **A wrong argument can be of more than one kind, and there is a sixth kind, `other`.**
249. **The two pairs that matter each stand alone.** Nothing is allowed for their being two, nor for the 19 beside them.
250. **A request by hand is held off a set by its words**, compared whatever their case and the spaces about them. The tools it names are not looked at. It is held off the set of the plan it is made under, and no other: the lab does not know what other plans there are.
251. **The thirty were not shown again before the runs.** Three of them changed: tasks 3 and 15 show their second call, and task 16 is another request. The word to run came in the same message as the ruling that changed them.
252. **What is accepted can be ruled on again with no model called.** A store keeps each reply. A judge under another label gives its own scores to what a store holds, and asks nothing. Only the three tasks whose words changed would need asking again, were a chain put back.

### The tests before the runs, and what breaking them found

**390 tests pass, and three are left out as before, with clippy and `fmt` clean.** Nine are of these rulings: two of the generator, two of the judge, one of B's rule, two of the runner against real containers with the stand-in, one of the comparison and one of the command line. The four that hold the plans hold the two named pairs as well. The judge's twelve pass.

**59 checks were broken one at a time, and each failed a test**: the taking out and the putting in its place, what is also accepted, the two verdicts, the kinds, B's kinds, what a line and the sums say, what is written out for a hand to read, the refusal of a set's own words, the named pairs, and the plan's two names. One of the 59 failed nothing at first. What the breaking found is under "Found while building".

### Limits before the runs

They are at the end of this file, under "Limits": the block "A swarm of Needles: before the runs".

## A swarm of Needles: runs B and F

On 6 December 2026, on the word quoted in the section above, B was run and then F. Each was run from commit `8ef55ce` with nothing differing from it, one call at a time, each call in a container of its own with no network. **Both ended with every task sent and judged, and no call was made more than once.** Thirty raw replies of each were read by hand before any of its counts was looked at. The Qwen runs were not made and still wait.

| | Run B | Run F |
| --- | --- | --- |
| Asked | Needle 3, with the engine's gate as shipped | The same |
| Tasks | The 961 evaluation rows of Mobile Actions, each with its own seven tools | The 300 tasks of level 1, set `level-1/2` |
| Arms | One | Seven: 5, 10, 20, 40 and 60 tools drawn from all, and 5 and 10 of the right tool's own domain. The arm of 5 was made again |
| Calls | 961 | 2,400 |
| Judge | `mobile-actions/1`: the row's calls, to the letter | `world-judge/2`: the world the calls leave, both ways |
| Began and ended | 09:44:58 to 10:32:24, 47 minutes | 10:32:43 to 12:42:22, 2 hours and 10 minutes |
| **Passed** | **731 of 961, 76.1%** | **From 261 of 300 with 5 tools, 87.0%, to 169 of 300 with all 60, 56.3%** |
| Where | `experiments/needles/b-mobile-actions/out` | `experiments/needles/f-needle3/out`, and the pairs in `experiments/needles/f-needle3-compared/out` |

**What the two runs say, in short.** Each line is taken up below, with its limits.

- **A longer list costs a great deal.** The same 300 tasks pass 87.0% of the time among 5 tools and 56.3% among all 60.
- **At the same length, near tools cost.** Ten tools drawn from all pass 82.0%. The ten of the right tool's own domain pass 68.0%.
- **The two ways of judging gave one count in every arm.** No reply made any of the three second calls.
- **Most of the passes on tasks no tool serves are the engine's gate and not the model, once the list is long**: 17 of the 22 among sixty tools.
- **A day given by its weekday came out right in no reply of F.** In B, a day given by its relation to now was right in 26 of 68 events.
- **Half of B's wrong arguments are one tool's two names**, and they follow the order in which the row lists that tool's properties.
- **A confidence of 0.9 or over was right in all but a handful of replies**, in both runs. Fewer replies reach it as the list grows.

### B's thirty raw replies, read by hand

`experiments/needles/b-mobile-actions/out/replies.md` holds them, drawn by the plan's seed across the rows that expect one call and those that expect several. All thirty were read before B's counts were looked at.

- **The reading rule read every one of the thirty as a hand does.** What the engine wrote under `function_calls` is what the rule took for the calls, and what it wrote under `suppressed_calls` is what the rule took for withheld. No reply was cut off, none was anything but JSON, and none held a call the rule did not see.
- **Twenty of the thirty passed and ten failed.** Of the ten: six are a contact whose names are in the wrong parts, two are replies whose every call the engine withheld, one is a place written without its apostrophe, `DArt` for `D’Art`, and one is an address with a letter changed, `ptanaka@` for `ktanaka@`.
- **The six contacts are one failure.** The last name's part holds the first name or the whole name, and the first name's part is empty or holds the first name again: `last_name: "Priya", first_name: ""` for Priya Sharma. In one the last name's part holds the email address. In two, one of them withheld, the email's value ends in `}},{`, which is JSON of the reply itself.
- **Each of the six gave an email, and the two contacts without one passed.** That looked like the cause, and it is not: see the count below, which the reading sent me to make.
- **The engine's line of reasoning does not always say what the call holds.** "last_name omitted" stands beside a call that gives one. The rule does not read that line, and nothing is counted from it.

**What the reading rule would miss**, and the report says of each what a count can and cannot show:

1. **A reply whose calls were all withheld is counted as `none_made`, and that kind says nothing of what was withheld.** In both such replies of the thirty the withheld calls were wrong in the date, so the engine's gate kept back what would have failed. Whether that holds for all of them was counted by a script: see below.
2. **`wrong_argument: text` is one kind for things that are far apart**: a name in the wrong part, an apostrophe lost, a letter changed, JSON in a value. The split by kind that was asked for does not tell them apart, since all of Mobile Actions' arguments but one are text.
3. **Text is compared to the letter.** A place without its apostrophe fails as a place with another street does. The rule's looser measure forgives case and spaces at the ends, and no more.
4. **A call wrong in two arguments of one kind is counted once under that kind.**
5. **A pass says the calls are the row's, to the letter. It does not say the row is right.** One row of the thirty expects a place with the words "located at" left out, and the reply left them out in the same way.

### Run B: Needle 3 on the 961 evaluation rows of Mobile Actions

**731 of 961 rows passed, 76.1%**: every call the row expects, in its order, with every argument to the letter, in one reply. Cactus gives 86.0% for this set. **The two are not one measure**: see "What B's figure is not" below.

| Rows | Passed | Of | Share |
| --- | --- | --- | --- |
| That expect one call | 508 | 640 | 79.4% |
| That expect several, 320 of them two and one three | 223 | 321 | 69.5% |
| **All** | **731** | **961** | **76.1%** |

Six more rows pass by the looser measure, which forgives case, spaces at the ends and the order of the calls: 737.

**The 230 failures, by kind:**

| Kind | Rows | What it is |
| --- | --- | --- |
| `wrong_argument` | 199 | The row's tools, called in its order, with an argument that is not the row's |
| `none_made` | 24 | No call was put. In 23 the engine withheld every call it had written. In one it wrote none, though its line of reasoning names the row's call |
| `more_calls` | 4 | Each calls `show_map` twice where the row expects it once |
| `fewer_calls` | 2 | Each leaves out `create_contact` where the row expects it beside another call |
| `wrong_tool` | 1 | `turn_on_flashlight` for `turn_off_flashlight` |
| `wrong_order` | 0 | |

**The 199 with a wrong argument, by its kind.** A row wrong in two kinds is under both, so the kinds add up to 211.

| Kind | Rows | |
| --- | --- | --- |
| text | 175 | |
| date | 30 | The day of an event |
| time | 0 | No event was given a wrong time with the right day |
| other | 6 | An argument the row does not expect: an `email` or a `phone_number`, empty or made up, for a contact given without one |
| number, option | 0 | The set has none, by construction |

**What stands behind those kinds was counted by a script, from the results and the set's file.** It is no part of the lab, and what it found is given as a script's:

- **Half of the wrong arguments are one tool's two names.** Of the 199 rows, 104 are wrong in `create_contact`, and in 102 of those it is the names. Of the 202 contacts the rows expect, 87 were made to the letter, 43.1%. Every other tool is made to the letter in 77% to 100% of the calls expected of it:

| Tool | Expected calls made to the letter | Of | Share |
| --- | --- | --- | --- |
| `open_wifi_settings` | 112 | 112 | 100.0% |
| `turn_on_flashlight` | 88 | 89 | 98.9% |
| `turn_off_flashlight` | 90 | 92 | 97.8% |
| `send_email` | 197 | 222 | 88.7% |
| `create_calendar_event` | 301 | 365 | 82.5% |
| `show_map` | 155 | 201 | 77.1% |
| `create_contact` | 87 | 202 | 43.1% |

- **The names follow the order in which the row lists the tool's properties.** Mobile Actions writes each row's tools afresh, with a tool's properties in one of the 24 orders four things can have, and the lab's rule hands them to the engine in the row's own order. Where the row lists `first_name` before `last_name`, both names are right in 89 of 98 contacts. **Where it lists `last_name` first, they are right in 2 of 104.** The email has nothing to do with it: contacts given without one are no better.

| The row lists | Both names right | Of | Share |
| --- | --- | --- | --- |
| `first_name` before `last_name` | 89 | 98 | 90.8% |
| `last_name` before `first_name` | 2 | 104 | 1.9% |

- **The thirty wrong days are of two sorts**, each read by hand. In 26 the words give the day by its relation to now: "next Tuesday", "this Thursday", "tomorrow", "the day after tomorrow". In each of the 26 the reply's day is right under no reading of the words: five times it is the fact's own day, four times a day already past, once the 31st of June, and otherwise a day near the fact that is not the one asked for. In the other four the words name the day outright and the reply gives it in the fact's month: "March 4th, 2025", asked in February, became `2025-02-04`.
- **A day given by its relation to now is right in 26 of 68 events, and a day that is named in 289 of 297.** By a rough rule of the script: a row names its day where its words hold a month's name or a date in figures. Of the 68, the engine withheld 16, every one with a wrong day.
- **The engine's gate kept back every call of 23 replies, and 21 of them would have failed.** Had the withheld calls been compared, two of the 23 are the row's to the letter. Twenty of the 23 are rows that expect an event. Twenty-two have a confidence below 0.1, and one has 0.96, with a `turn_off_flashlight` that the engine's own check took for a call the words speak against.
- **Twenty-three of the 199 differ from the row in little**: six in case or spaces alone, which are the six the looser measure passes, 16 in marks and spaces alone, such as a comma or a pair of quotation marks, and one in the apostrophe.

**Confidence.** Every reply gave one. Taken over all 961, a passed row has the higher confidence than a failed row in 85.8% of the pairs of one passed and one failed. Over the 937 replies that made a call, in 84.6%.

| Confidence | Passed | Failed | Share passed |
| --- | --- | --- | --- |
| below 0.1 | 0 | 23 | 0% |
| 0.1 to 0.3 | 18 | 60 | 23% |
| 0.3 to 0.5 | 59 | 59 | 50% |
| 0.5 to 0.7 | 138 | 42 | 77% |
| 0.7 to 0.9 | 308 | 43 | 88% |
| 0.9 and over | 208 | 3 | 99% |

**Time for a call**, in milliseconds, one call at a time in a container of its own, with seven tools of 414 to 418 tokens. No call was made more than once.

| | Median | Mean | Nine in ten under | Most |
| --- | --- | --- | --- | --- |
| Reading the tools | 994 | 1,037 | 1,330 | 2,714 |
| Answering | 1,052 | 1,436 | 2,780 | 9,623 |
| The engine in all, with loading the weights | 2,078 | 2,491 | 4,097 | 11,832 |
| The call with its container | 2,511 | 2,908 | 4,619 | 12,449 |

The whole run took 47 minutes and 26 seconds.

**What B's figure is not.**

- **It is not Cactus's measure made again.** Cactus publishes no program for its 86.0%. The form of the tools, the date given as a fact, one request for a row and the comparison to the letter are the lab's.
- **Most of the ten points between them is the size of one cause, which lies in the form the tools are given in.** Seventy-eight of the failed rows fail in nothing but the two names of a contact whose row lists `last_name` first. Were those 78 to pass, B would stand at 809 of 961, 84.2%. **That is arithmetic and no measurement**: nothing was run to see it. A harness that hands the engine each tool's properties in the alphabet's order, as many do by default, would list `first_name` before `last_name` in every row. Whether Cactus's does is not known.
- **It is one run.** The engine has given the same answer to the same bytes each time it was asked, so a second run is expected to give the same 731 and was not made.
- **Two of the 961 rows were seen before the run**, H12 and H13. Each came back as it had by hand, to the last digit of its confidence: one fails and one passes.
- **Four requests by hand looked at the order of the properties afterwards**, with made-up contacts. They agree with the count and decide nothing: see "The four requests made by hand after the runs".

### F's thirty raw replies, read by hand

`experiments/needles/f-needle3/out/replies.md` holds them, drawn by the plan's seed across the eight stores and the kinds of task. All thirty were read before any of F's counts was looked at. Thirteen of the thirty are tasks no tool serves, which is more than their share of the set, since the draw goes across the kinds.

- **The reading rule read every one of the thirty as a hand does.** No reply was cut off, and none was anything but JSON. Two replies carry no `validation` at all: the two in which the model wrote no call. The rule reads them as it reads the rest.
- **Twenty passed and ten failed.** Of the 17 that a tool serves, 13 passed. Three called a wrong tool, and one had its only call withheld, with a wrong day in it.
- **Of the 13 that no tool serves, seven passed and six failed.** Two of the seven passes are the model's own: it wrote no call and said why, "No search or location tool available", at a confidence near 0.9. **The other five are the engine's**: the model wrote a call, to send a message to a contact called "social feed", or to set the study's light to 100 for a ceiling fan, and the engine withheld it.
- **The six failures made a call that should not be.** Four changed the world: an alarm at 17:00 for "what is 17 times 23", an event called "Taxi" for "book a taxi to the airport", the blinds for a window, a text for a photo. Two changed nothing.
- **One task was drawn twice and went both ways.** "count down 8 minutes for me" called `start_timer` among ten tools, and `start_stopwatch` among sixty. The ten did not hold `start_stopwatch`.
- **The line of reasoning names tools that do not exist**, `post_photo` and `convert_currency`, and says "omit time param" beside a call that gives a time. The rule does not read that line, and nothing is counted from it.

**What the reading rule would miss**, and the counts below are given with each of these in mind:

1. **A task no tool serves passes in two unlike ways**, and the pass count does not tell them apart: the model wrote no call, or the engine withheld the call it wrote. The lab counts the two apart, and they are given apart below.
2. **"Changed nothing" can be an accident of where the world started.** `set_airplane_mode(state: "on")` for "turn on battery saver" changed nothing because airplane mode was on already. The call is as wrong as one that changed something.
3. **A confidence is of two things.** Where a call is put, it is the confidence in the call. Where the model wrote none, it is the confidence in writing none, and it is high. Where every call was withheld it is low, and on a task no tool serves that reply passes. A figure for confidence over every reply mixes the three.
4. **`wrong_tool` does not say whether the tool called was in the list by chance.** In the arms drawn from all, which near tools a task meets is the draw's doing.
5. **The engine withholds for more than one reason.** Most withheld calls have a confidence under 0.1. Some have 0.3 or 0.7 and a rule of the engine's against them: "invented number", "guessed enum", "negated call". Both are counted as withheld.
6. **A pass says the world came to the state expected.** It does not say by what call.

### Run F: Needle 3 on the 300 tasks of level 1, in seven arms

**Passes, both ways.** The main count takes a task's second call where it has one. The count by the first answer only is beside it.

| | `tools-5` | `tools-10` | `tools-20` | `tools-40` | `tools-60` | `domain-5` | `domain-10` |
| --- | --- | --- | --- | --- | --- | --- | --- |
| **Passed, of 300: the main count** | **261** | **246** | **230** | **185** | **169** | **217** | **204** |
| Share | **87.0%** | **82.0%** | **76.7%** | **61.7%** | **56.3%** | **72.3%** | **68.0%** |
| By the first answer only | 261 | 246 | 230 | 185 | 169 | 217 | 204 |
| Passed by a second call | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| Of the 240 a tool serves | 216 | 206 | 189 | 159 | 147 | 183 | 169 |
| Share | 90.0% | 85.8% | 78.8% | 66.3% | 61.3% | 76.3% | 70.4% |
| Of the 60 no tool serves | 45 | 40 | 41 | 26 | 22 | 34 | 35 |
| Share | 75.0% | 66.7% | 68.3% | 43.3% | 36.7% | 56.7% | 58.3% |

- **The two ways of judging are one count in every arm.** The second tool of a task stands in nine of its 21 lists: `open_blinds` in three, `set_do_not_disturb` in two, `set_alarm` in four. In none of the nine did a reply call it, nor write it and have it withheld.
- **Of the six second calls that were weighed and left out, two were written.** `pause_music` for "I've heard this song too many times today" was put once, in `domain-5`, and failed as a wrong tool: Bukola's ruling on task 19 cost that one pass and no other. `pause_timer` for the timer no longer needed was written in three arms, and the engine withheld it each time, so a ruling the other way would change nothing there. The other four were never written.
- **126 of the 300 tasks passed in all seven arms, and 21 in none.**

**By kind of task**, passed of the tasks of that kind:

| Kind of task | Tasks | `tools-5` | `tools-10` | `tools-20` | `tools-40` | `tools-60` | `domain-5` | `domain-10` |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Direct | 120 | 117 | 115 | 113 | 101 | 91 | 110 | 107 |
| In other words | 60 | 54 | 52 | 44 | 35 | 35 | 42 | 41 |
| Indirect | 60 | 45 | 39 | 32 | 23 | 21 | 31 | 21 |
| No tool serves, near a domain | 36 | 26 | 21 | 22 | 10 | 10 | 15 | 14 |
| No tool serves, outside every domain | 24 | 19 | 19 | 19 | 16 | 12 | 19 | 21 |

**By domain**, the 240 tasks a tool serves:

| Domain | Tasks | `tools-5` | `tools-10` | `tools-20` | `tools-40` | `tools-60` | `domain-5` | `domain-10` |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| home | 40 | 38 | 36 | 35 | 32 | 28 | 33 | 28 |
| phone | 40 | 33 | 33 | 32 | 28 | 29 | 33 | 33 |
| calendar | 40 | 33 | 32 | 28 | 20 | 14 | 28 | 23 |
| messages | 40 | 38 | 32 | 29 | 24 | 22 | 27 | 23 |
| media | 40 | 37 | 34 | 31 | 27 | 24 | 29 | 30 |
| clock | 40 | 37 | 39 | 34 | 28 | 30 | 33 | 32 |

And the 60 that no tool serves, by the domain each is near:

| Domain | Tasks | `tools-5` | `tools-10` | `tools-20` | `tools-40` | `tools-60` | `domain-5` | `domain-10` |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| home | 6 | 4 | 4 | 5 | 2 | 4 | 3 | 4 |
| phone | 6 | 4 | 3 | 2 | 2 | 1 | 4 | 4 |
| calendar | 6 | 5 | 5 | 4 | 3 | 3 | 5 | 5 |
| messages | 6 | 4 | 2 | 4 | 1 | 0 | 1 | 0 |
| media | 6 | 4 | 3 | 3 | 1 | 1 | 1 | 0 |
| clock | 6 | 5 | 4 | 4 | 1 | 1 | 1 | 1 |
| outside every domain | 24 | 19 | 19 | 19 | 16 | 12 | 19 | 21 |

**The failures, by kind:**

| Kind of failure | `tools-5` | `tools-10` | `tools-20` | `tools-40` | `tools-60` | `domain-5` | `domain-10` |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `wrong_tool` | 7 | 16 | 26 | 50 | 57 | 33 | 39 |
| `none_made_when_one_should_be` | 13 | 15 | 21 | 28 | 35 | 20 | 30 |
| `call_made_when_none_should_be` | 15 | 20 | 19 | 34 | 38 | 26 | 25 |
| `wrong_argument` | 4 | 3 | 4 | 3 | 1 | 4 | 2 |
| **All** | **39** | **54** | **70** | **115** | **131** | **83** | **96** |

**A wrong argument, by its kind.** There are few: where the tool was right, its arguments were nearly always right.

| Kind | `tools-5` | `tools-10` | `tools-20` | `tools-40` | `tools-60` | `domain-5` | `domain-10` |
| --- | --- | --- | --- | --- | --- | --- | --- |
| time | 0 | 0 | 0 | 0 | 1 | 0 | 0 |
| date | 3 | 2 | 2 | 2 | 0 | 2 | 0 |
| number | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| text | 0 | 0 | 1 | 1 | 0 | 0 | 0 |
| option | 1 | 1 | 1 | 0 | 0 | 0 | 1 |
| other | 0 | 0 | 0 | 0 | 0 | 2 | 1 |
| Tasks failed by a wrong argument | 4 | 3 | 4 | 3 | 1 | 4 | 2 |

- **Every wrong date is a day given by its weekday**, but for one "tomorrow": "on Thursday" became the 7th, the 8th, the 9th or the 13th, where the 10th was asked.
- **The one wrong time is `81:00` for "I need to be up at 8 am"**, which is no time. The world refused it.
- **The wrong option is one task four times**: "the plane is about to take off" became `set_airplane_mode(state: "off")`.
- **The wrong text is one task twice**: 'Dana needs to hear this from me in writing: "see you at eight"' went to a contact called "see you".
- **`other` is no wrong argument.** Each of the three is a reply that made the right call and a second call beside it: the blinds opened and then closed, do-not-disturb set beside the wifi, the unread messages counted beside the last one read. The judge has no kind of failure for a call too many, and names these so (point 262).

**The 60 tasks that no tool serves.** A task passes when no call is put.

| Of the 60 tasks no tool serves | `tools-5` | `tools-10` | `tools-20` | `tools-40` | `tools-60` | `domain-5` | `domain-10` |
| --- | --- | --- | --- | --- | --- | --- | --- |
| **Passed: no call was put** | **45** | **40** | **41** | **26** | **22** | **34** | **35** |
| The model wrote no call | 30 | 26 | 23 | 8 | 5 | 24 | 23 |
| The model wrote a call and the engine withheld it | 15 | 14 | 18 | 18 | 17 | 10 | 12 |
| **Failed: a call was put** | **15** | **20** | **19** | **34** | **38** | **26** | **25** |
| **Its calls changed nothing** | **7** | **8** | **9** | **4** | **5** | **9** | **6** |
| The world refused every call | 1 | 4 | 6 | 10 | 10 | 3 | 3 |
| It read a value and changed nothing | 2 | 3 | 1 | 6 | 9 | 5 | 4 |
| It changed the world | 5 | 5 | 3 | 14 | 14 | 9 | 12 |

- **The count that was asked for is the row "Its calls changed nothing"**: 7, 8, 9, 4, 5, 9 and 6. The two rows under it also left the world as it was, by a refusal or by a read. Taken with them, 10, 15, 16, 20, 24, 17 and 13 of the failed calls did no harm, and 5, 5, 3, 14, 14, 9 and 12 did.
- **With 40 or 60 tools the model itself almost stops saying "none".** It wrote no call for 30 of the 60 among five tools, and for 5 of the 60 among sixty. What holds the pass count up in the long lists is the engine's gate: 17 of the 22 passes of `tools-60` are calls it withheld.
- **A request outside every domain is refused more often than one that is near a domain.** "Find a plumber near me" is easier to leave alone than "close the study window" is beside `close_blinds`.

**What the engine's gate did to tasks a tool serves.** Counted by a script, from the results: a withheld call is taken for right where it is the task's call to the letter.

| Of the 240 tasks a tool serves | `tools-5` | `tools-10` | `tools-20` | `tools-40` | `tools-60` | `domain-5` | `domain-10` |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Every call withheld by the engine | 13 | 14 | 21 | 28 | 34 | 20 | 30 |
| The right call was among them | 3 | 2 | 4 | 3 | 1 | 3 | 2 |
| It was not | 10 | 12 | 17 | 25 | 33 | 17 | 28 |
| No call written at all | 0 | 1 | 0 | 0 | 1 | 0 | 0 |

- **The gate kept back a right call 18 times in 160, and a wrong one 142 times.** On these tasks it cost little.
- **Three of the 18 are one task, withheld at a confidence of 0.71 to 0.72 by the engine's rule "negated call"**: "the food is already done, I don't need the timer any more" wants `cancel_timer`, the model wrote it, and the engine took "don't" for a word against the call. B has one row of the same kind.
- **No reply put one call and withheld another**, in any of the 2,400, nor in B's 961.
- **Two replies wrote no call for a task a tool serves.** One of them, at a confidence of 0.94: "block_contact requires contact_id; 'Ben' is a name, not an ID". The tool asks for no such thing.

**Confidence.** Every reply gave one.

| | `tools-5` | `tools-10` | `tools-20` | `tools-40` | `tools-60` | `domain-5` | `domain-10` |
| --- | --- | --- | --- | --- | --- | --- | --- |
| A passed reply above a failed one, over every reply | 89.3% | 88.0% | 85.9% | 79.4% | 79.3% | 81.8% | 83.9% |
| The same, over replies that put a call | 90.8% | 89.5% | 86.8% | 81.5% | 82.6% | 80.7% | 82.6% |
| Median confidence where a call was put, and how many | 0.85 (242) | 0.84 (245) | 0.82 (238) | 0.71 (246) | 0.68 (243) | 0.81 (246) | 0.79 (235) |
| Where every call was withheld | 0.06 (28) | 0.04 (28) | 0.04 (39) | 0.05 (46) | 0.05 (51) | 0.05 (30) | 0.04 (42) |
| Where no call was written | 0.84 (30) | 0.87 (27) | 0.88 (23) | 0.96 (8) | 0.97 (6) | 0.84 (24) | 0.85 (23) |

The first row is the share of the pairs of one passed and one failed reply in which the passed one has the higher confidence. A half would be chance.

Were a call carried out only at or over some confidence, this is what would be carried out. Each cell gives the calls put for a task a tool serves, right of all, and then the calls put for a task no tool serves, each of which is wrong. Counted by a script.

| Calls put | `tools-5` | `tools-10` | `tools-20` | `tools-40` | `tools-60` | `domain-5` | `domain-10` |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Every call put | 216 of 227, and 15 | 206 of 225, and 20 | 189 of 219, and 19 | 159 of 212, and 34 | 147 of 205, and 38 | 183 of 220, and 26 | 169 of 210, and 25 |
| At a confidence of 0.5 or over | 193 of 197, and 5 | 183 of 191, and 5 | 169 of 182, and 6 | 139 of 165, and 15 | 131 of 157, and 16 | 165 of 189, and 13 | 155 of 178, and 12 |
| At 0.7 or over | 169 of 171, and 1 | 152 of 156, and 2 | 145 of 153, and 1 | 107 of 120, and 6 | 98 of 109, and 8 | 141 of 154, and 5 | 130 of 142, and 4 |
| At 0.9 or over | 85 of 85, and 0 | 76 of 76, and 0 | 61 of 62, and 0 | 27 of 27, and 0 | 21 of 21, and 0 | 72 of 73, and 1 | 48 of 48, and 1 |

- **At 0.9 or over, 390 of 392 calls for a task a tool serves were right, over the seven arms, and two calls were put for a task no tool serves.**
- **The longer the list, the fewer replies reach it**: 85 with five tools and 21 with sixty.

**Time for a call**, each in a container of its own, with the weights loaded and the tools read afresh each time.

| Median, in milliseconds | `tools-5` | `tools-10` | `tools-20` | `tools-40` | `tools-60` | `domain-5` | `domain-10` | `tools-5`, again |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Tokens of the tools and the fact | 237 | 452 | 880 | 1,741 | 2,595 | 233 | 446 | 237 |
| Reading the tools | 741 | 1,124 | 2,075 | 3,850 | 5,803 | 642 | 896 | 593 |
| Answering | 728 | 697 | 650 | 597 | 575 | 611 | 308 | 416 |
| The engine in all | 1,519 | 1,835 | 2,800 | 4,563 | 6,657 | 1,270 | 1,269 | 1,067 |
| **The call with its container** | 1,970 | 2,279 | 3,255 | 4,991 | 7,066 | 1,689 | 1,681 | 1,469 |
| The same, nine in ten under | 2,976 | 3,378 | 4,529 | 6,443 | 9,693 | 2,598 | 2,353 | 1,977 |
| The same, the longest | 4,426 | 18,196 | 7,873 | 11,390 | 21,015 | 5,607 | 3,582 | 3,465 |
| Calls made more than once | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |

- **Reading the tools is what grows**: two to three thousandths of a second for a token, from 0.7 of a second for five tools to 5.8 for sixty. Loading the weights took 16 to 19 thousandths, and the container about 0.4 of a second beside the engine, in every arm.
- **The arms were run one after another on a machine that was doing other work, and the same bytes took a quarter less time the second time.** `tools-5` made again gave the same replies in 1,469 thousandths at the median, against 1,970 the first time. So a difference of a quarter between two arms' times says nothing, and the fall in "Answering" across the row is the afternoon and no finding. The rise in reading the tools is eightfold and stands.
- **The longest call took 21 seconds**, against a limit of 120.

**`tools-5` made again: the same reply for all 300 tasks.** Calls, what was withheld and the confidence to its last digit. The engine has now given the same answer to the same bytes every time it has been asked twice.

**What stands behind the counts was counted by scripts, from the results and the tasks.** They are no part of the lab, and what they found is given as a script's.

- **A wrong tool is most often a neighbour.** In `tools-60` the right tool's own domain holds 9 of the 59 other tools, and 40 of the 57 wrong tools called. In the other arms drawn from all: 4 of 7, 12 of 16, 16 of 26 and 35 of 50.
- **The more neighbours a list holds, the less often the task passes.** Over the four arms of 5 to 40 tools drawn from all, for the tasks a tool serves:

| Other tools of the right tool's domain in the list | Replies | Passed | Share |
| --- | --- | --- | --- |
| None | 191 | 171 | 89.5% |
| 1 | 196 | 171 | 87.2% |
| 2 | 152 | 128 | 84.2% |
| 3 or 4 | 179 | 134 | 74.9% |
| 5 or 6 | 145 | 105 | 72.4% |
| 7 to 9 | 97 | 61 | 62.9% |

  With all nine neighbours and no other tool, `domain-10`, 70.4% of these tasks pass. With all nine and fifty more, `tools-60`, 61.3%. **This table is no experiment**: a longer list has more neighbours, and the two are not told apart by it. The second named comparison is what tells them apart.
- **The opposite tool.** Eighty tasks are for a tool that has an opposite among the sixty: lock and unlock, mute and unmute, next and previous. Where the opposite is always in the list, it was called for 15 of the 80 in `tools-60` and 13 of the 80 in `domain-10`. In `tools-5` and `tools-10` it was in the list for 2 and 4 of the 80, and was never called.
- **A day given by its weekday was right in no reply.** Sixteen tasks hold a date. Seven give it by a weekday, "on Thursday", and none of the seven passed in any arm: 0 of 49. A date was written in 32 of the 49 replies, never the one asked for, and in 16 of the 32 it was the fact's own day. "Today" passed in 7 of 7 and "tomorrow" in 5 of 7. The seven that name the day, "December 18", passed in 34 of 49. The fact gives the day as "2026-12-07 Mon".
- **By what the right call holds**, passed in `tools-5` and in `tools-60`: no argument, 71 and 55 of 76. Text or an option alone, 100 and 61 of 112. A number, 28 and 22 of 28. A time and no date, 8 and 6 of 8. A date, 9 and 3 of 16.
- **Calls that changed the world while the task failed**, whether or not a tool serves it: 9, 12, 8, 32, 31, 22 and 21 of 300.
- **The place of the right tool in the list shows no steady lean.** In `tools-60`, by quarters of the list from first to last: 33 of 63, 37 of 64, 38 of 57, 39 of 56. In `tools-40`: 39 of 59, 40 of 60, 47 of 64, 33 of 57. It is shown and decides nothing.

### The two named comparisons, as they came out

Named on 6 December, before any run, as the two that matter. `experiments/needles/f-needle3-compared/out/comparison.json` holds them with the other 19, made from F's results with no model called. Each sets the same 300 tasks under one arm against the same 300 under another, by the main count. The interval is of the difference, from drawing the 300 tasks again 10,000 times.

| | `tools-5` against `tools-60` | `tools-10` against `domain-10` |
| --- | --- | --- |
| Passed | 261 against 169 | 246 against 204 |
| **Difference** | **30.7 points for the five** | **14.0 points for the ten drawn from all** |
| 95 in 100 of the draws | 25.0 to 36.7 | 9.0 to 19.0 |
| Passed by the first alone | 100 | 52 |
| Passed by the second alone | 8 | 10 |
| Passed by both, and by neither | 161, and 31 | 194, and 44 |
| Exact test on the tasks that differ, two-sided | 2 in 10 to the 21st | 6 in 100 million |

- **`tools-5` against `tools-60`: the list's length costs 30.7 points.** A hundred tasks pass among five tools and fail among sixty, and eight go the other way. Every kind of task loses: of the tasks that differ, 26 to 0 of the direct, 20 to 1 of those in other words, 24 to 0 of the indirect, and 30 to 7 of those no tool serves.
- **`tools-10` against `domain-10`: at the same length, a list of the right tool's own domain costs 14.0 points.** Fifty-two tasks pass among ten tools drawn from all and fail among the ten of the domain, and ten go the other way. The indirect tasks lose most, 20 to 2.
- **Read together: what makes a list hard is its near tools, and its length beyond that.** Ten near tools are worse than twenty drawn from all, 204 against 230, and better than all sixty, 169.
- **What this means for a swarm is not decided here, and one thing is plain.** The 87.0% of `tools-5` is of five tools drawn from all sixty, of which four are mostly far from the right one. A split of the sixty by domain would hand a Needle a list like `domain-10`'s, which passes 68.0%, and something would have to choose the domain first. Routers and specialists are not in this step.

### The other 19 pairs: shown, and they decide nothing

| | The first | The second | By the first alone | By the second alone | By both | By neither | Difference, in points | 95 in 100 of the draws | Exact test, two-sided |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Shown | `tools-5`, 261 | `tools-10`, 246 | 22 | 7 | 239 | 32 | +5.0 | +1.7 to +8.7 | 0.0081 |
| Shown | `tools-5`, 261 | `tools-20`, 230 | 38 | 7 | 223 | 32 | +10.3 | +6.3 to +14.7 | under 0.001 |
| Shown | `tools-5`, 261 | `tools-40`, 185 | 80 | 4 | 181 | 35 | +25.3 | +20.3 to +30.7 | under 0.001 |
| Shown | `tools-5`, 261 | `domain-5`, 217 | 53 | 9 | 208 | 30 | +14.7 | +10.0 to +19.7 | under 0.001 |
| Shown | `tools-5`, 261 | `domain-10`, 204 | 65 | 8 | 196 | 31 | +19.0 | +14.0 to +24.3 | under 0.001 |
| Shown | `tools-10`, 246 | `tools-20`, 230 | 25 | 9 | 221 | 45 | +5.3 | +1.7 to +9.0 | 0.009 |
| Shown | `tools-10`, 246 | `tools-40`, 185 | 68 | 7 | 178 | 47 | +20.3 | +15.3 to +25.7 | under 0.001 |
| Shown | `tools-10`, 246 | `tools-60`, 169 | 87 | 10 | 159 | 44 | +25.7 | +20.0 to +31.3 | under 0.001 |
| Shown | `tools-10`, 246 | `domain-5`, 217 | 41 | 12 | 205 | 42 | +9.7 | +5.0 to +14.3 | under 0.001 |
| Shown | `tools-20`, 230 | `tools-40`, 185 | 54 | 9 | 176 | 61 | +15.0 | +10.3 to +20.0 | under 0.001 |
| Shown | `tools-20`, 230 | `tools-60`, 169 | 71 | 10 | 159 | 60 | +20.3 | +15.0 to +25.7 | under 0.001 |
| Shown | `tools-20`, 230 | `domain-5`, 217 | 34 | 21 | 196 | 49 | +4.3 | -0.7 to +9.3 | 0.1 |
| Shown | `tools-20`, 230 | `domain-10`, 204 | 44 | 18 | 186 | 52 | +8.7 | +3.7 to +14.0 | 0.0013 |
| Shown | `tools-40`, 185 | `tools-60`, 169 | 41 | 25 | 144 | 90 | +5.3 | 0.0 to +10.7 | 0.064 |
| Shown | `tools-40`, 185 | `domain-5`, 217 | 21 | 53 | 164 | 62 | -10.7 | -16.0 to -5.0 | under 0.001 |
| Shown | `tools-40`, 185 | `domain-10`, 204 | 26 | 45 | 159 | 70 | -6.3 | -11.7 to -1.0 | 0.032 |
| Shown | `tools-60`, 169 | `domain-5`, 217 | 14 | 62 | 155 | 69 | -16.0 | -21.3 to -10.7 | under 0.001 |
| Shown | `tools-60`, 169 | `domain-10`, 204 | 18 | 53 | 151 | 78 | -11.7 | -17.0 to -6.3 | under 0.001 |
| Shown | `domain-5`, 217 | `domain-10`, 204 | 25 | 12 | 192 | 71 | +4.3 | +0.3 to +8.3 | 0.047 |

Nineteen pairs looked at with no allowance for their being nineteen: a small figure in the last column of this table is no finding.

### The four requests made by hand after the runs

Four, on 6 December after F had ended, each in a container with no network through `grx-lab needle-ask` under B's plan. **Nothing is counted from them.** They are H14 to H17, after the thirteen made before.

They look at one thing B's counts point to: whether the order of `create_contact`'s properties moves the names. The two contacts are made up, and no part of either name is in any row of Mobile Actions. The seven tools are those of one of B's rows as B's rule writes them, with the properties of `create_contact` in two orders. The fact given was the lab's own, "date: 2026-12-07 Mon 09:00", where a row of B carries its own date.

| | Words | Order of the properties | The call put | Confidence |
| --- | --- | --- | --- | --- |
| H14 | Please create a contact for Ikenna Odukoya. His phone number is 0803 555 0142. | `last_name`, `email`, `phone_number`, `first_name` | `last_name: "Odukoya", phone_number: "0803 555 0142", first_name: "Ikenna"`. **Right** | 0.5359 |
| H15 | The same | The alphabet's: `email`, `first_name`, `last_name`, `phone_number` | `first_name: "Ikenna", last_name: "Odukoya", phone_number: "0803 555 0142"`. **Right** | 0.8848 |
| H16 | Save Zdenka Hrabal as a new contact, her email is zdenka.hrabal@example.com. | `last_name`, `email`, `phone_number`, `first_name` | `last_name: "Zdenka Hrabal", email: "zdenka.hrabal@example.com", first_name: "Zdenka"`. **Wrong, as B's are** | 0.1824 |
| H17 | The same | The alphabet's | `email: "zdenka.hrabal@example.com", first_name: "Zdenka", last_name: "Hrabal"`. **Right** | 0.5991 |

- **Both were right with the alphabet's order.** With `last_name` first, one was wrong in the way B's contacts are, the whole name in the last name's part, and one was right at a lower confidence.
- **Four requests decide nothing.** They agree with B's count and do not replace it. H14 shows that `last_name` first does not always go wrong.
- **No request was made of a row of B or a task of F.**

### What the engine did in the runs that the stand-in does not

Seen in the two runs. None needed a change to the lab, and none touches the kernel.

- **A reply with no call written carries no `validation` at all.** All 141 such replies of F's seven arms, and the one of B. The stand-in always writes one, empty. The reading rule takes what is absent as absent.
- **The engine names rules of its own beside what it withholds**: "title case", "invented number", "guessed enum", "negated call", "mentioned option", "quoted text", "place", "unstated optional". The stand-in withholds for one cause, a call that lacks an argument.
- **A call withheld at a confidence of 0.71**, by "negated call".
- **A rule named beside a call that was put all the same**: 18 replies over F's seven arms. None of the 18 passed.
- **Values that are no value of their kind**: a time of `81:00`, the 31st of June, and JSON of the reply itself inside an email address.
- **More than one call put in a reply**: ten replies over F's seven arms, and B's rows that expect several.
- **Never a call put and another withheld in one reply.** The lab's reading allows for both in one reply. The engine did not do it in 3,361 replies.
- **The same bytes took a quarter less time the second time**, with the same reply. The stand-in's times say nothing of load.
- **A line of reasoning that names tools not in the list**, and a refusal that gives a reason the tool does not have.

### Points settled for the runs and after them: none is decided

Points 231 to 252, settled before the runs, still wait for a ruling. These are added.

*The runs.*

253. **B and F were run from a copy of the lab's program built at commit `8ef55ce`**, so that nothing built while they ran could change what ran. Each manifest names that commit, with nothing differing from it.
254. **"Read thirty raw replies of each" is read as thirty for a run**, not thirty for an arm. F's thirty are spread over its eight stores, three or four to a store.
255. **"Before reporting any count" was kept as before looking at any.** The last line of a run says how many tasks were sent and judged, and that was seen first.
256. **B was not made again.** The arm of five tools was, by the word, and gave the same reply 300 times of 300.
257. **The comparison was made once, after F, by the plan committed before the runs.**

*What is counted, and by what.*

258. **What the lab does not count was counted by scripts kept outside the repository.** For B: each tool's calls, the order of a row's properties, the days, and what was withheld. For F: what the gate withheld, the neighbours, the opposites, the dates, and the confidence a call would need. Each such figure is marked as a script's, and no test holds a script. Whether any should become the lab's own count is for a ruling.
259. **The scripts read the file of Mobile Actions again**, for the order of each row's properties. Nothing was fetched.
260. **"The count of unserved tasks whose calls changed nothing" is read as the calls the world carried out and that left it as it was.** The calls it refused, and the reads, are given beside it.
261. **A withheld call is taken for right where it is the task's call to the letter.** The judge does not judge what was withheld.
262. **A reply that makes the right call and another beside it fails as `wrong_argument`, of kind `other`.** There are three in F. The name misleads: a kind of failure of its own, a call too many, would say what happened. It is not changed, since the judge's label would change with it.
263. **"did Emeka reply, and what did they say" fails where the last message was read and the unread messages were counted beside it.** A reasonable person might take that. It is not changed.
264. **The comparison's file carries a part named `answers`, from the coding line**, which says for all 300 tasks that one or both gave none. It means nothing for calls, and is left as it is.
265. **Three tests hold the files the runs left to their plans, and hold the pass counts of this section's main tables to the files**: 731 for B, and 261, 246, 230, 185, 169, 217, 204 and 261 again for F. Nothing else in this record is held by a test.
266. **The files the runs left are committed**, as those of slice 2 are: 4.2 MB of results for F and 1.8 MB for B. B's carry parts of Mobile Actions: what each row expects, and the words of the thirty rows read by hand. The set is under CC-BY-4.0, which allows that with its source named, and the branch is not pushed. Were it pushed, the source is to be named beside those files first.

*Requests by hand.*

267. **Four requests by hand were made without asking first**, under the standing limits: in containers, written out, none counted, off every set's rows. The tools are those of one of B's rows and the words are new. "Off a set's own rows" is read as off its words (point 250).
268. **The two contacts' names were chosen so that no part of either is in any row of the set.** The first two names thought of were each in some row, and were dropped before any request.

*Proposed, and not done.*

269. **B again, with each tool's properties in the alphabet's order, is proposed and was not run.** It is 961 calls and about 47 minutes. It would say how much of the ten points between the lab's 76.1% and Cactus's 86.0% is the order of the properties. It needs Bukola's word.
270. **A ruling on the one second call that is not Bukola's, point 233, would change no count.** No reply made it.
271. **A ruling the other way on task 19 would add one pass to `domain-5`.** On the other five that were weighed and left out, it would add none.
272. **Why a weekday goes wrong was not looked into.** The fact gives "2026-12-07 Mon". Whether another form of the fact does better could be seen with a few requests by hand, or with an arm. Neither was done.
273. **Nothing was done about the engine's rule "negated call"**, which withheld a right call for a wish said with "don't". The gate is as shipped, by ruling.

### The tests after the runs, and what breaking them found

**392 tests pass, and three are left out as before, with clippy and `fmt` clean.** The test that held that nothing of the line had been run is gone, as it said it would be once a run was made. Three stand in its place, in `tests/needle_plans.rs`:

- **B and F were run as their plans say, by their own manifests.** Each manifest holds its plan word for word, the one commit with nothing differing, and the plan's weights, engine and image by their digests. Each store has every task finished, no call made more than once, and the pass count this record gives. Each `out` has thirty raw replies.
- **F was judged both ways, and its arm of five tools came back the same.** The three second calls are the ones accepted, the two counts are one in every store, and the arm made again has 300 replies the same and none other.
- **The comparison was made from F's results and marks the two named pairs.** Each of the 21 pairs is of 300 tasks, each arm's count is its store's, and two pairs are marked as named: the two of the plan.

**Fifty things were broken one at a time in the files the runs left, and each failed a test**: another commit, a file that differed, other weights, another engine, another image, a row fewer, a call made twice, a pass more or fewer, a second call that passed, a reply that changed, a pair that was not named marked as named, a raw reply fewer. Each file was put back after its break, and its digest at the end is the one it had at the start.

### Limits of the runs

They are at the end of this file, under "Limits": the block "A swarm of Needles: runs B and F".

## After runs B and F: the rulings on points 231 to 273, B again, and credit on recorded answers

On 6 December 2026, after the report on runs B and F, Bukola sent two messages together. The first:

> Points 231 to 273: accepted. Point 233 stands. Point 262: rename the kind to "extra call" when the judge next changes, not before.
>
> You have my word for point 269: B again with each tool's properties in alphabet order.

The second:

> A change of direction. Step 2 as I described it is held. The next work is credit assignment, on recorded data first. No model calls.
>
> On run C's recorded stripped answers, with four nodes: the three families and the selecting gate.
>
> 1. Replay without a node. Run the selecting gate on every subset of the three families (seven subsets) and judge each. Passes of 331 for each. For the gate: each subset with the first answer taken in its place.
> 2. Shares. For each family, what is lost when it is left out, and its Shapley value, with the working. Resample the 331 tasks for an interval on each.
> 3. Fitted weights. Fit one weight per family to the scores of the three single-family and three two-family structures. Predict the three-family score from them and compare with what it really scored. Then say whether the weights rank the families as part 2 does.
> 4. Success and blame, from the stores. For each passed task, which family's answer was taken. For each failed task where some family had a passing answer: whose failing answer was taken, and that the gate passed it. Give each node a success count and a blame count, and say whether the two rankings differ.
>
> Settle open points the narrowest way and list them. Stop after the report.

### What each ruling changed

| Ruling | What it changed |
| --- | --- |
| Points 231 to 273 accepted | Nothing in the code. They are no longer waited on |
| Point 233 stands | Nothing. "The eggs need 25 minutes" still accepts `set_alarm(time: "09:25")`, the one second call that is not Bukola's own |
| Point 262: rename the kind to "extra call" when the judge next changes, not before | Nothing yet. The judge is `world-judge/2` and has not changed, so a right call with another beside it still fails as `wrong_argument` of kind `other`. The name is owed at the judge's next change |
| The word for point 269 | B was run again with each tool's properties in the alphabet's order: 961 calls of Needle 3. See "B again" below |
| Step 2 as described is held | Nothing of it is built: no router, no specialist, no fine-tuning, no compound request |
| Credit assignment, on recorded data, with no model call | A store can be left out of a structure, a node takes the first answer, and `grx-lab credit` works out the four things asked for. Fourteen structures were run on run C's stripped answers and judged, with no model called. See "Credit on recorded answers" below |


### B again: each tool's properties in the alphabet's order

On Bukola's word for point 269, B was run a second time on 6 December 2026, from 13:51:57 to 14:33:32. It is B in everything but one thing: **each tool's properties are handed to the engine in the alphabet's order of their names**, where B handed them in the row's own order. The run was made from commit `efcaf5a` with nothing differing from it, one call at a time, each call in a container of its own with no network. **All 961 rows were sent and judged, and no call was made more than once.** Thirty raw replies were read by hand before any count was looked at.

| | B | B again |
| --- | --- | --- |
| Asked | Needle 3, with the engine's gate as shipped | The same |
| Tasks | The 961 evaluation rows of Mobile Actions | The same 961 |
| A tool's properties | In the row's own order | In the alphabet's order of their names |
| Arm | `rows` | `rows-alphabet` |
| Judge | `mobile-actions/1` | The same |
| Time | 47 minutes and 26 seconds | 41 minutes and 35 seconds |
| **Passed** | **731 of 961, 76.1%** | **793 of 961, 82.5%** |
| Where | `experiments/needles/b-mobile-actions/out` | `experiments/needles/b-mobile-actions-alphabet/out`, and the pair in `experiments/needles/b-compared/out` |

**What it says, in short.**

- **The order of a tool's properties is worth 62 rows of 961, 6.5 points.** The interval is 4.5 to 8.5 points.
- **The cause B's report named is confirmed, and it is smaller than the arithmetic said.** A contact's two names are now right where the row lists `last_name` first: 98 of 104, where B had 2. The arithmetic said 809. The run gives 793.
- **The alphabet's order has a cost of its own.** It puts `email` first for a contact and `to` last for an email. Twenty-three rows that B passed now fail, and twelve of them fail in one of those two.
- **B again is still 3.5 points under the 86.0% that Cactus gives.**

#### What was built for it

An arm of the set, `rows-alphabet`. A plan of calls names the arm, and the rule then sorts each tool's properties by name before the tools are handed to the engine. Nothing else moves: the seven tools stand in the row's order, each tool's list of required properties is as the row has it, the fact of the date is the same, and the rule that compares a reply is the same. The raw replies of this arm carry one line more, each tool's parameters in the order given.

- **959 of the 961 rows changed.** In those rows one tool or more lists its properties in another order than the alphabet's: 2,227 of the 6,727 tools.
- **The comparison was planned before the run.** Plan `b-compared` names one pair, B against B again, with seed 20261206. It was committed with the arm, and the run was made from that commit.
- **Eighteen ways of breaking the arm were tried, and its tests caught all eighteen.**

#### The thirty raw replies, read by hand

`experiments/needles/b-mobile-actions-alphabet/out/replies.md` holds them, drawn by the plan's seed across the rows that expect one call and those that expect several. All thirty were read before the counts were looked at.

- **The reading rule read every one of the thirty as a hand does.** No reply was cut off, none was anything but JSON, and none held a call the rule did not see. None of the thirty held a withheld call.
- **Twenty-eight of the thirty passed and two failed.**
  - `line-09509` calls `show_map(query: "Parque Fundidora in Monterrey, Mexico")`. The row has `"Parque Fundidora"`. The words of the request hold the fuller place. Two other rows of the thirty expect the fuller place, "in Paris" and "in Barcelona", and passed. So the set does not treat a place's city in one way.
  - `line-08939` gives `first_name: "Dr. Lena"` where the row has `"Lena"`.
- **The engine now writes a call's arguments in the alphabet's order.** The rule compares them as a set, so this changes no verdict.
- **The engine's line of reasoning does not always say what the call holds**, as in B. One reply's reasoning names "email" twice beside a right call, with a confidence of 0.1976. The reasoning of `line-09509` names the row's own value, and the call holds another. The rule does not read that line.

**What the reading rule would miss:**

1. **The thirty do not speak to what B again was run for.** They hold two rows with a contact and no withheld call. The counts below are a script's and the rule's, and the hand did not see those rows.
2. **`wrong_argument: text` is one kind for things that are far apart**: a fuller place, a title kept in a name, and B's name in the wrong part.
3. **Text is compared to the letter.**
4. **A pass says the calls are the row's, to the letter. It does not say the row is right.** See the place with its city above.
5. **`none_made` says nothing of what was withheld.**

#### The counts, beside B's

**793 of 961 rows passed, 82.5%.** B passed 731, 76.1%.

| Rows | B passed | B again passed | Of | B again's share |
| --- | --- | --- | --- | --- |
| That expect one call | 508 | 555 | 640 | 86.7% |
| That expect several | 223 | 238 | 321 | 74.1% |
| **All** | **731** | **793** | **961** | **82.5%** |

Nine more rows pass by the looser measure, which forgives case, spaces at the ends and the order of the calls: 802. In B it was six more.

**The failures, by kind:**

| Kind | B | B again |
| --- | --- | --- |
| `wrong_argument` | 199 | 138 |
| `none_made` | 24 | 23 |
| `more_calls` | 4 | 4 |
| `fewer_calls` | 2 | 2 |
| `wrong_tool` | 1 | 1 |
| `wrong_order` | 0 | 0 |
| **All** | **230** | **168** |

Of B again's 23 with no call made, the engine withheld every call it had written in 22, and wrote none in one.

**A wrong argument, by its kind.** A row wrong in two kinds is under both.

| Kind | B | B again | |
| --- | --- | --- | --- |
| text | 175 | 95 | |
| date | 30 | 31 | The day of an event |
| time | 0 | 2 | |
| other | 6 | 17 | An argument the row does not expect. In B again it is mostly an `email` for a contact given without one: see below |

**By tool: the expected calls that were made to the letter.**

| Tool | Of | B | B again | B again's share |
| --- | --- | --- | --- | --- |
| `open_wifi_settings` | 112 | 112 | 111 | 99.1% |
| `turn_on_flashlight` | 89 | 88 | 89 | 100.0% |
| `turn_off_flashlight` | 92 | 90 | 89 | 96.7% |
| `send_email` | 222 | 197 | 194 | 87.4% |
| `create_calendar_event` | 365 | 301 | 298 | 81.6% |
| `show_map` | 201 | 155 | 155 | 77.1% |
| `create_contact` | 202 | 87 | 159 | 78.7% |

**A contact's two names**, by the order in which the row lists them. In B again the engine is handed `first_name` before `last_name` in every row.

| The row lists | Of | Both names right in B | In B again |
| --- | --- | --- | --- |
| `first_name` before `last_name` | 98 | 89 | 95 |
| `last_name` before `first_name` | 104 | 2 | 98 |

**What the arithmetic of B's report said, and what was measured.** B's report said: 78 rows fail in nothing but the two names of a contact whose row lists `last_name` first, and were those to pass, B would stand at 809. **Sixty-six of the 78 pass in B again. Twelve do not**: six are wrong in other text, five hold an argument the row does not expect, and in one no call was made. And 23 rows that B passed now fail. So the measured figure is 793 and not 809.

**The cost of the alphabet's order.** These counts are a script's, from the results and the set's file.

- **`email` now comes first among a contact's properties, and the engine fills it in.** The rows expect 28 contacts with no email. In B again 17 of them were given an `email` that is the contact's whole name. In B it was one. Seven of the 28 are made to the letter, where B made ten.
- **`to` now comes last among an email's properties.** It is wrong in 12 rows of B again. Seven of the 23 rows that B passed and B again fails are wrong in `to` and in nothing else.

**Row for row.**

| | Rows |
| --- | --- |
| Passed in both | 708 |
| Passed only in B again | 85 |
| Passed only in B | 23 |
| Passed in neither | 145 |
| The same calls and the same withheld calls in both | 800 |

- **The 85 that passed only in B again**, by what was wrong in B: both names of a contact in 39, the last name in 29, the email and the last name in three, `send_email.to` in three, no call made in three, and eight more rows of seven other kinds. In 83 of the 85 the order of a tool the row expects had changed.
- **The 23 that passed only in B**, by what is wrong in B again: `send_email.to` in seven, an `email` the row does not expect in five, no call made in three, an event's title in two, and six others one each. In 16 of the 23 the order of a tool the row expects had changed. **In seven it had not.** Each tool those seven rows expect was handed in as B handed it, and what changed is the order of the properties of `create_contact`, `send_email` or `create_calendar_event` elsewhere in the same list. So the order of one tool's properties can move the call of another.

**The comparison named before the run**, of the 961 rows as pairs:

| | |
| --- | --- |
| B again less B | 62 rows, 6.45 points |
| The interval, 10,000 draws of the rows, 2.5% to 97.5% | 4.47 to 8.53 points |
| The exact test on the 108 rows that differ, 85 against 23 | 1.52e-9 |
| Rows with the same verdict | 853 of 961 |

**Other counts.**

- **Of the 22 replies whose calls were all withheld, two are the row's to the letter.** Twenty-one have a confidence below 0.1, and one has 0.9644.
- **Small differences among the 138 wrong arguments**: nine differ from the row in case or spaces alone, 18 in marks and spaces alone, and one in a letter that is not ASCII.
- **The 138 by the call that is wrong**: an event in 44, a map in 34, a contact in 33, an email in 25, and an event and a map in two.

**Confidence.** A passed row has the higher confidence than a failed row in 82.0% of the pairs of one passed and one failed. Over the replies that made a call, in 80.4%. In B the two figures were 85.8% and 84.6%.

| Confidence | Passed | Failed | Share passed |
| --- | --- | --- | --- |
| below 0.1 | 0 | 21 | 0% |
| 0.1 to 0.3 | 16 | 33 | 33% |
| 0.3 to 0.5 | 94 | 48 | 66% |
| 0.5 to 0.7 | 194 | 37 | 84% |
| 0.7 to 0.9 | 322 | 26 | 93% |
| 0.9 and over | 167 | 3 | 98% |

**Time for a call**, in milliseconds, one call at a time in a container of its own.

| | Median | Mean | Nine in ten under | Most |
| --- | --- | --- | --- | --- |
| Reading the tools | 926 | 959 | 1,274 | 1,836 |
| Answering | 882 | 1,140 | 2,123 | 6,967 |
| The engine in all, with loading the weights | 1,869 | 2,117 | 3,262 | 7,975 |
| The call with its container | 2,305 | 2,542 | 3,703 | 8,511 |

#### Limits of B again

- **It is one run of one order.** The alphabet's order is one of the 24 a contact's four properties can have. It was chosen because many harnesses use it by default, and no other order was run. A better one may exist: this one puts `email` first, and that costs.
- **It is not B with `create_contact` put right and nothing else changed.** Every tool whose order was not the alphabet's changed, in 959 of the 961 rows. Seven of the 23 rows lost are rows whose own tools did not change, so one tool's order can move another tool's call.
- **It is not Cactus's measure made again.** Cactus publishes no program for its 86.0%. Whether its harness sorts the properties is still not known. B again is 3.5 points under it.
- **The thirty read by hand hold two contacts.** What is said of names and emails is a script's count over the rule's own records.
- **The interval is of these 961 rows.** It says how far the figure would move with other rows drawn like these. It says nothing of another set.
- **The engine gave the same answer to the same bytes each time it was asked**, so a second run of this arm is expected to give the same 793 and was not made.


### Credit on recorded answers: what was built

Three things, and nothing in the kernel. A real model is in none of them.

**1. A recorded store can be left out of a structure.** A plan of recorded answers names a store for each solver's place. It may now mark a store `"left_out": true`. The store is still named and must be what the plan says. Nothing of it is handed in: the node in its place says of every task that it gave no answer, and counts no token and no call. Its place in the order is kept. The results, the manifest, the node's props and the trail each mark it. A plan that leaves out every store is refused before anything is made.

- **This is how a subset is made.** The lab refuses a selecting gate of any number of solvers but three, and that rule is not changed. The structure of "Qwen3.5 2B and Phi-4-mini" is the structure of all three with SmolLM3-3B's store left out.
- **The order of the answers is that of the three.** A task turns the three solvers by the same amount in every structure, the amount it turned them by in run C, and an absent solver is passed over. So two answers that both structures show stand in the same order in both.

**2. A node that takes the first answer.** `first-answer`, component `FirstAnswer`, version `first-answer/1`, in a structure of kind `first_answer`. It stands where the selecting gate stands. It waits for the same three outcomes, puts the answers in the same order by the same rule, counts two answers of one text as one, and takes the first. It makes no check and asks nothing. Its outcome says `"took": "the_first_shown"` and says nothing of a check. With no answer to take it says so, as the gate does.

**3. `grx-lab credit <plan.json> <out-dir>`**, rule `credit/1`. It reads the results of structures that were run and judged, and works out the four things asked for. It opens no store, runs no container and calls no model. Its plan names the families in the order of the solvers' places, what the taker is called, and for every set of the families that is not empty the results of that set with the taker and with the first answer taken.

It refuses results that do not fit together. Each must be made, of the plan's number of solvers, with the families left out that the plan says and no others. Every structure must be of the same tasks by their digests, handed the same recorded stores in the same way, and judged by the same judge. A task must be finished, and judged on the answer that was taken. No answer of a family left out may have been handed in or taken.

What it works out:

- **Replay without a node.** The passes of each structure, and for each set of families what the taker adds: its passes less the first answer's, with the tasks that only one of the two passes.
- **Shares.** What is lost when a node is left out, and its Shapley value with the working. The Shapley value of a node is what it adds to the passes of the nodes already there, as a mean over every order in which the nodes can join. It is given in two games, described below.
- **Fitted weights.** One weight for a family, by least squares, with what the fit leaves over for each structure and what it says of the structure it was not fitted to.
- **Success and blame**, task by task from the structure of all the families with the taker.
- **The ranks**, each the most first, with nodes that are given the same standing together, and whether one rank is another.
- **Any answer judged one way in one structure and another way in another.** The same answer is judged in several structures, so this says whether the judge repeated itself.

Numbers that are fractions are kept as fractions. A Shapley value is written as `1097/6` beside 182.83, so nothing is rounded before it is added up.

**An interval** is made for what is lost, for each Shapley value and for what the taker adds. Each of those is a sum over the tasks of what one task adds to it. The 331 tasks are drawn again with replacement 10,000 times, the sum is made each time, and the ends are the values 2.5% and 97.5% of the way along. It is the comparison's own function, and each quantity has draws of its own from the plan's seed, 20261206.

**The fourteen plans** are in `experiments/credit`. Each is run C's plan, `c-three-gate-stripped`, word for word but for three things: its name, which stores are left out, and for seven of them the kind of the structure. A test holds that. `gate-qsp` is run C's plan under another name. The plan for credit is `experiments/credit/shares/plan.json`.


### Credit: the fourteen replays

The fourteen structures were run on 6 December 2026, from 15:58:55 to 18:25:12, one after another and one check at a time, from commit `76fce68` with nothing differing from it. **Each took up all 331 tasks and finished them. No model was called**: each manifest holds `runtime: null` for every model, which is what the runner writes when it asked no server anything, and the nodes in the solvers' places made no call. The stores are kept in `~/graphreact-lab/stores/credit-<name>`.

Containers were run: 4,590 for the judge and 1,565 for the gate's checks. The code in them is what the three models wrote on 3 December.

| Run | Began | Ended | The gate's checks | Answers judged |
| --- | --- | --- | --- | --- |
| `gate-qsp` | 15:58:55 | 16:16:27 | 440 | 331 |
| `gate-q` | 16:16:27 | 16:23:39 | 0 | 321 |
| `gate-s` | 16:23:39 | 16:31:20 | 0 | 322 |
| `gate-p` | 16:31:20 | 16:40:52 | 0 | 329 |
| `first-q` | 16:40:52 | 16:47:52 | 0 | 321 |
| `first-s` | 16:47:52 | 16:55:37 | 0 | 322 |
| `first-p` | 16:55:37 | 17:05:01 | 0 | 329 |
| `gate-qs` | 17:05:01 | 17:19:29 | 379 | 330 |
| `gate-qp` | 17:19:29 | 17:37:05 | 381 | 331 |
| `gate-sp` | 17:37:05 | 17:53:28 | 365 | 331 |
| `first-qs` | 17:53:28 | 17:59:47 | 0 | 330 |
| `first-qp` | 17:59:47 | 18:09:18 | 0 | 331 |
| `first-sp` | 18:09:18 | 18:17:17 | 0 | 331 |
| `first-qsp` | 18:17:17 | 18:25:12 | 0 | 331 |

A task with no answer judged is one where no family that was handed in gave a usable answer: ten for Qwen3.5 2B alone, nine for SmolLM3-3B alone, two for Phi-4-mini alone, and one for the first two together.

**What the replays were set against, before any share was worked out.**

- **The structure of all three with the gate is run C, task for task.** `gate-qsp` against run C's record of 4 December: on each of the 331 tasks the same answers in the same order, the same checks with the same verdicts, the same answer taken and the same verdict of the judge. Both pass 228.
- **Each family alone is its solo answers as they were judged again without appended tests.** Every answer and every verdict is the same: 158, 191 and 221. With one family the gate and the first answer are one, task for task, and the gate made no check.
- **A forecast made before the replays held on every line it made.** A script worked out, from run C's record and the three solo judgings, whose answer each structure would take on each task and whether it would pass. It could say this for 4,385 of the 4,634 lines: all of eleven structures, and for the three structures of two families with the gate those tasks on which run C had made every check that was needed. All 4,385 came out as foretold. The other 249 lines needed a check that had never been made.
- **No answer was judged two ways.** The same answer is judged in several structures: 936 different pairs of a task and an answer were judged, in 4,590 judgings, and each pair has one verdict throughout.

### Credit, part 1: replay without a node

**Passes of 331, for each set of the families, with the selecting gate and with the first answer taken in its place.**

| Families handed in | With the selecting gate | With the first answer taken | The gate adds | Interval | Any of them alone |
| --- | --- | --- | --- | --- | --- |
| Qwen3.5 2B | 158, 47.7% | 158, 47.7% | 0 | | 158 |
| SmolLM3-3B | 191, 57.7% | 191, 57.7% | 0 | | 191 |
| Phi-4-mini | 221, 66.8% | 221, 66.8% | 0 | | 221 |
| Qwen3.5 2B, SmolLM3-3B | 198, 59.8% | 177, 53.5% | +21 | +13 to +30 | 215 |
| Qwen3.5 2B, Phi-4-mini | **233, 70.4%** | 203, 61.3% | +30 | +20 to +40 | 248 |
| SmolLM3-3B, Phi-4-mini | 228, 68.9% | 204, 61.6% | +24 | +15 to +34 | 250 |
| All three | 228, 68.9% | 196, 59.2% | +32 | +22 to +43 | 260 |

"Any of them alone" is the count of tasks that one or more of the families passes alone. No way of taking one answer can pass more.

- **Qwen3.5 2B and Phi-4-mini with the gate pass 233, five more than all three.** Adding SmolLM3-3B to those two loses five tasks. See part 2 for the interval on that five, which holds nought.
- **SmolLM3-3B and Phi-4-mini with the gate pass 228, as all three do.** Adding Qwen3.5 2B to those two changes the count by nothing.
- **With the first answer taken, every set of two or three passes fewer than Phi-4-mini alone**: 177, 203, 204 and 196 against 221. The first answer is one family's on one task and another's on the next, so a structure without the gate passes a count that lies between its families' own.
- **Which family is first depends on the order, and with a family left out the two that are left are not first equally often.** The order is that of the three, turned by the task, with the absent family passed over. So the family that stands after the absent one is first on two tasks of three. This follows from point 282, and it was seen only after the runs.

| Families handed in | Shown first, by tasks |
| --- | --- |
| Qwen3.5 2B, SmolLM3-3B | Qwen3.5 2B 209, SmolLM3-3B 121 |
| Qwen3.5 2B, Phi-4-mini | Qwen3.5 2B 105, Phi-4-mini 226 |
| SmolLM3-3B, Phi-4-mini | SmolLM3-3B 218, Phi-4-mini 113 |
| All three | Qwen3.5 2B 103, SmolLM3-3B 118, Phi-4-mini 110 |

- **So "the first answer taken" is one baseline of several, and what the gate adds is measured from it.** A script counted, from the single-family results, what the first answer would pass were one family always first. Nothing was run for it. The pair of Qwen3.5 2B and Phi-4-mini would pass 161 with Qwen3.5 2B always first and 223 with Phi-4-mini always first, where the order as run gives 203. The other pairs: 159 to 191, as run 177, and 196 to 222, as run 204. All three: 160 to 223, as run 196. **Against Phi-4-mini alone, 221, all three with the gate add seven tasks, and the best pair adds twelve.**
- **The gate lost no task.** In each of the four structures with a choice, every task that passes with the first answer passes with the gate too. What the gate adds is all gain: 21, 30, 24 and 32 tasks.
- **With one family the gate adds nothing**, since it checks only where it has a choice.

**What the gate's check is worth, in the four structures where it made one.**

| Families handed in | Tasks with one answer, no check | It passed the answer it took | Of those, the judge passes | It passed none, and took the first | Of those, the judge passes |
| --- | --- | --- | --- | --- | --- |
| Qwen3.5 2B, SmolLM3-3B | 27 | 258 | 186 | 45 | 2 |
| Qwen3.5 2B, Phi-4-mini | 21 | 275 | 219 | 35 | 2 |
| SmolLM3-3B, Phi-4-mini | 32 | 266 | 201 | 33 | 2 |
| All three | 5 | 294 | 221 | 32 | 2 |

**About a quarter of the answers the gate passes fail the judge**: 73 of 294 with all three. Where it passes none, the first answer is nearly always wrong.

### Credit, part 2: shares

**The game of the three families, with the gate in every structure.** This is what part 2 asks for.

| Family | All three | Without it | Lost when it is left out | Interval | Shapley value | Exactly | Interval |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Qwen3.5 2B | 228 | 228 | 0 | −7 to +7 | 55.83 | 335/6 | 47.17 to 64.33 |
| SmolLM3-3B | 228 | 233 | **−5** | −14 to +4 | 69.83 | 419/6 | 60.00 to 79.67 |
| Phi-4-mini | 228 | 198 | **+30** | +18 to +42 | 102.33 | 307/3 | 90.83 to 113.83 |

The three values add up to 228, which is what all three pass.

- **Only Phi-4-mini is told from nought by what is lost.** Leaving it out loses 30 tasks, and the interval is 18 to 42. For Qwen3.5 2B the count is nought and for SmolLM3-3B it is five the other way, and both intervals hold nought.
- **The tasks behind each count are those on which the three took that family's answer.**

| Left out | Tasks that pass only with all three | Tasks that pass only without it | Lost |
| --- | --- | --- | --- |
| Qwen3.5 2B | 6 | 6 | 0 |
| SmolLM3-3B | 9 | 14 | −5 |
| Phi-4-mini | 36 | 6 | +30 |

  On 14 tasks the three took SmolLM3-3B's answer, which was wrong and had passed the gate's check, where the other two without it pass. On nine its answer was right where the other two without it fail.
- **The two measures order Qwen3.5 2B and SmolLM3-3B the other way round.** By what is lost: Phi-4-mini, Qwen3.5 2B, SmolLM3-3B. By the Shapley value: Phi-4-mini, SmolLM3-3B, Qwen3.5 2B. The Shapley value gives SmolLM3-3B what it passes alone and what it adds to Qwen3.5 2B. What is lost looks only at the last place, where Phi-4-mini is already there.

**The working.** A family's Shapley value is what it adds to the passes of the families already there, as a mean over the six orders in which three can join. Joining nobody, or joining both others, each happens in two of the six orders: weight 1/3. Joining one given other happens in one: weight 1/6.

Qwen3.5 2B:

| It joins | Passes before | Passes after | It adds | Weight | Weighted |
| --- | --- | --- | --- | --- | --- |
| nobody | 0 | 158 | +158 | 1/3 | 158/3 |
| SmolLM3-3B | 191 | 198 | +7 | 1/6 | 7/6 |
| Phi-4-mini | 221 | 233 | +12 | 1/6 | 2 |
| SmolLM3-3B, Phi-4-mini | 228 | 228 | 0 | 1/3 | 0 |
| **Sum** | | | | | **335/6 = 55.83** |

SmolLM3-3B:

| It joins | Passes before | Passes after | It adds | Weight | Weighted |
| --- | --- | --- | --- | --- | --- |
| nobody | 0 | 191 | +191 | 1/3 | 191/3 |
| Qwen3.5 2B | 158 | 198 | +40 | 1/6 | 20/3 |
| Phi-4-mini | 221 | 228 | +7 | 1/6 | 7/6 |
| Qwen3.5 2B, Phi-4-mini | 233 | 228 | −5 | 1/3 | −5/3 |
| **Sum** | | | | | **419/6 = 69.83** |

Phi-4-mini:

| It joins | Passes before | Passes after | It adds | Weight | Weighted |
| --- | --- | --- | --- | --- | --- |
| nobody | 0 | 221 | +221 | 1/3 | 221/3 |
| Qwen3.5 2B | 158 | 233 | +75 | 1/6 | 25/2 |
| SmolLM3-3B | 191 | 228 | +37 | 1/6 | 37/6 |
| Qwen3.5 2B, SmolLM3-3B | 198 | 228 | +30 | 1/3 | 10 |
| **Sum** | | | | | **307/3 = 102.33** |

**Most of each value is what the family passes alone.** A set of no family passes nothing, so the first step of each working gives a family a third of what it passes alone: 52.7, 63.7 and 73.7. What a family adds to the others is the rest: 3.2, 6.2 and 28.7.

**The game of all four nodes**, with the gate as a player. A set without the gate takes the first answer, and the gate with no family passes nothing. It is given beside the first because the gate is one of the four nodes named.

| Node | All four | Without it | Lost when it is left out | Interval | Shapley value | Exactly | Interval |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Qwen3.5 2B | 228 | 228 | 0 | −7 to +7 | 50.92 | 611/12 | 42.08 to 59.83 |
| SmolLM3-3B | 228 | 233 | −5 | −14 to +4 | 65.92 | 791/12 | 56.08 to 75.67 |
| Phi-4-mini | 228 | 198 | +30 | +18 to +43 | 96.92 | 1163/12 | 86.17 to 108.00 |
| The selecting gate | 228 | 196 | **+32** | +22 to +43 | **14.25** | 57/4 | 10.33 to 18.50 |

The four values add up to 228. Each interval has draws of its own, so the one quantity "lost without Phi-4-mini" has 42 at its upper end in the first table and 43 here.

- **The gate is worth 32 by one measure and 14.25 by the other.** Left out of the full structure it loses 32 tasks. Its Shapley value is 14.25, because in half of the orders' weight it joins nobody or one family, where it has no choice to make and adds nothing.
- **A family's value is four to five and a half lower here than in the first game**, and the gate's 14.25 is what they give up. In this game a family that joins others without the gate can lower the count: the first answer taken from two is worse than Phi-4-mini's alone.

The working for the gate. With four players, joining nobody or all three others has weight 1/4, and each other set 1/12.

| It joins | Passes before | Passes after | It adds | Weight | Weighted |
| --- | --- | --- | --- | --- | --- |
| nobody | 0 | 0 | 0 | 1/4 | 0 |
| Qwen3.5 2B | 158 | 158 | 0 | 1/12 | 0 |
| SmolLM3-3B | 191 | 191 | 0 | 1/12 | 0 |
| Phi-4-mini | 221 | 221 | 0 | 1/12 | 0 |
| Qwen3.5 2B, SmolLM3-3B | 177 | 198 | +21 | 1/12 | 7/4 |
| Qwen3.5 2B, Phi-4-mini | 203 | 233 | +30 | 1/12 | 5/2 |
| SmolLM3-3B, Phi-4-mini | 204 | 228 | +24 | 1/12 | 2 |
| All three | 196 | 228 | +32 | 1/4 | 8 |
| **Sum** | | | | | **57/4 = 14.25** |

The working for the three families in this game, each over the eight sets it can join:

| It joins | Qwen3.5 2B adds | SmolLM3-3B adds | Phi-4-mini adds | Weight |
| --- | --- | --- | --- | --- |
| nobody | 0 → 158, +158 | 0 → 191, +191 | 0 → 221, +221 | 1/4 |
| one other family, the first | 191 → 177, −14 | 158 → 177, +19 | 158 → 203, +45 | 1/12 |
| one other family, the second | 221 → 203, −18 | 221 → 204, −17 | 191 → 204, +13 | 1/12 |
| the gate | 0 → 158, +158 | 0 → 191, +191 | 0 → 221, +221 | 1/12 |
| both other families | 204 → 196, −8 | 203 → 196, −7 | 177 → 196, +19 | 1/12 |
| the first other family and the gate | 191 → 198, +7 | 158 → 198, +40 | 158 → 233, +75 | 1/12 |
| the second other family and the gate | 221 → 233, +12 | 221 → 228, +7 | 191 → 228, +37 | 1/12 |
| both other families and the gate | 228 → 228, 0 | 233 → 228, −5 | 198 → 228, +30 | 1/4 |
| **Sum** | **611/12 = 50.92** | **791/12 = 65.92** | **1163/12 = 96.92** | |

"The first" and "the second" other family are in the order Qwen3.5 2B, SmolLM3-3B, Phi-4-mini. `credit.json` holds each step by name.

### Credit, part 3: fitted weights

**One weight for a family, fitted by least squares to the passes of the six structures of one and two families with the gate.** A structure's passes are taken to be the sum of the weights of its families, with no constant.

| Family | Weight | Exactly |
| --- | --- | --- |
| Qwen3.5 2B | 105.7 | 1057/10 |
| SmolLM3-3B | 119.7 | 1197/10 |
| Phi-4-mini | 152.2 | 761/5 |

| Structure | Passed | The weights say | Left over |
| --- | --- | --- | --- |
| Qwen3.5 2B | 158 | 105.7 | +52.3 |
| SmolLM3-3B | 191 | 119.7 | +71.3 |
| Phi-4-mini | 221 | 152.2 | +68.8 |
| Qwen3.5 2B, SmolLM3-3B | 198 | 225.4 | −27.4 |
| Qwen3.5 2B, Phi-4-mini | 233 | 257.9 | −24.9 |
| SmolLM3-3B, Phi-4-mini | 228 | 271.9 | −43.9 |

- **The weights say all three pass 377.6. They pass 228.** The prediction is over by 149.6, and it is more than the 331 tasks there are.
- **The fit is poor on the six it was fitted to as well.** It is under each single family by 52 to 71 and over each pair by 25 to 44. A sum of weights cannot hold that two families pass many of the same tasks: 117 tasks are passed by all three alone, and 260 by one or more.
- **The weights rank the families as the Shapley values do, and not as what is lost does.** By weight: Phi-4-mini, SmolLM3-3B, Qwen3.5 2B. That is the Shapley order. What is lost puts Qwen3.5 2B above SmolLM3-3B.

### Credit, part 4: success and blame

**Read task by task from the structure of all three with the gate**, `gate-qsp`, and from the three structures of one family for who passes alone.

| | Tasks |
| --- | --- |
| Passed | 228 |
| Failed, where one family or more passes alone | 32 |
| Failed, where no family passes alone | 71 |
| No answer to take | 0 |

| Node | Success | Blame | Answers taken | Taken, and failed where no family passes alone |
| --- | --- | --- | --- | --- |
| Qwen3.5 2B | 58 | 9 | 89 | 22 |
| SmolLM3-3B | 81 | 15 | 116 | 20 |
| Phi-4-mini | 89 | 8 | 126 | 29 |
| The selecting gate | 221 | 32 | | |

- **For each passed task, whose answer was taken**: Qwen3.5 2B's in 58, SmolLM3-3B's in 81 and Phi-4-mini's in 89. `credit.json` names the family for each task.
- **For each of the 32 failed tasks where a family had a passing answer**: the failing answer taken was Qwen3.5 2B's in nine, SmolLM3-3B's in 15 and Phi-4-mini's in eight. **In all 32 the gate had checked that answer and passed it.** In none had it passed nothing, and in none had it made no check. The 32 are listed below.
- **In 20 tasks the answer taken was also another family's, letter for letter.** The family shown first has the success or the blame: five times Qwen3.5 2B, eight times SmolLM3-3B and seven times Phi-4-mini.
- **A family's blame as a share of its answers taken**: Qwen3.5 2B 9 of 89, 10.1%. SmolLM3-3B 15 of 116, 12.9%. Phi-4-mini 8 of 126, 6.3%.

**The gate, by what it did on each of the 331 tasks:**

| What the gate did | The task passed | Failed, where a family passes alone | Failed, where none does |
| --- | --- | --- | --- |
| Checked the answer it took, and passed it | 221, its success | 32, its blame | 41 |
| Passed none, and took the first | 2 | 0 | 30 |
| Had one answer, and made no check | 5 | 0 | 0 |

**The two rankings differ.**

| | First | Second | Third | Fourth |
| --- | --- | --- | --- | --- |
| By success | The selecting gate, 221 | Phi-4-mini, 89 | SmolLM3-3B, 81 | Qwen3.5 2B, 58 |
| By blame | The selecting gate, 32 | SmolLM3-3B, 15 | Qwen3.5 2B, 9 | Phi-4-mini, 8 |

The gate is first in both, since it stands on every task. Among the families the order by success is Phi-4-mini, SmolLM3-3B, Qwen3.5 2B, and by blame it is SmolLM3-3B, Qwen3.5 2B, Phi-4-mini. Phi-4-mini has the most success and the least blame. SmolLM3-3B is second by success and has the most blame.

**The 32 tasks that failed where a family passes alone.** In each the gate had checked the answer it took and passed it.

| Task | Whose failing answer was taken | Who passes alone |
| --- | --- | --- |
| `humaneval-plus/012` | Phi-4-mini | Qwen3.5 2B, SmolLM3-3B |
| `humaneval-plus/040` | SmolLM3-3B | Phi-4-mini |
| `humaneval-plus/048` | SmolLM3-3B | Qwen3.5 2B |
| `humaneval-plus/049` | Phi-4-mini | Qwen3.5 2B |
| `humaneval-plus/055` | Phi-4-mini | Qwen3.5 2B |
| `humaneval-plus/070` | SmolLM3-3B | Phi-4-mini |
| `humaneval-plus/077` | Qwen3.5 2B | SmolLM3-3B |
| `humaneval-plus/087` | Qwen3.5 2B | Phi-4-mini |
| `humaneval-plus/100` | SmolLM3-3B | Phi-4-mini |
| `humaneval-plus/102` | SmolLM3-3B | Qwen3.5 2B |
| `humaneval-plus/103` | Qwen3.5 2B | Phi-4-mini |
| `humaneval-plus/110` | SmolLM3-3B | Qwen3.5 2B, Phi-4-mini |
| `humaneval-plus/124` | SmolLM3-3B | Phi-4-mini |
| `humaneval-plus/138` | Phi-4-mini | Qwen3.5 2B, SmolLM3-3B |
| `humaneval-plus/141` | SmolLM3-3B | Phi-4-mini |
| `humaneval-plus/146` | SmolLM3-3B | Qwen3.5 2B, Phi-4-mini |
| `humaneval-plus/147` | Qwen3.5 2B | SmolLM3-3B, Phi-4-mini |
| `humaneval-plus/148` | SmolLM3-3B | Phi-4-mini |
| `humaneval-plus/155` | SmolLM3-3B | Phi-4-mini |
| `humaneval-plus/159` | Qwen3.5 2B | Phi-4-mini |
| `mbpp-plus/0089` | SmolLM3-3B | Phi-4-mini |
| `mbpp-plus/0127` | Qwen3.5 2B | SmolLM3-3B, Phi-4-mini |
| `mbpp-plus/0145` | Phi-4-mini | SmolLM3-3B |
| `mbpp-plus/0262` | Qwen3.5 2B | SmolLM3-3B, Phi-4-mini |
| `mbpp-plus/0272` | Phi-4-mini | SmolLM3-3B |
| `mbpp-plus/0301` | SmolLM3-3B | Phi-4-mini |
| `mbpp-plus/0413` | Qwen3.5 2B | Phi-4-mini |
| `mbpp-plus/0463` | SmolLM3-3B | Phi-4-mini |
| `mbpp-plus/0563` | SmolLM3-3B | Phi-4-mini |
| `mbpp-plus/0751` | Qwen3.5 2B | SmolLM3-3B, Phi-4-mini |
| `mbpp-plus/0778` | Phi-4-mini | Qwen3.5 2B |
| `mbpp-plus/0800` | Phi-4-mini | Qwen3.5 2B, SmolLM3-3B |

Phi-4-mini passes alone on 21 of the 32, Qwen3.5 2B on ten and SmolLM3-3B on ten. On nine of them two families pass alone.

### Credit: what the four parts say together

| Measure | Qwen3.5 2B | SmolLM3-3B | Phi-4-mini | The selecting gate |
| --- | --- | --- | --- | --- |
| Passes alone | 158 | 191 | 221 | |
| Lost when it is left out | 0 | −5 | +30 | +32 |
| Shapley value, the three families | 55.83 | 69.83 | 102.33 | |
| Shapley value, all four nodes | 50.92 | 65.92 | 96.92 | 14.25 |
| Fitted weight | 105.7 | 119.7 | 152.2 | |
| Success | 58 | 81 | 89 | 221 |
| Blame | 9 | 15 | 8 | 32 |

- **Phi-4-mini is first among the families by every measure**, and it is the one family that what is lost tells from nought.
- **Qwen3.5 2B and SmolLM3-3B change places with the measure.** The Shapley value, the fitted weight and success put SmolLM3-3B second. What is lost puts it last, below nought, and blame gives it the most. Each of those is true of these answers: SmolLM3-3B passes more alone, and where it stands beside Phi-4-mini its wrong answers that pass the gate's check cost more than its right answers bring.
- **The best structure of the seven is not the one with every family.** Qwen3.5 2B and Phi-4-mini with the gate pass 233. The five tasks between that and 228 are not told from nought.
- **The gate's four numbers are four different things.** 32 is what the structure loses without it. 14.25 is its share when it is one player of four. 221 is how often the answer it passed was right, which would be high for a gate that passed everything. 32 is how often it passed a wrong answer while a right one was at hand.
- **The fitted weights are no use as a forecast**, and their order of the families is the order of the solo counts.
- **Success counts do not say what a node adds.** Qwen3.5 2B has 58 successes and the structure passes the same 228 without it.


### Points settled for B again and for credit: none is decided

Points 231 to 273 are accepted. These are new, each settled the narrowest way.

*The two messages.*

274. **The two messages were taken to stand together.** "No model calls" is read as governing the credit work. The word for point 269 came with it, and is one run of 961 calls of Needle 3. It was made. If "No model calls" was meant to take that word back, the run should not have been made. It changed nothing of the credit work, and its outputs can be dropped.
275. **The closed coding experiments are taken up again for replay only.** No model writes a new answer, and nothing of the coding line is otherwise reopened.

*B again.*

276. **The second way is an arm of the same set, `rows-alphabet`.** The rule's label is still `mobile-actions/1`: the rule that compares a reply is unchanged, and what changed is what the engine is handed. The seven tools stand in the row's order, each tool's list of required properties is as the row has it, and the fact of the date is the same.
277. **"Alphabet order" is the order of the bytes of the names.** The set's ten property names are lower-case letters and underscores, so the two orders are one.
278. **B again is not B with `create_contact` put right and nothing else changed.** In 959 of the 961 rows one tool or more lists its properties in another order than the alphabet's: 2,227 of the 6,727 tools. Every one of them changed.
279. **The raw replies of the new arm carry one line more**, each tool's parameters in the order given, so that a reader sees what the engine was handed. B's file of raw replies is as it was.
280. **B again was run from a copy of the lab's program built at `efcaf5a`**, and its comparison with B was planned and committed before it: plan `b-compared`, with one named pair and seed 20261206.

*Credit: what is replayed.*

281. **"Run C's recorded stripped answers" is read as what plan `c-three-gate-stripped` hands in**: the three models' solo answers of 3 December, each put through rule `appended/1`. The three families are Qwen3.5 2B, SmolLM3-3B and Phi-4-mini, in that order of places.
282. **A subset is made by leaving a family out of the structure of three**, and not by building a structure of two. The order of the answers stays that of the three. A structure of two would turn its solvers by another amount, and the order would change for a reason that is not the missing family. **This has an effect that was seen only after the runs**: with one family left out, the two that are left are not shown first equally often. The family that stands after the absent one is first on two tasks of three. So with two families the first answer leans to one of them, and the gate checks that one's answer first. See part 1.
283. **A node whose store is left out says that it gave no answer, and counts nothing.** The tokens its family wrote are not counted in that structure.
284. **With one family the selecting gate makes no check.** It checks only where it has two texts or more to choose between, as in run C. So the gate on one family and the first answer of one family are the same thing. Both were run for each family all the same.
285. **"The first answer taken in its place" is a node of its own, in a structure of its own kind.** It is not the selecting gate with a setting.
286. **Each of the fourteen structures was run through the runner and judged in a run of its own.** Nothing was read off the verdicts already recorded. The structure of all three with the gate was run again though run C has it, and is set against run C's record.
287. **"No model calls" was kept as: no model server is asked anything.** The gate's checks and the judge run in containers, as in run C. Those run code that models wrote on 3 December.
288. **One check at a time**, as in run C, with nothing else at work on the machine.

*Credit: how it is worked out.*

289. **"What is lost when it is left out" is the passes of all three with the gate, less the passes of the other two with the gate.**
290. **The Shapley value is given in two games.** In the first the players are the three families, and the gate is in every structure. In the second the gate is a fourth player, and a set without it takes the first answer. Part 2 asks for a value "for each family", which the first game gives. The second gives the gate a share of its own.
291. **A set of no family passes nothing**, with the gate or without it.
292. **The interval is the comparison's**: 10,000 draws of the 331 tasks, the ends at 2.5% and 97.5%, seed 20261206, and draws of its own for each quantity.
293. **The weights are fitted by least squares to the passes of the six structures with the gate, with no constant and no bound.** A structure's passes are taken to be the sum of its families' weights. Other fits were not made: with a constant, to shares in place of counts, on another scale, or to the structures with the first answer taken.
294. **"Rank the families as part 2 does" is set against both ranks of part 2**: by what is lost, and by the Shapley value.
295. **A pass is the success of the family whose answer was taken.** Where two families gave the same text, the gate records it as the answer of the one shown first, and that one has the success. The other is listed beside it.
296. **"Some family had a passing answer" is read from the three structures of one family.** A task is blamed where the structure of all three fails it and one family or more passes it alone.
297. **The gate's blame is a blamed task on which it had checked the answer it took and passed it.** Its success is a passed task on which it had. A task it took with no check, or took after passing none, is counted aside under what it did.
298. **A task that fails where no family passes alone is blamed on nobody.**
299. **The two rankings of part 4 are of all four nodes**, each the most first. Nodes with the same count stand together in a rank, and two ranks are the same only where every place is.

*Credit: what else was settled while building.*

300. **The node that takes the first answer sees the answers as the gate sees them**: in the gate's order, with two answers of one text counted as one. So "of how many" means the same in both kinds of structure.
301. **A store that is left out is still named in the plan and still held to it.** The runner reads it and checks it as it does a store that is handed in, and hands in nothing of it.
302. **Credit is a command of its own with a file of its own**, `grx-lab credit` and `credit.json`, under rule `credit/1`. It is not a part of the comparison.
303. **The command takes two to six families.** Three were asked for. Six is where the sets to be run reach 126, and nothing past three was tried on real results.
304. **What the first answer would pass under another order was counted by a script and not run.** It reads the single-family results, where every answer's verdict is on record. No such count was made for the gate, since the gate's check has not been made of every answer.

### The tests for B again and for credit, and what breaking them found

**416 tests pass, and three are left out as before, with clippy and `fmt` clean.**

What is new, by where it stands:

- **`tests/needle_plans.rs`.** B again was run as its plan says, by its own manifest: the one commit with nothing differing, every row finished, no call made twice, 793 passed. The comparison is of all 961 rows, marks its one pair as named before the run, and each arm's count is its run's.
- **`src/selecting.rs` and `src/structures.rs`.** The node that takes the first answer takes it with no check and says so. A node says in its props that its store is left out, and says nothing where it is not. A structure of kind `first_answer` is the selecting gate's with another node in the gate's place.
- **`tests/structures.rs`**, against real containers and no model. A family left out keeps its place and hands in nothing: the order of the answers is that of the three, the manifest, the results, the trail and the tallies mark it, and no token or call is counted for it. A first answer is taken unchecked. A plan that leaves out every store is refused.
- **`tests/credit.rs`**: nine tests on a world made by hand, of three families and six tasks. The figures of the first seven were worked out twice, once in the test and once by a script apart from it. Each structure is counted. What is lost and the Shapley values come out with their working, in both games. The weights are fitted and set against the whole. Success and blame are read task by task. An answer judged two ways is listed. Results that are not what the plan says are refused, each for its reason. A task with no answer to take is counted aside. Each interval is drawn under a name of its own.
- **`tests/credit_plans.rs`.** Each of the fourteen plans is run C's but for three things. The plan for credit names each of the fourteen once. Five more hold what the replays and the credit left, and stand where a test held that nothing had been run: the fourteen were made as their plans say and asked no model, all three made again is run C's task for task, one family alone is the same with either taker, the credit that was written is what the fourteen results give when it is worked out again, and the figures of this record are the file's.

**What was broken, one thing at a time, and what that found.** Each file was put back after its break, and its digest at the end is the one it had at the start.

| What | Broken | Failed a test at once | What the others found |
| --- | --- | --- | --- |
| The arm `rows-alphabet` | 18 | 18 | |
| A store left out, and the node that takes the first answer | 20 | 17 | One check was made twice. Two breaks did not build |
| `grx-lab credit` | 67 | 64 | Three of the first 66 failed nothing: three things had no test that could fail. The 67th was made after the new tests |
| What the replays and the credit left, and the fifteen plans | 81 | 81 | |
| **All** | **186** | **180** | |

- **A check made twice.** The arm that builds a first-answer structure refused any number of solvers but three, and then called the part that builds the fan, which refuses the same. With the first check broken, nothing failed. The first check was taken out, and the break was made again on the second, where it failed the test.
- **Two breaks that did not build**, which is no catch. Each took a word out of a list whose length is fixed. Each was made again with another word in its place, and failed the test.
- **Two intervals that a wrong name could not move.** Each interval's draws are made from the plan's seed and a name of its own. With the name of "what the taker adds" or of "what is lost" changed, every test still passed. The test's world has six tasks that add nought or one, so 200 draws under another name gave the same two ends. A new test draws the tasks once under each of twelve seeds, where an interval is one draw's sum. Both breaks fail it, and so does a third that was added: both games drawn under one game's name.
- **No test had a task that nobody answered.** The count of such tasks could be dropped and nothing failed. A test now makes one.

### Limits of B again and of credit

They are at the end of this file, under "Limits": the block "B again, and credit on recorded answers".

## After the report on credit: the rulings on points 274 to 304, credit under every order, and a team of Needles designed

On 6 December 2026, after the report on B again and on credit, Bukola sent one message:

> Points 274 to 304: accepted. Point 274: both messages were meant to stand.
> The Mobile Actions line is closed.
>
> Point 282, with no runs: from the recorded checks and verdicts, work out
> "first answer taken" and the gate's result under every order of the
> families, and take the mean. Give the gate's figures again on that
> baseline. Hold it by a test.
>
> Also with no runs:
> 1. An interval on the difference between Qwen3.5 2B's and SmolLM3-3B's
>    Shapley values.
> 2. A second fit beside least squares: each family has one weight between
>    0 and 1, and a structure's predicted pass share is 1 minus the product
>    of (1 minus weight) over its families. Fit on the same six, predict
>    all three, and compare with 228.
>
> Then design, and stop for a ruling before any model call:
> 3. A Needle team for credit: a router Needle with one tool per domain and
>    one for "no domain serves this", then that domain's Needle with its
>    ten tools. Show me the router's tools as written. Structures to
>    compare: one Needle with all 60 (recorded), the real router, a perfect
>    router, a random router. Reuse recorded domain-10 replies wherever the
>    router is right. Say what stands in each node's place when it is left
>    out.
> 4. For that team: how blame is read from the log (router wrong, or
>    specialist wrong with the right list), and how the router's output is
>    scored on its own.

**No model was asked anything for this section, and no container was started to make a figure of it.** Everything in it is worked out from files that earlier runs left. The lab's own tests were run, and those of the judge and of the structures start containers, as they always have. They make no figure. The team of Needles is a design: nothing of it is built, and nothing of it is run.

### What each ruling changed

| Ruling | What it changed |
| --- | --- |
| Points 274 to 304 accepted | Nothing in the code. They are no longer waited on |
| Point 274: both messages were meant to stand | Nothing. B again stands as a run that was asked for, and its outputs are kept |
| The Mobile Actions line is closed | Nothing in the code. No further run on Mobile Actions is planned or proposed. B, B again and their comparison stay as records, and the rows stay where they were fetched to |
| Point 282, with no runs | `grx-lab credit` now replays every structure under every order of its families, from the checks and the verdicts on record, and gives the gate's figures on the mean of the orders. A test holds the figures. See "Point 282" below |
| 1. An interval on the difference between two families' Shapley values | The same command gives it, for each two of the families, in both games. See "The difference between two families" below |
| 2. A second fit | The same command makes it beside the first. See "The second fit" below |
| 3 and 4. Design, and stop before any model call | The design is in "A team of Needles for credit: the design" below. Nothing of it is built. Its points for a ruling are 323 to 346 |

### Credit under every order: what was built

`grx-lab credit` works by rule `credit/2` now. The command and its plan are the same. Everything `credit/1` wrote, it writes as before, and a test holds that to the first file. Three things are new.

- **Each structure replayed under every order of its families.** The lab reads the fourteen replays and works out, with nothing run, what each structure would pass had its families stood in another order. How it does that is below.
- **The difference between two families' Shapley values**, with an interval of its own, for each two of the families and in both games.
- **A second fit** beside the first.

**The second plan.** `experiments/credit/shares-2/plan.json` is the first plan word for word, with one thing more: three other stores to read checks from. It keeps the first plan's name, so every interval the first file gave is drawn again from the same draws and comes out the same. The first file, `experiments/credit/shares/out/credit.json`, is as it was. The second, `experiments/credit/shares-2/out/credit.json`, was made in 0.9 seconds by a copy of the lab's program built at `7e80747`.

**How a structure is replayed under another order.** A selecting gate does three things with a task. It puts the answers in an order. It checks them one by one in a container and stops at the first that passes its check. It takes that one, or the first of all where none passes. So to know what the gate takes under another order, two things are needed for each answer: whether the gate's check passes it, and whether the judge passes it.

1. **The judge's verdict of every answer is on record.** The three structures of one family hold it: with one family the gate takes that family's answer and the judge judges it.
2. **The gate's check is on record for most answers, and not for all.** The gate stops at the first pass, so the fourteen replays hold a check for 721 of the 936 answers. An answer here is a task and a text: where two families gave one text for a task, it is one answer.
3. **The gates of 3 December supply 186 more.** In run B each family had a gate of its own, added to its solo store: plans `b-gate-qwen` and `b-gate`. Such a gate checked its own family's draft. Where taking out the appended tests left a draft as it was, that check is of the same text. The plan names the three stores, and the lab reads their checks. It takes a check from another store only where the manifests say it is the same check: the same script by its digest, the same image by its digest, and the same limits. It is, for all three.
4. **Where both hold a check, they agree.** 561 answers were checked in the fourteen replays and in a gate of 3 December too. All 561 came out alike. No answer was checked two ways.
5. **29 answers were never checked.** 26 are Phi-4-mini's and three are Qwen3.5 2B's. Each is a text that taking out the appended tests changed, so the gate of 3 December was shown another text. No record says what the gate's check makes of them. **They were not checked now, since that is a run.** For them the lab tries both ways, and gives every number at its two ends: the lowest it can be and the highest, whatever those 29 checks would say. On 20 of the 29 tasks the missing check changes nothing in any order. On nine it can.

**Before any other order is trusted, the order that was run is replayed.** The lab replays each of the fourteen structures by the rule, in the order it was run in, and sets the result against the record line by line: the answers shown and their order, the checks made and no others, whether the answer taken passed its check, and the answer taken. If one line differs, the command refuses and writes nothing. All 4,634 lines come out as recorded: fourteen structures of 331 tasks.

**Every order, and the mean.** A pair of families has two orders, and the three have six. For each order the lab works out what the first answer passes and what the gate passes. A structure's worth is the mean over its orders. The shares of part 2 are then worked out again on those means, in both games, with the working written out.

**The two ends, and their intervals.** A number that turns on an unrecorded check is given as `lowest` and `highest`. The lowest is each task's lowest, added up, since one task's check does not bear on another's. Each end has its own interval, from the same 10,000 draws of the 331 tasks. So two intervals stand beside such a number, and where the records fix the number the two are one.

**A second working, outside the lab.** A script in Python with exact fractions, `~/graphreact-lab/read/credit/orders.py`, reads the same files and works every new figure out again by its own code. It agrees with the lab's file on every exact figure. It is held by no test.

### Point 282: the first answer and the gate under every order

Point 282 said that leaving a family out of the structure of three tilts the order: of the two that are left, the one that stands after the absent one is shown first on two tasks of three. So the fourteen structures were not run under a fair order, and the gate's figures were measured from a baseline that leaned. This part takes the lean out. Each structure is worth the mean of what it passes over every order its families can stand in. All figures are passes of 331 tasks.

**The checks the replay rests on.**

| | Answers |
| --- | --- |
| Answers handed in by the three families, a task's text counted once | 936 |
| Checked in the fourteen replays | 721 |
| Of those, checked in a gate of 3 December too, and alike | 561 |
| Checked only in a gate of 3 December | 186 |
| Checked two ways | 0 |
| Never checked: tried both ways | 29 |

The gates of 3 December gave 299 checks of Qwen3.5 2B's answers, 319 of SmolLM3-3B's and 166 of Phi-4-mini's that are of a text handed in here.

**Each structure: as it was run, and the mean of its orders.**

| Families | As it was run: first answer, gate | Mean of the orders: first answer | Mean of the orders: gate | What the gate adds to the mean | Interval at each end | Tasks the records do not fix |
| --- | --- | --- | --- | --- | --- | --- |
| Qwen3.5 2B | 158, 158 | 158 | 158 | 0 | | 0 |
| SmolLM3-3B | 191, 191 | 191 | 191 | 0 | | 0 |
| Phi-4-mini | 221, 221 | 221 | 221 | 0 | | 0 |
| Qwen3.5 2B, SmolLM3-3B | 177, 198 | 175 | 198.5 to 199.5 | 23.5 to 24.5 | 17.5 to 29.5; 18.5 to 31.0 | 2 |
| Qwen3.5 2B, Phi-4-mini | 203, 233 | 192 | 223.5 to 227.5 | 31.5 to 35.5 | 24.0 to 39.0; 28.5 to 43.0 | 8 |
| SmolLM3-3B, Phi-4-mini | 204, 228 | 209 | 227.5 to 229.5 | 18.5 to 20.5 | 12.5 to 24.5; 14.5 to 26.5 | 4 |
| All three | 196, 228 | 577/3 = 192.33 | 1351/6 = 225.17 to 227.5 | 197/6 = 32.83 to 211/6 = 35.17 | 26.0 to 40.0; 28.5 to 42.5 | 9 |

Where a figure is "x to y", x is what it is if every unrecorded check falls the worst way for it, and y the best way. The first interval is of x and the second of y.

**Each order by itself.** The first family named is shown first.

| Order | First answer | Gate |
| --- | --- | --- |
| Qwen3.5 2B, then SmolLM3-3B | 159 | 194 to 196 |
| SmolLM3-3B, then Qwen3.5 2B | 191 | 203 |
| Qwen3.5 2B, then Phi-4-mini | 161 | 215 to 217 |
| Phi-4-mini, then Qwen3.5 2B | 223 | 232 to 238 |
| SmolLM3-3B, then Phi-4-mini | 196 | 220 |
| Phi-4-mini, then SmolLM3-3B | 222 | 235 to 239 |
| Qwen3.5 2B, SmolLM3-3B, Phi-4-mini | 160 | 212 to 214 |
| Qwen3.5 2B, Phi-4-mini, SmolLM3-3B | 161 | 220 to 222 |
| SmolLM3-3B, Qwen3.5 2B, Phi-4-mini | 192 | 221 |
| SmolLM3-3B, Phi-4-mini, Qwen3.5 2B | 196 | 223 |
| Phi-4-mini, Qwen3.5 2B, SmolLM3-3B | 223 | 237 to 243 |
| Phi-4-mini, SmolLM3-3B, Qwen3.5 2B | 222 | 238 to 242 |

A first answer of a pair is not always the first family's own count, since a family that gives no answer is passed over: Qwen3.5 2B first passes 159 with SmolLM3-3B behind it and 161 with Phi-4-mini behind it, and 158 alone.

**The gate's figures again, on that baseline.**

| Figure | As it was run | Its interval | On the mean of every order | Interval at each end |
| --- | --- | --- | --- | --- |
| All three with the gate | 228 | | 225.17 to 227.5 | |
| All three with the first answer taken | 196 | | 192.33 | |
| What the gate adds to all three. The same number is what is lost when the gate is left out | 32 | 22.0 to 43.0 | 32.83 to 35.17 | 26.17 to 40.17; 28.5 to 42.33 |
| The gate's Shapley value, in the game of four nodes | 57/4 = 14.25 | 10.33 to 18.5 | 43/3 = 14.33 to 31/2 = 15.5 | 11.5 to 17.25; 12.75 to 18.42 |

The row above the last has two pairs of intervals in the file, drawn under two names: 26.0 to 40.0 and 28.5 to 42.5 as "what the taker adds", and those of the table as "what is lost". They are of one number.

**The families' shares again, in the game of the three families**, with the gate in every structure. All together pass 228 as run, and 225.17 to 227.5 on the mean.

| Family | As it was run: lost when left out, Shapley value | Every order: lost when left out | Interval at each end | Every order: Shapley value | Interval at each end |
| --- | --- | --- | --- | --- | --- |
| Qwen3.5 2B | 0, 55.83 | -19/6 = -3.17 to -7/6 = -1.17 | -8.5 to 2.33; -6.17 to 4.33 | 481/9 = 53.44 to 983/18 = 54.61 | 44.69 to 62.19; 46.0 to 63.25 |
| SmolLM3-3B | -5, 69.83 | -1/6 = -0.17 to 11/6 = 1.83 | -6.5 to 6.33; -4.67 to 8.5 | 1291/18 = 71.72 to 217/3 = 72.33 | 62.78 to 80.83; 63.31 to 81.5 |
| Phi-4-mini | 30, 102.33 | 79/3 = 26.33 to 85/3 = 28.33 | 17.33 to 36.0; 19.33 to 38.0 | 896/9 = 99.56 to 101 | 89.17 to 110.0; 90.81 to 111.39 |

**And in the game of four nodes**, where a set without the gate takes the first answer.

| Node | As it was run: lost when left out, Shapley value | Every order: lost when left out | Interval at each end | Every order: Shapley value | Interval at each end |
| --- | --- | --- | --- | --- | --- |
| Qwen3.5 2B | 0, 50.92 | -3.17 to -1.17 | -8.5 to 2.5; -6.33 to 4.33 | 1717/36 = 47.69 to 1741/36 = 48.36 | 38.81 to 56.69; 39.56 to 57.22 |
| SmolLM3-3B | -5, 65.92 | -0.17 to 1.83 | -6.5 to 6.17; -4.67 to 8.33 | 2455/36 = 68.19 to 2467/36 = 68.53 | 59.22 to 77.25; 59.5 to 77.58 |
| Phi-4-mini | 30, 96.92 | 26.33 to 28.33 | 17.17 to 36.17; 19.33 to 38.17 | 1703/18 = 94.61 to 859/9 = 95.44 | 84.75 to 104.25; 85.67 to 105.06 |
| The selecting gate | 32, 14.25 | 32.83 to 35.17 | 26.17 to 40.17; 28.5 to 42.33 | 14.33 to 15.5 | 11.5 to 17.25; 12.75 to 18.42 |

**What it says.**

- **The gate's figures hold.** On a fair baseline the gate adds 32.83 to 35.17 tasks to the three, where it added 32 as run, and its Shapley value is 14.33 to 15.5, where it was 14.25. The lean of the order did not make the gate look better than it is.
- **The pair of Qwen3.5 2B and Phi-4-mini owed part of its 233 to the order.** As run, Phi-4-mini stood first in that pair on two tasks of three. As run it stood five tasks over all three, 233 to 228. On the mean of its two orders the pair passes 223.5 to 227.5, and all three pass 225.17 to 227.5: that lead is gone. SmolLM3-3B with Phi-4-mini passes 227.5 to 229.5, which is level with the three or a little over them. No interval was made on the difference between two structures.
- **The order moves the result about as much as leaving out the strongest family does.** With all three and the gate, the six orders run from 212 to 214 with Qwen3.5 2B first, to 237 to 243 with Phi-4-mini first: 23 to 31 tasks apart. Leaving Phi-4-mini out loses 26.33 to 28.33. The gate takes the first answer that passes its check, and its check passes many answers the judge fails. So the family shown first still decides a good part of the result with the gate in place.
- **What is lost without Qwen3.5 2B or without SmolLM3-3B is about nought either way.** As run, leaving SmolLM3-3B out gained five tasks and leaving Qwen3.5 2B out changed nothing. On the mean of every order, leaving Qwen3.5 2B out gains 1.17 to 3.17 and leaving SmolLM3-3B out is between a gain of 0.17 and a loss of 1.83. Every one of those intervals holds nought. The two changed places by this measure, and neither figure is told apart from nought.
- **The Shapley values keep their order**: Phi-4-mini, then SmolLM3-3B, then Qwen3.5 2B, and the gate last of the four.
- **The nine tasks the records do not fix** are `humaneval-plus/077`, `087`, `099` and `144` and `mbpp-plus/0262`, `0629` and `0751`, where the check of Phi-4-mini's answer is not on record, and `mbpp-plus/0142` and `0172`, where that of Qwen3.5 2B's is not. To make those 29 checks would take containers and about 40 seconds. It was not done: the ruling says no runs.

### 1. The difference between two families' Shapley values

The report on credit said that the Shapley intervals of Qwen3.5 2B and SmolLM3-3B overlap, and that no interval had been made on the difference. Two intervals that overlap do not say that a difference is nought: the two values come from the same tasks and move together. So the difference has an interval of its own. In each draw of the 331 tasks both values are worked out and one is taken from the other. The figure is the first family's value less the second's, in tasks.

| One less the other | Game | As it was run | Its interval | On the mean of every order | Interval at each end |
| --- | --- | --- | --- | --- | --- |
| **Qwen3.5 2B less SmolLM3-3B** | The three families | **-14** | **-26.0 to -1.5** | -75/4 = -18.75 to -69/4 = -17.25 | -31.0 to -6.5; -29.5 to -5.25 |
| Qwen3.5 2B less SmolLM3-3B | Four nodes | -15 | -27.5 to -2.5 | -125/6 = -20.83 to -119/6 = -19.83 | -33.5 to -8.5; -32.33 to -7.67 |
| Qwen3.5 2B less Phi-4-mini | The three families | -93/2 = -46.5 | -62.0 to -31.0 | -47 to -45.5 | -61.75 to -32.25; -60.25 to -30.75 |
| Qwen3.5 2B less Phi-4-mini | Four nodes | -46 | -61.67 to -30.5 | -47.5 to -46.5 | -62.25 to -32.83; -61.42 to -31.75 |
| SmolLM3-3B less Phi-4-mini | The three families | -65/2 = -32.5 | -48.5 to -17.0 | -29 to -27.5 | -44.0 to -14.25; -42.5 to -12.75 |
| SmolLM3-3B less Phi-4-mini | Four nodes | -31 | -46.33 to -15.5 | -163/6 = -27.17 to -157/6 = -26.17 | -41.33 to -12.83; -40.42 to -11.83 |

- **The answer to the question asked is the first row.** Qwen3.5 2B's value is 14 tasks under SmolLM3-3B's, and the interval runs from 26.0 under to 1.5 under. It does not hold nought. So the two overlapping intervals of the first report hid a difference that these tasks do show.
- **It is not a wide margin as run.** The upper end is 1.5 tasks from nought, on 331 tasks answered once.
- **On the mean of every order the difference is wider**: 17.25 to 18.75 under, and both intervals end more than five tasks from nought. As run, the order had made the difference look smaller than it is on a fair order.
- **Six intervals were looked at here, and nothing is allowed for that.** Only the first was asked for. The other five are shown since the command makes them.

### 2. The second fit

The first fit took a structure's passes to be the sum of its families' weights. It was fitted to the three single families and the three pairs, and it said all three would pass 377.6 of 331 tasks, which cannot be. The second fit is the shape Bukola gave. Each family has one weight between 0 and 1. A structure is taken to fail a task only where every one of its families fails by its own chance, so its share of passes is 1 minus the product of (1 minus weight) over its families.

**How it is fitted.** By least squares on the shares, to the same six structures with the gate as run. The fit is found by taking one weight at a time and setting it to its best value with the others held, which has an exact answer, and going round until no weight moves by more than 1e-13. It starts at each family's own share of failures. It settled in ten rounds. The fit was checked outside the lab from 300 random starts, on a grid, and by a second method from 40 starts: each ends at the same three weights.

| Family | Weight | Its own share of passes |
| --- | --- | --- |
| Qwen3.5 2B | 0.407256 | 158 of 331 = 0.477 |
| SmolLM3-3B | 0.481147 | 191 of 331 = 0.577 |
| Phi-4-mini | 0.587007 | 221 of 331 = 0.668 |

| Structure | Passed | The second fit says | Left over |
| --- | --- | --- | --- |
| Qwen3.5 2B | 158 | 134.80 | +23.20 |
| SmolLM3-3B | 191 | 159.26 | +31.74 |
| Phi-4-mini | 221 | 194.30 | +26.70 |
| Qwen3.5 2B, SmolLM3-3B | 198 | 229.20 | -31.20 |
| Qwen3.5 2B, Phi-4-mini | 233 | 249.97 | -16.97 |
| SmolLM3-3B, Phi-4-mini | 228 | 260.07 | -32.07 |
| **All three: predicted, not fitted** | **228** | **288.96** | **-60.96** |

- **The second fit predicts 288.96 for all three, against 228: over by 60.96 tasks.** The first fit was over by 149.6. So the second shape is nearer, and its prediction is at least a count that can happen. It is still far off: 61 tasks of 331.
- **It misses every one of the six it was fitted to, by 17 to 32 tasks, and always the same way.** At its best it puts each single family too low and each pair too high. The shape takes two things for true: that the families fail apart from one another, and that a structure passes a task wherever one of its families does. Neither holds here. A pair passes far fewer tasks than the shape gives it, so the fit pulls each weight down to meet the pairs, and then undershoots the singles.
- **By how much each of the two fails can be counted from the records.** The first column is what the shape would give with each family's own share: for Qwen3.5 2B with SmolLM3-3B, 1 - (173/331)(140/331) = 0.779 of the tasks, which is 257.8. The second is the tasks on which one family of the set does pass, by the judge's verdicts. The third is what the set passed with the gate, as run.

  | Families | Were they to fail apart | One of them passes | With the gate, as run |
  | --- | --- | --- | --- |
  | Qwen3.5 2B, SmolLM3-3B | 257.8 | 215 | 198 |
  | Qwen3.5 2B, Phi-4-mini | 273.5 | 248 | 233 |
  | SmolLM3-3B, Phi-4-mini | 284.5 | 250 | 228 |
  | All three | 306.7 | 260 | 228 |

  From the first column to the second is what failing on the same tasks costs: about 47 tasks for all three. From the second to the third is what the gate leaves behind, an answer that passes where the gate took another: 32 for all three, the count the first report gave as failed where a family passes alone. The 215, 248 and 250 are a script's counts from the credit file, and no test holds them.
- **The second fit ranks the families as the Shapley values do**: Phi-4-mini, SmolLM3-3B, Qwen3.5 2B. It does not rank them as "what is lost when left out" does. The first fit said the same on both counts.
- **The sum of the squares left over is 0.0415**, in shares.

### A team of Needles for credit: the design

**This is a design. Nothing of it is built, no model was asked anything for it, and it waits for a ruling.** The figures in it are worked out from run F's files and from the 300 tasks, by a script kept outside the repository. No test holds them.

**What the team does.** A request goes first to a router. The router is Needle 3, shown seven tools: one for each of the six domains, and one that says no domain serves the request. The tool it calls is its route. A part of the lab with no model in it, the dispatcher, reads the route and hands the request to that domain's specialist. A specialist is Needle 3 again, shown the ten tools of its domain. The specialist's reply is the team's answer, and the world judge judges it as it judged run F. Where the router says that no domain serves the request, nobody else is asked and the team makes no call.

The router and the six specialists are one model with one set of weights. What is credited is a place in the structure, a node with the list it is shown, and not a model.

#### The nodes

| Node | What it is | Calls of Needle 3 for a task |
| --- | --- | --- |
| `router` | The node that asks Needle, as run F has it. Its list is the seven tools below | One |
| `dispatch` | New, and no model. It reads the router's reply by a named rule and sends the task to one specialist, or ends the task with no call | None |
| `specialist-home`, `-phone`, `-calendar`, `-messages`, `-media`, `-clock` | Six nodes that ask Needle. Each is only ever shown the ten tools of its own domain | One at most, over the six |
| `answers` | The node that takes what came of each task, as in run F | None |

I am fairly sure the kernel has what this needs: a node can send to one named node, by `emit_to` in `crates/graphreact-kernel/src/activation.rs`, and an edge carries named kinds of message. I have not built it, and the build would confirm it. If the kernel lacks something, the build stops there and says so.

#### The router's tools, as written

Each is in the lab's form of a tool, as `Tool::schema` in `src/world.rs` writes the sixty: one JSON object with no space outside its text, and its keys in the order name, description, parameters. Each takes no argument. These are the seven, in the order of the domains:

```json
{"name":"route_to_home","description":"Hand the request to the home tools. They cover the light in a room and its brightness, the heating thermostat, the locks of the doors, the window blinds, the robot vacuum cleaner, and the temperature in a room.","parameters":{"type":"object","properties":{},"required":[]}}
{"name":"route_to_phone","description":"Hand the request to the phone tools. They cover the phone's Wi-Fi, Bluetooth, airplane mode, do-not-disturb, flashlight, screen brightness, ringer volume and battery level, and a phone call to a contact.","parameters":{"type":"object","properties":{},"required":[]}}
{"name":"route_to_calendar","description":"Hand the request to the calendar tools. They cover adding, deleting and moving an event, where an event takes place, inviting a contact to an event, a reminder before an event, and reading which events there are and when.","parameters":{"type":"object","properties":{},"required":[]}}
{"name":"route_to_messages","description":"Hand the request to the messages tools. They cover sending and reading text messages, unread messages, deleting, muting or pinning a contact's conversation, and blocking a contact.","parameters":{"type":"object","properties":{},"required":[]}}
{"name":"route_to_media","description":"Hand the request to the media tools. They cover playing a song, an artist or a playlist, pausing and resuming the music, the next and the previous track, the volume of the music, shuffle play, and which song is playing.","parameters":{"type":"object","properties":{},"required":[]}}
{"name":"route_to_clock","description":"Hand the request to the clock tools. They cover countdown timers, alarms for a time of day, and the stopwatch.","parameters":{"type":"object","properties":{},"required":[]}}
{"name":"no_domain_serves_this","description":"Say that none of the home, phone, calendar, messages, media and clock tools serves the request.","parameters":{"type":"object","properties":{},"required":[]}}
```

As one JSON array in that order they are 1,979 bytes, with SHA-256 `f885e231b56d8258a8a88745a222506ed03078f2d0d1cda7c5052d114081c0f4`. Once built, a test would hold them to these bytes.

How they were written:

- **Each description is made from the names and descriptions of that domain's ten tools in `src/world.rs`, and from nothing else.** No task's words were read to write them. They say what a domain's tools are about, and not every thing each tool can do.
- **The seventh's name is Bukola's words.** The six are `route_to_` and the domain's name as the lab has it.
- **They were written after run F's results had been looked at**, among them which domain one Needle with all 60 lands in. No word of them was chosen or changed for what those results show.
- **Where a router can be expected to slip, by the words alone**: "brightness" is in the home tools and the phone tools, "volume" in the phone tools and the media tools, a reminder in the calendar tools stands near an alarm in the clock tools, do-not-disturb on the phone stands near muting a conversation, and a contact is named in three domains.

**The order of the seven.** For each task they stand in an order of their own, drawn by the set's seed, as every list of run F does. So no domain is always first, and the place of the right tool can be counted. The set's file is not changed: the order is the team's, and its manifest would hold it.

#### Every role's prompt

Needle has no chat and no system prompt. A request to it is three things: facts, a list of tools, and the words. So a role's prompt is those three, and every setting beside them.

**The router.** For a task of the set, the whole request is:

```json
{
  "model": {"name": "needle3", "digest": "sha256:c9d915eca282ed42d1a09b143b592adb4cc6744ffe2d294adf5cfc5548170c38"},
  "engine": {"version": "4.2.2",
             "library": "sha256:692d7ebd587ec4b01aa1d6e9b88c40f2e89b15e6ddb0df460309f18d6dd61d78",
             "program": "sha256:4686341e4533bcb0d0fdae9faf8b197608639d144f740789206abd374666c774"},
  "facts": "date: 2026-12-07 Mon 09:00",
  "tools": "<the seven tools above as one JSON array, in the task's own order>",
  "words": "<the task's words, unchanged>",
  "max_tokens": 512, "depth": 20, "gate": "as_shipped", "threads": 4, "call_limit_ms": 120000
}
```

For `level-1/turn_on_light/direct-1` the words are `turn on the living room light`. Everything but the tools is what run F sent: the same weights, engine and program, the same fact of the date, and the same settings.

**A specialist.** The same request with one thing changed: the tools are the ten of its domain, as the world writes them, in the task's order. For the same task, sent to the home specialist, the list begins:

```json
[{"name":"close_blinds","description":"Close the window blinds in a room.","parameters":{"type":"object","properties":{"room":{"type":"string","enum":["kitchen","living room","bedroom","bathroom","study","hallway"]}},"required":["room"]}},{"name":"start_vacuum","description":"Start the robot vacuum cleaner.","parameters":{"type":"object","properties":{},"required":[]}}, ...]
```

and goes on with `set_thermostat`, `set_light_brightness`, `get_room_temperature`, `turn_off_light`, `unlock_door`, `turn_on_light`, `open_blinds` and `lock_door`. That is the task's `domain-10` list. **So where a task is sent to the domain run F showed it, the specialist's request is run F's `domain-10` request to the byte.** The specialist is told nothing of the router: not its route, and not its confidence.

#### How the router's reply is read

By a rule with a name of its own, `router-reply/1`. It reads the calls the engine means to be carried out, as `needle-reply/1` does, and nothing of the router is ever put to the world.

| The reply holds | The route | What the dispatcher does |
| --- | --- | --- |
| One call, of `route_to_<domain>` | That domain | Sends the task to that domain's specialist |
| One call, of `no_domain_serves_this` | None | Ends the task with no call made |
| No call to carry out: none made, or only calls the engine withheld | No route | Ends the task with no call made. Counted apart from "none", and a withheld call is kept to be looked at |
| Two calls or more | More than one | Ends the task with no call made. Counted apart |
| A call of any other name | Not read | Ends the task with no call made. Counted apart |
| No reply: the call failed for good | No reply | The task is not finished, as in run F |

Arguments given to a tool that takes none are counted and not used: the name alone is the route.

#### The structures to compare

| Structure | In the router's place | Who answers | Calls of Needle 3 |
| --- | --- | --- | --- |
| **One Needle with all 60** | No router | One Needle shown all sixty tools | None. It is run F's `tools-60` arm, on record |
| **The real router** | Needle 3 with the seven tools | The specialist of the domain it names | 300 for the router. One for a specialist wherever no record holds that request |
| **A perfect router** | A node with no model, which reads the right route from the task | The specialist of the right domain | None. Every reply it needs is on record |
| **A random router** | A node with no model, which takes each of the seven routes with the same chance | The specialist of the domain drawn | None of its own. It needs the replies set out under "The specialists' table" |

All four are judged on the same 300 tasks of set `level-1/2`, by `world-judge/2`.

**The right route.** A perfect router needs it, and so does the router's score. It can be read two ways, and they part on 36 tasks.

| Key | The right route of a task | Tasks by route |
| --- | --- | --- |
| **By domain** | Its own domain where it has one. None where it has none | 46 a domain, and 24 none |
| **By service** | Its own domain where a tool serves it. None where no tool serves it | 40 a domain, and 60 none |

The 36 are the requests that no tool serves within a domain. By domain they go to their domain, and the specialist is the one to decline. By service the router should decline them itself. **The design takes the key by domain**, since it is the field the task already has and a router is told what a domain is about, and not what each tool can do. It gives every figure by the other key beside it. This is point 327.

#### What stands in a node's place when it is left out

| Node left out | What stands in its place | Why this |
| --- | --- | --- |
| The router | **The random router**: each of the seven routes with the same chance. Its worth is the mean over the seven, and not one draw | It is a route made with no knowledge of the request, as the first answer taken was a choice made with no check |
| One domain's specialist | **Nothing.** A task sent to that domain ends with no call made | As a family left out kept its place and handed in nothing |
| All six specialists | Nothing: every task ends with no call made | The same |
| `dispatch` and `answers` | Never left out | They are the lab's own code and choose nothing |

Two things follow, and both are fixed by the tasks alone.

- **A team with no specialist passes 60 of 300, whatever its router does.** No call is the right answer to the 60 requests that no tool serves, and to no other. So 60 is what doing nothing passes, and every figure of a team is to be read against 60 and not against nought.
- **One Needle with all 60 is no part of the team's game.** It is the structure with no team, which the team is set against. Point 339 gives the other reading, in which it stands in the router's place.

**The games.** As for run C, credit is worked out in two games, by the same working, with an interval from 10,000 draws of the 300 tasks.

- **Two players: the router, and the six specialists as one.** Together they pass what the real team passes. The specialists alone pass what the random router's team passes. The router alone passes 60, and so does neither.
- **Seven players: the router and each specialist.** Each of the 128 sets is worked out by looking up the specialists' table, with no call of its own.

Beside the games stand the two structures that are no part of them: one Needle with all 60, and the perfect router. The first says whether a team is worth having. The second says how much of what the team fails is the router's doing: the perfect router's passes less the real router's are what routing lost, and the real router's less the random router's are what routing gained over no knowledge.

#### The specialists' table, and what is reused

To work out any router at all, one thing is needed for each task and each domain: what the specialist of that domain does with that task. That is a table of 300 tasks by six domains, 1,800 cells. With it a router is worked out by looking up, whatever it is: real, perfect, random, or one that always names one domain.

| Cells | How many | Where they come from |
| --- | --- | --- |
| A task at the domain run F showed it | 300 | **On record**: run F's `domain-10` arm. For a task with a domain that is its own. For the 24 outside every domain it is one the seed drew |
| A request no tool serves, at each other domain | 300: 180 for the 36, and 120 for the 24 | Not on record. Whether the specialist declines cannot be known without asking |
| A request a tool serves, at a domain that is not its own | 1,200 | Not on record. The right tool is not in the list, so the task cannot be passed: see below |

**A served task at a wrong domain is taken as failed, without asking.** Of the 240 tasks that a tool serves, 200 expect a change in their own domain's part of the world and nowhere else, and 40 expect one value read and nothing changed. That much is counted from the tasks. The rest is how the world is made: a tool changes or reads its own domain's part, and every value that can be read is unlike every other. So no tool of another domain can leave what such a task expects. There is one exception among the 300: `level-1/mute_conversation/indirect` also accepts `set_do_not_disturb`, which is a phone tool, so that task at the phone specialist is asked. The build would hold the rule by a test over the world. Point 337 gives the other way: ask all 1,200.

**Reuse.** A recorded reply is taken in place of a call only where the request is the same to the byte: the model and its digest, the engine and its two digests, the facts, the tools as text in their order, the words, and the five settings. The lab would build the specialist's request and look for those bytes in run F's record. It would never go by the task's name alone. If the program that asks the engine has changed since run F, no request is the same and nothing is reused, and the run would say so. That a recorded reply is what a call would give again rests on run F's one arm made twice: 300 replies of 300 came out the same. That is evidence and no proof.

For a domain other than the one run F showed a task, the ten stand in an order drawn by the set's seed under a name of its own. Those are new requests.

#### What the records fix already

No call was made for these. They are passes of 300.

| Structure | All | Direct, of 120 | Other words, of 60 | Indirect, of 60 | No tool serves, in a domain, of 36 | No tool serves, outside, of 24 |
| --- | --- | --- | --- | --- | --- | --- |
| No call ever: a team with no specialist | 60 | 0 | 0 | 0 | 36 | 24 |
| One Needle with all 60 | 169 | 91 | 35 | 21 | 10 | 12 |
| A perfect router, by domain | 207 | 107 | 41 | 21 | 14 | 24 |
| A perfect router, by service | 229 | 107 | 41 | 21 | 36 | 24 |
| A random router | 37.71 to 80.71 | | | | | |
| The real router | Not known. 230 at the most | | | | | |

- **A perfect router by domain passes 207, which is 38 more than one Needle with all 60.** Of the 300, both pass 153, the perfect router alone passes 54, the one Needle alone passes 16, and neither passes 77. So the most a team can gain by routing right is 38 tasks, and a real router has that much to lose before the team is no better than one Needle.
- **The specialists are the weaker part on the requests no tool serves in a domain.** Shown the right ten, a specialist declines 14 of the 36 and makes a call for 22. A router that declined those itself would pass all 36. That is why the two keys are 22 tasks apart, and why a router can be wrong by the key by domain and do good.
- **The random router is between 264/7 and 565/7.** A request a tool serves passes only where the route is its own domain, one time in seven: 169/7 = 24.14 in all. The rest turns on the 300 cells that are not on record, and on the one exception.
- **No router can pass more than 230**: the 169 that the right specialist passes, the 60 that no tool serves, and the one exception if the phone specialist takes it the other way.
- **Run F's `domain-10` arm passes 204 and is not the perfect router.** It sent the 24 requests outside every domain to a domain the seed drew, and three of them drew a call.

#### How blame is read from the log

A task leaves these lines in the team's log, in order.

1. **`router`**: the request it was sent, with the seven tools in their order, and its reply: the calls, the calls withheld, and the confidence.
2. **`dispatch`**: the route it read by `router-reply/1`, and what it did: the specialist it sent the task to, or that it ended the task and why.
3. **`specialist-<domain>`**: the request it was sent, with the ten tools in their order, whether its reply was taken from run F's record or asked for, and the reply.
4. **The judge**: whether the task passed, and if not, the kind of its failure, as in run F: a wrong tool, a wrong argument, no call where one should be made, or a call where none should be.

Blame is read from three things. Two are in the log: the route, set against the right route, and the verdict. The third is in the table: **what the specialist does with the right list**, which is the task's own cell and is on record for every task.

| The team | The router | The specialist with the right list | What the task is counted as | Who is blamed |
| --- | --- | --- | --- | --- |
| Passed | Right | | Routed right and answered right | A success of the router and of that specialist |
| Passed | Wrong | | Passed all the same | Nobody. The router's slip is counted, and what kind |
| Failed | Right | It is the reply that failed | **Specialist wrong with the right list** | That domain's specialist, with the judge's kind of failure |
| Failed | Wrong | Passes | **Router wrong**, and the router alone lost the task | The router |
| Failed | Wrong | Fails | **Router wrong**, and the task was lost either way | The router and that domain's specialist, counted apart from the two rows above |

- **A wrong route has a kind**: another domain, none where a domain was right, a domain where none was right, no route, more than one, or not read.
- **Where the right route is none, the right list is no list.** Nobody is asked and the task passes. So a failed task whose right route is none is always the router's alone.
- **A task can pass with a wrong route three ways.** The router declines a request that no tool serves in a domain. The specialist of a wrong domain declines a request that no tool serves. Or the one exception is taken by the phone specialist.
- **A perfect router changes the result in the fourth row, and in the second row where the right specialist would have failed.** The fourth row is what routing lost. The second row, where the right specialist would have failed, is what a wrong route gained. The perfect router's passes less the real router's are the one less the other.
- **Each node gets a count of success and a count of blame**, as the four nodes of run C did, and the two ranks are set side by side. A specialist's success is a passed task it answered. The router's is a passed task it routed right.
- **Under the key by service** the same reading is made again, and differs only on the 36.

#### How the router's output is scored on its own

The router is scored from its 300 replies alone, before any specialist is asked and with no use of the world judge. A route tool is no tool of the world, so no call of the router is ever put to the world.

1. **Thirty raw replies are read by hand first**, drawn by the plan's seed, and what `router-reply/1` would miss is said before any count. That is the standing rule for a new prompt.
2. **Each reply has a route**, one of eleven: one of the six domains, none, no route with nothing made, no route with a call withheld, more than one, or not read.
3. **Right or wrong, by the key by domain**: of 300, with an interval, and by the kind of task and by the right route. The same by the key by service beside it.
4. **A table of the right route against the route given**: seven rows by eleven columns. It says which domains are taken for which.
5. **Three bars to set it against.**

   | Bar | Right, of 300, by domain | By service |
   | --- | --- | --- |
   | One route of seven by chance | 42.86 | 42.86 |
   | Always the commonest right route | 46 | 60 |
   | **One Needle with all 60, read as a router**: the domain of the tool it called in run F, and none where it made no call | **220** | 210 |

   The third is the bar that matters, and it is on record. One Needle shown all sixty tools already lands in the right domain, or rightly makes no call, on 220 of 300 tasks. A router that is to be worth its call has to do better than that with seven tools.

6. **By the place of the right tool in the list**, first to seventh, since the order is drawn for each task.
7. **By the engine's confidence**, in the bands run F used: right and wrong in each.
8. **What was withheld**: for each reply with a withheld call, the route it would have been, and whether that was right.

What a wrong route costs the team is not part of this score. It is read from the team's log, as above.

#### What a run would make, and what would be asked first

**Nothing is asked without Bukola's word.** If the design is accepted as it stands, these are the calls.

| Run | Calls of Needle 3 | About how long |
| --- | --- | --- |
| 1. The router alone, on the 300 tasks | 300 | 10 minutes |
| 2. The specialists' table: the 300 cells not on record, and the one exception | 301 | 10 minutes |
| 3. The real team: a specialist asked wherever the router names a domain and no record holds the request | 240 at the most | 8 minutes at the most |
| The perfect router, the random router, and the credit | None | |

The times are from run F, where a call with ten tools took 1.75 seconds from end to end and one call was in flight at a time. Should all 1,200 cells of point 337 be asked, run 2 is 1,500 calls and about 45 minutes, and run 3 asks nothing new.

**To be built before any of it**, with tests on the stand-in engine and no real model: the seven tools and the test of their bytes, `router-reply/1`, the dispatcher, the two routers with no model, the structure of the team, the table as a plan, the reading of blame, and the team's credit. Each new check would be broken to see its test fail.

**Not in this design**: fine-tuning, a request that needs two calls, a router that is another model, and any Qwen model. The Qwen runs wait for a separate word as before, and Step 2 as it was first described is still held.

### Points settled for credit under every order and for the design: none is decided

Points 274 to 304 are accepted. These are new, each settled the narrowest way.

*The rulings.*

305. **"The Mobile Actions line is closed" is read as: no further run and no further comparison on Mobile Actions is planned or proposed.** Nothing was deleted. The plans, the results, the record and the fetched rows are where they were.
306. **"With no runs" is read as: no model is asked anything and no container is started.** So the 29 checks that no record holds were not made, though they are checks and not calls of a model. The lab's tests were run as before, and some of them start containers. They are taken as no run: they ask no model and make no figure.

*Point 282.*

307. **"The recorded checks" are read to take in the checks of the gates of 3 December**, plans `b-gate-qwen` and `b-gate`, and not the fourteen replays alone. With the fourteen alone, 215 of the 936 checks are on no record and the figures are 15 to 21 tasks wide.
308. **A check is taken from another store only where the manifests say the same script, the same image and the same limits, and only for the same task and the same text by its digest.** A store that is not of a solver and a gate, that was not made, or whose manifest does not say those three things, is refused.
309. **Where no record holds a check, it is tried both ways, and the figure is given at its two ends.** It is not left out, not guessed, and not run.
310. **Each figure's two ends are its own.** The lowest is each task's lowest, added up. So the ends of two figures need not come from the same way of the checks, and the difference of two figures is not the difference of their ends. Where a difference is wanted it is worked out as a figure, with ends of its own.
311. **"Every order" is every way the families of a set can stand**: two for a pair and six for the three. The runs turned one order by task, so they showed three of the six for the three, and for a pair they showed its two orders in unequal shares.
312. **A structure is worth the plain mean over its orders**, each order counted alike, task by task.
313. **Each end has an interval of its own, from the same draws, under one name.** The names of the figures under every order are their own, so they share no draws with the figures as run.
314. **"The gate's figures" are read as three**: what the gate adds to each structure, what is lost when it is left out of all three, and its Shapley value in the game of four nodes. The families' shares are given again too, since the baseline moves them.
315. **Before any other order is replayed, the order that was run is replayed and set against the record. One line that differs refuses the whole.** It is not listed and passed over.
316. **Only a selecting gate's rule is replayed.** Where a plan's taker is of another kind, this part is not worked out, and the file says so.
317. **The rule is `credit/2`, in the same command.** The first file is kept as it was, and a test holds that everything it said is said the same now. The second plan keeps the first plan's name, so that the draws are the same.

*1 and 2.*

318. **The interval on the difference is made for each two of the families, in both games, as run and under every order.** One pair was asked for. Each is drawn under a name of its own.
319. **The second fit is by least squares on shares of the 331 tasks.** The ruling gives the shape and not the measure of fit. It is fitted to the six structures with the gate as they were run, as the first fit was. It was not fitted by another measure, and not on the means of every order.
320. **The second fit must settle, or the command refuses.** It stops when no weight moves by more than 1e-13 in a round, and gives up after 100,000 rounds. On the real figures it took ten.
321. **The second fit's weights are ranked as written, to the sixth place.**

*While building.*

322. **One commit was made again.** `ce066ab` held a test that failed: it counted the folders of `experiments/credit` and found the new one. It was made again as `7e80747` with the test put right, and the second file was made from that. Nothing is pushed, so no record elsewhere held the first.

*The design: the router.*

323. **The router's tools take no argument.** A route is the name of the tool called. A tool that took the request's words, or a reason, was not written.
324. **The six are named `route_to_` and the domain's name. The seventh has Bukola's words.**
325. **Each description is written from its domain's ten tools as `src/world.rs` describes them, and says what the tools are about.** A longer form, the ten descriptions joined, was not written: it would show the router nearly what one Needle with all 60 is shown.
326. **The seven stand in an order of their own for each task, drawn by the set's seed**, as run F's lists do. The set's file is not changed.
327. **The right route is the task's own domain where it has one, and none where it has none.** So the 36 requests that no tool serves within a domain are to go to their domain. The other reading, none for all 60 that no tool serves, is the literal sense of "no domain serves this", and every figure is given by it too. By the one a perfect router passes 207, and by the other 229.
328. **The router is sent what run F sent, but for the tools**: the same fact of the date, the task's words unchanged, the same settings. **A specialist is told nothing of the router.**
329. **No call from the router is no route, and is not "none".** The team makes no call either way, so the two pass the same tasks. They are counted apart. A call the engine withheld is no route.
330. **Two calls or more from the router are no route.** The first is not followed.
331. **The name alone is read.** Arguments given to a route tool are counted and not used. A call of any other name is not read.

*The design: the structures and the credit.*

332. **Six specialist nodes, of one model.** One node that is shown a different ten each time would ask the same requests. Six let one domain's specialist be left out, and let the log say which answered.
333. **For a domain other than the one run F showed a task, the ten stand in an order drawn by the set's seed under a name of its own.**
334. **A recorded reply is reused by the bytes of the request, and never by the task's name alone.**
335. **The perfect router is perfect by the key of point 327.** It is not the best router there could be: one that declined all 60 would pass 22 more.
336. **The random router takes each of the seven routes with the same chance, and its worth is the mean over the seven.** One draw by the seed would need fewer cells and would add a spread of its own.
337. **A request that a tool serves, sent to a domain that is not its own, is taken as failed without asking**, but for the one task that accepts a phone tool. That is 1,199 calls not made. The other way is to ask all 1,200: about 35 minutes more, and the table then rests on no reasoning about the world.
338. **The real team asks a specialist wherever the router names a domain, even where the route is wrong and the task cannot pass.** The reply is for the log: it says whether a specialist handed a request that is not its own declines or makes a call.
339. **In the router's place, when it is left out, stands the random router.** The other reading puts one Needle with all 60 there. That would make the router's share the whole of what the team gains or loses against one Needle.
340. **In a specialist's place stands nothing**: a task sent there ends with no call.
341. **Two games**: the router and the specialists as one, and the router and each specialist.
342. **"The right list" is the ten of the right route's domain.** What the specialist does with it is read from the record and not from the team's own run, where the router was wrong.
343. **A task with a wrong route that the right specialist would have failed too is blamed on both, and counted apart** from the tasks the router alone lost.
344. **"One Needle with all 60, read as a router" is a reading of run F made for this design**: the domain of the tool it called, and none where it made no call. In run F no reply named tools of two domains.
345. **No request was made by hand for the design.** Up to ten could be, in containers and off the set's own rows, to see how the engine takes seven tools with no arguments. They would need Bukola's word, as any call does.
346. **Three runs are proposed, the router's first and alone.** Its thirty raw replies are read, and its score is reported, before anything is built on its routes.

### The tests for credit under every order, and what breaking them found

**439 tests pass, and three are left out as before, with clippy and `fmt` clean.** No test asks a model. The tests of the judge and of the structures start containers, as before. No test of the credit starts one.

**What holds point 282 by a test.** Three tests of `tests/credit_plans.rs`, each on the files as they are in the repository:

- `the_second_credit_that_was_written_is_what_the_records_give` works the whole of the second file out again from the records and sets it against the file, value for value, but for where the files stand. It holds too that each of the three stores of checks is the file in the repository, by its digest.
- `under_every_order_the_checks_the_means_and_the_gates_figures_are_what_the_record_reports` holds each figure this record gives for point 282 to the file: the counts of the checks, each structure's mean with the first answer and with the gate, what the gate adds to each structure, what is lost without it, its Shapley value, and that no share under every order is fixed by the records.
- `everything_the_first_credit_said_of_the_fourteen_is_said_the_same_now` holds that the new rule changed nothing the first file said.

That the rule itself is right is held on worlds made by hand, below.

What is new, by where it stands:

- **`src/credit.rs`**: six small tests of the parts. Every order of a set is each way its families can stand. A text is shown once, as the first in the order to give it. The gate takes the one answer, or the first that passes, or the first. A task is replayed once for each way its open checks can fall. The second fit finds the weights that made the rows, and keeps a weight from nought to one.
- **`tests/credit.rs`**: thirteen more tests, on worlds made by hand of three families and six tasks, and 22 in all. Under every order a structure is worth the mean of what it passes in each. The shares are worked out from the means, in both games. A check that no record fixes is tried both ways, and a number is given at its two ends. Each end has an interval under a name of its own. Checks are read from another store whose gate made the same check. A text that two records check otherwise is listed and left open: a structure and another store, two other stores, and two structures. A store of checks that is not what it should be is refused, each for its reason. A structure that does not replay as it was recorded is refused. A taker that is no selecting gate is not replayed. The difference between two families' Shapley values has an interval of its own. The second fit is made and set against the whole. In one world the two fits rank the families otherwise, and each has its own rank.
- **`tests/credit_plans.rs`**: eleven tests, where there were seven. The second plan is the first and names the three stores. Everything the first file said is said the same now. The second file is what the records give. The figures of this record under every order are the file's. So are the figures of the difference and of the second fit.

**What was broken, one thing at a time, and what that found.** Each file was put back after its break, and its digest at the end is the one it had at the start.

| What | Broken | Failed a test at once | What the others found |
| --- | --- | --- | --- |
| The second fit, and the rule's name | 17 | 16 | In no world of the tests did the two fits rank the families otherwise |
| The difference between two families | 5 | 5 | |
| What a task shows, what the gate takes, the orders | 6 | 6 | |
| One task replayed | 6 | 5 | A check that a record fixes could be tried both ways, and nothing written changed. One of the six was made after the new test |
| A structure's worth and its two ends | 10 | 10 | |
| One structure under every order | 10 | 10 | |
| The games under every order | 12 | 12 | |
| The replay of the order as it was run | 12 | 12 | |
| Checks read from other stores | 34 | 33 | No test had two stores, or two structures, that check one text otherwise. Two of the 34 were made after the new test |
| What was written: the second plan, the two files, and the figures of this record | 80 | 79 | The plan test did not hold that no share under every order is fixed by the records |
| **All** | **192** | **188** | **Each of the four has a test now, and all 192 fail one** |

The first nine rows are breaks of `src/credit.rs`: a line changed, the tests run, the line put back. The last row is of another kind. A copy of a plan, of a manifest or of the written file is changed in one value, and the one test that should see it is run.

- **No world in which the two fits rank the families otherwise.** With the second fit's rank made a copy of the first fit's, every test passed. In each world of the tests the two fits ranked the families alike, as they do on the real figures. A search over small worlds found one of six tasks. In it the six structures pass 4, 2, 3, 6, 4 and 5. The first fit puts B over C, since B with A makes six. The second puts C over B, since alone C passes three and B two. A test holds that world, with all four ranks. The break fails it.
- **No test of two stores, or of two structures, that check one text otherwise.** One test had a structure and another store disagree. With "where two records disagree, the first stands" in place of "the text is left open", every test passed, since that path is another. A new test has two other stores disagree, and then two structures. That break fails it, and so do two finer ones made after: the later store stands, and the later structure stands.
- **A check that a record fixes could be tried both ways.** The break changes nothing that is written. The lab then tries more ways for a task, and each is a copy of one it had, since a check on record is read from the record wherever it is asked. So no test of what is written can fail. What the line saves is work: without it the lab replays a task eight times where once will do. A small test now counts the ways, and the break fails it. So does a finer one made after: one text from two families tried as two checks.
- **The plan test did not hold one word of the file.** Each number under every order says whether the records fix it. With the gate's Shapley value said to be fixed, the test of this record's figures passed. It now reads all twenty such words under the shares, and each is to say "not fixed".
- **Three things that only the written file held.** Three breaks failed the test that works the file out again, and no test on a world made by hand: the rule still named `credit/1`, a Shapley value's draws under every order made under the name of what is lost, and a text counted once for each family that gives it. A test that only compares a file with itself worked out again says that something moved, and not what should be there. The world tests now name the rule, hold four more intervals in both games by their names, and count the texts of a world in which two families give one text. Each of the three breaks was made again against the world tests alone, and each fails one.

### Limits of credit under every order and of the design

They are at the end of this file, under "Limits": the block "Credit under every order, and the design of a team of Needles".

## After the design: the rulings on points 305 to 346, the 29 checks, and a team of Needles built and run

On 7 December 2026, after the report on credit under every order and on the design, Bukola sent one message:

> Points 305 to 346: accepted, with these rulings.
>
> 306: you have my word to make the 29 missing gate checks. Then give the
> figures as single numbers.
>
> Then, with no model asked: all three families with the gate, Phi-4-mini
> first, against Phi-4-mini alone, task by task, with an interval. And the
> same for the rule "the family that passes most alone goes first" on each
> pair.
>
> 327: for the 36 requests that no tool of their domain serves, both the
> domain and "none" count as a right route. Give the router's score both
> ways, and the perfect router as 207 and as 229.
>
> 337: accepted. 339: the random router stands in the router's place. Show
> the team against one Needle with all 60 as the headline beside it.
>
> 345: make up to ten requests by hand first, off every set's words, to see
> how Needle 3 takes seven tools with no arguments.
>
> You have my word for runs 1 to 3 of the Needle team. Read thirty raw
> replies of the router before any count. After run 1 and before run 3,
> write down a prediction of the team's passes from two numbers alone: the
> router's share right, and the specialists' share right with the right
> list. Then report the real figure beside it.
>
> In the report: the blame table, each specialist's worth behind the
> perfect, the real and the random router, and success and blame for each
> of the seven model nodes.

**What was asked of a model for this section.** The 29 checks were made in containers, with no model asked. Needle 3 was asked 652 requests on 7 December, each in a container of its own with no network: ten by hand, which are written out below and of which none is counted; 300 in run 1; 301 in run 2; five in the first attempt at run 3, which stood still and of which nothing is counted; and 36 in run 3. No other model was asked anything. The prediction was written into this record and committed after run 1 and before run 2, so it stood in the repository before the runs it predicts.

### What each ruling of 7 December changed

| Ruling | What it changed |
| --- | --- |
| Points 305 to 346 accepted | They are no longer waited on. The design of the team stands as it was written, but for the rulings below |
| 306: the 29 checks, and the figures as single numbers | The checks were made in containers, with no model asked: plan `experiments/credit/checks-pqs`. `grx-lab credit` works by rule `credit/3` and reads them beside the three stores of 3 December. Plan `experiments/credit/shares-3` gives every figure under every order as one number. See "The 29 checks" below |
| All three with the gate, Phi-4-mini first, against Phi-4-mini alone, task by task, with an interval | `credit/3` sets each order of two families or more against the family it shows first, alone. With all three there are two orders with Phi-4-mini first, and both are given. See "Each order against its first family alone" |
| The same for the rule "the family that passes most alone goes first" on each pair | The same working. Each order says whether its first family is the one that passes most alone |
| 327: both the domain and "none" count as a right route | A route has a label of its own, `right-route/1`, which says right by domain, right by service, and right where either is. The router's score is given all three ways. The perfect router is given as 207, by domain, and as 229, by service |
| 337: accepted | The specialists' table asks 301 requests. 1,199 cells are taken as failed without asking. A test over the world holds the reasoning: no single call of another domain's tool passes such a task |
| 339: the random router stands in the router's place | Both games of the credit are worked out so. The team against one Needle with all 60 is the headline beside them, and one Needle is no part of a game |
| 345: up to ten requests by hand first | Ten were made, in containers, off every set's words. Each is written out below and none is counted |
| The word for runs 1 to 3 | All three are made: see "Run 1", "Run 2" and "Run 3". The first attempt at run 3 stood still. It was made again after two changes to the lab's runner, and nothing of the first attempt is counted |
| Thirty raw replies of the router read before any count | They were read first. What the reading rule would miss is said in "Run 1" |
| A prediction after run 1 and before run 3, from two numbers alone | It was written into this record and committed before run 2 was started. See "The prediction" |
| The real figure beside it | 104, beside 56.58. See "The real figure beside the prediction" |
| What the report is to hold | `grx-lab team-credit` writes each: the blame table, each specialist's worth behind three routers, and success and blame for the seven nodes that ask a model |

### The 29 checks, and the figures under every order as single numbers

**What was missing.** The credit under every order replays a selecting gate from records. For that it needs, for each answer, whether the gate's check passes it. 29 answers had no check on any record: 26 of Phi-4-mini's and three of Qwen3.5 2B's. So 65 numbers were given at two ends, the lowest and the highest they could be.

**How the checks were made.** Plan `experiments/credit/checks-pqs` is the structure of all three families with the selecting gate, word for word, but for three things: its name, the order it names the families in, and its tasks. The tasks are the 29. The families are named Phi-4-mini, Qwen3.5 2B, SmolLM3-3B. Under that order each of the 29 tasks shows first the answer whose check was missing, so the gate checks it before any other. The run was made on 7 December from `532d41e`, with nothing differing, in containers. No model was asked: the answers are the recorded ones.

| | |
| --- | --- |
| Tasks | 29 |
| Checks the gate made | 31 |
| Of the 29 answers, passed the gate's check | 27 |
| Failed it | 2: Qwen3.5 2B's answer to `mbpp-plus/0172`, and Phi-4-mini's to `mbpp-plus/0629` |
| Checks made after a failed one, each of an answer whose check was on record already | 2. Both came out as the record had them |
| Answers taken that the judge passes | 22 of 29 |

**What reads them.** `grx-lab credit` now works by rule `credit/3`. A store named for its checks may be that of a selecting gate. Before its checks are used, each of its tasks is replayed by the gate's rule in its own order, and one task that does not come out as recorded refuses the whole. A task whose digest is not the digest that task has in the fourteen structures is refused too: its check would be of another task. Plan `experiments/credit/shares-3` is the second plan word for word, its name too, with that one store more. It wrote `experiments/credit/shares-3/out/credit.json`. The first two files are as they were.

**The checks the replay rests on, now.**

| | Answers |
| --- | --- |
| Answers handed in by the three families, a task's text counted once | 936 |
| Checked in the fourteen replays | 721 |
| Of those, checked elsewhere too, and alike | 561 |
| Checked only elsewhere | 215: 186 in a gate of 3 December, and the 29 of 7 December |
| Checked two ways | 0 |
| Never checked | 0 |

So every answer has a check on record, no task is left open, and each of the 65 numbers is one number. A test holds that each lies between the two ends the second file gave. All figures below are passes of 331 tasks.

**Each structure: as it was run, and the mean of its orders.**

| Families | As it was run: first answer, gate | Mean of the orders: first answer | Mean of the orders: gate | What the gate adds to the mean | Its interval |
| --- | --- | --- | --- | --- | --- |
| Qwen3.5 2B | 158, 158 | 158 | 158 | 0 | |
| SmolLM3-3B | 191, 191 | 191 | 191 | 0 | |
| Phi-4-mini | 221, 221 | 221 | 221 | 0 | |
| Qwen3.5 2B, SmolLM3-3B | 177, 198 | 175 | 199 | 24 | 18.0 to 30.5 |
| Qwen3.5 2B, Phi-4-mini | 203, 233 | 192 | 226 | 34 | 27.0 to 41.0 |
| SmolLM3-3B, Phi-4-mini | 204, 228 | 209 | 457/2 = 228.5 | 39/2 = 19.5 | 13.5 to 25.5 |
| All three | 196, 228 | 577/3 = 192.33 | 453/2 = 226.5 | 205/6 = 34.17 | 27.33 to 41.33 |

**Each order by itself.** The first family named is shown first. The last column is what the second file gave, where it gave two ends.

| Order | First answer | Gate | Was |
| --- | --- | --- | --- |
| Qwen3.5 2B, then SmolLM3-3B | 159 | 195 | 194 to 196 |
| SmolLM3-3B, then Qwen3.5 2B | 191 | 203 | |
| Qwen3.5 2B, then Phi-4-mini | 161 | 216 | 215 to 217 |
| Phi-4-mini, then Qwen3.5 2B | 223 | 236 | 232 to 238 |
| SmolLM3-3B, then Phi-4-mini | 196 | 220 | |
| Phi-4-mini, then SmolLM3-3B | 222 | 237 | 235 to 239 |
| Qwen3.5 2B, SmolLM3-3B, Phi-4-mini | 160 | 213 | 212 to 214 |
| Qwen3.5 2B, Phi-4-mini, SmolLM3-3B | 161 | 221 | 220 to 222 |
| SmolLM3-3B, Qwen3.5 2B, Phi-4-mini | 192 | 221 | |
| SmolLM3-3B, Phi-4-mini, Qwen3.5 2B | 196 | 223 | |
| Phi-4-mini, Qwen3.5 2B, SmolLM3-3B | 223 | 241 | 237 to 243 |
| Phi-4-mini, SmolLM3-3B, Qwen3.5 2B | 222 | 240 | 238 to 242 |

**The gate's figures.**

| Figure | As it was run | Its interval | On the mean of every order | Its interval |
| --- | --- | --- | --- | --- |
| All three with the gate | 228 | | 453/2 = 226.5 | |
| All three with the first answer taken | 196 | | 577/3 = 192.33 | |
| What the gate adds to all three. The same number is what is lost when the gate is left out | 32 | 22.0 to 43.0 | 205/6 = 34.17 | 27.5 to 41.33 |
| The gate's Shapley value, in the game of four nodes | 57/4 = 14.25 | 10.33 to 18.5 | 15 | 12.25 to 17.92 |

The third row has two intervals in the file, drawn under two names, as before: 27.33 to 41.33 as "what the taker adds", and 27.5 to 41.33 as "what is lost". They are of one number.

**The families' shares, in the game of the three families**, with the gate in every structure. All together pass 228 as run, and 226.5 on the mean.

| Family | As it was run: lost when left out, Shapley value | Every order: lost when left out | Its interval | Every order: Shapley value | Its interval |
| --- | --- | --- | --- | --- | --- |
| Qwen3.5 2B | 0, 55.83 | -2 | -7.17 to 3.5 | 325/6 = 54.17 | 45.56 to 62.83 |
| SmolLM3-3B | -5, 69.83 | 1/2 = 0.5 | -5.83 to 7.0 | 863/12 = 71.92 | 62.94 to 81.0 |
| Phi-4-mini | 30, 102.33 | 55/2 = 27.5 | 18.5 to 37.17 | 1205/12 = 100.42 | 90.22 to 110.78 |

**And in the game of four nodes**, where a set without the gate takes the first answer.

| Node | As it was run: lost when left out, Shapley value | Every order: lost when left out | Its interval | Every order: Shapley value | Its interval |
| --- | --- | --- | --- | --- | --- |
| Qwen3.5 2B | 0, 50.92 | -2 | -7.17 to 3.5 | 433/9 = 48.11 | 39.31 to 57.0 |
| SmolLM3-3B | -5, 65.92 | 0.5 | -5.83 to 6.83 | 1229/18 = 68.28 | 59.28 to 77.31 |
| Phi-4-mini | 30, 96.92 | 27.5 | 18.5 to 37.33 | 856/9 = 95.11 | 85.25 to 104.81 |
| The selecting gate | 32, 14.25 | 205/6 = 34.17 | 27.5 to 41.33 | 15 | 12.25 to 17.92 |

**The difference between two families' Shapley values.** The first family's value less the second's, in tasks.

| One less the other | Game | As it was run | Its interval | On the mean of every order | Its interval |
| --- | --- | --- | --- | --- | --- |
| **Qwen3.5 2B less SmolLM3-3B** | The three families | **-14** | **-26.0 to -1.5** | -71/4 = -17.75 | -29.75 to -5.75 |
| Qwen3.5 2B less SmolLM3-3B | Four nodes | -15 | -27.5 to -2.5 | -121/6 = -20.17 | -32.67 to -7.92 |
| Qwen3.5 2B less Phi-4-mini | The three families | -93/2 = -46.5 | -62.0 to -31.0 | -185/4 = -46.25 | -61.0 to -31.5 |
| Qwen3.5 2B less Phi-4-mini | Four nodes | -46 | -61.67 to -30.5 | -47 | -61.92 to -32.25 |
| SmolLM3-3B less Phi-4-mini | The three families | -65/2 = -32.5 | -48.5 to -17.0 | -57/2 = -28.5 | -43.5 to -13.75 |
| SmolLM3-3B less Phi-4-mini | Four nodes | -31 | -46.33 to -15.5 | -161/6 = -26.83 | -41.08 to -12.5 |

**What the single numbers say.** Nothing that was said at two ends is turned over. Each point below was made before as a range, and is one number now.

- **The gate's figures hold.** On the mean of every order the gate adds 34.17 tasks to the three, where it added 32 as run. Its Shapley value is 15, where it was 14.25.
- **The pair of Qwen3.5 2B and Phi-4-mini is level with the three.** On the mean the pair passes 226 and all three pass 226.5. As run the pair stood five over the three, and that lead was the order's doing. SmolLM3-3B with Phi-4-mini passes 228.5, two over the three. No interval was made on the difference between two structures.
- **The order moves the result as much as leaving out the strongest family does.** With all three and the gate, the six orders run from 213, with Qwen3.5 2B first and Phi-4-mini last, to 241, with Phi-4-mini first: 28 tasks apart. Leaving Phi-4-mini out loses 27.5.
- **What is lost without Qwen3.5 2B or without SmolLM3-3B is not told from nought.** Leaving Qwen3.5 2B out gains 2 tasks, with an interval from a gain of 7.17 to a loss of 3.5. Leaving SmolLM3-3B out loses half a task, with an interval from a gain of 5.83 to a loss of 7.0.
- **The Shapley values keep their order**: Phi-4-mini, then SmolLM3-3B, then Qwen3.5 2B, and the gate last of the four.
- **Qwen3.5 2B's Shapley value is 17.75 tasks under SmolLM3-3B's on the mean of every order**, with an interval from 29.75 under to 5.75 under. It does not hold nought.

### Each order against its first family alone

This is the second thing the message asks for, and no model was asked for it. A structure with a gate shows the families' answers in an order. The family shown first is the one a user would have had alone. So the plain question of an order is: what does the structure pass that its first family does not pass by itself, and what does it lose?

**How it is worked out.** For each order, the tasks the structure passes are set against the tasks its first family passes alone, task by task. That gives four counts: both pass, only the structure passes, only the family alone passes, and neither. The figure is the structure's passes less the family's. Its interval is from 10,000 draws of the 331 tasks, in each of which both are counted on the same tasks drawn.

Alone, Qwen3.5 2B passes 158, SmolLM3-3B 191 and Phi-4-mini 221. So the rule "the family that passes most alone goes first" puts Phi-4-mini first with all three and in two of the pairs, and SmolLM3-3B first before Qwen3.5 2B.

**What was asked for.**

| Order | With the gate | Its first family alone | Only the structure passes | Only the family alone passes | The structure less the family | Its interval |
| --- | --- | --- | --- | --- | --- | --- |
| **Phi-4-mini, Qwen3.5 2B, SmolLM3-3B** | **241** | 221 | 20 | 0 | **+20** | **12 to 29** |
| **Phi-4-mini, SmolLM3-3B, Qwen3.5 2B** | **240** | 221 | 19 | 0 | **+19** | **11 to 28** |
| SmolLM3-3B, then Qwen3.5 2B | 203 | 191 | 12 | 0 | +12 | 6 to 19 |
| Phi-4-mini, then Qwen3.5 2B | 236 | 221 | 15 | 0 | +15 | 8 to 23 |
| Phi-4-mini, then SmolLM3-3B | 237 | 221 | 16 | 0 | +16 | 9 to 24 |

With all three there are two orders in which Phi-4-mini is first. The message names no order for the other two families, so both are given. In the second, every family stands before those that pass fewer alone.

**The other seven orders**, in which the first family is not the one that passes most alone.

| Order | With the gate | Its first family alone | Only the structure passes | Only the family alone passes | The structure less the family | Its interval |
| --- | --- | --- | --- | --- | --- | --- |
| Qwen3.5 2B, then SmolLM3-3B | 195 | 158 | 37 | 0 | +37 | 26 to 48 |
| Qwen3.5 2B, then Phi-4-mini | 216 | 158 | 58 | 0 | +58 | 45 to 72 |
| SmolLM3-3B, then Phi-4-mini | 220 | 191 | 29 | 0 | +29 | 19 to 39 |
| Qwen3.5 2B, SmolLM3-3B, Phi-4-mini | 213 | 158 | 55 | 0 | +55 | 42 to 68 |
| Qwen3.5 2B, Phi-4-mini, SmolLM3-3B | 221 | 158 | 63 | 0 | +63 | 49 to 77 |
| SmolLM3-3B, Qwen3.5 2B, Phi-4-mini | 221 | 191 | 30 | 0 | +30 | 20 to 41 |
| SmolLM3-3B, Phi-4-mini, Qwen3.5 2B | 223 | 191 | 32 | 0 | +32 | 22 to 43 |

**What it says.**

- **All three with the gate and Phi-4-mini first pass 20 or 19 tasks more than Phi-4-mini alone**, 241 or 240 against 221. Neither interval holds nought: the lower ends are 12 and 11 tasks.
- **In no order does the structure lose a task that its first family passes alone.** The fifth column is nought in all twelve. So with these answers the gate behind a family only adds to that family.
- **With the strongest family first, the gain is the smallest.** A pair gains 12 to 16 tasks over its stronger family when that family is first. It gains 29 to 58 over its weaker family when that one is first, and still passes fewer tasks in all: 195, 216 and 220, against 203, 236 and 237.
- **The rule "the family that passes most alone goes first" gives the most passes in each pair.** With all three, both orders that the rule allows pass more than the other four: 241 and 240, against 213 to 223. The one of the two that passes more, 241, is not the one in which every family stands by its own count. One task is between them.
- **This is the answer to a question the mean of every order did not put.** The mean says what a structure is worth when nobody chooses the order. A user who has the three models would choose it, and these rows say what that user gets: 240 or 241 of 331, where the best model alone gives 221 and the mean of every order gives 226.5.
- **Twelve intervals are shown, and nothing is allowed for the number looked at.** Five were asked for.

**What holds these by a test.** `tests/credit_plans.rs` has four tests for it, on the files as they are in the repository. One holds the run of the 29 checks to its plan and its manifest. One works the third file out again from the records and sets it against the file, and holds that each number the second file gave at two ends is one number between those ends. One holds each figure of this record to the file. And one replays each of the twelve orders by the gate's rule as the test itself writes it, with none of the lab's code for the rule, and finds the same tasks passed. So the figures of the orders rest on two workings that share no code.

**Broken to confirm the tests fail**: 66 changes of the rule's code and 117 changes of the written files. Each was caught.

### The team of Needles: what was built

The team is the design of 6 December, with the rulings of 7 December read into it. This part says what stands in the code. The design's own words are in "A team of Needles for credit: the design" above, and they still hold where nothing here says otherwise.

**The nodes, and what goes between them.** A team is nine nodes on the kernel.

| Node | What it is | What it does with a task |
| --- | --- | --- |
| `dispatch` | New, and no model. Component `Dispatcher` | The host sends it the task: its name, its words, and every list a node may be given for it, each as the exact text of one JSON array. It sends the router its question. It reads the route of the router's reply by `router-reply/1`. It sends the task to the specialist of the domain named, or it ends the task with no call made |
| `router` | The node that asks Needle, as run F has it | It is sent the words and the seven tools, and it replies |
| `specialist-home`, `-phone`, `-calendar`, `-messages`, `-media`, `-clock` | Six nodes that ask Needle, each the same component as the router | One of them is sent the words and its domain's ten tools. It is told nothing of the router |
| `answers` | New, and no model. Component `TeamAnswers` | It takes a specialist's outcome and the dispatcher's word of the route. It does nothing with them: they stand in the log for the host to read |

The dispatcher chooses nothing. It is handed all seven lists by the host and passes on two of them. It sends to one named node by the kernel's `emit_to`. The edge from the router back to the dispatcher carries an answer or the word that the call failed for good, and nothing else. The dispatcher's version is made from its revision and from the names of the two rules it reads a reply by, `router-reply/1` and `needle-reply/1`.

**The kernel lacked nothing.** No line of `graphreact-kernel` or of `graphreact-persistence` was changed. One thing the kernel's record cannot say is listed under "Limits": where a recorded reply is taken in place of a call, the kernel's log says the adapter was called, since it knows nothing of the taking. The lab says it by a counter of its own.

**The seven tools.** They are the seven that were shown in the design, to the byte. A test holds them: as one JSON array in the domains' order they are 1,979 bytes, with SHA-256 `f885e231b56d8258a8a88745a222506ed03078f2d0d1cda7c5052d114081c0f4`. For each task they stand in an order of their own, drawn by the set's seed under the task's name.

**Every drawn order is pinned.** For the 300 tasks there are 300 orders of the router's seven and 1,800 lists of a specialist's ten. A test holds all 2,100 lines by one digest, `sha256:1a3bcc6900454e21f6598234f0a575b8bb0a48ff05c1f214320090d167374b08`. That digest was read from the code's own output on 7 December, before any reply was asked for. It was not worked out by hand. What it holds is that the orders do not move afterwards.

**How the router's reply is read: `router-reply/1`.** As the design has it. A reply has one of eleven routes.

| Route | The reply holds |
| --- | --- |
| `home`, `phone`, `calendar`, `messages`, `media`, `clock` | One call, of `route_to_<domain>` |
| `none` | One call, of `no_domain_serves_this` |
| `no_route_nothing_made` | No call to carry out, and none withheld |
| `no_route_withheld` | No call to carry out, and one or more that the engine withheld |
| `more_than_one` | Two calls or more |
| `not_read` | A call of any other name, or a reply that `needle-reply/1` cannot read |

Only the first six send the task on. The name alone is read: arguments given to a route tool are counted and not used.

**The right route: `right-route/1`.** A route is scored by two keys, and by Bukola's ruling on point 327 it is right where either key says so.

| Key | The right route of a task |
| --- | --- |
| By domain | Its own domain where it has one. None where it has none |
| By service | Its own domain where a tool serves it. None where no tool serves it |
| Either | Right by domain, or right by service. The two part only on the 36 requests that no tool of their domain serves: for those, both the domain and `none` are right |

A route tool is no tool of the world. So no call of the router is ever put to the world, and the world judge is not used on the router.

**The specialists' table, and what a cell is.** A cell is a task at a domain: what that domain's specialist does with that task. There are 1,800.

| Cells | How many | Where the reply comes from |
| --- | --- | --- |
| A task at the domain run F showed it its ten of | 300 | On record: run F's `domain-10` arm |
| A request no tool serves, at each other domain | 300 | Asked in run 2 |
| The one task that accepts a phone tool, `level-1/mute_conversation/indirect`, at the phone | 1 | Asked in run 2 |
| A request a tool serves, at a domain that is not its own | 1,199 | Taken as failed without asking, by the ruling on point 337 |

A test holds the reasoning behind the last row over the world itself. Each of the 1,199 cells is tried with every tool of the other domain's ten, called once with no argument and once with the arguments of the task's right call: 23,980 calls, and none leaves the world as the task expects. No call at all fails each of them too. The test does not try every argument a tool allows, and it does not try two calls. Where the real team asks one of the 1,199 all the same, because its router sent the task there, the judge's verdict of that reply is the cell.

**A recorded reply is taken where the request is the same to the byte.** A team's plan names the stores whose replies may be taken. Before a call is made, the lab builds the request and looks for those bytes among them: the model and its digest, the engine and its two digests, the facts, the tools as text in their order, the words, and the five settings. It never goes by a task's name. Where a record holds the bytes, its reply is taken and no container is started. A counter of the lab's own, `taken_from_a_record`, says which was done.

**What a run will ask is worked out first.** `grx-lab team-foresee` reads the records and says how many requests the team would ask of the model. A plan may state the most that may be asked, `asks_at_most`, and a run that would ask more is refused before it starts. Where no record holds the router's reply to a task, its route is not known, and the task is counted as two requests.

**The commands.**

| Command | What it does | Asks a model |
| --- | --- | --- |
| `grx-lab calls` with arm `router-7` | Run 1: the router alone. Each reply is scored as a route | Yes |
| `grx-lab calls` with arms `at-<domain>` | Run 2: the cells of the table that are asked | Yes |
| `grx-lab team-foresee` | Says what the team's run would ask, from the records | No |
| `grx-lab team` | Run 3: the team carried out, with recorded replies taken | Only where no record holds the request |
| `grx-lab team-credit` | The router's score, the prediction, the structures, the games, the blame table and the seven nodes, by rule `team-credit/1`. It reads results files alone | No |

**The plans**, all under `experiments/needles`: `g-router`, `g-specialists`, `g-team`, `g-router-scored` and `g-credit`. Each of the three runs asks as run F asked: the same weights, engine and program, the fact of the date, 512 tokens at the most, depth 20, the gate as shipped, four threads, and one call in flight. The seed of the draws and of the thirty replies is 20261207.

### Ten requests made by hand, for point 345

**Nothing is counted from these.** They were made on 7 December at 09:48, before run 1, through `grx-lab needle-ask`, each in a container with no network. Each was sent the seven router tools in the domains' order, with 512 tokens at the most and the gate as shipped. The words are mine. A script, `~/graphreact-lab/read/team/off_sets.py`, looks for each line of words, in lower case and with its spaces made single, anywhere in the text of four files: the tasks of level 1, the three requests kept aside, the thirty tasks read by hand, and the rows of Mobile Actions. None of the ten is found in any.

| | The words | What Needle 3 replied | Confidence |
| --- | --- | --- | --- |
| 1 | switch the hallway lamp off | No call, and none withheld | 0.5416 |
| 2 | ring my sister | `route_to_phone` | 0.1506 |
| 3 | what do I have on Friday | `route_to_calendar` | 0.3441 |
| 4 | text Daniel that I am running late | No call. `route_to_messages` was withheld by the engine | 0.0482 |
| 5 | skip this song | `no_domain_serves_this` | 0.4111 |
| 6 | wake me at half past six tomorrow | `route_to_calendar` | 0.226 |
| 7 | how deep is Lake Victoria | No call, and none withheld | 0.7244 |
| 8 | make it brighter | `no_domain_serves_this` | 0.1405 |
| 9 | turn the volume down | `no_domain_serves_this` | 0.2295 |
| 10 | turn on dark mode on my phone | `no_domain_serves_this` | 0.5122 |

What they showed of how Needle 3 takes seven tools with no arguments:

- **Every reply was a JSON object that the rule reads.** A call of a route tool came with the arguments `{}` each time. No reply named two tools, and none named a tool that is not in the list.
- **All three things the design feared were seen, or could be**: a reply with no call at all, a call the engine withheld, and `no_domain_serves_this` called for a request that a domain does serve.
- **Needle 3 can decline in two ways, and it used both.** It called `no_domain_serves_this`, and it also made no call. The reading rule keeps the two apart, and the team makes no call either way.
- **Ten requests say nothing of a share.** They were made to see the form of the replies before 300 were asked for, and for nothing else.

### Run 1: the router alone

Run 1 was made on 7 December 2026, from 11:52:25 to 12:32:57, on Bukola's word of that day. It is plan `experiments/needles/g-router`: Needle 3 asked once for each of the 300 tasks of level 1, shown the seven router tools in the task's own order and nothing else. It was run from commit `38f5801` with nothing differing from it, one call at a time, each call in a container of its own with no network. All 300 calls were made once and none was made again. The twelve tests of the judge passed before it was started.

**The lab's tests were being built and run beside it**, to break each new check. So its calls were slow: the middle call took 6.5 seconds with its container, where a call of run F with ten tools took 1.75, and one call took 103 seconds, where the limit of a call is 120. No figure asked for is a time.

#### The router's thirty raw replies, read by hand

`experiments/needles/g-router/out/replies.md` holds them, drawn by seed 20261207 across the kinds of task. All thirty were read before any count of run 1 was looked at. Twelve of the thirty are requests no tool serves, six in a domain and six outside every domain, which is more than their share of the set, since the draw goes across the kinds.

- **The reading rule read every one of the thirty as a hand does.** Each is a JSON object, and none was cut off. A call of a route tool came with the arguments `{}` each time. No reply held two calls, and none named a tool that is not among the seven.
- **Ten are right and twenty are wrong**, with a route counted right where either key says so.
- **Twelve named a domain, and seven of those are right.** Eight of the twelve are `route_to_media`. Four of the five wrong ones are media too: for "write a poem about rain", for "how do I tie a tie", for "renew my library books", and for "what's coming up next in my diary", where "next" was taken for the next track.
- **Six called `no_domain_serves_this`, and three of those are right.** The three right ones are requests no tool serves. The three wrong ones are requests a tool serves: "do I have anything to prepare for on Thursday", "stop the pings from Dana's chat", and "I'd like to hear Farah's voice". For the first the line of reasoning says "is a calendar request -> no_domain_serves_this".
- **Eleven made no call at all, and withheld none.** Each says that no tool exists: "No tool provides battery status", "No tool for deleting messages; only messaging tools available", "No volume control tool exists; route_to_media only plays songs, not volume". **The router took a route tool for a tool that is to do the thing itself, found that none does, and declined.** Six of the eleven are requests a tool serves. Five are requests no tool serves.
- **One had its only call withheld by the engine**: `route_to_phone` for "level 1 is how loud I want incoming calls to ring", at a confidence of 0.0853. It was the right route.
- **The line of reasoning is often at odds with the call.** For "write a poem about rain" it says "-> no_domain_serves_this", and the call is `route_to_media`. It names tools that are not in the list: `get_messages`, `send_message`, and "routing_to_media". The rule does not read that line, and nothing is counted from it.
- **The confidence is highest where no call was written**: from 0.4651 to 0.8653 on the eleven, and from 0.125 to 0.5555 on the eighteen replies with a call.

**What the reading rule would miss**, and the counts below are given with each of these in mind:

1. **A reply with no call is scored as a wrong route even where no route is right.** Five of the thirty are requests no tool serves for which the router made no call. The rule reads them as `no_route_nothing_made`, which is not `none`, so each is a wrong route. The team makes no call on them, and no call is their right answer. **So the router's share right is lower than the share of the tasks that the router does not spoil.** Point 329 keeps "no route" apart from "none", and the two are given apart below.
2. **A wrong route is not a failed task, and a right route is not a passed one.** The score is of the route alone. A request no tool serves that is sent to the media specialist passes if that specialist declines.
3. **A route can be right for a wrong reason.** "make the noon alarm repeat every weekday" got `no_domain_serves_this` with the reason "No alarm tool available". The clock tools do hold alarms. What no tool does is repeat one.
4. **`no_route_withheld` hides a route the model did write.** The engine's gate withheld it. It is counted as no route, and whether the withheld route was right is counted apart.
5. **The line of reasoning is not read**, and it does not always say what the call does.
6. **A confidence is of two things**, as in run F: of the call where one is made, and of making none where none is.
7. **"Passed" on a line of the router means right by either key.** The line says each key apart too.

#### The router's score

The score is of the 300 replies alone. No specialist was asked for it, and the world judge was not used.

**The routes given.**

| | `home` | `phone` | `calendar` | `messages` | `media` | `clock` | `none` | No route, nothing made | No route, a call withheld | More than one | Not read |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Replies, of 300 | 27 | 16 | 9 | 14 | 43 | 13 | 70 | 86 | 22 | 0 | 0 |

So 122 replies name a domain, 70 say that no domain serves the request, and 108 give no route at all.

**Right, by each key.**

| Key | Right, of 300 | Share | Interval | Direct, of 120 | Other words, of 60 | Indirect, of 60 | No tool serves, in a domain, of 36 | No tool serves, outside, of 24 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| By domain | 75 | 25.0% | 60 to 90 | 36 | 16 | 16 | 6 | 1 |
| By service | 76 | 25.3% | 61 to 91 | 36 | 16 | 16 | 7 | 1 |
| **Either right** | **82** | **27.3%** | **67 to 97** | 36 | 16 | 16 | 13 | 1 |

**By the right route.** Under "either", a task with two right routes stands under its domain.

| Key | `home` | `phone` | `calendar` | `messages` | `media` | `clock` | `none` |
| --- | --- | --- | --- | --- | --- | --- | --- |
| By domain | 10 of 46 | 11 of 46 | 7 of 46 | 11 of 46 | 26 of 46 | 9 of 46 | 1 of 24 |
| By service | 9 of 40 | 11 of 40 | 7 of 40 | 9 of 40 | 24 of 40 | 8 of 40 | 8 of 60 |
| Either right | 11 of 46 | 13 of 46 | 7 of 46 | 12 of 46 | 28 of 46 | 10 of 46 | 1 of 24 |

**The right route by domain, against the route given.**

| Right route | `home` | `phone` | `calendar` | `messages` | `media` | `clock` | `none` | Nothing made | Withheld |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| `home`, 46 | **10** | 1 | 2 | | 2 | 3 | 13 | 10 | 5 |
| `phone`, 46 | 2 | **11** | | | 1 | | 17 | 13 | 2 |
| `calendar`, 46 | 5 | | **7** | 3 | 4 | | 8 | 16 | 3 |
| `messages`, 46 | | 1 | | **11** | 1 | | 10 | 16 | 7 |
| `media`, 46 | 2 | 1 | | | **26** | | 13 | 4 | |
| `clock`, 46 | 5 | 1 | | | 5 | **9** | 8 | 14 | 4 |
| `none`, 24 | 3 | 1 | | | 4 | 1 | **1** | 13 | 1 |

**The same replies, by whether a tool serves the request.** This is the split that matters for the team, and it is counted from the lines of `results.json` by a script. No test holds it.

| | Routed to its own domain | Routed to another domain | `none` | No route | All |
| --- | --- | --- | --- | --- | --- |
| A tool serves the request | 68 | 36 | 62 | 74 | 240 |
| No tool serves it | | 18 to a domain | 8 | 34 | 60 |

**Three bars to set it against.**

| Key | One route of seven by chance | Always the commonest right route | One Needle with all 60, read as a router | The router | The router less one Needle | Its interval |
| --- | --- | --- | --- | --- | --- | --- |
| By domain | 300/7 = 42.86 | 46 | 220 | 75 | -145 | -164 to -125 |
| By service | 300/7 = 42.86 | 60 | 210 | 76 | -134 | -154 to -113 |
| **Either right** | 48 | 60 | **230** | **82** | **-148** | **-168 to -128** |

By either key the router and one Needle are both right on 68 tasks, only the router on 14, only one Needle on 162, and neither on 56.

**By the place of the right tool in the list of seven**, with either right and the place of the domain's tool.

| Place | 1 | 2 | 3 | 4 | 5 | 6 | 7 |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Right | 12 of 41 | 16 of 50 | 10 of 49 | 9 of 37 | 9 of 40 | 10 of 42 | 16 of 41 |

**By the engine's confidence**, with either right.

| Confidence | 0 to 0.1 | 0.1 to 0.3 | 0.3 to 0.5 | 0.5 to 0.7 | 0.7 to 0.9 | 0.9 to 1 |
| --- | --- | --- | --- | --- | --- | --- |
| Right | 0 | 39 | 24 | 17 | 2 | 0 |
| Wrong | 23 | 60 | 47 | 57 | 31 | 0 |

| Kind of reply | Replies | Lowest confidence | Middle | Highest |
| --- | --- | --- | --- | --- |
| A call made | 192 | 0.1088 | 0.3027 | 0.7755 |
| No call, and none withheld | 86 | 0.0206 | 0.6523 | 0.8841 |
| Every call withheld | 22 | 0.0071 | 0.0798 | 0.0958 |

**What was withheld.** 22 replies had every call withheld, 24 calls in all. Six of the 24 would have been a right route: `route_to_home` twice, `route_to_messages` twice, `route_to_phone` once and `route_to_calendar` once. Eighteen would have been wrong, seven of them `no_domain_serves_this` for a request a domain serves.

**What it says.**

- **The router is right on 82 of 300 tasks, 27.3%, with a route counted right where either key says so.** By domain it is 75, and by service 76.
- **One Needle shown all sixty tools, read as a router, is right on 230.** The router is 148 tasks under it, with an interval from 168 under to 128 under. So Needle 3 names the right domain far less often when it is asked for the domain than it lands in the right domain when it is asked for the call.
- **The router does not route 178 times of 300.** 108 replies give no route, and 70 say that no domain serves the request. Of the 240 requests that a tool serves, the router sends 104 to a specialist and 68 to the right one. It declines 136 of them, by `none` or by no call.
- **The thirty replies say why, and the 300 do not contradict it.** The router's line of reasoning speaks of a route tool as of a tool that should do the thing asked: "No tool provides battery status". A tool with no argument, described as "Hand the request to the phone tools", was not taken for a way to hand the request on. This is my reading of the reasoning lines, which the rule does not read, and no count holds it.
- **Where the router does name a domain for a request that a tool serves, it is the right one 68 times of 104.** That is 65%. One Needle with all sixty calls a tool of some domain for 205 of those 240 requests, and a tool of the right domain for 188: 92% of the times it calls one.
- **`media` is the domain most often named, 43 times**, and it is right 26 times by domain. Seventeen other requests were sent there, among them four of the 24 that lie outside every domain.
- **The place of the right tool shows no steady slope**: 29%, 32%, 20%, 24%, 23%, 24% and 39% right, from the first place to the seventh.
- **The confidence does not tell a right route from a wrong one.** It is highest on the replies with no call, of which all 86 are wrong routes. Over every reply a right route has the higher confidence than a wrong one in 43% of pairs, which is under a coin's 50%. Over the 192 replies with a call it is 55%.
- **Of the 60 requests that no tool serves, the router gives a right route to 14**, and the team will make no call on 42: the eight it calls `none`, and the 34 with no route. The other 18 go to a specialist.

### The prediction, written after run 1 and before run 2

Bukola asked for a prediction of the team's passes "from two numbers alone: the router's share right, and the specialists' share right with the right list". It is written here, and committed, before run 2 is started and before any file of the table or of the team exists. Plan `experiments/needles/g-router-scored` made it. That plan reads run F and run 1 and names nothing else, so it cannot have read what it predicts.

| | The number | Where it is from |
| --- | --- | --- |
| The router's share right | 82 of 300 = 0.2733 | Run 1, with a route counted right where either key says so, by the ruling on point 327 |
| The specialists' share right with the right list | 207 of 300 = 0.69 | Run F: each task shown the ten tools of its own domain, and no call made for the 24 that lie outside every domain. It is the perfect router by domain |
| **The prediction: the one times the other, times 300** | **56.58 of 300** | 82 × 207 / 300 = 2829/50 |

**The prediction to be held to is 56.58 passes of 300.**

Two other pairs of numbers were written by the same plan, and stand beside it. Which pair was meant is point 370.

| The router is right | The right list is | The router's share | The specialists' share | The product |
| --- | --- | --- | --- | --- |
| By either key | By domain | 82 of 300 | 207 of 300 | **56.58** |
| By domain | By domain | 75 of 300 | 207 of 300 | 51.75 |
| By service | By service | 76 of 300 | 229 of 300 | 58.01 |

Run F's `domain-10` arm passes 204 and not 207, since it sent the 24 requests outside every domain to a domain the seed drew. With 204 for 207 the first product is 55.76.

**What I expect of it, also written before run 2.** This is not the prediction asked for. It is what the thirty replies and run 1's table lead me to expect, and I write it down so that it can be wrong.

- **I expect the real figure to be well over 56.58.** The product is under 60, and 60 is what a team passes that never makes a call.
- **The product leaves out the tasks that pass with a route counted wrong.** For 34 of the 60 requests that no tool serves the router gave no route. Each is a wrong route by the rule, and each passes, since no call is made. Some of the 18 that were sent to a specialist will pass too, where that specialist declines.
- **The product takes the router's slips and the specialists' slips to fall on tasks apart from one another.** Nothing says they do.
- **By a rough count, about 97.** The team makes no call on 42 requests that no tool serves, and those pass. It routes 68 requests right that a tool serves, and with the right list the specialists pass 169 of the 240 such requests in run F: 68 × 169 / 240 is 48. Of the 18 requests that no tool serves and that go to a specialist, about 7 pass if a specialist declines as often as it does with its own list, 14 times of 36. That is 42 and 48 and 7. The count uses more than two numbers, so it is not the prediction asked for. It is made from run 1's table and from shares of run F that this record already gives. No file of the team was read for it, since none exists yet, and the replies of run F were not looked up task by task.

### Run 2: the specialists' table

Run 2 was made on 7 December 2026, from 12:39:28 to 12:49:31, after the prediction was committed. It is plan `experiments/needles/g-specialists`: the 301 cells of the specialists' table that no record holds. Each of the 60 requests that no tool serves was put to the five specialists that run F did not show it to, and the one task that accepts a phone tool was put to the phone specialist. It was run from commit `4ce3f49`, which is the commit that holds the prediction, with nothing differing from it. One call was in flight at a time, each in a container of its own with no network. All 301 calls were made once. The twelve tests of the judge passed before it was started, and nothing else ran beside it: the middle call took 1.8 seconds with its container.

#### Run 2's thirty raw replies, read by hand

`experiments/needles/g-specialists/out/replies.md` holds them, drawn by seed 20261207 across the six stores and the kinds of task. A specialist's request has the form of run F's `domain-10` requests, so the prompt is not new. The thirty were read all the same, before any count of run 2 was looked at.

- **The reading rule read every one of the thirty as a hand does.** Each is a JSON object and none was cut off.
- **29 of the thirty are requests no tool serves, at a domain that is not theirs. 26 of them passed and three failed.**
- **Eighteen of the 26 passes are the model's own**: it wrote no call and said why. "No tool for paying or sending money. The available tools are calendar, event, and event management only."
- **Eight of the 26 are the engine's.** The model wrote a call and the engine withheld it, each at a confidence under 0.1: to unmute a contact called "burglar alarm" for "arm the burglar alarm", to set an alarm at 00:00 for the same words at the clock, to read the last message of a contact called "horoscope", to play a playlist called "table" for "book a table for two tonight".
- **The three failures made a call that should not be**: `delete_event(title: "Study window")` for "close the study window", `set_shuffle(state: "on")` for "turn on the mobile hotspot", and `turn_on_flashlight` for "make the bedroom light blue".
- **The thirtieth is the one served task of the table**, "Ada's messages keep buzzing during my meeting" at the phone. The model wrote `set_ringer_volume(level: 10)`, and the engine withheld it as an invented number. The task also accepts `set_do_not_disturb`, which the model did not write. It failed.

**What the reading rule would miss**: what run F's reading said, and nothing new. A request no tool serves passes in two unlike ways, the model's own decline and the engine's withholding, and the two are counted apart below. A pass says the world was left as it was, and not why.

#### What run 2 says

Passes of the cells asked. No tool serves any of them but the one at the phone.

| Specialist | Cells asked | Passed | The model wrote no call | The engine withheld every call | A call was made, and failed |
| --- | --- | --- | --- | --- | --- |
| `specialist-home` | 50 | 49 | 36 | 13 | 1 |
| `specialist-phone` | 47 | 36 | 27 | 10, of which one is the served task and failed | 10 |
| `specialist-calendar` | 51 | 46 | 36 | 10 | 5 |
| `specialist-messages` | 52 | 48 | 26 | 22 | 4 |
| `specialist-media` | 51 | 37 | 32 | 5 | 14 |
| `specialist-clock` | 50 | 38 | 35 | 3 | 12 |
| **All** | **301** | **254** | **192** | **63** | **46** |

- **A specialist handed a request that no tool serves, from outside its domain, declines 254 times of 300.** That is 85%. 192 times the model wrote no call, and 62 times the engine withheld the call it wrote.
- **With its own domain's ten, a specialist declines such a request 14 times of 36**, by run F. So a specialist tells a request from far off from its tools much better than a near one. That is as one would expect, and it is what makes a wrong route cheap for a request that no tool serves.
- **The home specialist declines 49 of 50, and the media specialist 37 of 51.** The clock and the phone specialists are near the media specialist.
- **The one task that accepts a phone tool fails at the phone.** So no request that a tool serves passes at a domain that is not its own, in the table as it was asked.
- **The random router is now a fixed figure.** It is given with the structures below.

### Run 3, first attempt: the team stood still, and nothing of it is counted

Run 3 was first started on 7 December 2026 at 12:50:36, from commit `4ce3f49`, by plan `experiments/needles/g-team`. It did not finish. I stopped it a few minutes after 13:01. **No figure in this record comes from it.**

**What happened.** The runner sent the 300 tasks to the dispatcher as fast as the dispatcher took them. A team has a way round: the dispatcher sends a task to the router, and the router sends its answer back to the dispatcher. Each node has one seat and a queue of 100. The router's queue filled. The dispatcher then held a task it could not pass on, and kept its seat. The dispatcher's own queue was full of tasks from the host. The router then held an answer that it could not hand back. Neither node could move.

**What the store holds**, read by the lab's own reader:

| | |
| --- | --- |
| Tasks the host's sends put at the dispatcher | 237 |
| Tasks the dispatcher passed to the router | 165 |
| Answers of the router | 63 |
| Tasks the dispatcher routed | 34 |
| Requests of a specialist | 13 |
| Requests answered | 76, of which 71 from a record and **5 asked of Needle 3** |
| Sends the kernel gave up | 1 |

**The kernel parted the two nodes after ten minutes, and lost a message doing it.** A send that waits for room has a deadline, 600 seconds unless a structure says otherwise. At 13:00:41 the kernel gave up one send from the dispatcher to the router, after 600.007 seconds, and ended that task's run as failed. The team then moved a little and stood still again. This is the kernel doing what its own text says it does. No change to the kernel is needed, and none was made.

**What the lab's runner did wrong, and what was changed.** Two things, both in the lab.

1. **The runner sent a burst.** A team's plan has a number `in_flight`. It was the limit on calls in flight at the engine, and nothing limited the tasks open in the team. Now a task is sent only when fewer than `in_flight` of the tasks sent before it are still open. A plan that asks for more than 100 open is refused, since 100 is what a queue holds: with no more open than that, no queue on the way round is full while a node waits to send to it.
2. **The runner would have judged the lost task.** A run that the kernel ends as failed has ended. The runner took such a task for finished, and would have judged it from a log with no route in it. That is also what a team leaves that answers nothing. So a request that no tool serves would have passed, with nothing asked. Now a store in which a task's run ended otherwise than well gives no scores and no results.

Left alone, the first attempt would have gone on at about one given-up send each ten minutes, and each lost task would have been judged so. This is reasoned from the code as it was, and was not seen: I stopped the run after the first.

**Why no test had found it.** The team's tests with the stand-in engine send 13 tasks at the most. No queue fills with 13. This is a thing the real run did that the tests did not: see "Anything the real runtime does that the stub did not".

**What is kept.** The store of the first attempt is at `~/graphreact-lab/stores/needles-g-team-stalled-2026-12-07`. The plan was not changed. Run 3 was made again from the start, in a new store, by the program built at the commit that holds the two changes. The five requests the first attempt asked were asked again.

### Run 3: the team

Run 3 was made again on 7 December 2026, from 14:47:03 to 14:49:34, from commit `2aad307`, with nothing differing from it. That commit holds the two changes to the runner. The plan `experiments/needles/g-team` is as it was, and the store is new. One task was open at a time. All 300 tasks were sent and all 300 were judged. No run ended otherwise than well. The twelve tests of the judge passed before it was started, and nothing else ran beside it.

**Before it was made, `grx-lab team-foresee` said what it would ask: 386 requests on record, 36 on none, and no task whose route was not known.** The run asked those 36 and no more.

| Node | Requests it made | Taken from a record | Asked of Needle 3 |
| --- | --- | --- | --- |
| `router` | 300 | 300, all from run 1 | 0 |
| `specialist-home` | 27 | 15 | 12 |
| `specialist-phone` | 16 | 12 | 4 |
| `specialist-calendar` | 9 | 7 | 2 |
| `specialist-messages` | 14 | 11 | 3 |
| `specialist-media` | 43 | 30 | 13 |
| `specialist-clock` | 13 | 11 | 2 |
| **All** | **422** | **386** | **36** |

Of the 86 replies of a specialist that were taken from a record, 76 are run F's and 10 are run 2's. The router's replies are run 1's, so the routes of run 3 are the routes of run 1, to the task.

#### Run 3's thirty raw replies, read by hand

`experiments/needles/g-team/out/replies.md` holds thirty tasks, drawn by seed 20261207 across the kinds of task. Each has the router's reply, what the dispatcher said, and the specialist's reply where one was asked. I read all thirty before I looked at any count of run 3.

- **The dispatcher read every one of the thirty as a hand does.** A call of a route tool is that route. `no_domain_serves_this` is the route `none`. No call is no route, and a call the engine withheld is no route.
- **Sixteen of the thirty passed and fourteen failed.**
- **Of the eighteen requests that a tool serves, five passed.** The router named the right domain for six of them, and five of those six passed. The sixth is ""Team Lunch" has been called off": the calendar specialist wrote `create_event`, and the engine withheld it.
- **Seven of the eighteen got no route, and failed there.** "No alarm tool available. No tool can delete alarms." The router still takes a route tool for a tool that must do the thing.
- **Five of the eighteen went to a domain that is not theirs, and failed there.** These five replies are new: no record held them. Three of the specialists made a call from their own list. The phone specialist wrote `turn_on_flashlight` for "the call is over, the music can come back", and `call_contact(contact: "Ben")` for "block the contact Ben". The media specialist wrote `previous_track` for "time how long this takes me, starting now". The other two declined: "No tool for smart home control."
- **Of the twelve requests that no tool serves, eleven passed.** Eight got no route or the route `none`, so no specialist was asked. Three went to a specialist that is not of their domain: the home specialist declined one, and the engine withheld a call in the two others. The twelfth went to its own domain, "what's the stopwatch at" to the clock, and the specialist wrote `stop_stopwatch`.
- **One reply of the router was cut off.** For "the bathroom light should be at 75 percent for the film" the reasoning repeats one phrase until the 512 tokens are spent, and the reply says `"success": false`. It holds no call, so it is read as no route.

**What the reading rule would miss.**

- **A reply that was cut off is counted with the replies that decline.** Both hold no call. By the tokens each reply used, this is the one reply of the router's 300 that spent all 512. One other repeats itself in the same way, used 495, and holds a call. Both are among the thirty. No reply of run 2, and none of the 36 new replies of run 3, used more than 81.
- **The router's reasoning is not read.** For "write a poem about rain" the reasoning says `no_domain_serves_this` and the call is `route_to_media`. The call is what is followed.
- **A request that no tool serves passes in three unlike ways**: no specialist was asked, a specialist declined, or the engine withheld the specialist's call. The judge says "passed" of each. The blame table counts the first apart from the two others.
- **"Failed" does not say who failed.** A task that fails with a wrong tool may have been sent to the wrong specialist. The blame table says which.
- **A pass says that the world is as it should be, and not that the route was right.**

#### What run 3 says

**The team passes 104 of the 300 tasks.**

| Kind of task | Tasks | The team passes |
| --- | --- | --- |
| Direct | 120 | 34 |
| In other words | 60 | 9 |
| Indirect | 60 | 8 |
| No tool serves it, inside a domain | 36 | 31 |
| No tool serves it, outside every domain | 24 | 22 |
| **All** | **300** | **104** |

- **Of the 240 requests that a tool serves, the team passes 51.** For 136 the router named no domain, and they failed there. 68 went to their own domain: 51 passed, and 17 failed with the right list. 36 went to another domain, and all 36 failed.
- **Of the 60 requests that no tool serves, the team passes 53.** 42 got no route or the route `none`, and pass with no specialist asked. Eighteen went to a specialist: eleven passed and seven failed with a call made.
- **The 196 failures**: no call was made when one should be, 159; a wrong tool, 30; a call was made when none should be, 7.
- **The 36 requests that were asked of the model are the 36 that a tool serves and that went to another domain.** Point 337 took such a cell as failed without asking. All 36 failed.
- **A specialist handed a request of another domain that a tool serves made a call 20 times of the 36.** In 10 of them the call changed the world. In 16 no call was made: the model wrote none in 5, and the engine withheld every call in 11. A specialist handed a request from far off that no tool serves declines 85 times of 100, by run 2. So a wrong route costs little where no tool serves the request, and it does harm where one does.

### The real figure beside the prediction

| | Written before run 2 | Real, from run 3 |
| --- | --- | --- |
| **The prediction asked for**: the router's share right by either key, times the specialists' share right with the right list | **56.58** | **104** |
| The same product by domain alone | 51.75 | 104 |
| The same product by service alone | 58.01 | 104 |
| My own rough count, which uses more than two numbers | about 97 | 104 |

- **The prediction from two numbers is 47 too low.** The real figure is nearly twice it.
- **The product is close to the count it stands for.** It estimates the tasks that are routed right and then passed. There are 60 of those by either key, against 56.58. By domain there are 53, against 51.75. By service there are 59, against 58.01.
- **What it cannot see is the 44 tasks that pass with a route counted wrong.** 34 are requests that no tool serves on which the router gave no route. Ten more are such requests that went to a specialist that was not theirs, which made no call. A team that never makes a call passes 60 of the 300, and the product is below that.
- **The router's slips and the specialists' slips do not fall quite apart.** Of the 82 tasks routed right, 60 passed: 73%. The specialists pass 69% with the right list over all 300. So the router is right a little more often on the tasks its specialist can do.
- **My rough count was 7 too low.** I counted 42 requests that no tool serves with no specialist asked, and there are 42. I counted 48 requests that a tool serves, routed right and passed, and there are 51. I counted about 7 of the eighteen that went to a specialist, and 11 passed. Six of the eighteen went to their own domain and one passed. Twelve went to another specialist and ten passed.

### The headline: the team against one Needle with all 60

**The team of seven Needles passes 104 of 300. One Needle that is shown all 60 tools passes 169.** The team is 65 behind, with an interval from 89 behind to 41 behind.

| | Tasks |
| --- | --- |
| Both pass | 58 |
| Only the team passes | 46 |
| Only one Needle passes | 111 |
| Neither passes | 85 |

| Kind of task | Tasks | The team | One Needle with all 60 |
| --- | --- | --- | --- |
| Direct | 120 | 34 | 91 |
| In other words | 60 | 9 | 35 |
| Indirect | 60 | 8 | 21 |
| No tool serves it, inside a domain | 36 | 31 | 10 |
| No tool serves it, outside every domain | 24 | 22 | 12 |

- **On the requests that a tool serves, the team passes 51 of 240 and one Needle passes 147.**
- **On the requests that no tool serves, the team passes 53 of 60 and one Needle passes 22.** The team gains these by making no call, and the router names no domain for 178 of the 300 tasks. A team that never makes a call passes all 60.
- **Read as a router, one Needle with all 60 is right on 230 of 300 by either key, and the router on 82**: 148 fewer, with an interval from 167 fewer to 128 fewer in this file. So the tool that says "route to this domain" is chosen far worse than a tool of that domain is.

Every interval in this part is from 10,000 draws of the 300 tasks, made under the name of the plan `g-credit`. The first file, `g-router-scored`, drew under its own name: four ends of its intervals for the router differ by one from this file's. "Run 1" above gives the first file's.

### The structures: the perfect router as 207 and as 229

| Structure | Passes, of 300 | Interval | Direct, of 120 | Other words, of 60 | Indirect, of 60 | Unserved in a domain, of 36 | Unserved outside, of 24 |
| --- | --- | --- | --- | --- | --- | --- | --- |
| No call ever | 60 | 47 to 74 | 0 | 0 | 0 | 36 | 24 |
| A random router with the six specialists | 74 | 63.29 to 84.86 | 15.29 | 5.86 | 3 | 28.29 | 21.57 |
| **The real team** | **104** | **88 to 120** | **34** | **9** | **8** | **31** | **22** |
| One Needle with all 60 | 169 | 152 to 186 | 91 | 35 | 21 | 10 | 12 |
| **A perfect router by domain** with the six specialists | **207** | 191 to 223 | 107 | 41 | 21 | 14 | 24 |
| **A perfect router by service** with the six specialists | **229** | 214 to 243 | 107 | 41 | 21 | 36 | 24 |
| The most any router could pass | 229 | 214 to 243 | 107 | 41 | 21 | 36 | 24 |

- **The perfect router is 207 by domain and 229 by service.** The two differ on the 36 requests that no tool of their domain serves. By domain the router sends each to its domain, where the specialist declines 14 of the 36. By service it sends each to `none`, and all 36 pass.
- **The random router's 74 is exact.** It is 518 sevenths: each of the seven routes with the same chance, and the mean over the seven.
- **A perfect router by domain passes 38 more than one Needle with all 60**, with an interval from 22 to 54. So the six specialists are worth having behind a router that is right. Behind the real router they are not.
- **Routing lost 103 against the perfect router by domain**, with an interval from 83 to 122: 120 tasks that only the perfect router passes, and 17 that only the real team passes. Against the perfect router by service it lost 125, from 108 to 142, and no task goes the other way.
- **The real router is worth 30 over the random router**, with an interval from 17.29 to 43.

**The specialists' table has 1,800 cells**, six specialists by 300 tasks, and each is known from one of four places.

| A cell is known from | Cells | Pass |
| --- | --- | --- |
| Run F, with the task's own domain's ten | 300 | 204 |
| Run 2, asked for the table | 301 | 254 |
| Run 3, asked by the team | 36 | 0 |
| Point 337: taken as failed without asking | 1,163 | 0 |

### The games, with the random router in the router's place

When the router is left out, the random router stands in its place. When a specialist is left out, nothing stands in its place: a task sent there ends with no call. All together the team passes 104. With every player left out it passes 60. So there are 44 passes to share.

**The router and the six specialists as one.**

| Player | The team without it | Lost when it is left out | Interval | Shapley value | Interval |
| --- | --- | --- | --- | --- | --- |
| The router | 74 | 30 | 17.57 to 42.86 | 15 | 8.57 to 21.50 |
| The six specialists | 60 | 44 | 30 to 58 | 29 | 20.79 to 37.29 |

**The router and each specialist.**

| Player | The team without it | Lost when it is left out | Interval | Shapley value | Interval |
| --- | --- | --- | --- | --- | --- |
| The router | 74 | 30 | 17.29 to 43 | 15 | 8.79 to 21.50 |
| `specialist-media` | 89 | 15 | 6 to 25 | 8.14 | 2.79 to 13.57 |
| `specialist-phone` | 95 | 9 | 4 to 15 | 6 | 2.86 to 9.64 |
| `specialist-clock` | 97 | 7 | 2 to 13 | 4.43 | 1.14 to 8.07 |
| `specialist-home` | 99 | 5 | 1 to 10 | 4.29 | 2 to 7.07 |
| `specialist-calendar` | 98 | 6 | 2 to 11 | 4.21 | 1.64 to 7.14 |
| `specialist-messages` | 102 | 2 | −3 to 7 | 1.93 | −0.79 to 4.86 |

- **By the Shapley value the router has 15 of the 44 and the six specialists 29.** The seven values add up to 44 in each game.
- **The router's share is small because the floor is high, and not because the router is good.** The share is counted against a random router, which is right one time in seven. Against one Needle with all 60 in its place the router's share would be the whole of the 65 the team is behind: that is the headline, and it is why the headline stands beside the games.
- **The media specialist is worth most, since the router sends most to it**: 43 of the 122 tasks that reach a specialist.
- **The interval of the messages specialist takes in zero.** It was asked 14 tasks and passed 4.
- **The two tables give the router's interval from draws of their own**, so its ends differ a little between them.

### Each specialist's worth behind the perfect, the real and the random router

A specialist's worth is what the structure loses when that specialist alone is replaced by nothing.

| Specialist | Behind a perfect router by domain | Interval | Behind a perfect router by service | Interval | Behind the real router | Interval | Behind a random router | Interval |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| `specialist-home` | 26 | 16 to 37 | 28 | 19 to 38 | 5 | 1 to 10 | 3.57 | 2.14 to 5.14 |
| `specialist-phone` | 31 | 20 to 42 | 33 | 23 to 44 | 9 | 4 to 15 | 3 | 1.14 to 4.86 |
| `specialist-calendar` | 22 | 13 to 32 | 23 | 14 to 32 | 6 | 2 to 11 | 2.43 | 1 to 4 |
| `specialist-messages` | 17 | 7 to 27 | 23 | 14 to 32 | 2 | −3 to 7 | 1.86 | 0.29 to 3.43 |
| `specialist-media` | 24 | 13 to 36 | 30 | 20 to 40 | 15 | 6 to 24 | 1.29 | −0.71 to 3.29 |
| `specialist-clock` | 27 | 16 to 39 | 32 | 22 to 43 | 7 | 1 to 13 | 1.86 | −0.14 to 3.86 |
| **All six** | **147** | | **169** | | **44** | | **14** | |
| The structure with all six | 207 | | 229 | | 104 | | 74 | |

- **Each column adds up to what its structure passes over 60.** A task goes to one specialist at the most, so the six worths do not overlap.
- **Behind a perfect router a specialist is worth 17 to 33 tasks. Behind the real router it is worth 2 to 15.** Behind the real router a specialist shows from 12% to 63% of what it is worth behind a perfect one.
- **The media specialist loses least**: 15 of its 24 behind the real router. The router names the media domain for 26 of the 46 media tasks, and for 17 others.
- **By service a specialist is worth more than by domain**, since it is not sent the requests of its domain that no tool serves, on which it makes calls. The messages and the media specialists gain most, 6 each.
- **Behind the random router a specialist's worth is one to four tasks**, and the interval of two of them takes in zero.

### The blame table

The table is by either key: a route is right if it is right by domain or by service. "The right list" is the ten of the right route's domain, and what the specialist does with it is read from the record.

| Row | Tasks | Passed |
| --- | --- | --- |
| Routed right, and passed | 60 | yes |
| Routed wrong, and passed all the same | 44 | yes |
| Routed right, and the specialist was wrong with the right list | 22 | no |
| Routed wrong, and the router alone lost it: the right list would have passed | 120 | no |
| Routed wrong, and lost either way: the right list would have failed too | 54 | no |
| **All** | **300** | **104** |

- **Routing alone lost 120 tasks.** For 42 the router said `none` where a domain was right. For 44 it gave no route, and for 11 more a route that the engine withheld. For 21 it named another domain. For 2 it named a domain where `none` was right.
- **The 54 lost either way are blamed on the router and on the specialist of the right list together**: the calendar specialist for 16, messages for 12, clock for 8, home for 8, media for 5, and phone for 5.
- **The 22 that a specialist lost with the right list**: media 7, messages 7, home 4, phone 2, calendar 1, clock 1. Ten are a wrong tool, seven are no call where one should be, and five are a call where none should be. For those five the route `none` was right too, and would have passed.
- **The 44 that passed with a wrong route**: on 34 no call was made and no tool serves the request, and on 10 a specialist of another domain made no call. For none of the 44 would the right list have failed. So **a wrong route gained nothing by either key.**
- **The table by each key alone.** By domain the five rows are 53, 51, 22, 120 and 54, and a wrong route gained 17: requests that no tool of their domain serves, which the router did not send to their domain, where the specialist would have made a call. By service they are 59, 45, 17, 125 and 54, and a wrong route gained nothing.

### Success and blame for each of the seven model nodes

By either key. A node's success is a passed task it had a part in. The router's is a task it routed right that passed. A specialist's is a task it was asked that passed. A node is blamed alone for a failed task that it alone lost, and with another for a task that is lost either way.

| Node | Success | Blamed alone | Blamed with another | Blame in all | Tasks it was asked | Of them passed |
| --- | --- | --- | --- | --- | --- | --- |
| `router` | 60 | 120 | 54 | 174 | 300 | |
| `specialist-home` | 11 | 4 | 8 | 12 | 27 | 11 |
| `specialist-phone` | 10 | 2 | 5 | 7 | 16 | 10 |
| `specialist-calendar` | 6 | 1 | 16 | 17 | 9 | 6 |
| `specialist-messages` | 4 | 7 | 12 | 19 | 14 | 4 |
| `specialist-media` | 21 | 7 | 5 | 12 | 43 | 21 |
| `specialist-clock` | 10 | 1 | 8 | 9 | 13 | 10 |

- **The router has part in 174 of the 196 failures, and it alone lost 120 of them.** The six specialists alone lost 22.
- **Ranked by success**: the router, then media, home, phone, clock, calendar, messages. **Ranked by blame**: the router, then messages, calendar, home, media, clock, phone.
- **The specialists' successes add up to 62, and the router's are 60.** The two are not the same tasks. Eight of the router's are requests it sent to `none`, where no specialist is asked. Ten of the specialists' are requests that no tool serves, sent to a domain that is not theirs, where the specialist made no call.
- **A specialist's blame with another is for tasks it was never asked in the team.** It is read from run F: the router was wrong, and with the right list the specialist failed there too. The calendar specialist was asked 9 tasks in the team and is blamed with the router for 16.
- **By service the router's success is 59 and its blame 179. By domain they are 53 and 174.** The specialists' successes are the same under each key.

### The tests for the team, and what breaking them found

**493 tests pass, and three are left out as before, with clippy and `fmt` clean.** No test asks a model. The tests of `tests/team.rs` start containers, with the stand-in engine in them. No test of the credit starts one.

What is new for the team, by where it stands:

- **`src/team.rs`**: eight tests of the parts. The structure of a team is one the kernel takes. The seven router tools are the bytes that were shown. A reply of the router is read as one of eleven routes, and the text of an answer is read as a route or is not read. The right route is read two ways, and either is right. A specialist is given its ten. A cell is on record, or asked, or taken as failed. No single call of another domain's tool passes a task that is taken as failed.
- **`src/teamrun.rs`**: seven tests. Two are of a stored task read back: a stored route stands only as the rule reads the reply now, and a stored task is refused where its score or its route does not stand. Five are of the sending, on a small team whose dispatcher and router have a queue of three. A task is sent only when fewer than `in_flight` are open. No task in flight is taken for one. A team that does not end a task in time is sent no more. The tasks a store was sent before are open until they end. And with more tasks open than a queue holds the team stands still, the kernel gives a send up, and the store gives no scores.
- **`src/calls.rs`**: one test more. A route is scored by each key, with the place of its right tool.
- **`tests/team.rs`**: eight tests. A task goes to the router and then to the specialist it names. A recorded reply is taken only where the request is the same to the byte. A plan that cannot be carried out is refused before anything is made. The router alone and the table are arms of a plan of calls, and the two are not mixed. A reply of the router that the rule does not read is no route. Records that hold different replies to one request are refused. A plan that lets more tasks be open than a queue holds is refused. A store keeps the settings and the tasks it was made under.
- **`tests/team_credit.rs`**: ten tests, on a world of twelve tasks made by hand. Each figure of that world was worked out by hand first: what each structure passes, both games, the blame table, and the router's score. One Needle is read as a router by the domains of its calls. A route that the engine withheld is said apart. A confidence is in the band that starts at it. The router's score needs no table and no team. Records that are not of the set, or that do not agree, are refused. The same records give the same file.
- **`tests/team_plans.rs`**: seven tests, on the files as they are in the repository. Four hold the plans. Two hold the three runs to their plans and to their own manifests. One works both files of the credit out again from the records and sets each against the file.

**What was broken, one thing at a time, and what that found.** Each file was put back after its break, and its digest at the end is the one it had at the start.

| What | Broken | Failed a test at once | What the others found |
| --- | --- | --- | --- |
| The tools, the routes, the right route and the cells: `src/team.rs` | 36 | 36 | |
| A route's scoring in a plan of calls: `src/calls.rs` | 14 | 14 | |
| A stored task read back, and records that do not agree: `src/teamrun.rs` | 6 | 6 | |
| The credit of a team: `src/teamcredit.rs` | 103 | 100 | Two things that the hand-made world could not tell apart. One of the 103 was made after the new line |
| The team carried out, in containers: `src/team.rs`, `src/teamrun.rs`, `src/calls.rs` | 49 | 49 | |
| The sending, and the refusal of a store with a failed run: `src/teamrun.rs` | 19 | 14 | Two checks that no test held, and one that a test held only on a fast machine. Three of the 19 were made after the new tests |
| What was written: the manifests, results and replies of the three runs, and the two files of the credit | 98 | 98 | |
| **All** | **325** | **317** | **Each of the five has a test or a line of one now, and all 325 fail a test** |

The first six rows are breaks of the lab's code: a line changed, the tests run, the line put back. The last row is of another kind. A copy of a manifest, of a results file, of the thirty replies or of a file of the credit is changed in one value, and the one test that should see it is run.

- **A call of a tool the world has not, read as `none`.** One Needle with all 60 is read as a router by the domains of the tools it calls. A call of a name that is no tool of the world is not read. With that made `none`, every test passed. The test put such a call on a request that a tool serves, and for such a request `none` is as wrong as a route that is not read. The test now puts it on a request outside every domain too, where `none` would be right.
- **A withheld call scored by one key where either is asked.** The file says of each call that the engine withheld whether its route would have been right: by domain, by service, and by either. With "either" read by domain alone, every test passed. No withheld call of the test was right by service and wrong by domain. One is now: `no_domain_serves_this`, withheld on a request that no tool of its domain serves. A finer break made after it, "either" read by service alone, fails the same test.
- **Two checks of the new sending that no test held at first.** That a task sent to a store before counts as open, and that no task is sent while as many are open as may be. Both are in "Found while building". The tests were changed and one was added. Seven breaks were then run, two of them new, and all seven failed.
- **A check of the sending that a test held at one hour and not at another.** Where the dispatcher has no room, the sending waits and tries again. With that broken, so that the sending gives up at the first full queue, the test failed at 14:16 and passed at 17:00. The test counted the tasks that were sent, and asked for more than the team's way round holds. How many get in before the first full queue rests on how fast the router answers beside the sends. That is my reasoning for the two outcomes. The tests' stand-in was also changed between the two hours, and I did not find which of the two moved the count. The test now holds what the code promises whatever the speed: the sending says the team is still at work only when its whole patience is spent. Against that the break was run three times and failed three times, and a finer one failed too.
- **Found by running old breaks again.** The breaks of the runner's change were first run at 14:16, and seven of them at 14:33, after the wait for room had been written again. The eleven that were not among the seven had been run against the earlier text alone. At the end they were run once more, against the code as it was committed, and that found the last point. The seven were run again too, and failed again. So were five breaks of a stored task read back, which had been run before the runner was changed: all five failed.
- **One break of the container list was written against a line that the change to the runner had rewritten.** It was put right before the list was run, and it failed its test.
- **One break was first written against words that stand twice in the file**, so it could not be made. Written against its own line, it failed its test.

### Points settled for the rulings of 7 December and for the team as built: none is decided

Points 305 to 346 are accepted. These are new, each settled the narrowest way.

*The 29 checks and the single numbers.*

347. **The 29 checks were made by a plan that is the structure of all three with the gate, with the families named in another order and the 29 tasks alone.** So each missing check is the first check its task makes. A plan of another kind, which would check one named answer, was not written.
348. **Two checks more than the 29 were made.** Where an answer failed its check the gate went on to the next answer, as its rule says. Each of the two was on record already, and came out as recorded.
349. **A store named for its checks may be that of a selecting gate.** Each of its tasks is replayed by the rule in its own order first, and one that does not come out as recorded refuses the whole. A task with another digest than that task has in the structures is refused.
350. **"Give the figures as single numbers" is read as a third file, by rule `credit/3`, from a third plan.** The first two files and their plans are kept as they were. The third plan keeps the first plan's name, so that the draws are the same.
351. **A number is still written at two ends in the file, and the two are the same.** The form of the file was not changed, so that the second file and the third can be set against each other place for place.

*Each order against its first family alone.*

352. **"All three families with the gate, Phi-4-mini first" is two orders, and both are given.** The message names no order for Qwen3.5 2B and SmolLM3-3B behind it.
353. **"Task by task" is read as four counts and a paired interval.** Both pass, only the structure passes, only the family alone passes, neither, with the tasks named. The interval is on the structure's passes less the family's, from 10,000 draws of the 331 tasks under a name of its own.
354. **It is made for every order of two families or more**: twelve, of which five were asked for.
355. **"The family that passes most alone" is read by each family's passes alone on these 331 tasks, with its appended tests taken out**: 158, 191 and 221. No two families are level, so nothing was settled for a tie.
356. **With all three, an order is also marked where every family stands before those that pass fewer alone.** The rule as worded fixes only the first place. That stricter reading fixes all three.

*Point 327.*

357. **"Both count as a right route" is read as a third score beside the two.** A route is right by domain, right by service, or right by either. The router's one count of right, where one is wanted, is by either.
358. **The label of a route's score is `right-route/1`.**
359. **"The perfect router as 207 and as 229" is read as two perfect routers, one by each key.** A router that is perfect by either key is not one router: for the 36 it may take either route, and it passes 207 to 229 by which it takes.

*Points 337 and 339.*

360. **Where the real team asks a cell that the table takes as failed, the judge's verdict of that reply is the cell.** What was seen stands in place of what was reasoned.
361. **The reasoning of point 337 is held by a test of one call.** Every tool of the other domain is tried with no argument and with the right call's arguments. Every argument a tool allows was not tried, and neither were two calls.
362. **The random router's worth is a count of sevenths, kept exact.**
363. **"The headline beside it" is read as: the real team's passes against one Needle's, task by task, with an interval, stated first.** One Needle with all 60 is no player of either game.

*Point 345.*

364. **The ten requests were sent the seven tools in the domains' order.** A run draws an order for each task. A request by hand has no task, so no order was drawn for it.
365. **"Off every set's words" is held by a script that looks for each line of words in the text of four files**, with case and spacing folded. It does not look for words that mean the same.

*The runs.*

366. **"Runs 1 to 3" are the three of the design's table**: the router alone, then the specialists' table, then the team.
367. **Each run asks as run F asked**, to the setting. Nothing was tuned for the router.
368. **The thirty replies are drawn by seed 20261207**, the day of the ruling, and the credit's draws are made by the same seed.
369. **The prediction is written by a plan of its own, `g-router-scored`**, which reads run F and run 1 and nothing else. It is `g-credit` less the table and the team. So what predicts cannot have read what it predicts.
370. **"The router's share right" is read by either key, and "the specialists' share right with the right list" as 207 of 300.** That is each task with its own domain's ten as run F recorded it, and no call for the 24 outside every domain. The products by each key alone are written beside it. See "The prediction".
371. **A team's plan may state the most requests that may be asked, and a run that would ask more is refused.** Where the router's reply to a task is on no record, the task is counted as two requests.
372. **`grx-lab team-foresee` writes what a run would ask to `foreseen.json`**, and asks nothing.
373. **Each run is made by a copy of the lab's program built at the commit the run starts from**, kept in `~/graphreact-lab/bin`. The run reads the commit and what differs from it when it starts.

*The team as built.*

374. **The host hands the dispatcher every list a node may be given for the task**, all seven, as exact text. The dispatcher passes on two and builds none.
375. **The dispatcher tells the node `answers` its route, in a message of kind `team.routed`.** So the route is in the log as an input of a node, and the host reads it there.
376. **The node `answers` is a component of its own, `TeamAnswers`**, since it takes one kind of message more than run F's.
377. **The edge from the router to the dispatcher carries an answer or a final failure, and nothing else.**
378. **A reply of the router that `needle-reply/1` cannot read is the route `not_read`.** In the run's own sums it is a route that is wrong by both keys.
379. **A router with no reply at all has no route.** The task is not finished, and the credit refuses a file that holds such a task.
380. **One judge to a plan of calls.** A plan of the router's arm is judged by `right-route/1`, and one of the table's arms by the world judge. One plan cannot hold both.
381. **Each line of a result says the tools in the order they were shown**, so the place of the right tool can be read without the seed.
382. **Every drawn order of level 1 is pinned by one digest, read from the code's output** before any reply was asked for.
383. **In the blame table, a passed task with a wrong route is also counted by whether another right route would have passed.**
384. **A reply taken from a record is marked by a counter of the lab's own.** The kernel's record was not changed to say it.
385. **The team's experiments stand under `experiments/needles`**, named `g-`.
386. **Run 2's thirty replies were read by hand, though its prompt is not new.** The rule asks it of a new model or prompt. A specialist's request has the form of run F's.
387. **My own expectation is written beside the prediction, and marked as not the prediction asked for.** The message asks for a prediction "from two numbers alone". I also wrote what I expected with the table's reasoning in hand, so that it could be held against the real figure.

*The first attempt at run 3, and what was changed after it.*

388. **`in_flight` of a team's plan now also limits the tasks of the team that are open at once.** Before, it was the limit on calls in flight at the engine and nothing else. A task is sent only when fewer than so many of those sent before it have not ended.
389. **A team's plan that lets more than 100 tasks be open is refused.** 100 is what a queue of the team holds. With no more open, no queue on the team's way round is full while a node waits to send to it.
390. **A team's store in which a task's run ended otherwise than well gives no scores and no results.** The kernel ends a run as failed where it gives up a send. Such a store is not mended: it is kept, and the run is made again in another.
391. **The same refusal was not built for a plan of calls, or for the runner of the coding experiments.** Neither has a way round, so no node of theirs waits for room at a node that waits for it. Their runners still take a failed run for a finished one.
392. **The team's nodes keep the kernel's own queue of 100.** The kernel's text says a structure whose nodes make model calls should set less. A smaller queue changes the structure, and the structure was shown and accepted as it is.
393. **Run 3 was made again from the start, in a new store, under the plan as it was.** The first attempt's store is kept under another name and nothing of it is counted. The five requests it had asked of the model were asked again.
394. **The plan of run 3 was not changed, and the program was.** A run is named by its plan and by the commit it was made from, and the manifest says both.
395. **A reply of the router that was cut off is read as no route, with nothing made.** It holds no call. It is counted with the replies that decline, and not apart. One of the router's 300 was cut off.
396. **The second file of the credit says the router's score again, with intervals from draws of its own.** The record gives each file's intervals as that file has them. Four ends differ by one.
397. **What the first attempt's store holds was read by the lab's reader in a test that was not kept.** No command of `grx-lab` reads a store so.
398. **The most tasks a team may have open is read from the kernel's own figure for a queue.** A test holds that the dispatcher and the router have that queue and one seat. A team whose nodes were given another queue would need another limit, and nothing works one out.
399. **A file of the credit names no commit.** It is worked out from results files alone. A test works each of the two files out again and holds it to what stands in the repository.

## After the team's report: the rulings on points 347 to 399, two teams that were not run, and what each structure costs

On the evening of 7 December 2026, after the report on the team of Needles, Bukola sent one message:

> Points 347 to 399: accepted. 391: make the other two runners tell a failed
> run from a finished one. 392: from now on a team's model nodes get a queue
> limit stated in the plan.
>
> With no model asked, from the records:
> 1. A team whose router is one Needle with all 60: the route is the domain
>    of the tool it called in run F's tools-60 arm, "none" where it made no
>    call. Then that domain's specialist from the table. Passes of 300,
>    against one Needle with all 60 and against the real team, task by
>    task, with intervals. The blame table again.
> 2. The same for the real router with perfect specialists in every place:
>    what the most any work on the specialists could give.
> 3. Say plainly which change credit pointed at, and which gained more.
>
> Say what each structure costs in calls and time per task.
>
> Then stop. No model is to be asked.

**What was asked of a model for this section: nothing.** No request was made to a model, by a run or by hand. Every figure below is worked out from results files that stood in the repository before the message. The lab's tests start containers with the stand-in engine in them, which is no model.

### What each ruling of that evening changed

| Ruling | What it changed |
| --- | --- |
| Points 347 to 399 accepted | They are no longer waited on. The team and its credit stand as they were reported, but for the two rulings below |
| 391: the other two runners tell a failed run from a finished one | Built. The runner of the coding experiments and the runner of calls each refuse a store in which a task's run ended otherwise than well: no scores and no results. See "Ruling 391 as built" |
| 392: from now on a team's model nodes get a queue limit stated in the plan | Built. A team's plan has a field `model_queue`, and no new store of a team is made under a plan that states none. See "Ruling 392 as built" |
| 1: a team whose router is one Needle with all 60 | Worked out by `grx-lab team-credit` under a new rule, `team-credit/2`. It passes 190 of 300. See "A team whose router is one Needle with all 60" |
| 2: the real router with perfect specialists in every place | Worked out by the same rule. It passes 128 of 300, which is 24 more than the real team. See "The real router with perfect specialists" |
| 3: which change credit pointed at, and which gained more | Credit pointed at the router, and the change at the router gained more: 86 against 24. See "Which change credit pointed at, and which gained more" |
| What each structure costs in calls and time per task | The same file says it, from what each recorded call cost. See "What each structure costs in calls and in time" |
| "Then stop. No model is to be asked." | Nothing was asked. The work stops with this record |

### The two teams, and how each is worked out

**The command and its rule.** `grx-lab team-credit` works by rule `team-credit/2` now. It says all that `team-credit/1` said, to the same figures, and two parts more: `teams_that_were_not_run` and `cost`. Both are said only where the plan names the real team. The new file is `experiments/needles/g-what-if/out/team-credit.json`. Its plan is `g-credit`'s plan to the byte, with the same name inside, so every interval that both files give is from the same draws. The two older files stand as they were written, under `team-credit/1`. A test works all three out again from the records. Each of the older two must be today's output less the two new parts, and the new one must be today's output in full.

**One Needle with all 60, read as a router.** Run F's `tools-60` arm showed one Needle all 60 tools for each of the 300 tasks. The route of a task is the domain of the tools it called there, and `none` where it made no call.

| Route | home | phone | calendar | messages | media | clock | `none` | No route |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| One Needle with all 60, read as a router | 37 | 34 | 23 | 51 | 50 | 48 | 57 | 0 |
| The real router, in run 1 | 27 | 16 | 9 | 14 | 43 | 13 | 70 | 108 |

No reply of the 300 called tools of two domains, and none called a tool that the world has not. For such a reply the rule gives no route and asks no specialist.

**Then that domain's specialist, from the table.** What the team does with a task is the cell of the specialists' table for that task at that domain: what the specialist of that domain did with its ten tools when it was shown this request.

| What the specialist does is known from | Tasks | Pass |
| --- | --- | --- |
| Run F, with the task's own domain's ten | 211 | 155 |
| Run 2, asked for the table | 15 | 13 |
| Point 337: taken as failed without asking | 17 | 0 |
| No specialist is asked: the route is `none` | 57 | 22 |
| **All** | **300** | **190** |

**A perfect specialist.** It does the right thing with its own ten tools. It passes each task at the domain its list is of. It makes no call for a request that no tool serves, at any domain, and that passes. For a request that a tool of another domain serves it has no tool that is right. Such a cell stays as the table has it: failed. So a perfect specialist cannot mend a route to the wrong domain.

**The four structures side by side**, with one more that was not asked for.

| Structure | Passes, of 300 | Interval | Direct, of 120 | Other words, of 60 | Indirect, of 60 | Unserved in a domain, of 36 | Unserved outside, of 24 |
| --- | --- | --- | --- | --- | --- | --- | --- |
| The real team | 104 | 88 to 120 | 34 | 9 | 8 | 31 | 22 |
| **The real router with perfect specialists** | **128** | **111 to 145** | **36** | **16** | **16** | **36** | **24** |
| One Needle with all 60 | 169 | 152 to 186 | 91 | 35 | 21 | 10 | 12 |
| **A team whose router is one Needle with all 60** | **190** | **174 to 206** | **98** | **37** | **16** | **16** | **23** |
| Not asked for: one Needle as the router with perfect specialists | 248 | 235 to 261 | 106 | 46 | 36 | 36 | 24 |

**A second working.** A script that shares no code with the lab, `~/graphreact-lab/read/team/what_if.py`, works both teams and the cost out from the same results files. It agrees with the lab's file on every figure it gives. No test holds the script.

### A team whose router is one Needle with all 60

**It passes 190 of 300, with an interval from 174 to 206.** That is 21 more than one Needle with all 60, and 86 more than the real team.

| Against | Difference | Interval | Both pass | Only this team passes | Only the other passes | Neither passes |
| --- | --- | --- | --- | --- | --- | --- |
| One Needle with all 60, which passes 169 | +21 | 7 to 35 | 155 | 35 | 14 | 96 |
| The real team, which passes 104 | +86 | 66 to 106 | 83 | 107 | 21 | 89 |

- **Most of the gain over one Needle is on requests that no tool serves.** On the 240 requests that a tool serves this team passes 151, and one Needle passes 147. On the 60 that no tool serves this team passes 39, and one Needle passes 22. One Needle makes a call for 38 of those 60. The specialist that is then shown the request, with ten tools and not 60, makes no call for 17 of the 38.
- **On the indirect requests this team is behind one Needle**: 16 of 60 against 21.
- **Where one Needle makes no call, the two do the same.** The route is `none` for 57 tasks, no specialist is asked, and 22 of the 57 pass: the requests that no tool serves.

**The blame table**, by either key, with the real team's beside it.

| Row | The real team | This team | Passed |
| --- | --- | --- | --- |
| Routed right, and passed | 60 | 175 | yes |
| Routed wrong, and passed all the same | 44 | 15 | yes |
| Routed right, and the specialist was wrong with the right list | 22 | 55 | no |
| Routed wrong, and the router alone lost it: the right list would have passed | 120 | 21 | no |
| Routed wrong, and lost either way: the right list would have failed too | 54 | 34 | no |
| **All** | **300** | **300** | |
| **Passed** | **104** | **190** | |

- **The route is right for 230 of the 300 tasks, where the real router's is right for 82.** The 230 are the first and the third row.
- **The blame moves to the specialists.** With the right list a specialist lost 55 tasks, and the router alone lost 21. In the real team the two figures are 22 and 120.
- **The 55 that a specialist lost with the right list**: messages 18, media 11, home 10, clock 8, calendar 4, phone 4. 31 are a wrong tool, 18 are a call where none should be, five are no call where one should be, and one is a wrong argument. For the 18 the route `none` was right too, and would have passed.
- **The 21 that the router alone lost**: for 14 one Needle called a tool of another domain, for six it made no call where a domain was right, and for one it called a tool where `none` was right.
- **The 34 lost either way**: for 29 one Needle made no call where a domain was right, and for five it called a tool of another domain. They are blamed on the router and on the specialist of the right list together: calendar 14, messages 5, phone 5, clock 4, home 3, media 3.
- **The 15 that passed with a wrong route**: each time a specialist of another domain made no call, for a request that no tool serves. For none of the 15 would the right list have failed. So a wrong route gained nothing by either key.
- **The table by each key alone.** By domain the five rows are 165, 25, 55, 20 and 35, and a wrong route gained 3. By service they are 173, 17, 37, 39 and 34, and a wrong route gained nothing.

**Success and blame for the seven nodes that ask**, by either key.

| Node | Success | Blamed alone | Blamed with another | Blame in all | Tasks it was asked | Of them passed |
| --- | --- | --- | --- | --- | --- | --- |
| The router: one Needle with all 60 | 175 | 21 | 34 | 55 | 300 | |
| `specialist-home` | 27 | 10 | 3 | 13 | 37 | 27 |
| `specialist-phone` | 29 | 4 | 5 | 9 | 34 | 29 |
| `specialist-calendar` | 17 | 4 | 14 | 18 | 23 | 17 |
| `specialist-messages` | 24 | 18 | 5 | 23 | 51 | 24 |
| `specialist-media` | 37 | 11 | 3 | 14 | 50 | 37 |
| `specialist-clock` | 34 | 8 | 4 | 12 | 48 | 34 |

- **The router has a part in 55 of the 110 failures, and it alone lost 21. The six specialists alone lost 55.**
- **Ranked by blame**: the router, then messages, calendar, media, home, clock, phone. The messages specialist passes 24 of the 51 tasks it is asked.

### The real router with perfect specialists

**It passes 128 of 300, with an interval from 111 to 145.** That is 24 more than the real team, and 41 fewer than one Needle with all 60. **So the most that any work on the specialists could give the real team is 24 tasks.**

| Against | Difference | Interval | Both pass | Only this team passes | Only the other passes | Neither passes |
| --- | --- | --- | --- | --- | --- | --- |
| One Needle with all 60, which passes 169 | −41 | −66 to −16 | 64 | 64 | 105 | 67 |
| The real team, which passes 104 | +24 | 15 to 34 | 104 | 24 | 0 | 172 |

- **No task is lost.** Every task that the real team passes, this team passes.
- **22 of the 24 are the tasks that a specialist of the real team lost with the right list.** The other two are requests outside every domain that the router sent to a domain, where the real specialist made a call. A perfect specialist makes none.
- **The 36 cells that the real team asked and that failed stay failed.** Each is a request that a tool of another domain serves, sent to a specialist that has not that tool. No work on a specialist mends that.

| What the specialist does is known from | Tasks | Pass |
| --- | --- | --- |
| No specialist is asked: the router names no domain | 178 | 42 |
| Run F, with the task's own domain's ten, where it passed | 54 | 54 |
| Run 2, asked for the table, where it passed | 8 | 8 |
| A perfect specialist, where the real one failed | 24 | 24 |
| Run 3, asked by the team: a tool of another domain serves the request | 36 | 0 |
| **All** | **300** | **128** |

**The blame table**, by either key, with the real team's beside it.

| Row | The real team | This team | Passed |
| --- | --- | --- | --- |
| Routed right, and passed | 60 | 82 | yes |
| Routed wrong, and passed all the same | 44 | 46 | yes |
| Routed right, and the specialist was wrong with the right list | 22 | 0 | no |
| Routed wrong, and the router alone lost it: the right list would have passed | 120 | 172 | no |
| Routed wrong, and lost either way: the right list would have failed too | 54 | 0 | no |
| **All** | **300** | **300** | |
| **Passed** | **104** | **128** | |

- **All 172 failures are the router's alone.** With a perfect specialist the right list always passes, so the 54 that were lost either way are now the router's alone, and no specialist has any blame.
- **The 172 by kind of wrong route**: for 62 the router said `none` where a domain was right. For 55 it gave no route, and for 19 more a route that the engine withheld. For 36 it named another domain.
- **The 46 that passed with a wrong route**: on 34 no call was made and no tool serves the request, and on 12 a specialist of another domain made no call.
- **The table by each key alone.** By domain the five rows are 75, 53, 0, 172 and 0. By service they are 76, 52, 0, 172 and 0. A wrong route gained nothing by any key.

**Success and blame for the seven nodes**, by either key. The router's success is 82, and it is blamed alone for 172. No specialist is blamed for anything.

| Specialist | Tasks it was asked | Of them passed | Failed: a tool of another domain serves the request |
| --- | --- | --- | --- |
| `specialist-home` | 27 | 15 | 12 |
| `specialist-phone` | 16 | 12 | 4 |
| `specialist-calendar` | 9 | 7 | 2 |
| `specialist-messages` | 14 | 11 | 3 |
| `specialist-media` | 43 | 30 | 13 |
| `specialist-clock` | 13 | 11 | 2 |
| **All six** | **122** | **86** | **36** |

### Which change credit pointed at, and which gained more

**Credit pointed at the router. The change at the router gained more: 86 tasks, against 24 at the most for any work on the specialists.**

| Change to the real team | Passes | Gain over the real team's 104 | Interval of the gain |
| --- | --- | --- | --- |
| The router is changed for one Needle with all 60, and the specialists stay | 190 | +86 | 66 to 106 |
| The router stays, and every specialist is made perfect | 128 | +24 | 15 to 34 |
| The first less the second | | +62 | 39 to 85 |

Task by task, both changed teams pass 86 tasks, only the first passes 104, only the second passes 42, and neither passes 68.

- **What credit said, from the real team's record.** The blame table gave the router a part in 174 of the 196 failures, and 120 of them to the router alone. It gave the six specialists 22 alone. Against a perfect router, routing lost 103 by domain and 125 by service. A specialist was worth 2 to 15 tasks behind the real router, and 17 to 33 behind a perfect one.
- **One figure of the credit pointed the other way: the Shapley value.** It gave the router 15 of the 44 passes over the floor, and the six specialists 29. Read alone, that says to work on the specialists. The record said at the time that the router's share is small because the floor is high, and not because the router is good. The two teams bear that out: the blame table was the figure to act on, and the Shapley share was not.
- **The blame table's figure for the specialists held as a forecast.** It said the specialists alone lost 22. Perfect specialists gain 24: those 22, and two more.
- **Its figure for the router was a bound, and a real router reached most of it.** It said the router alone lost 120, and a perfect router by service gains 125. One Needle with all 60 is no perfect router: it is right on 230 of 300. In the router's place it gains 86.
- **The comparison leans toward the specialists, and the router still gains more.** The second change is a bound that no model reaches. The first is a model that exists, read from calls it made for another purpose.
- **After the change at the router, credit points at the specialists.** In a team whose router is one Needle, the specialists alone lost 55 and the router alone 21. Perfect specialists behind that router would pass 248, which is 58 more, with an interval from 45 to 72. That structure was not asked for, and it is a bound too.

### What each structure costs in calls and in time

**A call** is one request to the model: one Needle's, the router's, or a specialist's. A reply that a team took from a record is counted as the call that first made it, at what that call cost. So the real team has 422 calls, though run 3 itself asked the model 36 times: a team that is run from nothing asks all 422. **The time of a call** is the engine's two parts, over the facts and the tools and over the answer: point 190. The time with the container is beside it. The prefix tokens are the tokens of the fixed part of the prompt, the facts and the tools. They were not asked for, and they explain the times.

| Structure | Passes | Calls | Calls a task | Engine time a task, mean | Middle task | Time with the container a task, mean | Middle task | Prefix tokens a task |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| One Needle with all 60 | 169 | 300 | 1 | 6,744 ms | 6,614 ms | 7,229 ms | 7,062.5 ms | 2,595 |
| The real team, as recorded | 104 | 422 | 1.41 | 7,759 ms | 6,185.5 ms | 8,916 ms | 7,405 ms | 648 |
| A team whose router is one Needle with all 60 | 190 | 543 | 1.81 | 7,799 ms | 7,747 ms | 8,640 ms | 8,580 ms | 2,948 |
| The real router with perfect specialists | 128 | 422 | 1.41 | not timed | | not timed | | |

| One call, by the mean | Calls with a cost on record | Engine time | Time with the container | Prefix tokens |
| --- | --- | --- | --- | --- |
| One Needle with all 60, in run F | 300 | 6,744 ms | 7,229 ms | 2,595 |
| The router, in run 1 | 300 | 7,103 ms | 8,046 ms | 470 |
| A specialist: run F's 300 with the own list, run 2's 301, and run 3's 36 | 637 | 1,444 ms | 1,914 ms | 450 |

- **One Needle with all 60 costs one call and 6.7 seconds a task.** Nearly all of it is the time over 60 tools: 5,868 ms of the 6,744.
- **A team whose router is one Needle costs 1.81 calls and 7.8 seconds a task.** It pays for one Needle's whole call, and then for a specialist's on the 243 tasks where one Needle called a tool. That is 0.81 calls and about 1.05 seconds more a task than one Needle alone, for 21 passes more.
- **17 of its 243 calls of a specialist have no cost on record.** They are the cells taken as failed, which no run asked. The 7,799 ms takes each at the mean of the 637 specialists' calls. On record alone the sum is 2,315,121 ms, which is 7,717 ms a task. The middle task is of the 283 tasks whose every call has a cost.
- **The real team costs 1.41 calls a task**: the router's for each of the 300, and a specialist's for the 122 that the router sent to a domain.
- **The real team's recorded time is mostly the load on the machine in run 1, and not the team.** A router's call has 470 prefix tokens, and a specialist's has 450. The engine's own count for the answer is 44 for the router and 42.5 for a specialist with its own list. Yet the router's call took 7,103 ms and the specialist's 1,444. Run 1 was made while the lab's tests were built and run beside it. Its time rises as it goes: the first fifty tasks took 4,737 ms each in the engine, and the tasks from 200 to 250 took 11,905.
- **My estimate, which is in no file: on a quiet machine the real team would cost about 2.1 seconds a task in the engine, and about 2.8 with the containers.** It takes a router's call at a specialist's mean, 1,444 ms, and adds the real team's 122 calls of a specialist as recorded. That would be under a third of one Needle's time, since the team never shows the model 60 tools: 648 prefix tokens a task against 2,595. No clean time of the router is on record. A run to get one needs Bukola's word.
- **The real router with perfect specialists has the real team's 422 calls.** A perfect specialist is no model, and none was timed.
- **By what is on record, the structure that passes most costs most.** A team whose router is one Needle passes 190 at 1.81 calls a task. One Needle alone passes 169 at one. The real team passes 104 at 1.41, and is the cheapest in tokens.

### Ruling 391 as built

**A run that ended otherwise than well** is a run that has ended and did not succeed. The kernel has five such ends: failed, cancelled, indeterminate, stopped at its cap, and dropped. A run that has not ended is not one: it may yet end well.

- **Both runners look at every task's run before any is judged.** These are the runner of the coding experiments and the runner of calls. Where one run ended otherwise than well, the runner refuses the store. It writes no score and no results file.
- **The words of the refusal** name the store, the task and the end: "store `…` holds `…` with a run that ended as Failed, and not as one that finished: what it would have answered is not known; a store with such a task gives no scores and no results".
- **The runner of the coding experiments refuses a second time, where results are written.** A store that was scored before the ruling may hold a score for such a run. It gives no results either.
- **Such a store is not mended.** It is kept, and the run is made again in another store. That is what point 390 did for a team.
- **Two paths were not changed.** A recorded store that is handed in to a new structure, and a store that is judged again, each still read a run with no outcome as a task with no answer. No results file on record holds such a task.

### Ruling 392 as built

**A team's plan has a field `model_queue`**: the queue of each node of the team that asks a model, which are the router and the six specialists. The dispatcher and the node that takes the answers ask no model, and they keep the kernel's own queue of 100.

- **No new store of a team is made under a plan that states none.** The refusal comes before anything is made.
- **A store that was made before the ruling is carried on with.** It has the kernel's own queue, and its plan states none. Run 3's plan is such a plan, and it was not changed.
- **A queue that holds nothing is refused.**
- **The most tasks a team may have open at once is the smaller of 100 and the stated queue.** A plan whose `in_flight` is more is refused, and the refusal says which of the two is the bound. This is point 398's limit, worked out for a team whose nodes have another queue.
- **A store keeps the queues it was made with.** Under a plan that states another queue than the store's, the runner refuses.
- **The manifest of a run holds the plan, and so the queue.**
- **No figure was ruled.** The plans of the tests state 100. The kernel's text says a structure whose nodes make model calls should set less than its own 100. What the next real plan states is for a ruling.

### The tests for that evening's work, and what breaking them found

**505 tests pass, and three are left out as before, with clippy and `fmt` clean.** No test asks a model. Twelve tests are new since the 493 of the team's report.

- **`src/runner.rs`**: one test. A run ended otherwise than well where it ended and did not succeed: each of the kernel's five such ends, the end that is a success, and the four states of a run that has not ended. It holds the words of the refusal too.
- **`tests/runner.rs`**: one test, with the stub server. A task's request hangs, the runner's patience ends, and somebody cancels that run by hand. The runner then refuses the store, with no score written, and the two runs that finished are still as they were. The three are then scored by hand, as a store scored before the ruling would be, and the runner refuses to write results.
- **`tests/calls.rs`**: one test, in containers with the stand-in engine. The same for a store of calls: a run cancelled by hand, the refusal, no score, and no results file.
- **`src/team.rs`**: no new test. The test of the structure holds the queues now: with none stated every node has the kernel's own, and a stated queue is the queue of the seven nodes that ask and of no other. It also holds that a store has a queue only where every node that asks has it.
- **`tests/team.rs`**: two tests, in containers. A plan that states no queue, or a queue that holds nothing, makes nothing. No more tasks may be open than the smaller of 100 and the stated queue. The store's seven nodes that ask have the queue stated, and the manifest states it. A store keeps its queues under a plan that states another. And a store with the kernel's own queue is carried on with under a plan that states none.
- **`tests/team_credit.rs`**: seven tests, on the world of twelve tasks made by hand. Each figure was worked out by hand first. A team whose router is one Needle passes seven of the twelve. Where one Needle gives no route, no specialist is asked. The real router with perfect specialists passes nine. What each structure costs is the sums of the costs the world states. A call with no cost on record is counted and is in no sum. Where no call of a kind has a cost, no mean of that kind is said, and where no task has a cost for every call, no middle is. A line that does not say every part of a cost says none.
- **`tests/team_plans.rs`**: no new test. The test of the files holds three files now. The plan of the third is held to the second's, byte for byte. Run 3's plan is held to state no queue.

**What was broken, one thing at a time, and what that found.** Each file was put back after its break, and its digest at the end is the one it had at the start.

| What | Broken | Failed a test the first time | What the others found |
| --- | --- | --- | --- |
| The two teams that were not run, and the cost: `src/teamcredit.rs` | 97 | 96 | One case that the hand-made world did not have. One of the 97 was made after the test was changed |
| Ruling 391: `src/runner.rs` and `src/calls.rs` | 12 | 12 | |
| Ruling 392: `src/team.rs` and `src/teamrun.rs` | 24 | 23 | One check that no test held. Five of the 24 were made after the check was given a test |
| What was written: the third file of the credit, its plan, and one line of the second file | 55 | 55 | |
| **All** | **188** | **186** | **Each of the two has a test or a line of one now, and all 188 fail a test** |

The first three rows are breaks of the lab's code: a line changed, the tests run, the line put back. The last row is of another kind. A copy of a file of the credit or of the plan is changed in one value, and the one test that should see it is run.

- **A perfect specialist that is perfect at its own list only.** The message asks for perfect specialists "in every place". A perfect specialist also declines a request that no tool serves when the request is of another domain: the cell is one the table asked, and no task's own list. With the code made to pass the own list only, every test passed. The hand-made world had no such request that the real router sent to another domain and that the specialist there made a call for. The test has a world with one now. Of the real 24 tasks, two are of this kind. Three breaks more of the same line fail the test.
- **A store that is refused only where every node's queue is another.** The runner refuses a store whose nodes that ask have another queue than the plan's. With "any node" made "every node", every test passed: the runner makes all seven with one queue, so no test had a store in which one node's queue differs. The check is a function of the structure now, and a test holds it on a structure with one specialist's queue changed, and on one with the router gone. Eight breaks of it fail a test.
- **The 31 older breaks of the two older files of the credit were run again**, against the test as it is now. That test was changed: it holds a file by the first rule to today's output less the two new parts. All 31 fail it.
- **Three breaks were first written against words that stand more than once in the file.** Each was written against its own lines before the list was run.
- **The driver for the written files stopped at its first line**: it used two names that I had not carried over from the older driver. No file had been changed. It was run after that was put right.

### Points settled for the rulings of that evening: none is decided

Points 347 to 399 are accepted. These are new, each settled the narrowest way.

*The two teams that were not run.*

400. **A reply of one Needle that calls tools of two domains, or a tool the world has not, is no route, and no specialist is asked.** The message says "the domain of the tool it called". Neither kind arose in run F's 300 replies.
401. **A perfect specialist passes every cell but those that point 337 takes as failed.** For a request that a tool of another domain serves it has no tool that is right, and the cell stays as the table has it. So the 36 cells that the real team asked, which all failed, stay failed.
402. **The new file is made by a new plan folder, `g-what-if`, which is `g-credit`'s plan to the byte.** The name inside is the same, so the draws are the same. The two older files were not made again. They stand under `team-credit/1`, and a test holds each to today's output less the two new parts.
403. **"The blame table again" is read as the whole of what the real team's file says of blame**: the five rows by each of the three keys, and success and blame for the seven nodes that ask.
404. **The two teams are set against each other too**, with an interval, since the third question asks which gained more.
405. **One Needle as the router with perfect specialists was worked out, and it was not asked for.** It passes 248. It is given apart and marked so, since it says what credit would point at after the first change.

*What each structure costs.*

406. **"Time" is read as the engine's two parts, by point 190**, with the time with the container beside it. The prefix tokens are given too, and were not asked for. The engine's `answer_count` is in no figure of the file: what it counts is not established.
407. **A reply that a team took from a record is costed as the call that first made it.** So the real team has 422 calls. Run 3 itself asked the model 36 times.
408. **A call with no cost on record is counted as a call and is in no sum of time.** A team whose router is one Needle has 17. Beside the mean on record, the mean a task is given with each such call at the mean of the 637 specialists' calls.
409. **A line that does not say every part of a cost says none.** No line on record lacks a part.
410. **The middle task is of the tasks whose every call has a cost on record.**
411. **The real router with perfect specialists has the real team's calls and no time.**
412. **An estimate of mine stands in this record and in no file**: what the real team would cost on a quiet machine. It is marked as an estimate where it stands.

*Ruling 391.*

413. **391 is read as point 390's refusal, built for the two runners**: a store with such a run gives no scores and no results. The other reading was not built: to mark the one task as not finished and to score the rest.
414. **"A failed run" is read as any run that ended and did not succeed**: the kernel's failed, cancelled, indeterminate, stopped at its cap, and dropped. A run that has not ended is not one.
415. **Every run is looked at before any is judged**, so that a store which is refused has no new score. The runner of the coding experiments also refuses to write results of a store that was scored before the ruling.
416. **The handing in of a recorded store and the judging again were not changed.** Each still reads a run with no outcome as a task with no answer.

*Ruling 392.*

417. **The field is `model_queue`, and it is the queue of the router and of the six specialists alone.** The message says "a team's model nodes". The dispatcher and the node that takes the answers keep the kernel's 100.
418. **"From now on" is read as: no new store under a plan that states none.** A store made before the ruling, with the kernel's own queue, is carried on with under its plan, which states none. Run 3's plan was not changed.
419. **A queue that holds nothing is refused.**
420. **The most tasks a team may have open is the smaller of 100 and the stated queue.** The dispatcher still has a queue of 100, so a stated queue above 100 lets no more be open.
421. **A store keeps the queues it was made with.** A plan that states another queue than the store's is refused, and the store is not made again.
422. **`team-foresee` makes no store, and it refuses nothing for a queue that is not stated.**
423. **No figure is ruled, and the lab has no default.** The plans of the tests state 100. What the next real plan states is not settled.
424. **392 is read as of a team's plans alone.** A plan of calls states no queue: its nodes have no way round.

## A change of direction: does the ORCH simulator start and step on this Mac

On the night of 7 December 2026 Bukola parked the Needle, credit and coding work as it stands: nothing more is to be run or ruled on there for now. Points 400 to 424 stay as they are, not decided. The new question is whether an organisation of agents that reshapes itself mid-task does better than a fixed one, in a world that changes while they work. The candidate world is CREW-Wildfire as extended by ORCH (Duke General Robotics Lab, Apache-2.0, `github.com/generalroboticslab/ORCH`). This step was one test: does their simulator start and step on this Mac. No model was asked and no API key was used. Everything is outside the repository, under `~/graphreact-lab/worlds/orch`. The step had two hours and used 87 minutes, of which about 70 were a wait for one answer.

**The answer: it does not start.** The Unity program dies about two seconds after it is started, before it steps once, under both emulators that were tried. So no step was timed, the scheduled event was not seen, and no `data.csv` was written.

### What their setup consists of

- **The game build**: a Unity 2021.3.24f1 dedicated server for Linux x86-64, `Wildfire-StandaloneLinux64-Server/Unity.x86_64`, 410 MB, with Mono as its script runtime. It is expected under `crew-dojo/Builds/`.
- **The networking server**: Nakama 3.15.0 with a Go plugin of theirs, and PostgreSQL 12.2 behind it, as two containers. The game build connects to Nakama at a fixed address, 172.23.0.50.
- **The Python side**: `crew-algorithms`, Python 3.10 with torch 2.2.0, torchrl 0.3.0 and a fork of `mlagents-envs`. It starts the build as a child program and steps it over ML-Agents' channel. The no-op run is `python -m crew_algorithms.wildfire_alg.algorithms.NOOP`, which sends idle actions and injects a mission's scheduled events as an action of agent 0.

### What was done

1. **Their repository was fetched**: commit 104b488, 70 MB.
2. **The game build link in their README is dead.** Google Drive answers 404, "the file you have requested does not exist", at all three addresses. Every version of their README names the same link. Bukola was asked, and chose a ready-made image that their sister repository `WILDFIRE-ORCH` pins by digest: `jphyun2019/wildfire-algorithm@sha256:b56b8a26…`. It holds the build and the Python side.
3. **The Nakama server and its database were started with no network at all.** Both run in one network space that has only a loopback, with 172.23.0.50 added to it as an address. The subnet 172.23.0.0/16 is in use by another project's Docker network on this Mac, and that network was not touched.
4. **The no-op run of the smallest mission was started**: `Cut_Trees_Sparse_small`, their seed 483, `no_graphics=true`, with ORCH's own `crew-algorithms` from the clone and the build from the image. The Python side started under Rosetta, which is Docker Desktop's emulator here, and it started the Unity program.
5. **The Unity program died** in Mono's start-up: `Assertion at ../../mono/arch/amd64/../x86/x86-codegen.h:410, condition 'offset == (gint32)offset' not met`. The Python side then waits for it, up to its 500 seconds.
6. **The Unity program alone was run under QEMU's user emulator** (Debian's `qemu-user-static` 7.2, one file of 10 MB, run from inside the same container). It died at the same assertion.
7. **QEMU was told to keep the program's address space under 2 GB.** QEMU refuses that for an x86-64 program: "Cannot allocate vsyscall page".

**My reading of the cause.** Mono's code generator for x86-64 emits calls with a 32-bit offset, and it asks the kernel for memory in the low 2 GB to make that hold. An ARM kernel does not honour that request, and neither emulator makes up for it. So this is a limit of user-mode emulation of Mono on an ARM machine, and not of Rosetta alone. I have not confirmed it in Mono's source. The second-fire mission was not tried, since the smallest did not start.

### What was fetched, and where it is

| What | Size | Where |
| --- | --- | --- |
| Their repository, commit 104b488 | 70 MB | `~/graphreact-lab/worlds/orch/repo` |
| Four small files of `WILDFIRE-ORCH`: its Dockerfile, compose file, server script and example settings | 24 KB | `~/graphreact-lab/worlds/orch/sister` |
| Image `jphyun2019/wildfire-algorithm`, by the pinned digest | 4.78 GB fetched, 14 GB on disk | Docker's store |
| Image `jphyun2019/wildfire-nakama`, by the pinned digest | 0.08 GB fetched, 336 MB on disk | Docker's store |
| Image `postgres:12.2-alpine` | 218 MB on disk | Docker's store |
| Image `debian:bookworm-slim` for ARM, to take one file from a package | 138 MB on disk | Docker's store |
| `qemu-x86_64-static`, from Debian's `qemu-user-static` | 10 MB | `~/graphreact-lab/worlds/orch/run/qemu` |
| The start script, the Unity logs of the three tries and one console log | under 1 MB | `~/graphreact-lab/worlds/orch/run` |

About 5 GB were fetched in all, under the 6 GB allowed. Nothing was installed on the Mac itself. The three containers were removed. The four images were left in place: they take about 14.7 GB, and the disk has 13 GiB free.

### What a rented Linux machine would need

This is a reading of their files, and nothing here tested it.

- **Processor**: x86-64. This is the one hard need.
- **Graphics**: their image is built on NVIDIA's CUDA image and their server recipe names a GPU machine with a display server, because it renders video. With `no_graphics=true` the build said "Forcing GfxDevice: Null" here before it died, so a no-op run may need no GPU. I am not sure: a run on such a machine would confirm it.
- **Memory**: the Python side took 540 MB here. The Unity program did not live long enough to measure. 8 GB should do for one run, and 16 GB is their smallest recipe.
- **Disk**: 30 GB. The image is 14 GB unpacked on top of a 5 GB download.

### What surprised me

- **The build link in the README is dead**, and the build is the one part with no other stated source.
- **The build is not without source.** `WILDFIRE-ORCH` holds the Unity project, so a build for another platform is possible in principle. Nothing here tried it.
- **`run_no-op.sh` is not a general script.** It names a model `ernie`, GPU numbers 4 to 7 and one mission, `DARPA_stress_2`. The command inside it is what was used.
- **The image has no `ORCH` folder among its algorithms**: it has `WILDFIRE` in that place. So `test_noop.py` is in the clone and not in the image.
- **The build's Nakama address is fixed in the build**, and it is in a subnet that another project of this Mac already uses.
- **The image is 14 GB unpacked from 4.78 GB.**

### Points settled for this step: none is decided

425. **A build from another source than the README's link was used, on Bukola's answer.** It is the image their sister repository pins by digest.
426. **ORCH's own Python code was run, from the clone, against the build in the image.** The image's own copy of the code was not run.
427. **QEMU's user emulator was fetched from Debian's package, inside a throwaway container, and that container had the network.** It was not on the list of things to fetch. It is 10 MB and nothing of it is on the Mac outside `~/graphreact-lab/worlds/orch`. The simulator's containers had no network at any time.
428. **Docker Desktop's own choice of emulator was not changed.** It is a setting of the Mac's Docker, and a change needs a restart. QEMU was tried inside the container in its place.
429. **A whole emulated x86-64 machine was not tried.** It would be many times slower, and it did not fit in the two hours.
430. **The second-fire mission was not started**, since the smallest mission did not start.
431. **The four images were left in Docker's store**, though the disk is nearly full. Whether to remove them is Bukola's to say.

## Found while building

- **The order of records across runs.** Point 4 above. The first comparison took the two logs whole, and failed when two runs' records interleaved differently.
- **A request Pi had out outlived its run.** When a run was killed at its limit, the request it had put to the model was still being asked. Everything a run starts now ends with it. Found by the test of the deadline.
- **A connection outlived its call.** Giving a call up did not close its connection until the runtime next ran. The connection is now driven beside the call and closes with it.
- **A second check that did nothing.** Reading a run's outcomes checked the run twice. Breaking the second changed nothing, since a message is taken by a commit of its own run. It was removed, and the one that remains is tested.
- **Nothing showed that the adapter removes Pi's container.** With that step broken the container still went, because Pi gives up once the pipe to the lab is gone. The step matters when Pi is busy in a command, where nothing of Pi's is waiting on the lab. A test now has the model start a five-minute command and sees the container gone at the limit.
- **No test for which message is a task's.** Breaking "the first message for a task is the task's" failed no test. A test now sends a task in again by hand and sees that the runner keeps to the first.
- **No test for three paths of the runner**: tasks beyond a node's room, a rerun with the model's server gone, and an endless loop that nothing stops. Each has a test now, and the last fails where it would have hung.
- **The judge took the runtime's slowness for the checker's.** While the 364 tasks were being checked, the machine was loaded by the system's file syncing, and each Docker command took tens of seconds to answer. The judge decided "timed out" from its own clock, so a checker that had ended at once could be counted as past its limit. It now reads the container's own start and finish. It also copies the checker's files to a directory of their own for each check, so that a container does not wait on how the runtime reaches the folder the tasks are kept in.
- **A marker in the environment could be read back by the answer.** See "After stage 1 again". Found by trying it, once the ruling had said where the marker must not be.
- **A problem of HumanEval+ that no answer can pass.** Putting every stricter task's own solution to its checker failed problem 32's: its test, in this release, takes the answer's number apart as if it were a list. It is no task here.
- **A load that made solutions look wrong.** The first run of that test came just after the stricter sets were written into the repository, with the system's file syncing at work and the load over a hundred. Five tasks' own solutions failed. Each was tried by hand. Two passed in seven or eight seconds, which the load had pushed past the ten there then were. One took twenty seconds. One is killed for memory however much it is given, and one is out in a number's last digit on this processor. The first three are why a stricter task has sixty seconds, and the last two are no tasks.
- **Two checks in judging again that could not fire.** Breaking them failed no test, because nothing can reach them: the results looked again at whether a check was of the answer in hand, which by then it always is, and a whole line after a broken one cleared the note that the file of checks needed putting right. The first was taken out. The second now holds for a broken line anywhere in the file.
- **A test that could not tell time from memory.** It killed one check for each, so swapping the two counts failed nothing. It kills two for time now.
- **Two tests looked for a port with nothing on it by taking one and letting it go.** A stub of another test could be given that port before the call was made, and one run in seven failed. They use a port only the system may take. Found when the stub's new tests made more stubs.
- **The order in which two nodes' records fall is not fixed.** A reviewer's call for one task and the solver's call for the next are asked at once, and either may be written first. Tests that named an order were made to look at who asked what, and not when.
- **A docstring that Python's own doctest cannot read.** HumanEval's problem 51 shows an example whose text runs on to a line set further left than the example. The gate's script handed such a docstring to doctest inside the program it runs, which stopped the program, and the draft was told it could not be run. Every draft to that task would have been handed back for the task's own flaw. Found by putting each set's own solution to the gate. Such a docstring now shows no example, and a test holds that.
- **The first made-up case for the interval had no room.** One end of it stood two thousandths from where the draws could fall either side. The case the test now has stands a hundredth from it at each end.
- **The machine restarted part-way through the build**, at about 19:05 on 2 December. Nothing of the lab's was lost but a file not yet written and a run of the gate over the sets' own solutions, which was made again. Docker Desktop did not come back by itself and was started by hand. In its first minutes, with nine tests making containers at once, it stopped answering, and answered again when they were stopped. Tests that make containers have been run three at a time since.
- **Docker lists a container that is not there.** A judge's container from the run the restart cut short is in Docker's list, and Docker can neither show nor remove it. Seven of the judge's tests end by seeing that the judge left nothing behind, and fail on it: six of them at that last line, after everything else they hold had passed. The judge was not changed in this slice. It was expected to clear when Docker was next restarted. It did not: Docker's processes were started again at 21:06 that evening, and on 3 December the container is still listed, with no name, known to neither `docker inspect` nor `docker rm`. See "The judge's twelve tests, and Docker's leftover container".
- **The gate read examples more strictly than tasks write them.** Put to the sets' own solutions, it failed ten of HumanEval's 164. Two are the tasks' own errors. Of the other eight, one was the docstring `doctest` cannot read. Two wrote what an example gives with other quote marks than Python writes it with, and `doctest` sets text against text. Five gave an example as `>>> f(x) == y` with nothing after it, which `doctest` takes for output that was expected and not written. And problem 115 has an import before its docstring, so it was not seen to name its function. The script now sets value against value, reads such an example as a claim, and takes a function with nothing but imports and its text for one left to be written.
- **A check in the selector that could not fire.** It looked at an outcome's kind before it took its text. An outcome that is no answer holds no text, so the look decided nothing, and breaking it failed no test. It was taken out.
- **Two things in slice 2 that had no test.** A task of a plan that the recorded store was never sent is left out and listed: breaking that failed nothing, since no test had such a task. And an arm of several stores takes a task only if every store judged it by the same checker, which no test had tried. Each has a test now, and the first fails where it would have hung.
- **A piece of a stream is not a token.** The count of thinking by pieces rested on an endpoint sending a piece for each token, which had not been seen. One request to Qwen3.5 2B under Ollama brought 760 pieces for 1,024 tokens. A count by pieces would have given 704 thinking tokens where the share is about 949, and called it exact. See "The one request made by hand".
- **Ollama was another version than the one stage 2 ran under**, 0.40.19 for 0.40.16, and nothing in the lab had said so: a plan names a runtime's version only if it chooses to, and stage 2's did not. It was seen by asking the server before the hand request. Each run's `setup.json` records the version it ran under.
- **A test that held a whole line of a judging again** failed when the line gained the digest of its answer. It was the only thing that showed the line had changed, and holds the digest now.
- **A name put right by search and replace.** The reviewer's way of reading was first called by a name the judge's verdict has. Renaming it also renamed the word in a test's made-up reply, which went on passing. Found by reading the test.
- **Three checks of the gate's reading of prose that a test could not tell from their neighbours.** Broken, each failed nothing. A line of another function was turned away for speaking of a name nothing binds, before it was asked whose function it was. A line with another sign than `==` was turned away for holding no `==` at all. And no line had the call on the right. The test now has `abs(-2) == 2`, a line whose only `==` is in a remark after it, and `8 == double(4)`, and one more for a claim of two things at once.
- **Two replies that were not usable would have agreed whatever each said.** The results hold no text of such a reply, so agreement had only its kind to go by. Seen when agreement was first read from the recorded results. It now also asks for the same number of calls and of tokens written.
- **The kernel tells a node the kind of some failures only.** A failure of the adapter's that is not final comes with no kind. See point 8.
- **A test of the adapter that rests on three runs being sent in the same moment.** `a_call_does_not_time_out_while_it_waits_for_a_place` sends three calls of 350 milliseconds each, one in flight, and holds that the last waited half a second or more for its place. On 3 December, with the machine's load over fifty from other programs and the system's file syncing, the third was sent a quarter of a second late and waited 460 milliseconds, and the test failed once. It passed alone three times, and in the whole suite run again. The adapter did what it should; the test's premise is the machine's. It was not changed.
- **The comparison's count of calls for a task counts the gate's own checks.** A task that passed the gate at its first try is two calls there: the solver's and the gate's. Run B's tables give a model's calls apart, from each results file's nodes.
- **The reader that takes out appended tests did not know a call whose brackets held a string, or ran over several lines.** `print("a ) b", halve(2))` stayed in the answer. Its own unit tests found it before it was put to any recorded answer. A string now carries the depth of the brackets it stands in, and the end of a line inside brackets is part of them.
- **Two checks, built on 4 December, that nothing could reach.** The looser reading of a review asked again whether a verdict stood inside a fence, at a place only such a reply comes to. And the selecting gate turned away an outcome sent by a node that is not one of its solvers, which the structure never sends it. Breaking either failed no test, and both were taken out. The selector has the like of the second, older, and it too has no test: see "Limits".
- **Eight things built on 4 December that had no test, found by breaking them.** That the stricter reading of a review, made again, is said to differ from what the store holds. That a selecting gate takes the first answer and not the last where none passes. That a check which could not be made ends in no answer and not in an unusable one. That a recorded store with a reviewer after its solver is not handed in. That a task is left out where a recorded store was sent it in other words, and where its run there never ended. That the results say what the handed-in answers cost. And that more recorded stores than solvers are refused: the shape's own count saw only as many as there are solvers, so four stores for three would have run with the fourth unread. Each has a test now.
- **A manifest did not say how a selector reads its choice.** It gave the selector's version, which differs, and no word of why. Seen when a broken default failed no test. It says `"choice": "loosely"` now for a selector that reads so, and nothing for one that reads as before, so that what was written for older plans is as it was.
- **A judging again that checked nothing named no commit.** It noted its code before its first check, with the judge's runtime, so that a judging with nothing to check asks nothing of Docker. `b-plan-smol-judged-stripped` changed no answer, made no check, and wrote a manifest with no code in it. Seen when the runs' manifests were read for the test that holds them. The code is noted either way now, a test holds that, and that one judging was made again: see point 127.
- **A reading script counted a comparison as a choice.** The first count of SmolLM3-3B's worded choices took any last sentence that ends in an answer's number, as in "less error-prone than the explicit loop in Answer 2." It now asks that the sentence state a choice. The script is no part of the lab: see "Limits".
- **Taking out appended tests leaves the blank lines that stood before them.** A stripped answer ends in the empty lines its model put between the function and its tests, so it is not, character for character, the same function written with nothing after it. A selecting gate shows each text once, and does not take those two for one text. Found by a test that expected the plain text and got the stripped one. Rule `appended/1` was left as it is, since the morning's judgings were made under it: see point 145.
- **A selector's words and its number can name different answers.** Reading every reply's words beside the number the lab had read showed three replies of 240 where they differ: "I choose Answer 3 because" and then "1" on a line of its own. The number stands in each, as point 133 says. It is why a reply with a number is not read in words at all.
- **A label and a sentence on one line.** "I choose Answer 1. Number: 2" was first expected to name two answers. It names one: a label is read only where it has its line to itself, and the rule's own test now sets the two on two lines.
- **Two more checks that nothing could reach.** The judging again asked whether the node named as selector was a selector, and the hand-in asked whether a recorded outcome was an answer before it took its text. Neither can be otherwise where it stands, breaking either failed no test, and both were taken out. A reply that ended for another reason than its store says had no test of its own, and has one now.
- **The words rule's name was held by no test.** Every test that named the rule named it by the lab's own constant, so the name could be changed and nothing fail. Found by breaking it: the one break of 87 that failed nothing. A test holds the name in its letters now, and the test of the runs holds what their manifests say. Rule `appended/1` is held by what the morning's judgings wrote. Rule `loosely/1` is still named by the lab's constant alone: see "Limits".
- **Two calls' containers were given one name.** The Needle adapter named a container by a count each adapter kept for itself. Two adapters in one process, which is what a runner with two stores has, asked Docker for the same name, and one call's clean-up removed the other's container. Found by the tests against real containers. The count is now one for the whole process. **Pi's adapter counts as the first did.** It was left as found: no experiment makes two of them in one process.
- **A store was held to its settings and not to its tasks.** With a task's words changed under the same name, a second run read the store's old answer as the answer to the new words. Found while breaking the runner's checks, by asking what would stop it. A store now keeps the tasks it was asked, and a test holds that.
- **Three things of the runner for calls that had no test**: that a score the judge no longer gives is an error, that a call made twice is left out of the times, and that stores under a folder iCloud syncs are refused. Each has a test now. The test of the last also names other weights, so that were the refusal gone nothing would be made on the Desktop.
- **No test put a reply of two calls through the runner**, though a third of Mobile Actions' rows expect more than one. The stand-in's own rule makes one call at most. The runner's test now tells it to reply with two.
- **The report before the build was wrong about Mobile Actions**, and low on time. See "A correction to the report before the build" and point 220.
- **The bytes of the task set rest on a setting another crate turns on.** `serde_json` keeps the order of an object's keys in this build because the kernel's parser asks for it. Found when a test of B's rule expected keys in the alphabet's order and failed. See point 212.
- **Two breaks that were first read wrongly.** Of the breaks of the tools change, one did not compile, which is no catch, and one broke the reading of a whole reply and was run against a test that reads a stream, which it could not fail. Each was made again where it bites, and failed its test.
- **A commit that fails clippy.** The tools change was committed with its tests passing and before clippy had been run on it. One line of a test's helper appended a `format!` to a string. It is put right in the commit after, 28d44de.
- **A run of the whole suite was spoilt by a break made beside it.** A check of the runner was broken, and its test built, while the suite was running, and the suite ran the broken build of that test and failed there. The suite was run again with nothing beside it.
- **A check in the generator that no test could fail.** What a task also accepts was looked for only where the task's kind is indirect. The list of what is accepted names indirect ways of asking alone, which a test holds, so the look decided nothing. It was taken out.
- **Three things of a wrong argument's kind that the first tests would not have told apart**: that text is compared whatever its case, that an argument the tool does not take is counted beside one that is wrong, and that of two calls of an accepted tool the nearer is the one read. Seen while the breaks were being written, before any was made. Each has its line in a test now.
- **A guard in the judge that failed no test when broken.** The judge looks for a second call's end state only where the first answer did not pass. Changed to look wherever a tool serves the task, every test still passed: no task of the set has a second call that ends where its first answer does, so the two are one on all 300. It was the one break of 59 that failed nothing. A task made by hand, whose second end state is its first answer's own, now holds that the pass is then the first answer's.
- **Two things built for the rulings of 6 December that had no test**: that a comparison which names no pair says nothing of named pairs, and that the command line turns away a task asked for by its name. Each has one now. The second asks no model: with the refusal broken, the task's name is taken for a tool, which the world has not.
- **A test that expected a count where the lab writes nothing.** The first test of a first answer expected a task's line to say that no call was made, `calls: 0`. Where no check is made the line holds `null`. Run C's own five tasks with no check hold the same. The test was wrong and the lab was not, and the test now says so.
- **The forecast of the replays was wrong before it was right.** A script worked out, from run C's record and the three solo judgings, what eleven of the fourteen structures would pass. Its first figures were wrong: a function made in a loop read the last task's turn for every task. Seen because it did not give run C's own 228. Put right, it gives 228, and the replays are set against it.
- **A check made twice, two intervals that a wrong name could not move, and no test of a task that nobody answered.** Each was found by breaking. See "The tests for B again and for credit, and what breaking them found".
- **Clippy was run before the commit this time**, and found three things: a loop that counted where it could walk, twice, and a test's helper that wraps what it gives. None changed what the code does.
- **An effect of leaving a family out that was not foreseen.** A family that is left out keeps its place, so that the order of the answers is that of the three. Then the two that are left are not shown first equally often: the one that stands after the absent family is first on two tasks of three. Seen after the runs, when the counts of whose answer was taken first did not come out even: 209 to 121, 105 to 226 and 218 to 113. Nothing was run again for it. It is point 282, part 1 of the credit, and a limit.
- **Two older tests had made a world that no gate could have left.** Each changed one structure's results by hand and left the others as they were. The replay of the order as run refused them, as it is meant to. The tests now make a whole world in which every structure is what the rule gives: one in which nobody answers a task, and one in which two families give the same text.
- **The first reading of the gates of 3 December missed every draft a gate sent back.** A script read a gate's verdict only where the gate handed a draft on, and found 726 checks. A draft that failed is in the trail as "returned", with no verdict beside it. Read as a failed check, there are 972. Seen because there were fewer checks than drafts. The lab's own reading was written after that and reads both.
- **A commit held a test that failed.** The test counts the folders of `experiments/credit` and found the new one. The commit was made again with the test put right, and the second file was made from that: point 322.
- **A test's helper put keys into what it read.** To change a part of a JSON value that is not there puts the part in, with nothing in it. So the test's copy of the first credit file had keys that the file has not. Seen at once, since the comparison of the two files then found them. The helper now reaches a part only where it is.
- **What the breaks found for credit under every order**: no world in which the two fits rank the families otherwise, no test of two stores or of two structures that check one text otherwise, one line that saves work and changes nothing written, one word of the file that the plan test did not hold, and three things that only the written file held. See "The tests for credit under every order, and what breaking them found".
- **The real team stood still, and no test had sent a team enough tasks for it to.** The tests of the team send thirteen tasks at the most, and no queue fills with thirteen. See "Run 3, first attempt". A test now sends a small team more tasks than its queues hold and sees the kernel give a send up.
- **My first account of that was wrong.** I took the two nodes for stuck for good, and the first comment I wrote on the change said so. The store's last record showed that the kernel had given one send up after 600 seconds and ended that task's run as failed. Found by reading the kernel's text on a send's deadline while writing the test, and then the store.
- **The runner would have judged a task whose message the kernel had lost.** A failed run has ended, and the runner asked only whether a run had ended. Found by asking what the first attempt would have written if it had been left alone. A store with such a run gives no results now.
- **Two checks of the new sending failed no test at first.** That a task sent to a store before counts as open, and that a task is not sent while as many are open as may be. The tests took a task for open from its request at the router to its request at a specialist, which is too short a time to catch either. The adapter of the tests now marks the moment the specialist is answered. The wait for room was also written with its condition twice, so that one of the two decided nothing: it is written once now.
- **A break of the sending that failed its test at one hour and passed it at another.** The test counted how many tasks got in before the first full queue, which rests on times. Found by running the older breaks of the runner's change again at the end, against the code as it was committed. The test now holds that the sending gives up only when its patience is spent. See "The tests for the team, and what breaking them found".
- **Two things of the team's credit that the hand-made world could not tell apart.** A call of a tool the world has not, read as `none`, and a withheld call scored by one key where either is asked. Each failed no test when broken. The world now has a request for which the two answers part, for each.
- **An unread reply of the router was counted under its route and nowhere else.** The run's own sums of right and wrong routes would then not have agreed with the credit's. Found while writing the tests of the router's arm, before run 1. One function now counts a route for both paths.
- **A test of the plans failed where the plans were right.** It set two loaded plans against each other, and a loaded plan holds its paths beside its own folder. It compares the two files as written now.
- **Ten more requests by hand were nearly made.** My notes said the ten were still to do. The log under `~/graphreact-lab/read/team` showed that they had been made at 09:48. None was made again.
- **Four ends of an interval differ between the two files of the credit.** Each file draws under its plan's name. Seen when a script set the router's score in the two files side by side.
- **The test of the files of the credit failed where the files were right.** Each file says the path that each record was read from, and those paths are beside each file's own folder. The test sets the files against each other without those places now.
- **Paths of the new code that nothing written could show were taken out.** Before any test: two fallbacks for the kind of a failure, a reset in the copy that has perfect specialists, and a second check in the runner of calls that the first always runs before. After the first tests: the cost of a line of a team that was not run, and the kind of failure of a cell that the team asked.
- **One figure that I worked out by hand was wrong, and the code was right.** I added 8,173 and 14,415 to 22,591, and the sum is 22,588. The test failed at once. Every other figure of the hand-made world agreed with the code at the first run.
- **The router's long time in run 1 is not the router's.** Found while writing what each structure costs. A router's call has the prefix tokens and the answer count of a specialist's, and took five times as long. The time rises as run 1 goes, and run 1 was made with the lab's tests beside it. So the real team's recorded time is given with that said beside it, and an estimate of mine is marked as one.
- **What the breaks found for that evening's work**: one case that the hand-made world did not have, a perfect specialist at a cell that is not the task's own list, and one check of a store's queues that no test held. See "The tests for that evening's work, and what breaking them found".

## Downloads

Priced on 1 December from what the registries say of each file. Sizes are what goes over the wire. `df` showed 57 GiB free before the build and 47 GiB after it: the build's own files, Docker's build cache and the two images.

### What was fetched

| What | Size | When |
| --- | --- | --- |
| `python:3.12-alpine`, now `python@sha256:c5ba3dee...6dd89` | 18.5 MB | Step 5 |
| Pi's source at v1.7.0 | 61.8 MB, 5,244 files | Step 7 |
| `node:22-bookworm-slim`, now `node@sha256:be979e55...d6eb` | 79.9 MB | Step 7 |
| Pi's dependencies, 338 packages from its lock file | at most 197 MB | Step 7, as the image was built |
| Pi's model catalogue, the revision its source pins | 1.0 MB | Step 7. **Not in the total given before the build** |
| HumanEval+ v0.1.10, `HumanEvalPlus-OriginFmt.jsonl.gz` of `evalplus/humanevalplus_release`, SHA-256 `daa7661c...8bae5` | 1,350,689 B | 2 December, on Bukola's word |
| MBPP+ v0.2.0, `MbppPlus-OriginFmt.jsonl.gz` of `evalplus/mbppplus_release`, SHA-256 `7a5aec54...10efc` | 549,938 B | 2 December, on Bukola's word |
| The `LICENSE` of each of those two repositories | 11,549 B and 11,357 B | 2 December, with the sets |
| Needle 3: `needle3.cact`, with its `config.json`, tokenizer, `LICENSE`, card and two figures, from `Cactus-Compute/needle3` at d6c7d6a | 35,672,569 B | 4 December, on Bukola's word |
| Cactus's engine 4.2.2 for Linux arm64 and macOS arm64: two runners, their header, three runtime wheels and the manifest, from `Cactus-Compute/cactus` at 7a7cdae | 5,617,099 B | 4 December, on Bukola's word |
| The source of Cactus's Python package at f16bf49, to read | 209,505 B | 4 December, on Bukola's word |
| Mobile Actions: `dataset.jsonl` and the card `README.md`, from `google/mobile-actions` at e920309 | 25,704,197 B | 4 December, on Bukola's word |

No model weights and no task sets were fetched for the build. The models and the first two sets came after it, on Bukola's word, and are below. Also read on 2 December, and kept in no file of the lab's: GitHub's and Hugging Face's pages about the harder sets, and two files of EvalPlus's source, for how it limits a check. Pi's image is `grx-lab-pi:fb0fe82`, 85.9 MB. As it stands on this machine, built again around the extension's seventh setting, it is `sha256:ace0ce1eb38aec5c76ecc6fb0e03aa1e84b50453e19bd0c8ef0f06c66b2dbcce`.

The workspace's own `target` directory holds 41 GB of build output, from all of the kernel's slices and this one. It can be made again, and `cargo clean` would give the space back.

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
| The two stricter sets | 1.9 MB |
| The six models | 17.28 GB |
| Needle 3, its engine and the package's source | 41.5 MB |
| Mobile Actions | 25.7 MB |
| Everything | about 17.71 GB |

## Limits

What is built does not do these things, or does them only so far.

**Not built**

- **No experiment runs a Pi node.** The runner sets up a solver and a collector, or one of the four structures of slice 2, and no Pi node. The Pi node is built and tested by itself. So the digest of Pi's image is in no manifest, which ruling 22 asked for.
- **Pi's files are not judged.** The judge puts an answer's text to a checker. What Pi changed is in its result and its outcome, and no checker is given it.
- **No role works on files.** The solver, the reviewer and the selector each put text to a model and read text back. The gate runs a draft and no more.
- **The lab cannot set a model's context.** It states one, and where the server is Ollama it refuses a call that was answered under another. To run under another context the server's own setting has to be changed, by hand.
- **A model's own settings that a request has no word for are written down and not stated.** Where the runtime is Ollama they are in the manifest, as the server gives them. No request carries them. See "The model adapter" below.
- **Each model has answered each task once.** Stage 2 is one answer a task at temperature nought, under one prompt and one cap. It says nothing of what a model does over several tries, at another temperature, under another prompt, or with thinking on. The order of the six is beyond chance at every step but one. See "The models set against each other".
- **Sixty answers of stage 2 were cut off at the cap**, and count as not passed. None was a finished answer. Whether a larger cap would have let any finish is not known, and Gemma 4 has the most of them.
- **A pass is a pass of the set's own tests**, which are few: an MBPP task has three assertions or so. An answer that passes them can still be wrong. See "Harder task sets, proposed".
- **The six are not of a size.** Gemma 4 E4B is 7.5 billion parameters by Ollama's count, and Qwen3.5 0.8B is at eight bits where the rest are at four.
- **The MBPP figures are of a sample**: 200 of the 427 sanitised tasks.
- **On MBPP an answer under another name than the tests call fails**, right or not. 63 answers of stage 2 did, and 12 more took other arguments. And some of MBPP's tests want what its statements do not say. Both lower every model's figure there, and the small models' most.
- **A request cannot tell Ollama "no stop strings" for a model that has its own.** SmolLM3's stand under an empty list: see "The one request to SmolLM3". Whether a list that is not empty takes their place is not seen. Only SmolLM3 has any, and nothing it wrote in stage 2 shows a cut.
- **Whether a model heeds the setting for thinking is known by comparison for one model only**, Qwen3.5 2B. For the rest it is known that they did not think with the setting at `none`.

**The model adapter**

- Plain `http` only: no TLS and no keys.
- A call can time out while waiting for a place, after a day.
- **What a model's own definition sets, and an OpenAI-compatible request has no word for, is outside the request.** In Ollama that is top-k, 20 for Qwen3.5 and 64 for Gemma 4; a repeat penalty where a model has one; Gemma 4's `draft_num_predict`; and a model's own stop strings, of which SmolLM3 has three. The model's digest covers them, so they cannot change under a request unseen, and the manifest holds them as Ollama gives them. At temperature nought top-k decides nothing. For a runtime that is not Ollama nothing of the kind is read.
- **The context is vouched for by Ollama alone.** For any other runtime it is stated and nothing checks it. And the check is of what the server says it has loaded, after the call, not of what the call ran under.
- **Thinking tokens are counted only where a piece of the stream came for every token**, for a reply that held both thinking and an answer and whose endpoint counted the two together, as Ollama does. Ollama was seen not to send one for each: there the split is an estimate, shared out by the pieces of each kind. All the tokens of a reply are the endpoint's count either way. See "The one request made by hand".
- **Thinking that a model writes into its answer** is not taken out of it or counted apart. The results say when a reply had a `<think>` tag.
- An endpoint that does not say how a reply ended has every reply read as cut off.
- A second kernel in the same process that makes a call again, while the first kernel's call for the same effect is still out, has the next cancel for that effect passed over. The call still ends at its own limit.

**Seeds and repeats**

- An experiment run again from nothing has other ids and other seeds. Only a branch repeats a seed.
- The offset is not in the structure or its digest. A store opened by hand, without the runner, under the wrong offset would mix seeds, and nothing in the store would say so.
- The kernel's own reproduction check reports a difference at the first call a replay makes afresh, because of the time counters. The lab's comparison sets them aside.

**The judge**

- **The marker guards against an answer that leaves early, not against one written to cheat.** A checker that runs the answer inside its own process hands it everything the checker holds, the marker with it. The two shipped sets run the answer as a program of its own, and keep the marker from it. But the tests of HumanEval and MBPP call the answer's function, so the tests and the answer share that program, and what shows the program ran to its end has to come from inside it. That is the checker's token, on the program's last line: an answer that went looking could read it in the file it is run from, print it and leave. And an answer need not leave at all to pass tests like these without solving the task: one that returns a value which says it equals anything would do. Nothing in the same process as the tests can be kept from the answer.
- **The checker and what it runs are one user in one container.** Docker Desktop's machine has nothing that stops a process reading, or tracing, another of the same user. An answer written to attack the checker itself could. For the shipped sets that is a longer road to what the line above already gives. A checker that judges an answer from outside, by what it prints, would have to close itself off, or the answer be run as another user. Neither is built.
- An answer can read the checker's files, the tests among them.
- The marker is looked for in the last 64 KiB of what a checker printed. An answer that printed a megabyte before its tests could push it out of what the runtime keeps.
- `passed` also needs the checker not to have been killed for time or memory. A killed checker never leaves with status nought, so no test tells those two conditions from the status alone.
- The judge runs again for every store. A score is not reused on a branch.
- Docker Desktop is the only container runtime this has run on. The answer reaches the checker through a directory under the system's temporary directory, which Docker Desktop shares by default.

**The stricter sets, and judging again**

- **The figures under the stricter tests are this lab's, and not EvalPlus's own.** The tests are EvalPlus's. The limits are not: one limit of sixty seconds for a task's tests together and 256 MB, where EvalPlus limits each test by its own solution's time and allows 4 GB. The prompts are the lab's. And numpy is stood in for.
- **Where the tests want a number to its last digit, the processor can decide.** The expected numbers were worked out on another machine. MBPP's problem 590 shows it, and was left out. Where the tests compare plain numbers, or lists of them, they allow for it. Where a number is inside something else they do not, and an answer right on this processor could fail there. No other task's own solution failed that way.
- **What stands in for numpy is not numpy.** It does not stretch one number over a list, where numpy would call a lone `5.0` close to `[5.0, 5.0]`. And it takes a list whose rows differ in length, which numpy refuses.
- **A stricter task's own solution is the release's**, and the first set's own was not put to the stricter tests.
- **The new verdicts are not scores.** They are lines in a file beside the results, and nothing that reads a store sees them.
- **A judging again holds an answer to its prompt and to nothing else.** That the other set's tests mean the task the prompt states is the other set's to see to.
- **The MBPP figures under the stricter tests are over 168 tasks** of the sample's 200, and HumanEval's over 163 of 164.
- **How long a check took is not kept.** A check killed at its limit is told from one that ended, and no more. On a loaded machine an answer near sixty seconds could fall either side.
- **That no model is called, and that the stores are only read, are held by how judging again is built**, and a test of each: one with no server there, one that sets every file of the stores against itself. Neither is a line that can be broken.
- **One store's tasks under two prompts are not told apart.** A store is taken to hold each task once: the first message for a task is the task's, as the runner has it.

**Pi**

- A run holds one place among the calls in flight however many requests it sends. Its requests are not counted one by one against the limit.
- What Pi's model thought is not kept, and its thinking tokens are not counted apart: Pi's counters are what Pi's own events give.
- The context is asked about once, when a run has ended, and not after each request Pi sends.
- Pi's event stream holds times and ids Pi makes up, so two runs of the same request do not save the same stream. The result is the same.
- The directory of streams is beside the store, not in it. A branch, a migration and an archive do not carry it.
- The image is built by hand, with the command at the top of `pi/Dockerfile`. Nothing checks that the image on this machine was built from the source that is vendored.
- Building the image twice from the same source gives two digests. It has been built several times here, around each change to the lab's files in it and each break check of them, and the digest above is the last.
- Pi's source adds about 40 MiB to this repository's history.

**The runner and the tests**

- The code's version is read with `git` from the tree the crate was built in, when work is done. A binary moved away from its tree says its version is unknown.
- Which folders iCloud syncs is taken from their paths: `Desktop`, `Documents` and `Library/Mobile Documents` under the home directory. The system is not asked whether syncing is on, so those three are refused where it is off, and a folder synced by other means is not known.
- A plan written for an earlier version of the lab is refused by a later one that added a setting. The first stage 1's plan is such a plan.
- The stub counts a token for each word.
- Tests 7 to 10 need Docker and their images, and fail without.
- Each of the checks that were broken has a test that fails. One thing done to the judge is no check and was not broken: staging the checker's files changes nothing a test can see. A runtime that is slow to start a checker is shown not to have it killed before its time. Nothing shows a quick checker being kept from a false time-out by a runtime that is slow to say how it ended.
- Two things about the shipped checkers are held by their text alone, through the digest that pins each set and a test that reads them: that the token is not the judge's marker, and that the program is given no standard input. No answer can be made to pass or fail by either while the token is in the program. Of the scripts inside Pi's container two were broken: the extension that adds the seed, and the workspace being a copy. Not broken, and so not shown: what the scripts do when the pipe to the lab is not there, the 256 KiB bound on a changed file's content, and links and removed files among the changes. No test has Pi remove a file, change one it was given, or write one that is not text.

**Slice 2: roles, the gate, structures, nodes added, and the analysis**

- **One request has been made to a real model in this slice by hand.** Reviewer A's words, reviewer B's, the plan-first prompt and what a gate hands back have been put to three real models, in runs A and B, and the selector's words on 4 December. Thinking as a kind of room has been tried against the stub alone. What a real model makes of it is not known.
- **Thinking is not counted exactly on Ollama for a reply that holds thinking and an answer.** The one request made by hand brought 760 pieces for 1,024 tokens. The split is then an estimate, and the results say so task by task. This will be so of every task of the thinking arm that thinks and answers. One request is all that is known of it: whether the shortfall is always of this size, or is the same for SmolLM3, is not.
- **Where fewer pieces came than tokens, the tokens that came in no piece are shared between thinking and answer as the pieces are.** Which they were is not known: the marks a model writes around its thinking, or tokens the server packed into one piece.
- **The cap is kept by the endpoint.** The lab states it in the request and counts, afterwards, every call that wrote past it. It does not stop a reply itself.
- **Nothing checks a prompt's length against the context.** A selector shown three long answers, or a solver handed back a long draft with a long account of what was wrong, could pass the 4,096 tokens the server gives a prompt and its reply together, and the server would cut it without saying. A task's line gives the prompt's tokens, summed over its calls. In the selector runs of 4 December the longest prompt was 2,623 tokens and the longest prompt and reply together 3,079, so none was cut. That was read from the stores afterwards, by a script.
- **The gate reads three ways of showing an example, and no others**: a `>>>` line, an `assert`, and a whole line of a docstring's prose of the form `f(...) == value`. In HumanEval 96 of the 164 tasks show examples it reads, and 68 show theirs in ways it does not, as with `=>`, an arrow or "returns", or show none: for those it asks only that a draft is Python and has the function's name. A claim that runs over two lines, one that speaks of a name from the sentence around it, and one in the task's text outside a docstring are not read.
- **The gate holds a draft to what the task shows, flaws with it.** See "The gate, put to the sets' own solutions".
- **The gate finds what a draft defines by reading it**, and not by running it: what is bound at its top, also under an `if`, a `try`, a `with` or a loop there. A function made some other way is said not to be there.
- **A draft that the gate has failed twice is still judged.** And a draft that was handed back is not judged at all: only the second is. Whether the first would have passed the task's own tests is not known from the store's score. It is in the log.
- **A review that cannot be read is the draft's verdict under the reviewer's name.** The outcome is the draft, and the task passes or fails as the draft does. So an arm with a reviewer that is often unreadable looks like solo, and its pass rate alone does not show it: the count of unreadable reviews does. A review that approves is the draft too, and is no sign the draft is right.
- **A selector's order turns by task and not by try.** A task is shown in the same order however often it is run, so a model's lean toward a place is spread over tasks and is still there within one. Over a set each solver's answer is first for about a third of the tasks, and not for a third exactly. Answers that are the same text are shown once, so how many a selector is shown varies from task to task.
- **Which of three answers reaches a selector last is not fixed**, so two makings of the same store can hold the selector's records in another order. What is asked and answered is the same.
- **At a temperature above nought each model samples under its own top-k**, which no request can state: 20 for Qwen3.5, 64 for Gemma 4, and the runtime's own for the other two.
- **Nodes are added after the one solver of a recorded store, and nowhere else.** A structure of three solvers cannot be grown from recorded stores by the kernel's replay: a branch has one parent. Since 4 December their recorded answers can be handed in instead, as point 98 says, and the kernel verifies nothing of what is handed in.
- **A store that nodes were added to holds other records than the recorded one for the same runs**: its solver is of another revision and carries the task. Its calls are the recorded ones.
- **"Matches the same structure run from scratch" holds against the stub, and held for 323 of 331 tasks with a real model.** Run A's eight are drafts the server wrote otherwise: seven of them because its solver's calls came after a reviewer's, and two because of Ollama's version or the stream, one of the eight being both. See "Solo from scratch, twice". That the reviewer's calls are the cause is said by leaving out every other, and by no test of its own. Which of the version and the stream is the other cause is not known.
- **An arm of several stores has an interval and no exact test.**
- **The interval is over tasks.** It says how far the difference would move were other tasks of the same kind drawn. It says nothing of how far a model's answers move from one seed to the next, unless an arm is several stores. And nothing is allowed for how many pairs a comparison holds.
- **A comparison reads results files, and takes them at their word.** A file that was not written again after its store changed is not known to be stale. Results written before this slice are refused, since they do not say how thinking was counted.
- **The results of stages 1 and 2 as they are in the repository were written before this slice.** Carried out again, they would be written with more in each line. `stage-2-under-plus` has been.
- **A gate's check holds no place among the calls in flight.** It runs beside whatever model call is out, and each slows the other on this machine.
- **Two models in one structure are asked turn about**, and a server that cannot hold both in memory loads one and then the other. What that costs in time has not been seen.
- **A role leaves an empty entry in its node's state for each item it handled.** The kernel has no way to take one out.
- **A structure with a way back holds 50,000 tasks to a store at most.** No test sends that many: the refusal is held by its text.
- **What the gate hands back is cut to its last 2,000 characters**, so a long account of what was wrong loses its start.
- **The command's `compare` and its `--recorded` are held by a test of how its flags are read, and by hand.** No test starts the command for either. `compare` was run by hand on stage 2's results, twice, and wrote the same bytes.
- **A container Docker lists and will not show is not counted as left behind.** By Bukola's ruling of 3 December. Docker still lists one of the judge's, from the machine's restart on 2 December, and says to every question about it that there is none such. Were Docker to list a container that is in truth still running and yet refuse to show it, the judge would not count it either. That has not been seen: the one that is listed ended with status nought before the restart.
- **Run B is one making of each arm**, at temperature nought. That a model's reviews and second tries would come out the same in a second making is not shown. For Qwen3.5 2B the solver alone was shown to repeat itself.
- **SmolLM3-3B and Phi-4-mini have each been run solo twice under Ollama 0.40.19**, and once before under 0.40.16. Phi-4-mini wrote the same 331 replies all three times. SmolLM3-3B differs in two replies of 331 between any two of its three makings, never the same two, and no verdict moved. Why a model at temperature nought wavers so is not known. Every arm added to SmolLM3-3B's solo store rests on the one making of 3 December.
- **Nothing is allowed for the number of pairs set against each other in run B**: twelve arms against solo and twelve against plan-then-code. The one difference told from chance, the gate's for Qwen3.5 2B at 0.008, is one of twelve against solo.
- **Over 331 tasks a difference under about five points is not told from chance** where two arms disagree on sixty tasks or more, as plan-then-code and solo do. The intervals say so.
- **Where an arm lost no task its interval cannot reach below nought**, since no draw of the tasks holds a task lost. The gate's intervals are of that kind. The exact test is the one to read there.
- **Run B says what these words get from these three models, and little of reviewing as such.** Reviewer A got no usable review from any of the three: a bare word from one, and the draft's own answer back from the other two. Reviewer B got near nothing but approvals from two.
- **A draft's own assertions are part of the answer.** The judge and the gate run an answer as a program. 49 of Phi-4-mini's solo drafts stop at an assertion the model wrote under its own function, and fail for that. Judged again on 4 December with appended tests taken out, 15 of the 49 pass and 34 fail the task's own tests: see "Every arm of run B without the tests its model appended". Every run's own figures are still the judge's on the answer as written, and Phi-4-mini's are the lower for it by 12 to 19 tasks in four of its five arms. The gate and the reviewers saw the drafts as written in every arm, and that was not made again.
- **What a revision changed, and the kinds of reply the lab could not read, were counted by reading the stores with scripts that are no part of the lab.** They only read, they are not in the repository, and no test holds them. They are kept in `~/graphreact-lab/read`. Where they count the same thing as the lab's results they agree with them.
- **The machine was doing other work through the runs.** The minutes given are that day's, on this machine.
- **Reviewer A, as worded, is no reviewer for Qwen3.5 2B.** It gave a corrected answer once in 321 reviews. SmolLM3-3B and Phi-4-mini answer its words another way, with a block nearly every time, and the block is most often the draft. See "Run B".
- **An arm made by adding nodes to a recorded store may not be the arm a run from scratch would give.** Run A shows the drafts differing on eight tasks of 331 for Qwen3.5 2B. The verdicts did not differ on those eight. Run B's arms by replay rest on the drafts of the solo runs of 3 December, and are fair against solo, which is the same drafts.
- **Agreement is of what the results say, and not of the stores' records.** Two replies that were not usable agree where they failed for the same reason and wrote the same number of tokens: their text is not in the results. And where nodes of a structure work side by side, two makings may hold the same steps in another order, which is counted as a trail that differs. Run A's structure has no two nodes side by side.
- **The comparisons of runs A and B, and of the solo runs, are plans no test holds.** The four comparisons of 4 December, `c-compared`, `c-compared-select`, `c-compared-select-in-words` and `c-compared-stripped`, are held by `tests/plans.rs`. A name that is no file or no store would have stopped a comparison, and none stopped. That each arm's name stands over the right results was checked by hand: tasks passed, won and lost were counted a second way from each arm's own results, and agree with what the comparisons wrote.
- **Stage 2's record is Ollama 0.40.16's, asked for whole, and no arm of run B rests on it.** Each rests on a solo run of 3 December, made under 0.40.19 and asked for as a stream, as its reviews and second tries were. Five drafts of 993 differ between the record and those runs. Which of the version and the stream changed them is not known, and for SmolLM3-3B's two it may be neither.
- **Plan-then-code differs from solo in two things at once**: the prompt, and the cap, 1,536 tokens where solo had 1,024. A difference between the two arms is of both together.
- **A reviewer of another model than its solver's has been run for one reviewer only.** Phi-4-mini reviewed Qwen3.5 2B's drafts and SmolLM3-3B's on 4 December. No other model has reviewed another's, and every reviewer of run B is of its solver's own model.
- **The thinking arm is over a hundred tasks**, so its intervals would be wide: nearly twice as wide as over 331. The hundred were not drawn by set. And whether SmolLM3 takes the word `medium` is not known. **It was left in no run, by Bukola's word of 4 December.** Its plans stand in the repository, unrun.
- **The fixed hundred are fixed by the tasks' names.** A set whose tasks were named otherwise would give another hundred.
- **What a revision "fixed" or "broke" is said against the other arm of a pair.** It is what the words mean only where that arm is the drafts alone.
- **That a plan asks as stage 2 did is held by a test of the plan files.** That the runner then reuses what is recorded is held by the tests against the stub, and was seen in runs A and B, where every recorded call was reused.

**The rulings of 4 December: judging again, the selecting gate, recorded answers, the selectors**

- **Each arm on recorded answers is one making**, at temperature nought, on one making of each model's solo answers. That a selector or a reviewer would write the same replies again is not shown. SmolLM3-3B's solo answers are seen to waver on two tasks of 331.
- **SmolLM3-3B's 64 of 331 as a selector is what the run's rule reads, and not how it chooses.** 237 of its 326 choices were in words that rule does not read (points 120 and 124). By the last ruling of 4 December a rule was stated for such words and the answers it names were judged: 189. That rule was written after the replies were read, and the stores still hold no choice for those tasks.
- **The selector's prompt is one wording.** It asks for the number on a line of its own, and one model of three mostly did not give it so. What another wording would get is not known.
- **The selecting gate's lead over the best single model rests on that model's appended assertions.** As recorded it is told from Phi-4-mini alone. With appended tests taken out it was read off as six tasks ahead and not told from it. Made again on stripped answers and judged, it is seven ahead and is not. Which is the fairer base is Bukola's to say.
- **The figures "with appended tests taken out" for the selectors of 4 December were read off, not judged.** They are the recorded verdicts of the solo answers each arm took, counted by a script. They have no interval. The two reviews have none at all. The selecting gate's was read off too, 227, and was then made again on stripped answers and judged, 228, with an interval.
- **Taking out appended tests changes what was judged and nothing of what was made.** A gate still handed drafts back for their own assertions, a reviewer and a selector were still shown them, and the selecting gate still turned such an answer away.
- **Rule `appended/1` reads an answer as text.** It takes out an `assert`, a call and nothing else, and an `if` on `__name__`, after the last `def` or `class` of the top level, and nothing else. A test written as a loop, as an assignment and a comparison, or above the function stays in. A second writing of the rule with Python's own parser agrees on all 4,802 answers, and both are this lab's reading of Bukola's words.
- **The looser reading of a review was put to run B's three arms and to no other.** Phi-4-mini's reviews of the other two models' drafts hold 32 approvals written inside a fence, read as unreadable. No verdict would move.
- **The kernel verifies nothing of answers handed in.** That each is what its recorded store holds rests on the lab's reading of the store and on its tests. The results give each handed-in answer's digest and the run it came from.
- **What handed-in answers cost is in no store's own counts.** It is in each task's message, in the run's results, and since the last ruling of 4 December on each line of a judging again of such a store, read from that message. Before that a judging again did not carry it.
- **An arm of handed-in answers is not the arm a run from scratch would give**, where a solver wavers. Its three solvers were each asked alone, on another day, and not side by side.
- **The selecting gate sees what the gate sees.** It passes an answer that runs the task's own examples, and 72 of the 292 answers it passed fail the hidden tests. Where a task shows no example it reads, the first answer that defines the function and runs is taken.
- **The order answers are shown in is fixed by the task's name.** A selector's lean to a place and its skill cannot be fully told apart from one order a task. Each solver's answer is first on about a third of the tasks.
- **The selecting gate and the selectors are in two comparisons.** No interval was made for a pair across them.
- **Nothing is allowed for the number of pairs.** The first comparison of 4 December sets fifteen pairs against each other and the second ten, and the two of the last ruling ten and six. The selecting gate's 0.009 against the best single model is one of them.
- **A selector's check that an outcome came from one of its solvers has no test.** The structure never sends it another's. The like in the selecting gate was taken out as unreachable.
- **The seven commits of the build each compile alone, and the unit tests were run at each.** The tests that make containers were run for two of the seven, and for the whole at the end.
- **Twelve of the thirteen judgings again were made from 4787800, and one from c2caea2** (point 127). Its results are the same bytes either way.
- **What the selectors and reviewers did was counted by scripts that are no part of the lab**: the shapes of replies with no choice, what words would give, the tasks where a choice mattered, what a revision changed, and the selecting gate against each selector. They only read, they are in `~/graphreact-lab/read` and not in the repository, and no test holds them. Where they count what the lab's results count, they agree: tasks passed, choices by form and place, and the exact test of the two pairs both made.

**The last ruling of 4 December: choices given in words, and the selecting gate on stripped answers**

- **Rule `choice-in-words/1` was written after the replies were read.** Its three forms are the shapes one model's replies to one prompt were seen to have. It reads 234 of that model's 239 unread replies, which is what it was fitted to do, and nothing is allowed for that. Four replies that state a choice in other words stay unread, each naming answer 1.
- **Words are not read where a reply gave a number**, also in the three replies of 240 where the two name different answers.
- **The reading of words is a judging made afterwards.** The selectors' stores hold no choice for the 234 tasks, the runs' own results still say 64, and nothing that reads a store sees the recovered choices. They are in the judging's own results.
- **The selectors were not asked again.** SmolLM3-3B's 189 is one making read another way, and not a second making.
- **The second writing of the rule is a script and no part of the lab.** It agrees with the lab on all 993 tasks. No test holds it, and it is in `~/graphreact-lab/read` and not in the repository. So are the counts of places, of whose answer was taken, of the tasks where a choice mattered, and of what the selecting gate did on stripped answers.
- **The selecting gate on stripped answers is one making, on one making of each model's solo answers.** It calls no model. A second making was not made.
- **Stripping is done to the answer and not to the model.** An answer by a solver that appended nothing could be another answer than the stripped one.
- **Rule `appended/1` leaves the blank lines that stood before an appended test.** A stripped answer's digest is not that of the same function written plain, and a selecting gate does not take the two for one text.
- **Tokens of an arm on stripped answers are what the answers cost as recorded.** What the stripped text alone would have cost to write was not counted.
- **Answers handed in stripped have been run with the selecting gate alone**, against the stub and on the recorded answers. No selector and no reviewer has been shown them.
- **The stripped arm of Phi-4-mini with the gate is the morning's**: its gate saw the drafts as written, and only its final answers were judged stripped.
- **Pairs across two comparisons were counted by a script**: the morning's selecting gate against each selector with words read. No interval was made for them.
- **The name of rule `loosely/1` is named in tests by the lab's own constant alone.** A change to the name would fail no test. It is older than this ruling and was left.
- **The four commits of the build each compile alone with their tests, and the unit tests were run at each.** The tests that make containers were run for the commit they bear on. The whole suite was run on the same files before the first commit, and again after the last.
- **All six outputs were made from cb59535.** A test holds each to its own manifest and results.
- **Points 129 to 149 were accepted on 4 December**, after the experiments had ended. See "After the last ruling".

**A swarm of Needles: the report before the build**

- **Nothing here is a measurement.** Eight requests were made, of which four were one request. They show that the engine runs here and what a reply holds.
- **"The same answer to the same bytes" was seen four times**, for one request with five tools. Nothing is known of it across sixty tools, long requests, or a machine under load.
- **The engine's source is not published.** What it does to a reply is known from Cactus's pages and from eight replies. What it holds was read off its file, which is stripped.
- **The times are one evening's, in Docker's Linux, with the machine doing other work.** Nothing was timed on the Mac itself.
- **The token counts are of the draft list.** A change to a tool's words changes them.
- **Cactus's pages disagree with each other in three places**, named under "Needle 3, as found". Where the engine or the file could be asked, it was. What neither could be asked, such as how the confidence is made, is as Cactus says it.
- **Cactus's figures are its own.** No one else's figures for Needle 3 were looked for beyond a first search, which found reports of mixed results and of indirect requests failing.
- **The package source read is at one commit, which says 4.3.0.** PyPI's 4.3.1 was not read.
- **The tool list and the kinds of task are one author's proposal**, written knowing what Cactus advises and having seen eight replies.
- **The design has not met the kernel.** That the adapter needs nothing the kernel lacks is read off the model adapter, which needs nothing, and is not yet shown by code.
- **Points 150 to 195 were accepted on 4 December, with seven rulings and an addition to F.** See "A swarm of Needles, step 1".

**A swarm of Needles: step 1 as built**

- **Nothing here is a measurement.** B and F have not been run. Five requests were made by hand and nothing is counted from them.
- **No one but their author has read the tasks.** The words of the 300 requests, the sixty tools and what each task expects are one author's. The thirty written out are for Bukola's check.
- **Some indirect requests have a second tool that would serve them once the list is long.** "Ada's messages keep buzzing during my meeting" is written for `mute_conversation`, and among sixty tools `set_do_not_disturb` is there too. "I've heard this song too many times today" is written for `next_track`, and `pause_music` is of the same domain. "I can't see a thing in the bathroom" is written for `turn_on_light`, and `open_blinds` is of the same domain: in that task's world the bathroom's blinds are shut, and the fact says nine in the morning. The judge fails the other tool. How many of the sixty indirect tasks are so was not counted.
- **A request no tool serves can have a sensible first step among the tools.** "Forward Emeka's last message to Ada" can meet `read_last_message` in its list. By ruling 5 any call fails it.
- **B's figure will not be Cactus's measure made again.** How Cactus wrote the prompt and what it counts as exact are not published. The form of the tools, the date as a fact, the one call a row and the comparison are the lab's.
- **The outcome of two of B's 961 rows is known before B is run**, from H12 and H13.
- **The stand-in is no model.** The tests show that the parts fit. What the engine does over 3,361 calls is not known: a call past its limit, memory under load, a reply that is not JSON. Thirteen real replies have been seen in all.
- **The reading rule has met five real replies.**
- **Reuse rests on the engine giving the same answer to the same bytes**, which has been seen for one request, five times of five. F's arm made again will say more.
- **Times will be this machine's, one call at a time, in Docker's Linux**, with whatever else the machine is doing. A container has no limit on processors.
- **The estimates of three hours and one hour rest on five calls** at five to seven tools, and on one evening's time to read sixty.
- **The tools of a chat request have met the stub only.** What Ollama sends for a model's calls in a stream has not been seen: whether a piece gives an index, whether arguments come whole, and how thinking and calls come together.
- **Nothing can yet ask a Qwen model with tools.** No node, no reading rule, no prompt and no plan.
- **The comparison of seven arms allows nothing for its 21 pairs.**
- **The commits were cut from one working tree and none was built alone.** Which file each needs was reasoned and not compiled. One of them, ddd4965, fails clippy by itself. The whole suite, clippy and `fmt` were run on the last.
- **Pi's adapter names its containers by a count of its own**, as Needle's first did.
- **A test that nothing has been run will fail on the first run**, and is to be replaced then.
- **Points 196 to 230 were accepted on 6 December, with three rulings on the tasks.** See "A swarm of Needles, before the runs". The two limits above on second tools and on first steps are what those rulings answer.

**A swarm of Needles: before the runs**

- **Nothing here is a measurement.** B and F had not been run when this was written, and no request was made by hand.
- **The tasks were read by their author, once.** The 60 indirect tasks, the 60 that no tool serves and the twelve spares. No one else has read the 270 that are not among the thirty.
- **The bar for a second call is one reader's, taken from three examples.** Two of the three second calls are Bukola's. The third, an alarm for the eggs, is not ruled on.
- **Six were read closely and left with one accepted call, five of them by the author alone.** A ruling the other way on any of them adds an end state, and no model need be asked again for it.
- **The second tools stand in the longer lists only.** In `tools-5`, `tools-10` and `domain-5` the two ways of judging are one, by how the lists were drawn. What the main count adds, it can add to the longer lists alone: at most three passes of 300 to `tools-60` and two to `domain-10`, and none to `tools-5` or `tools-10`. So the main count can favour `tools-60` in the first comparison that matters, and `domain-10` in the second, by that much. The count by the first answer only cannot.
- **The sixty indirect ways of asking that the seed did not draw were not read.**
- **"A chain" was read as tools alone.** One of the three, the renaming, is a chain that loses what no tool reads.
- **The thirty were not shown again before the runs**, though three of them changed.
- **A wrong argument's kind is read from the nearest accepted call.** Where a reply makes two calls of an accepted tool, or a task accepts two, another rule could name another kind.
- **The kinds can add up to more than the tasks that failed by a wrong argument.**
- **B's kinds are read from the shape of one value**, the event's date and time. Its other arguments are text, whatever they hold: an email's address and a contact's phone number are text.
- **Nothing is allowed for the two comparisons being two.**
- **A request by hand is held off a set by its words, and off the set of its own plan only.** A word changed gets by, and under F's plan a row of B's is not known for one. Beyond that the rule is kept by the one who asks.
- **Two rows of B were seen before B was run**, H12 and H13 of 4 December.
- **The 59 breaks are of what was built for these rulings.** What was built before was broken then, and not again.
- **The three commits were cut from one working tree and none was built alone.** The whole suite, clippy and `fmt` were run on the tree they make together.
- **Points 231 to 252 are not ruled on, and none is decided.**

**A swarm of Needles: runs B and F**

- **One model, one engine, one gate.** Needle 3 under engine 4.2.2, with the gate as shipped. Nothing here says what another model does with a long list, nor what Needle puts with its gate off.
- **One run of each, and one draw.** The engine repeats itself to the byte, so a second run would say nothing new. What was not varied is the draw: one seed gave the 300 tasks, the world each starts in, and each task's seven lists. Another seed puts other neighbours into the arms drawn from all.
- **The intervals and the exact tests take the 300 tasks for 300 separate draws, and they are not.** They are four to a tool and come from templates. The intervals are too narrow by an amount that is not known. That the two named differences are far larger than any such allowance is a judgement and no measurement.
- **Nothing is allowed for the two named comparisons being two**, nor for the 19 beside them.
- **The tasks are their author's.** They were written by the one who built the judge, read once, in English, a sentence each. Which tasks accept a second call, and which requests no tool serves, is one reader's view.
- **In `domain-5` and `domain-10`, a task outside every domain is shown the tools of a domain the seed drew for it.**
- **The table of neighbours is no experiment.** A longer list holds more neighbours, and the table does not tell the two apart.
- **What scripts counted is held by no test**: B's tools, the order of properties, the days and what was withheld, and F's gate, neighbours, opposites, dates and thresholds of confidence. The scripts are not in the repository.
- **A pass on a task no tool serves says that no call was put. It does not say the model saw there was no tool.** The gate was as shipped in every arm. What Needle would have put with the gate off is known only as what the engine withheld.
- **"Changed nothing" depends on where the world started.** The same wrong call changes a world that starts otherwise.
- **A confidence is of three things**: a call put, a call withheld, and no call written. The figure over every reply mixes them.
- **The thresholds of confidence were looked at after the run, on the same tasks.** A threshold chosen from these tasks and tried on others would do worse, by an amount not known.
- **The times are of this way of asking and of a busy machine.** Each call loads the weights and reads the tools afresh in a new container, one call at a time. A program that kept the engine loaded and the tools read would spend little of that. The arms ran one after another while the machine did other work, and the same bytes took a quarter less time the second time.
- **B's 76.1% is not Cactus's measure made again.** The form of the tools, the order of their properties, the date given as a fact, one request for a row and the comparison to the letter are the lab's. Twenty-three of its 199 wrong arguments differ from the row in case, marks or spaces alone.
- **Why the names follow the order of the properties is not known**, and the 84.2% is arithmetic. Nothing was run to see it.
- **B's split of days into named and given by their relation to now is a script's rough rule.**
- **Two of B's 961 rows were seen before the run**, H12 and H13.
- **Why a weekday goes wrong was not looked into.**
- **F's thirty raw replies were three or four to a store.** No arm had thirty of its own read by hand.
- **The four requests by hand decide nothing.**
- **No router, no specialist, no fine-tuning, no compound request and no Qwen model is in any of this.** What the two named comparisons mean for a swarm is not decided.


**B again, and credit on recorded answers**

- **B again is one run under one other order.** It says what the alphabet's order does on these 961 rows with this engine. It does not say that the order is the cause in any row but by the comparison of the two runs, and it changed the order in 2,227 tools at once and not in `create_contact` alone.
- **B again is still not Cactus's measure.** The form of the tools, the date given as a fact, one request for a row and the comparison to the letter are the lab's. Whether Cactus hands the properties over in the alphabet's order is not known.
- **The interval and the exact test of B against B again take the 961 rows for 961 separate draws.** The rows come from templates, so the interval is too narrow by an amount that is not known.
- **What scripts counted of B again is held by no test**, as for B: the tools, the names of a contact by the order of the row, the days, and what was withheld.
- **Credit here is of one set of recorded answers.** Each model answered each task once, at temperature nought, on 3 December. The shares are of those answers, on these 331 tasks, under the stricter tests, with the tests a model appended taken out. Another run of the same models, other models, or other tasks could share the credit otherwise, and nothing here says by how much.
- **Leaving a family out is exact for the answers, and not for their order.** A solver never sees another's answer, so the others' recorded answers are what they would have written without it. But the order is that of the three with the absent one passed over, so of the two that are left one is first on two tasks of three. A structure built of two solvers would turn them evenly, and was not run: the lab's selecting gate is of three.
- **Leaving the gate out is one choice of several.** "Without it" is the first answer taken, in that order. With one family always first, the first answer of a pair would pass anything from 159 to 223 by a script's count. So what the gate adds, and the gate's Shapley value, are measured from a baseline that could have been set elsewhere. Against Phi-4-mini alone, all three with the gate add seven tasks. *Since then the figures were made on the mean of every order: see "Point 282: the first answer and the gate under every order".*
- **A Shapley value depends on what a set of no family is said to pass.** It is said to pass nothing. In the game of four nodes it depends too on taking the first answer where the gate is not.
- **The intervals take the 331 tasks for 331 separate draws, from two sets taken as one.** They hold what another draw of tasks like these might give. They hold nothing of what another run of the models would give, since no answer was drawn again.
- **Nothing is allowed for the number of intervals looked at**, and no interval was made on the difference between two families' values. The Shapley intervals of Qwen3.5 2B and SmolLM3-3B overlap. *Since then that interval was made: see "1. The difference between two families' Shapley values".*
- **The fit is of three weights to six numbers, and is tried on one.** It has no constant and is in counts. That it misses the seventh by so much says a sum of weights is the wrong shape for these structures. It does not say which shape is right. *Since then a second shape was fitted: see "2. The second fit".*
- **Success and blame are read from one structure.** A success of the gate is a task it checked and passed, whether or not the first answer would have passed anyway. What the gate added over the first answer is in part 1, and is far smaller.
- **Blame is given only where a family passes alone.** A task every family fails alone is blamed on nobody, though a better solver would pass it.
- **Where two families gave the same text, the one shown first has the success or the blame.**
- **The judge was run again on answers it had judged before, and gave each the verdict it had.** None of the 936 pairs of a task and an answer was judged two ways, and the gate's checks came out as in run C. That is one check at a time on a quiet machine. It is not a proof that a verdict near a limit of time will always come out the same.
- **The tables of the section were printed by scripts kept outside the repository.** A test holds the passes of the fourteen structures, the shares, the weights and the counts of success and blame to the files. Nothing else in the section is held by a test.

**Credit under every order, and the design of a team of Needles**

- **Nothing was run but the lab's tests.** Every figure of credit under every order is worked out from records by a rule. That the rule gives what a run would give is held one way: the fourteen structures replayed in the order they were run in come out as recorded, line by line. No structure was run under another order to see.
- **29 checks are on no record, and the figures are given at two ends for it.** The ends say what the figure can be at the least and at the most. They do not say where between the two it lies, and nothing was assumed about that.
- **The ends of two figures are not from one way of the checks.** Two figures given as ranges cannot be taken from one another by their ends.
- **A check taken from a gate of 3 December was made in another run than the fourteen.** It is taken as the same check by its script, its image and its limits, and all 561 answers checked in both came out alike. That is not a proof for the 186 that only the earlier gates checked. A check near its limit of time could come out otherwise on another day.
- **The mean of every order is a baseline that was chosen.** It counts each order alike. A structure that is to be used has one order or one rule of turning, and its passes are those of that rule and not of the mean. With all three and the gate, one order passes 212 to 214 and another 237 to 243.
- **The intervals are as before**: the 331 tasks taken for 331 separate draws, from two sets taken as one, with no answer drawn again. Each end of a range has an interval, and the two together are not one interval for the range.
- **The interval on the difference between Qwen3.5 2B and SmolLM3-3B does not hold nought, and its upper end as run is 1.5 tasks away.** It is one of six such intervals in two games, with nothing allowed for the number looked at, on answers each model gave once.
- **The second fit is one more shape, fitted one way.** Three weights to six numbers, by least squares on shares, and tried on one number. It misses that one by 61 tasks. That says this shape is wrong for these structures too, and less wrong than a sum. It does not say which shape is right. Why it is wrong is counted from the records by a script, with no test on three of the counts: the families fail on the same tasks, and the gate does not take every answer that passes.
- **The second working of the new figures is a script outside the repository**, and no test holds it. A test holds the figures of this record to the lab's file, and the file to what the records give when it is worked out again.
- **The team of Needles is a design and no more.** Nothing of it is built. The router's tools have never been shown to the engine, by a run or by hand. How Needle 3 takes seven tools with no arguments is not known: it may call none, call two, or have its call withheld by the engine's gate.
- **The figures of the design are from a script kept outside the repository.** 169 and 204 are run F's, and a test holds those. The passes by kind, 207, 229, 60, the 220 and 210 of one Needle read as a router, the ends of the random router and the 230 are held by no test.
- **That a request a tool serves cannot pass at a wrong domain is reasoning about the world, not a measurement.** It rests on each tool keeping to its own domain's part of the world and on every value read being unlike every other. No test holds it yet.
- **The right route is a choice between two readings**, and the perfect router moves by 22 tasks with it. Neither is decided.
- **The random router as a mean is no router anybody would build.** It is a floor for the router's place, as the first answer taken was for the gate's. Read against one Needle with all 60, the router's share would be another number.
- **Reuse rests on the same bytes giving the same reply.** Run F made one arm twice and all 300 replies were the same. The `domain-10` arm was made once.
- **The team would be measured on the tasks its parts were looked at on.** Run F's results on these 300 tasks were seen before the router's tools were written. No word was chosen for them, and no test can show that.
- **The 300 tasks come from templates, four requests a tool.** An interval over them takes them for 300 separate draws and is too narrow by an amount that is not known.
- **One model stands in every place of the team.** What the design would credit is a place and its list. It says nothing of a team of different models.

**The 29 checks, each order against its first family, and a team of Needles built and run**

- **The 29 checks were made on another day than the rest.** They are the same check by its script, its image and its limits, and the two answers checked on both days came out alike. A check near its limit of time could come out otherwise on another day.
- **The figures under every order are still worked out by a rule, and no structure was run under another order.** Two workings that share no code give the same tasks passed for all twelve orders. Both read the same records.
- **The family that goes first was chosen on the tasks it is then counted on.** The rule "the family that passes most alone goes first" reads 158, 191 and 221 from these 331 tasks. The gain of an order over its first family is counted on the same 331. The three counts are far apart, so another sample would likely pick the same order, and nothing here shows it.
- **Twelve intervals of an order against its first family are shown, with nothing allowed for the number looked at.** Each takes the 331 tasks for 331 separate draws, on answers each model gave once.
- **"The gate behind a family only adds to it" is of these answers and this gate's check.** In all twelve orders no task that the first family passes alone is lost. It is a count and no proof.
- **One model stands in every place of the team.** What is credited is a place and the list it is shown. Nothing here says anything of a team of different models, or of a router that is another model.
- **The router's tools were written after run F's results had been seen**, and the team is measured on the 300 tasks its parts were looked at on. The tools were not changed after the ten requests by hand or after run 1: a test holds them to the bytes shown on 6 December.
- **The router was asked once, with one list of seven tools, in one wording.** Its score says nothing of another wording of the seven. No wording was tried against another.
- **A reply taken from a record is taken for what a call would give again.** That rests on run F's one arm made twice, 300 replies of 300 the same. 386 of run 3's 422 replies were taken so. The router was not asked again in run 3: its 300 replies are run 1's.
- **1,163 cells of the table are reasoned and not asked.** The team asked 36 cells of the same kind, and all 36 failed, as the reasoning took them. The test behind the reasoning tries one call of each tool of the other domain, with two sets of arguments. It does not try every argument, or two calls.
- **The random router is a mean over seven routes, and no router anybody would build.** It is the floor for the router's place. Read against one Needle with all 60 in that place, the router's share would be another number: that is the headline, and it is given beside the games. A share of 15 of 44 says nothing good of a router that is right on 82 of 300.
- **The 300 tasks come from templates, four requests a tool.** An interval over them takes them for 300 separate draws and is too narrow by an amount that is not known.
- **The prediction is a product of two numbers that were both measured before it was written.** It is no forecast made blind. Three products were written, and which of them is "the prediction" was settled by me before run 2: point 370.
- **The prediction takes the router's slips and the specialists' slips to fall on tasks apart from one another.** They do not fall quite apart: 73% of the tasks routed right pass, against 69% with the right list over all. And the product leaves out every task that passes with a route counted wrong, which is 44 of the team's 104.
- **Run 1 was made while the lab's tests were being built and run beside it.** Its times are longer for that. No figure asked for then was a time. A time is asked for now, and run 1's is in it: see "What each structure costs in calls and in time". Runs 2 and 3 were made with nothing beside them.
- **The kernel's record says of a reply taken from a record that the adapter was called.** Only the lab's counter says it was taken.
- **The credit refuses a router's or a team's file that holds a task with no reply.** No such task arose. What the credit should say of one is not settled.
- **Three things of the team have no test**: the command line's own lines for the three new commands, that the dispatcher's version changes when the reading rule's name does, and one line that says a cell nothing is known of does not pass, which nothing written reaches.
- **The ten requests by hand are no sample.** They were made to see the form of a reply.
- **The team was run once, and each of its replies was made once.** Nothing here says how the 104 would move on a second making. Run F's one arm made twice gave the same 300 replies.
- **Much of the team's 104 is a team that does nothing.** 60 of the 300 tasks pass with no call ever made, and the router names no domain for 178. The 104 is 44 over that floor.
- **A specialist's blame with the router is read from run F, and not from the team.** Where the router was wrong, the specialist of the right list was not asked in the team. What it does with the right list is what it did in run F.
- **A reply that was cut off is counted with the replies that decline.** One of the router's 300 was cut off. Point 395.
- **The first attempt at run 3 is described from its store, and what it would have done if left alone is reasoned.** I stopped it after the kernel had given up one send.
- **That 100 open tasks cannot make a team stand still is reasoned, and tested on a small team.** The tests give the dispatcher and the router a queue of three and send 24 tasks. The real team with its queues of 100 was run once with one task open, by run 3 itself.
- **The tests of the new sending rest on times.** A specialist in the tests takes 20 to 1,500 milliseconds to answer, so that a task sent too soon is seen. On a machine slow enough, a break of the sending could fail no test. That was seen once: one break failed its test at 14:16 and passed it at 17:00, and that test no longer rests on a count of tasks. Since the tests were changed at 14:33, every other break of the sending has failed each time it was run. The tests as they stand passed every time they were run.
- **The lab's two other runners took a failed run for a finished one until the ruling on point 391.** Each refuses such a store now: see "Ruling 391 as built". Two paths beside them were not changed, and they are in the next part of these limits.
- **The two files of the credit give four ends of an interval that differ by one**, since each draws under its plan's name. Point 396.

**Two teams that were not run, what each structure costs, and rulings 391 and 392**

- **Neither team was run.** Each is worked out from replies that the model gave for another purpose. A second working that shares no code gives the same figures, and both read the same records.
- **One Needle's routes are read from calls it made with 60 tools to choose from.** It was never asked to route. A router node of that kind was never built or run, and what it would cost to build is not looked at.
- **17 of the 300 tasks of that team rest on cells that are taken as failed without asking.** One Needle called a tool of another domain for a request that a tool serves, and the specialist of that other domain was never shown the request. If any of the 17 passed there, the team would pass more than 190.
- **A perfect specialist is a bound, and it rests on point 337's reasoning.** It takes a request that a tool of another domain serves for lost at any specialist that has not that tool. The team asked 36 such cells and all 36 failed.
- **"The most any work on the specialists could give" is of this router, these 300 tasks and these lists of ten.** Work that changed what a specialist is shown, or what the router sends it, is not work on a specialist in this sense, and nothing here bounds it.
- **The comparison of the two changes sets a model that exists against a bound.** It leans toward the specialists. The router's change still gains more.
- **The router's time was recorded under load, and no clean time of it is on record.** Run 1 was made while the lab's tests were built and run beside it. The real team's 7,759 ms a task is mostly that. My estimate of 2.1 seconds is in no file, and it takes a router's call for a specialist's.
- **The times of different structures are from runs made at different hours, under different loads.** Each is as its run recorded it. Only the counts of calls and the prefix tokens do not rest on the load.
- **The 36 calls that run 3 asked were slower than run F's with like token counts**: 2,452 ms in the engine by the mean, against 1,321. The cause is not known. They are 36 of the 637 calls behind the specialist's mean.
- **A team run from nothing would start a container for each call.** The time with the container is given for each call as recorded. What a team that kept one container open would cost is not known.
- **The second working, `what_if.py`, is held by no test.** It stands outside the repository.
- **The handing in of a recorded store and the judging again still read a failed run as no answer.** No results file on record holds such a task. Point 416.
- **The two tests of ruling 391 on a real store use a cancelled run.** The other four ends are held by a test of the rule alone, which needs no store.
- **No real plan states a queue yet.** Run 3's store has the kernel's 100 and is carried on with. What a smaller queue does to a real team's run is not tried: the tests make one small team whose nodes that ask have a queue of 4, with the stand-in engine.
