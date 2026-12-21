//! A lab for running experiments with real models, on top of the kernel.
//!
//! Nothing here is part of the kernel, and nothing here changes it. See
//! `docs/lab/README.md` for the design, the rulings on it and the limits.
//!
//! - [`seed`]: the seed for a call, made from the message in hand and the
//!   store's repeat offset. A handler never chooses one.
//! - [`chat`]: a chat request as the log holds it: the model's exact
//!   identity, the seed and every setting, and a model's answer with
//!   what it thought kept apart.
//! - [`model`]: the adapter for OpenAI-compatible chat endpoints.
//! - [`ollama`]: asking an Ollama server what context it has a model
//!   loaded with, which a request can state and cannot send, and what
//!   the model is defined as, for the manifest.
//! - [`needle`]: the adapter for Needle 3, which asks Cactus's engine
//!   once in a container with no network, the request and the reply as
//!   the log holds them, and the node that asks.
//! - [`limit`]: the one limit on calls in flight.
//! - [`solver`]: the solver, the collector, and prompts as versions.
//! - [`review`]: the reviewer, which is shown a task and a draft and
//!   says whether the draft stands.
//! - [`select`]: the selector, which is shown a task and several
//!   answers and names one, and the desk, which hands a task to each of
//!   several solvers.
//! - [`selecting`]: the selecting gate, which is handed several answers
//!   and takes the first that passes the gate's check, and the node
//!   that hands in an answer recorded in another store.
//! - [`structures`]: the structures the lab sets up, how a plan states
//!   one with the model of each node, and the changes that grow a
//!   recorded solver and collector into another.
//! - [`outcome`]: reading what came of a task out of a log.
//! - [`task`]: tasks, loaded from files: a prompt plus a checker.
//! - [`judge`]: the code judge, which runs a checker in a container and
//!   scores as the host.
//! - [`gate`]: the gate, a node that checks a draft by code against
//!   what its task itself shows, and the adapter that runs the check in
//!   a container.
//! - [`pi`]: the Pi node, and the adapter that runs Pi in a container.
//! - [`runner`]: the runner, which carries out an experiment and writes
//!   its results and its manifest.
//! - [`rejudge`]: judging a store's recorded answers again under another
//!   set's checkers, with the stores only read and no model called. The
//!   answers may be taken as recorded, with the tests a model appended
//!   taken out, or as a looser reading of a reviewer's replies gives
//!   them.
//! - [`appended`]: taking out of an answer the tests a model appended
//!   after its last function.
//! - [`compare`]: setting two arms against each other over the same
//!   tasks, from their results: which tasks each passed that the other
//!   failed, an exact test on those counts, an interval on the
//!   difference, and the tokens each wrote.
//! - [`same`]: whether two stores wrote the same records, times apart.
//! - [`calls`]: experiments of calls, in which each task is put to a
//!   model with a list of tools in each arm, and judged by what its
//!   calls do.
//! - [`mobile`]: the evaluation rows of Mobile Actions as tasks of
//!   calls, and the rule a reply to one is compared by.
//! - [`world`]: a simulated world of sixty tools in six domains over
//!   plain data, which carries a call out, leaves itself as it was, or
//!   refuses.
//! - [`level1`]: the tasks of level 1, made from templates by a
//!   recorded seed: one request, one call, or none where no tool serves
//!   the request, and the lists of tools each is asked with.
//! - [`worldjudge`]: the world judge, which sets the world a model's
//!   calls leave, and what they read, against what a task expects, and
//!   does not match calls.
//! - [`team`]: a team of Needles: a router that names a domain or
//!   none, a dispatcher that reads the route and chooses nothing, and
//!   a specialist for each domain with that domain's ten tools.
//! - [`teamrun`]: carrying out a team on a set of the world's tasks,
//!   with a recorded reply taken in place of a call where the request
//!   is the same to the byte.
//! - [`teamcredit`]: the credit of a team from its results: the
//!   router's score, the blame table, each specialist's worth behind
//!   a perfect, the real and a random router, and success and blame
//!   for each node that asks.
//! - `stub`: a stub model server, for tests only, behind the `stub`
//!   feature.

pub mod appended;
pub mod calls;
pub mod chat;
pub mod compare;
pub mod credit;
pub mod gate;
pub mod http;
pub mod judge;
pub mod level1;
mod level1_words;
pub mod limit;
pub mod mobile;
pub mod model;
pub mod needle;
pub mod ollama;
pub mod outcome;
pub mod pi;
pub mod rejudge;
pub mod review;
pub mod runner;
pub mod same;
pub mod seed;
pub mod select;
pub mod selecting;
pub mod solver;
pub mod structures;
#[cfg(feature = "stub")]
pub mod stub;
pub mod task;
pub mod team;
pub mod teamcredit;
pub mod teamrun;
pub mod world;
pub mod worldjudge;

pub use appended::{without_appended_tests, TakenOut, APPENDED_RULE};
pub use calls::{
    AskedSpec, CallsPlan, CallsReport, CallsRunner, NeedleSpec, TasksSpec, AGAIN, ANSWERS_NODE,
    CALLER_NODE, REPLIES, REPLIES_DRAWN,
};
pub use chat::{
    ChatAnswer, ChatMessage, ChatRequest, Counted, ModelIdentity, Sampling, ToolCall, ToolList,
    Usage,
};
pub use compare::{
    compare, exact_two_sided, interval, read_arm, Arm, ArmSpec, ComparePlan, CompareReport, Judged,
    StoresOf, COMPARISON, DEFAULT_RESAMPLES,
};
pub use gate::{
    end_of, gate, gate_version, script_digest, GateAdapter, GateError, GateProps, GateRequest,
    GateVerdict, CHECK, DEFAULT_ERROR_CHARS, GATE, GATE_ADAPTER, GATE_CHECKED, GATE_FAILED,
    GATE_MS, GATE_REVISION, GATE_SCRIPT,
};
pub use http::{Endpoint, EndpointError};
pub use judge::{
    create_args, marker_line, measures, named_measures, printed_marker, CodeJudge, JudgeError,
    Verdict, ANSWER_FILE, CHECKER_DIR, CONTAINER_LABEL, JUDGE_LABEL, OUT_OF_MEMORY, OWN_MEASURES,
    PASSED, TIMED_OUT, USABLE,
};
pub use level1::{
    arms, domain_arm, tools_arm, Expected, WorldSet, WorldTask, DOMAIN_SIZES, LEVEL1,
    LEVEL1_REVISION, LEVEL1_SEED, SIZES,
};
pub use limit::InFlight;
pub use mobile::{
    judge_row, MobileRow, MobileVerdict, MOBILE_ACTIONS, MOBILE_ARM, MOBILE_ARM_ALPHABET,
    MOBILE_RULE,
};
pub use model::{
    is_final, ModelAdapter, ANSWER_TOKENS, CHAT, COMPLETION_TOKENS, DEFAULT_CALL_LIMIT,
    DEFAULT_DECLARED_DEADLINE, MODEL, PROMPT_TOKENS, QUEUED_MS, THINKING_TOKENS, WALL_MS,
};
pub use needle::{
    digest_of, file_digest, needle_caller, needle_caller_version, program_digest, read_reply,
    without_timings, CallTask, EngineIdentity, NeedleAdapter, NeedleError, NeedleProps,
    NeedleRequest, ReadReply, ANSWER_COUNT, ANSWER_MS, ASK, AS_SHIPPED, DECODE_TPS,
    DEFAULT_MAX_TOKENS, DEFAULT_NEEDLE_LIMIT, DEFAULT_THREADS, DEPTH, LOAD_MS, NEEDLE, NEEDLE3,
    NEEDLE_ANSWER, NEEDLE_CALLER, NEEDLE_CALLER_REVISION, NEEDLE_CONTAINER_LABEL, NEEDLE_FAILED,
    NEEDLE_PROGRAM, NEEDLE_READING, PEAK_RAM_MB, PREFILL_TPS, PREFIX_TOKENS, TIMINGS, TOOLS_MS,
};
#[cfg(feature = "stub")]
pub use needle::{STAND_IN_ENGINE, STAND_IN_WEIGHTS};
pub use ollama::ContextError;
pub use outcome::{outcomes_of, Outcome, Recorded};
pub use pi::{
    pi, pi_node, PiAdapter, PiProps, PiRequest, WorkspaceRef, DEFAULT_PI_LIMIT, MODEL_REQUESTS, PI,
    PI_ANSWER, PI_COMMIT, PI_CONTAINER_LABEL, PI_FAILED, PI_IMAGE, PI_NODE, RUN,
};
pub use rejudge::{
    answer_digest, Answers, Checked, RejudgePlan, RejudgeReport, Rejudger, Under, CHECKS,
};
pub use review::{
    read_review, read_review_loosely, review_prompt, reviewer, reviewer_version, Loosely,
    ReadsVerdict, Review, APPROVED, LOOSE_RULE, MISSPELT_BY_AT_MOST, REVIEWER, REVIEWER_REVISION,
    REVISED, UNREADABLE,
};
pub use runner::{
    Experiment, ModelSpec, MoreRoom, Plan, PromptSpec, Prompts, RecordedOf, Report,
    ReviewerPromptSpec, RunError, Runner, SelectorPromptSpec, MANIFEST, RESULTS, SETUP, STORES,
};
pub use same::{but_for_time, first_difference, TIME_SUFFIX};
pub use seed::{Seed, Seeds, SEEDS};
pub use select::{
    desk, read_choice, read_choice_in_words, read_choice_loosely, selector, stated_in_words,
    turn_of, ChoiceForm, NoWords, ReadsChoice, SelectorPrompt, SelectorProps, WordsForm,
    ANSWERS_SLOT, ANSWER_SLOT, CHOICE_RULE, DESK, DESK_VERSION, NUMBER_SLOT, SELECTOR,
    SELECTOR_REVISION, WORDS_RULE,
};
pub use selecting::{
    first_answer, handed_in, recorded, selecting_gate, selecting_gate_version, FirstAnswerProps,
    HandedInAs, RecordedProps, SelectingGateProps, FIRST_ANSWER, FIRST_ANSWER_VERSION, LEFT_OUT,
    RECORDED, RECORDED_FIELD, RECORDED_VERSION, SELECTING_GATE, SELECTING_GATE_REVISION,
    THE_FIRST_SHOWN,
};
pub use solver::{
    carrying_version, collector, collector_node, fenced_blocks, fill, lines_outside_blocks,
    outcomes_edge, read_answer, role_node, role_version, solver, solver_node, solver_that_carries,
    Prompt, PromptError, SolverProps, TaskMessage, Why, ADAPTER_ERROR, ANSWER, COLLECTOR,
    COLLECTOR_VERSION, DRAFT_SLOT, ERROR_SLOT, MODEL_ANSWER, MODEL_FAILED, NO_ANSWER, OUTCOMES,
    RETURNED, SOLVER, SOLVER_REVISION, TASK, TASK_SLOT, UNUSABLE,
};
pub use structures::{
    growth, CallerSpec, ModelRoom, Parts, Room, ShapeError, SolverSpec, StructureSpec,
    COLLECTOR_NODE, DESK_NODE, FIRST_ANSWER_KIND, FIRST_ANSWER_NODE, GATE_NODE,
    MOST_TASKS_ON_A_WAY_BACK, REVIEWER_NODE, SELECTING_GATE_NODE, SELECTOR_NODE,
    SOLVERS_TO_SELECT_FROM, SOLVER_NODE, WAY_BACK_ROOM,
};
pub use task::{dir_digest, Limits, Task, TaskError, TaskSet};
pub use world::{tool, tool_list, Call, Done, Tool, World, DOMAINS, FACTS, TOOLS, WORLD_REVISION};
pub use worldjudge::{
    judge as judge_world, WorldVerdict, CALL_WHEN_NONE, NONE_WHEN_ONE, WORLD_JUDGE_LABEL,
    WRONG_ARGUMENT, WRONG_TOOL,
};
