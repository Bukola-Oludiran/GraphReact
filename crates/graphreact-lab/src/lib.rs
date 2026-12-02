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
//! - [`limit`]: the one limit on calls in flight.
//! - [`solver`]: the solver, the collector, and prompts as versions.
//! - [`outcome`]: reading what came of a task out of a log.
//! - [`task`]: tasks, loaded from files: a prompt plus a checker.
//! - [`judge`]: the code judge, which runs a checker in a container and
//!   scores as the host.
//! - [`pi`]: the Pi node, and the adapter that runs Pi in a container.
//! - [`runner`]: the runner, which carries out an experiment and writes
//!   its results and its manifest.
//! - [`rejudge`]: judging a store's recorded answers again under another
//!   set's checkers, with the stores only read and no model called.
//! - [`same`]: whether two stores wrote the same records, times apart.
//! - `stub`: a stub model server, for tests only, behind the `stub`
//!   feature.

pub mod chat;
pub mod http;
pub mod judge;
pub mod limit;
pub mod model;
pub mod ollama;
pub mod outcome;
pub mod pi;
pub mod rejudge;
pub mod runner;
pub mod same;
pub mod seed;
pub mod solver;
#[cfg(feature = "stub")]
pub mod stub;
pub mod task;

pub use chat::{ChatAnswer, ChatMessage, ChatRequest, Counted, ModelIdentity, Sampling, Usage};
pub use http::{Endpoint, EndpointError};
pub use judge::{
    create_args, marker_line, measures, named_measures, printed_marker, CodeJudge, JudgeError,
    Verdict, ANSWER_FILE, CHECKER_DIR, CONTAINER_LABEL, JUDGE_LABEL, OUT_OF_MEMORY, OWN_MEASURES,
    PASSED, TIMED_OUT, USABLE,
};
pub use limit::InFlight;
pub use model::{
    is_final, ModelAdapter, ANSWER_TOKENS, CHAT, COMPLETION_TOKENS, DEFAULT_CALL_LIMIT,
    DEFAULT_DECLARED_DEADLINE, MODEL, PROMPT_TOKENS, QUEUED_MS, THINKING_TOKENS, WALL_MS,
};
pub use ollama::ContextError;
pub use outcome::{outcomes_of, Outcome, Recorded};
pub use pi::{
    pi, pi_node, PiAdapter, PiProps, PiRequest, WorkspaceRef, DEFAULT_PI_LIMIT, MODEL_REQUESTS, PI,
    PI_ANSWER, PI_COMMIT, PI_CONTAINER_LABEL, PI_FAILED, PI_IMAGE, PI_NODE, RUN,
};
pub use rejudge::{answer_digest, Checked, RejudgePlan, RejudgeReport, Rejudger, Under, CHECKS};
pub use runner::{
    Experiment, ModelSpec, Plan, PromptSpec, Report, RunError, Runner, MANIFEST, RESULTS, SETUP,
    STORES,
};
pub use same::{but_for_time, first_difference, TIME_SUFFIX};
pub use seed::{Seed, Seeds, SEEDS};
pub use solver::{
    collector, collector_node, fenced_blocks, outcomes_edge, read_answer, solver, solver_node,
    Prompt, PromptError, SolverProps, TaskMessage, Why, ADAPTER_ERROR, ANSWER, COLLECTOR,
    COLLECTOR_VERSION, MODEL_ANSWER, MODEL_FAILED, NO_ANSWER, OUTCOMES, SOLVER, TASK, TASK_SLOT,
    UNUSABLE,
};
pub use task::{dir_digest, Limits, Task, TaskError, TaskSet};
