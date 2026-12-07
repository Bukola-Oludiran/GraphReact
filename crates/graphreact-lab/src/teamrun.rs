//! Carrying out a team of Needles on a set of the world's tasks.
//!
//! Each task is sent to the team's dispatcher with every list a node
//! may be given for it. The router is asked, the dispatcher reads its
//! route, and the specialist of the domain it names is asked. The
//! team's answer is that specialist's reply, judged by the world judge
//! with the ten tools the specialist was shown. Where the router names
//! no domain the team makes no call, and that is judged as no call.
//!
//! **A recorded reply is taken in place of a call where the request is
//! the same to the byte**, and never by a task's name: the model and
//! its digest, the engine and its two digests, the facts, the tools as
//! text in their order, the words, and the five settings. A plan names
//! the stores whose replies may be taken. The adapter that asks looks
//! for a request's bytes among them first, and makes a call only where
//! none holds it. It says which it did by a counter of its own,
//! [`TAKEN_FROM_A_RECORD`]. The kernel's own record says of every one
//! that the adapter was called: it knows nothing of the taking.
//!
//! One store, [`TEAM_STORE`]. Run again with the same directories, it
//! sends nothing that was sent and judges nothing that was judged.
//!
//! **What a run will ask of the model is worked out before anything is
//! made**, from the records alone: [`TeamRunner::foresee`]. A plan may
//! state the most requests that may be asked, and a run that would ask
//! more is refused. Where no record holds the router's reply to a task
//! its route is not known, and the task is counted as two requests.
//!
//! What is written: `setup.json`; `results.json`, each task with the
//! router's reply and route, what the dispatcher did, the specialist's
//! reply, where each reply came from, and how the task was judged;
//! `manifest.json`; and `replies.md`, thirty tasks drawn by the plan's
//! seed with every raw reply, to be read by hand.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use graphreact_kernel::{Kernel, KernelConfig, SendError};
use graphreact_persistence::{
    AdapterFuture, DurableEffectAdapter, EffectAdapterRegistry, EffectId, EffectOutcome,
    EffectReport, Measure, ReplayPolicy, ReportFuture, RunId, RunStatus, RuntimeRecordV1,
    ScoreSubject,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};

use crate::calls::{
    judged_by_the_world, no_reply_judged, placed, reply_of, score_under, unreadable_judged,
    AskedSpec, CallsPlan, CallsRunner, Judged, Reply, Setup, TasksSpec, REPLIES, REPLIES_DRAWN,
};
use crate::compare::Draws;
use crate::judge::{CodeJudge, JudgeError, PASSED};
use crate::level1::{WorldSet, WorldTask};
use crate::needle::{
    digest_of, needle_caller_version, read_reply, NeedleAdapter, NeedleProps, NeedleRequest,
    ReadReply, ASK, NEEDLE, NEEDLE_READING,
};
use crate::outcome::Outcome;
use crate::runner::{
    code_version, io, read_json, synced_folder, write_whole, Read, RunError, MANIFEST, RESULTS,
    SETUP,
};
use crate::solver::{ANSWER, NO_ANSWER, TASK};
use crate::team::{
    cell, dispatcher_version, domain_of_node, model_nodes, route_of_text, router_list,
    router_order, scored, seed_of, specialist_list, specialist_node, team_structure, Route,
    TeamTask, DISPATCH_NODE, ROUTED, ROUTER_NODE, ROUTER_READING, TEAM_ANSWERS_NODE,
};
use crate::world::{tool_list, DOMAINS, FACTS, WORLD_REVISION};
use crate::worldjudge::WORLD_JUDGE_LABEL;

/// The one store of a team's run.
pub const TEAM_STORE: &str = "team";
/// The counter by which the adapter says that a reply was taken from a
/// record, and no call was made.
pub const TAKEN_FROM_A_RECORD: &str = "taken_from_a_record";
/// The file that says what a run would ask of the model.
pub const FORESEEN: &str = "foreseen.json";

fn one_place() -> usize {
    1
}

/// A store whose recorded replies may be taken in place of a call.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RecordedSpec {
    /// Where an experiment keeps its stores. `~/` is the home
    /// directory.
    pub stores: PathBuf,
    /// The store of them.
    pub store: String,
}

impl RecordedSpec {
    /// What a record is called where a reply is said to come from it.
    fn named(&self) -> String {
        format!("{}/{}", self.stores.display(), self.store)
    }
}

/// A run of a team.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TeamPlan {
    pub name: String,
    /// Who every node that asks is: one model under one engine.
    pub caller: AskedSpec,
    /// The set of the world's tasks: its directory, beside the plan
    /// unless it says otherwise.
    pub tasks: PathBuf,
    /// The stores whose recorded replies are taken in place of a call,
    /// where the request is the same to the byte.
    #[serde(default)]
    pub recorded: Vec<RecordedSpec>,
    /// The most requests that may be asked of the model over the whole
    /// of the run. Where more are on no record, the run is refused
    /// before anything is made. A task whose route is not known is
    /// counted as two.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub asks_at_most: Option<usize>,
    /// The limit on calls in flight.
    #[serde(default = "one_place")]
    pub in_flight: usize,
    /// If given, only the first so many tasks are used, in their order.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub first_tasks: Option<usize>,
    /// The seed the thirty tasks to read by hand are drawn by.
    pub replies_seed: u64,
}

impl TeamPlan {
    /// Read a plan from a file.
    pub fn load(path: &Path) -> Result<Self, RunError> {
        let bytes = std::fs::read(path).map_err(io(path))?;
        serde_json::from_slice(&bytes).map_err(|error| {
            RunError::Plan(format!(
                "`{}` is not a plan of a team: {error}",
                path.display()
            ))
        })
    }
}

/// The digest of a request: of its bytes as the lab writes a request,
/// which hold everything that can change the answer and nothing else.
#[must_use]
pub fn request_digest(request: &NeedleRequest) -> String {
    digest_of(&serde_json::to_vec(request).expect("a request is valid JSON"))
}

/// A reply on record: what the adapter gave for a request, and the
/// record it is in.
#[derive(Debug, Clone, PartialEq)]
struct Held {
    result: Value,
    from: String,
}

/// The replies of some records, each by the digest of the request it
/// answers.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RecordedReplies {
    replies: BTreeMap<String, Held>,
    /// What was read: each record, and how many requests it added.
    read: Vec<(String, usize)>,
}

impl RecordedReplies {
    /// The replies a log holds are added under `from`. A request is
    /// added once: where a record holds another reply to a request
    /// that is held already, the records do not agree, and nothing of
    /// them is taken.
    pub(crate) fn add(&mut self, from: &str, log: &[RuntimeRecordV1]) -> Result<usize, RunError> {
        let mut asked: BTreeMap<&EffectId, NeedleRequest> = BTreeMap::new();
        let mut added = 0;
        for record in log {
            match record {
                RuntimeRecordV1::ActivationCommitted(commit) => {
                    for intent in &commit.effect_intents {
                        if intent.adapter != NEEDLE || intent.operation != ASK {
                            continue;
                        }
                        if let Ok(request) = NeedleRequest::from_input(&intent.input) {
                            asked.insert(&intent.id, request);
                        }
                    }
                }
                RuntimeRecordV1::EffectCompleted {
                    effect_id,
                    outcome: EffectOutcome::Succeeded(result),
                    ..
                } => {
                    let Some(request) = asked.get(effect_id) else {
                        continue;
                    };
                    let digest = request_digest(request);
                    match self.replies.get(&digest) {
                        Some(held) if held.result != *result => {
                            return Err(RunError::Plan(format!(
                                "`{from}` and `{}` hold different replies to one request, whose words are `{}`; a recorded reply is taken only where the records agree",
                                held.from, request.words
                            )));
                        }
                        Some(_) => {}
                        None => {
                            self.replies.insert(
                                digest,
                                Held {
                                    result: result.clone(),
                                    from: from.to_owned(),
                                },
                            );
                            added += 1;
                        }
                    }
                }
                _ => {}
            }
        }
        self.read.push((from.to_owned(), added));
        Ok(added)
    }

    /// Read the records a plan names. A store that is not there is
    /// refused: a plan says what it rests on.
    pub fn read(specs: &[RecordedSpec], plan_dir: &Path) -> Result<Self, RunError> {
        let mut recorded = Self::default();
        for spec in specs {
            let root = placed(&spec.stores, plan_dir).join(&spec.store);
            let read = Read::of(&root)?.ok_or_else(|| {
                RunError::Plan(format!(
                    "the plan takes recorded replies from `{}`, and no store is there",
                    spec.named()
                ))
            })?;
            recorded.add(&spec.named(), &read.log)?;
        }
        Ok(recorded)
    }

    /// The record that holds a reply to `request`, if one does.
    #[must_use]
    pub fn holds(&self, request: &NeedleRequest) -> Option<&str> {
        self.replies
            .get(&request_digest(request))
            .map(|held| held.from.as_str())
    }

    fn reply_to(&self, request: &NeedleRequest) -> Option<&Value> {
        self.replies
            .get(&request_digest(request))
            .map(|held| &held.result)
    }

    /// How many requests are held.
    #[must_use]
    pub fn len(&self) -> usize {
        self.replies.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.replies.is_empty()
    }

    fn said(&self) -> Value {
        self.read
            .iter()
            .map(|(from, requests)| json!({ "record": from, "requests": requests }))
            .collect()
    }
}

/// The adapter of a team: it gives a recorded reply where a record
/// holds the request to the byte, and asks Needle where none does.
#[derive(Debug)]
pub struct Recalling {
    asks: NeedleAdapter,
    recorded: Arc<RecordedReplies>,
}

impl Recalling {
    #[must_use]
    pub fn new(asks: NeedleAdapter, recorded: Arc<RecordedReplies>) -> Self {
        Self { asks, recorded }
    }
}

impl DurableEffectAdapter for Recalling {
    fn replay_policy(&self) -> ReplayPolicy {
        self.asks.replay_policy()
    }

    fn execute<'a>(
        &'a self,
        effect_id: &'a EffectId,
        operation: &'a str,
        input: &'a Value,
    ) -> ReportFuture<'a> {
        let held = (operation == ASK)
            .then(|| NeedleRequest::from_input(input).ok())
            .flatten()
            .and_then(|request| self.recorded.reply_to(&request).cloned());
        match held {
            Some(result) => {
                Box::pin(
                    async move { EffectReport::ok(result).with_counter(TAKEN_FROM_A_RECORD, 1) },
                )
            }
            None => self.asks.execute(effect_id, operation, input),
        }
    }

    fn safe_on_branch(&self) -> bool {
        self.asks.safe_on_branch()
    }

    fn default_deadline(&self) -> Option<Duration> {
        self.asks.default_deadline()
    }

    fn cancel<'a>(&'a self, effect_id: &'a EffectId) -> AdapterFuture<'a, ()> {
        self.asks.cancel(effect_id)
    }
}

/// A request that no record holds: the task, and the node that makes
/// it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ToAsk {
    pub task: String,
    pub node: String,
}

/// What a run of a team will ask of the model, by the records its plan
/// names.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize)]
pub struct Foreseen {
    pub tasks: usize,
    /// The requests a record holds: no call is made for them.
    pub requests_on_record: usize,
    /// The requests no record holds: each is asked of the model.
    pub to_ask: Vec<ToAsk>,
    /// The tasks whose route is not known, since no record holds the
    /// router's reply: each may ask a specialist too.
    pub tasks_whose_route_is_not_known: usize,
}

impl Foreseen {
    /// The most requests the run may ask of the model.
    #[must_use]
    pub fn at_most(&self) -> usize {
        self.to_ask.len() + self.tasks_whose_route_is_not_known
    }
}

/// The request a node that asks makes of a task: what the lab's node
/// makes from its props, the tools it is sent and the words.
fn request_of(props: &NeedleProps, tools: &str, words: &str) -> NeedleRequest {
    NeedleRequest {
        model: props.model.clone(),
        engine: props.engine.clone(),
        facts: props.facts.clone(),
        tools: tools.to_owned(),
        words: words.to_owned(),
        max_tokens: props.max_tokens,
        depth: props.depth,
        gate: props.gate.clone(),
        threads: props.threads,
        call_limit_ms: props.call_limit_ms,
    }
}

/// What the tasks will ask, by the records: the router's request of
/// each, and, where a record holds its reply, the request of the
/// specialist that reply routes to.
fn foreseen(
    seed: u64,
    tasks: &[&WorldTask],
    props: &NeedleProps,
    recorded: &RecordedReplies,
) -> Result<Foreseen, RunError> {
    let mut foreseen = Foreseen {
        tasks: tasks.len(),
        ..Foreseen::default()
    };
    for task in tasks {
        let sent = team_task(seed, task)?;
        let to_ask = |node: String| ToAsk {
            task: sent.task.clone(),
            node,
        };
        let Some(reply) = recorded.reply_to(&request_of(props, &sent.router, &sent.words)) else {
            foreseen.to_ask.push(to_ask(ROUTER_NODE.to_owned()));
            foreseen.tasks_whose_route_is_not_known += 1;
            continue;
        };
        foreseen.requests_on_record += 1;
        // The route as the dispatcher will read it: of the reply's
        // text as the node that asks hands it on.
        let route = reply.get("reply").map_or(Route::NotRead, |reply| {
            route_of_text(&serde_json::to_string(reply).expect("a reply is valid JSON"))
        });
        if let Some(domain) = route.domain() {
            let tools = sent
                .specialists
                .get(domain)
                .expect("a list for each domain");
            if recorded
                .holds(&request_of(props, tools, &sent.words))
                .is_some()
            {
                foreseen.requests_on_record += 1;
            } else {
                foreseen.to_ask.push(to_ask(specialist_node(domain)));
            }
        }
    }
    Ok(foreseen)
}

/// What a run of a team did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TeamReport {
    pub sent: usize,
    pub judged: usize,
    /// What the run was to ask of the model, by the records, worked out
    /// before anything was made.
    pub foreseen: Foreseen,
    /// How many requests the nodes made, and how many of them were
    /// answered from a record.
    pub requests: usize,
    pub taken_from_a_record: usize,
    pub results: PathBuf,
    pub manifest: PathBuf,
    pub replies: PathBuf,
}

/// The task as the host sends it to the dispatcher.
fn team_task(seed: u64, task: &WorldTask) -> Result<TeamTask, RunError> {
    let specialists = DOMAINS
        .iter()
        .map(|domain| {
            let list = tool_list(&specialist_list(seed, task, domain)).ok_or_else(|| {
                RunError::Plan(format!(
                    "a list of task `{}` names a tool the world has not",
                    task.name
                ))
            })?;
            Ok(((*domain).to_owned(), list))
        })
        .collect::<Result<_, RunError>>()?;
    Ok(TeamTask {
        task: task.name.clone(),
        words: task.words.clone(),
        router: router_list(&router_order(seed, &task.name)).expect("the seven are router tools"),
        specialists,
    })
}

/// One request a node of the team made, as the log holds it.
#[derive(Debug, Clone, PartialEq)]
struct Asked {
    node: String,
    request: NeedleRequest,
    /// What the adapter counted when the request was settled. `None`
    /// until it is.
    counters: Option<BTreeMap<String, u64>>,
}

impl Asked {
    fn taken_from_a_record(&self) -> bool {
        self.counters
            .as_ref()
            .is_some_and(|counters| counters.get(TAKEN_FROM_A_RECORD) == Some(&1))
    }
}

/// What the log holds of one task of a team.
#[derive(Debug, Clone, Default, PartialEq)]
struct Logged {
    asked: Vec<Asked>,
    /// The router's reply, as the dispatcher was sent it.
    router_reply: Option<String>,
    /// The dispatcher's word: the route it read and what it did.
    routed: Option<Value>,
    /// The specialist's reply: its node and the text.
    answer: Option<(String, String)>,
    /// A call that failed for good: whose it was, the kind, and what
    /// was said.
    no_answer: Option<(String, String, String)>,
}

impl Logged {
    fn of(log: &[RuntimeRecordV1], run: &RunId) -> Self {
        let mut logged = Self::default();
        let mut at: BTreeMap<&EffectId, usize> = BTreeMap::new();
        let text = |payload: &Value, name: &str| {
            payload
                .get(name)
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned()
        };
        for record in log {
            match record {
                RuntimeRecordV1::ActivationCommitted(commit) if commit.run_id == *run => {
                    for intent in &commit.effect_intents {
                        if intent.adapter != NEEDLE {
                            continue;
                        }
                        if let Ok(request) = NeedleRequest::from_input(&intent.input) {
                            at.insert(&intent.id, logged.asked.len());
                            logged.asked.push(Asked {
                                node: intent.node_id.clone(),
                                request,
                                counters: None,
                            });
                        }
                    }
                    for message in &commit.emitted_messages {
                        match (message.to.as_str(), message.message_type.as_str()) {
                            (DISPATCH_NODE, ANSWER) => {
                                logged.router_reply = Some(text(&message.payload, "text"));
                            }
                            (TEAM_ANSWERS_NODE, ROUTED) => {
                                logged.routed = Some(message.payload.clone());
                            }
                            (TEAM_ANSWERS_NODE, ANSWER) => {
                                logged.answer =
                                    Some((message.from.clone(), text(&message.payload, "text")));
                            }
                            (TEAM_ANSWERS_NODE, NO_ANSWER) => {
                                let of = message
                                    .payload
                                    .get("of")
                                    .and_then(Value::as_str)
                                    .unwrap_or(&message.from)
                                    .to_owned();
                                logged.no_answer = Some((
                                    of,
                                    text(&message.payload, "kind"),
                                    text(&message.payload, "error"),
                                ));
                            }
                            _ => {}
                        }
                    }
                }
                RuntimeRecordV1::EffectCompleted {
                    effect_id,
                    counters,
                    ..
                } => {
                    if let Some(asked) = at.get(effect_id).and_then(|at| logged.asked.get_mut(*at))
                    {
                        asked.counters = Some(counters.clone());
                    }
                }
                _ => {}
            }
        }
        logged
    }

    fn asked_by(&self, node: &str) -> Option<&Asked> {
        self.asked.iter().find(|asked| asked.node == node)
    }

    /// The route the dispatcher read, as it said it.
    fn route(&self) -> Option<Route> {
        self.routed
            .as_ref()
            .and_then(|routed| routed.get("route"))
            .and_then(Value::as_str)
            .and_then(Route::from_word)
    }
}

/// Whether what a store holds of a task's route stands: the
/// dispatcher's word is the route the rule reads now in the router's
/// reply, and the specialist asked is the one of that route.
fn route_stands(logged: &Logged) -> bool {
    let read_now = logged.router_reply.as_deref().map(route_of_text);
    let sent_to = logged
        .asked
        .iter()
        .find_map(|asked| domain_of_node(&asked.node));
    logged.route() == read_now && read_now.and_then(Route::domain) == sent_to
}

/// A reply read, where it is one the rule reads.
fn read_text(text: &str) -> Option<ReadReply> {
    serde_json::from_str::<Value>(text)
        .ok()
        .and_then(|reply| read_reply(&reply).ok())
}

fn calls_of(read: &ReadReply) -> (Value, Value) {
    let listed = |calls: &[crate::world::Call]| -> Value {
        calls
            .iter()
            .map(|call| json!({ "name": call.name, "arguments": call.arguments }))
            .collect()
    };
    (listed(&read.calls), listed(&read.withheld))
}

fn names_of(tools: &str) -> Vec<String> {
    serde_json::from_str::<Value>(tools)
        .ok()
        .and_then(|tools| {
            tools.as_array().map(|tools| {
                tools
                    .iter()
                    .filter_map(|tool| tool["name"].as_str().map(str::to_owned))
                    .collect()
            })
        })
        .unwrap_or_default()
}

/// One task of a team's run, read from the log and judged.
struct Line<'a> {
    task: &'a WorldTask,
    finished: bool,
    logged: Logged,
    judged: Option<Judged>,
}

impl Line<'_> {
    fn passed(&self) -> bool {
        self.judged
            .as_ref()
            .is_some_and(|judged| judged.measures.get(PASSED) == Some(&Measure::YesNo(true)))
    }

    /// What one node's request and reply come to in a line.
    fn asked_said(
        asked: &Asked,
        reply: Option<&str>,
        recorded: &RecordedReplies,
    ) -> Map<String, Value> {
        let mut said = Map::new();
        said.insert("node".to_owned(), json!(asked.node));
        said.insert("tools".to_owned(), json!(names_of(&asked.request.tools)));
        said.insert(
            "taken_from_a_record".to_owned(),
            json!(asked.taken_from_a_record()),
        );
        said.insert(
            "taken_from".to_owned(),
            if asked.taken_from_a_record() {
                json!(recorded.holds(&asked.request))
            } else {
                Value::Null
            },
        );
        if let Some(counters) = &asked.counters {
            for (name, count) in counters {
                if name != TAKEN_FROM_A_RECORD {
                    said.insert(name.clone(), json!(count));
                }
            }
        }
        match reply.map(|text| (text, read_text(text))) {
            Some((_, Some(read))) => {
                let (calls, withheld) = calls_of(&read);
                said.insert("calls".to_owned(), calls);
                said.insert("withheld".to_owned(), withheld);
                said.insert("confidence".to_owned(), json!(read.confidence));
            }
            Some((text, None)) => {
                said.insert("unreadable".to_owned(), json!(text));
            }
            None => {}
        }
        said
    }

    fn value(&self, recorded: &RecordedReplies) -> Value {
        let task = self.task;
        let mut line = Map::new();
        line.insert("task".to_owned(), json!(task.name));
        line.insert("digest".to_owned(), json!(task.digest()));
        line.insert("finished".to_owned(), json!(self.finished));
        let Some(judged) = &self.judged else {
            return Value::Object(line);
        };
        line.insert("kind".to_owned(), json!(task.kind));
        line.insert(
            "domain".to_owned(),
            json!(task.domain.clone().unwrap_or_else(|| "outside".to_owned())),
        );
        line.insert(
            "served".to_owned(),
            json!(if task.is_served() {
                "served"
            } else {
                "unserved"
            }),
        );
        let logged = &self.logged;
        line.insert(
            "router".to_owned(),
            logged.asked_by(ROUTER_NODE).map_or(Value::Null, |asked| {
                let mut said = Self::asked_said(asked, logged.router_reply.as_deref(), recorded);
                if let Some(text) = &logged.router_reply {
                    said.extend(scored(task, route_of_text(text)));
                }
                Value::Object(said)
            }),
        );
        line.insert(
            "dispatch".to_owned(),
            logged.routed.clone().unwrap_or(Value::Null),
        );
        let specialist = logged
            .asked
            .iter()
            .find(|asked| domain_of_node(&asked.node).is_some());
        line.insert(
            "specialist".to_owned(),
            specialist.map_or(Value::Null, |asked| {
                let domain = domain_of_node(&asked.node).expect("a specialist's node");
                let reply = logged
                    .answer
                    .as_ref()
                    .filter(|(from, _)| *from == asked.node)
                    .map(|(_, text)| text.as_str());
                let mut said = Self::asked_said(asked, reply, recorded);
                said.insert("domain".to_owned(), json!(domain));
                said.insert("cell".to_owned(), json!(cell(task, domain).as_str()));
                Value::Object(said)
            }),
        );
        line.insert(
            "answered_by".to_owned(),
            json!(logged.answer.as_ref().map(|(from, _)| from)),
        );
        line.insert(
            "measures".to_owned(),
            judged
                .measures
                .iter()
                .map(|(name, measure)| {
                    let value = match measure {
                        Measure::YesNo(yes) => json!(yes),
                        Measure::Number(number) => json!(number),
                    };
                    (name.clone(), value)
                })
                .collect::<Map<String, Value>>()
                .into(),
        );
        for (name, value) in &judged.said {
            line.insert(name.clone(), value.clone());
        }
        Value::Object(line)
    }
}

/// Judge what the log holds of a task: the specialist's reply with the
/// ten it was shown, or no call where the dispatcher ended the task, or
/// no reply where a call failed for good.
fn judge(seed: u64, task: &WorldTask, logged: &Logged) -> Judged {
    if let Some((of, kind, error)) = &logged.no_answer {
        let mut judged = no_reply_judged(kind, error);
        judged.said.insert("no_answer_of".to_owned(), json!(of));
        return judged;
    }
    match &logged.answer {
        Some((node, text)) => {
            let Some(domain) = domain_of_node(node) else {
                return unreadable_judged(
                    Value::String(text.clone()),
                    format!("`{node}` is no specialist of the team"),
                );
            };
            let list = specialist_list(seed, task, domain);
            match reply_of(&Outcome::Answer { text: text.clone() }) {
                Reply::Read(reply, read) => judged_by_the_world(task, &list, &reply, &read),
                Reply::Unreadable(reply, why) => unreadable_judged(reply, why),
                Reply::None { kind, error } => no_reply_judged(&kind, &error),
            }
        }
        // No specialist was asked: the team made no call.
        None => judged_by_the_world(
            task,
            &[],
            &Value::Null,
            &ReadReply {
                calls: Vec::new(),
                withheld: Vec::new(),
                confidence: None,
            },
        ),
    }
}

/// The line of a task that has ended and has a score in the store. It
/// is refused where the store does not stand as the rules read it now:
/// the score is to be the one the judge gives now, and the route the
/// one the rule reads now in the router's reply.
fn line_as_stored<'a>(
    seed: u64,
    task: &'a WorldTask,
    logged: Logged,
    scored: &BTreeMap<String, Measure>,
) -> Result<Line<'a>, RunError> {
    let judged = judge(seed, task, &logged);
    // What the store was scored as is what the judge gives now, or the
    // judge has changed under its label.
    if judged.measures != *scored {
        return Err(RunError::Plan(format!(
            "store `{TEAM_STORE}` holds a score for `{}` under `{WORLD_JUDGE_LABEL}` that the judge does not give now; a judge that has changed is given another label",
            task.name
        )));
    }
    if !route_stands(&logged) {
        return Err(RunError::Plan(format!(
            "store `{TEAM_STORE}` holds a route for `{}` that `{ROUTER_READING}` does not read in the router's reply now; a rule that has changed is given another name",
            task.name
        )));
    }
    Ok(Line {
        task,
        finished: true,
        logged,
        judged: Some(judged),
    })
}

/// Carries out a team's run.
pub struct TeamRunner {
    plan: TeamPlan,
    plan_dir: PathBuf,
    out: PathBuf,
    stores: PathBuf,
    patience: Duration,
    docker: CodeJudge,
}

impl TeamRunner {
    /// A runner for `plan`, which was read from `plan_dir`, writing to
    /// `out` and keeping its store under `stores`.
    #[must_use]
    pub fn new(
        plan: TeamPlan,
        plan_dir: impl Into<PathBuf>,
        out: impl Into<PathBuf>,
        stores: impl Into<PathBuf>,
    ) -> Self {
        Self {
            plan,
            plan_dir: plan_dir.into(),
            out: out.into(),
            stores: stores.into(),
            patience: Duration::from_secs(24 * 60 * 60),
            docker: CodeJudge::new(),
        }
    }

    /// How long the store is waited for before the run gives up.
    #[must_use]
    pub fn with_patience(mut self, patience: Duration) -> Self {
        self.patience = patience;
        self
    }

    /// A runner of calls under the same caller: the adapter and the
    /// settings of a node that asks are its.
    fn calls(&self) -> CallsRunner {
        CallsRunner::new(
            CallsPlan {
                name: self.plan.name.clone(),
                caller: self.plan.caller.clone(),
                tasks: TasksSpec::Team {
                    dir: self.plan.tasks.clone(),
                },
                arms: Vec::new(),
                again: Vec::new(),
                in_flight: self.plan.in_flight,
                first_tasks: self.plan.first_tasks,
                replies_seed: self.plan.replies_seed,
            },
            &self.plan_dir,
            &self.out,
            &self.stores,
        )
    }

    fn tasks<'a>(&self, set: &'a WorldSet) -> Vec<&'a WorldTask> {
        set.tasks
            .iter()
            .take(self.plan.first_tasks.unwrap_or(usize::MAX))
            .collect()
    }

    /// What the run will ask of the model, by the records the plan
    /// names. Nothing is made, nothing is sent and no model is asked:
    /// the set, the plan's two files of the model and the records are
    /// read.
    pub fn foresee(&self) -> Result<Foreseen, RunError> {
        let set = WorldSet::load(&placed(&self.plan.tasks, &self.plan_dir))?;
        let seed = seed_of(&set)?;
        let calls = self.calls();
        let (_, model, engine) = calls.adapter()?;
        let props = calls.props_with(FACTS, model, engine);
        let recorded = RecordedReplies::read(&self.plan.recorded, &self.plan_dir)?;
        foreseen(seed, &self.tasks(&set), &props, &recorded)
    }

    /// Carry out the run, or carry on with it.
    pub fn run(&self) -> Result<TeamReport, RunError> {
        let set = WorldSet::load(&placed(&self.plan.tasks, &self.plan_dir))?;
        let seed = seed_of(&set)?;
        let tasks = self.tasks(&set);
        if let Some(home) = std::env::var_os("HOME") {
            if let Some(folder) = synced_folder(&self.stores, Path::new(&home)) {
                return Err(RunError::Synced {
                    dir: self.stores.clone(),
                    folder,
                });
            }
        }
        // Whatever of the plan cannot be carried out is found before
        // anything is made or sent.
        let calls = self.calls();
        let (_, model, engine) = calls.adapter()?;
        let props = calls.props_with(FACTS, model.clone(), engine.clone());
        let recorded = Arc::new(RecordedReplies::read(&self.plan.recorded, &self.plan_dir)?);
        let foreseen = foreseen(seed, &tasks, &props, &recorded)?;
        if let Some(most) = self.plan.asks_at_most {
            if foreseen.at_most() > most {
                return Err(RunError::Plan(format!(
                    "the plan lets the model be asked {most} requests at the most, and {} are on no record, with {} more that may be, the route of their task not being known; nothing was made",
                    foreseen.to_ask.len(),
                    foreseen.tasks_whose_route_is_not_known
                )));
            }
        }
        let AskedSpec::Needle(needle) = &self.plan.caller;
        let version = self.docker.ready()?;
        let image = self.docker.image_id(&needle.image)?;
        std::fs::create_dir_all(&self.out).map_err(io(&self.out))?;
        std::fs::create_dir_all(&self.stores).map_err(io(&self.stores))?;

        let setup_path = self.out.join(SETUP);
        let mut setup: Setup = read_json(&setup_path)?.unwrap_or_default();
        let code = code_version();
        if setup.code.last() != Some(&code) {
            setup.code.push(code);
        }
        setup.runtime = Some(json!({ "runtime": "docker", "version": version }));
        setup.image = Some(json!({ "named": needle.image, "id": image }));
        setup.caller = Some(json!({
            "model": model,
            "engine": engine,
            "node": needle_caller_version(),
        }));
        write_whole(
            &setup_path,
            &serde_json::to_value(&setup).expect("valid JSON"),
        )?;

        let (sent, judged) = self.work(seed, &tasks, &props, &recorded)?;

        let lines = self.lines(seed, &tasks)?;
        let (requests, taken) = lines.iter().flat_map(|line| &line.logged.asked).fold(
            (0, 0),
            |(requests, taken), asked| {
                (
                    requests + 1,
                    taken + usize::from(asked.taken_from_a_record()),
                )
            },
        );
        let results_path = self.out.join(RESULTS);
        write_whole(
            &results_path,
            &json!({
                "name": self.plan.name,
                "judge": WORLD_JUDGE_LABEL,
                "reading": NEEDLE_READING,
                "router_reading": ROUTER_READING,
                "store": TEAM_STORE,
                "sum": sum_of(&lines, &recorded),
                "tasks": lines.iter().map(|line| line.value(&recorded)).collect::<Vec<_>>(),
            }),
        )?;
        let manifest_path = self.out.join(MANIFEST);
        write_whole(
            &manifest_path,
            &json!({
                "name": self.plan.name,
                "plan": self.plan,
                "tasks": { "world": set.said, "judge": WORLD_JUDGE_LABEL },
                "tasks_in_the_set": set.tasks.len(),
                "reading": NEEDLE_READING,
                "router_reading": ROUTER_READING,
                "judge": WORLD_JUDGE_LABEL,
                "world": WORLD_REVISION,
                "caller": { "model": model, "engine": engine, "node": needle_caller_version(), "props": props },
                "dispatcher": dispatcher_version(),
                "nodes_that_ask": model_nodes(),
                "store": TEAM_STORE,
                "recorded": recorded.said(),
                "foreseen": {
                    "requests_on_record": foreseen.requests_on_record,
                    "requests_to_ask": foreseen.to_ask.len(),
                    "tasks_whose_route_is_not_known": foreseen.tasks_whose_route_is_not_known,
                    "asks_at_most": self.plan.asks_at_most,
                },
                "setup": serde_json::to_value(&setup).expect("valid JSON"),
            }),
        )?;
        let replies_path = self.out.join(REPLIES);
        std::fs::write(&replies_path, self.replies(&lines, &recorded))
            .map_err(io(&replies_path))?;
        Ok(TeamReport {
            sent,
            judged,
            foreseen,
            requests,
            taken_from_a_record: taken,
            results: results_path,
            manifest: manifest_path,
            replies: replies_path,
        })
    }

    /// Send the store what it has not been sent, wait for it, and judge
    /// what has no score.
    fn work(
        &self,
        seed: u64,
        tasks: &[&WorldTask],
        props: &NeedleProps,
        recorded: &Arc<RecordedReplies>,
    ) -> Result<(usize, usize), RunError> {
        let root = self.stores.join(TEAM_STORE);
        let config = KernelConfig::new(&root);
        let (components, structure) = team_structure(props);
        let (asks, ..) = self.calls().adapter()?;
        let mut adapters = EffectAdapterRegistry::default();
        adapters.register(NEEDLE, Arc::new(Recalling::new(asks, Arc::clone(recorded))));
        let began = Instant::now();
        let still_at_work = || RunError::StillAtWork {
            store: TEAM_STORE.to_owned(),
            waited: began.elapsed(),
        };
        let messages: Vec<(String, Value)> = tasks
            .iter()
            .map(|task| {
                Ok((
                    task.name.clone(),
                    serde_json::to_value(team_task(seed, task)?).expect("valid JSON"),
                ))
            })
            .collect::<Result<_, RunError>>()?;

        let kernel = match Read::of(&root)? {
            Some(read) => {
                // A store keeps the settings it was made under, and the
                // tasks it was asked.
                let asked = serde_json::to_value(props).expect("valid JSON");
                let made_under = |node: &str| {
                    read.model
                        .structure()
                        .nodes
                        .get(node)
                        .map(|node| node.props.clone())
                };
                if model_nodes()
                    .iter()
                    .any(|node| made_under(node).as_ref() != Some(&asked))
                {
                    return Err(RunError::Plan(format!(
                        "store `{TEAM_STORE}` was made under other settings than this plan's; a store keeps the settings it was made under"
                    )));
                }
                let sent = read.sent();
                if let Some((name, _)) = messages
                    .iter()
                    .find(|(name, message)| sent.get(name).is_some_and(|sent| sent != message))
                {
                    return Err(RunError::Plan(format!(
                        "store `{TEAM_STORE}` holds `{name}` as it was asked in other words or tools than the tasks have now; a store keeps the tasks it was asked"
                    )));
                }
                Kernel::recover(&config, components, adapters)?
            }
            None => Kernel::create(&config, components, adapters, structure)?,
        };
        let already = Read::of(&root)?.map(|read| read.runs()).unwrap_or_default();
        let mut sent = 0;
        for (name, message) in &messages {
            if already.contains_key(name) {
                continue;
            }
            loop {
                match kernel.send(DISPATCH_NODE, TASK, message.clone()) {
                    Ok(_) => break,
                    Err(SendError::Full(_)) if began.elapsed() < self.patience => {
                        kernel.wait_until(Duration::from_secs(1), |model| {
                            model.no_room(DISPATCH_NODE).is_none()
                        });
                    }
                    Err(SendError::Full(_)) => return Err(still_at_work()),
                    Err(error) => return Err(error.into()),
                }
            }
            sent += 1;
        }

        // Wait for every task's run to end.
        loop {
            let runs = Read::of(&root)?.map(|read| read.runs()).unwrap_or_default();
            let all_ended = kernel.wait_until(Duration::from_secs(1), |model| {
                messages.iter().all(|(name, _)| {
                    runs.get(name).is_some_and(|run| {
                        model.run_status(run).is_some_and(RunStatus::is_terminal)
                    })
                })
            });
            if all_ended {
                break;
            }
            if began.elapsed() >= self.patience {
                return Err(still_at_work());
            }
        }

        // Judge what has ended and has no score yet.
        let read = Read::of(&root)?.ok_or_else(|| RunError::Unreadable {
            path: root.clone(),
            why: "the store is not there".to_owned(),
        })?;
        let runs = read.runs();
        let mut judged = 0;
        for task in tasks {
            let Some(run) = runs.get(&task.name) else {
                continue;
            };
            if score_under(&kernel.scores(), run, WORLD_JUDGE_LABEL).is_some() {
                continue;
            }
            let verdict = judge(seed, task, &Logged::of(&read.log, run));
            kernel
                .score(
                    ScoreSubject::Run(run.clone()),
                    WORLD_JUDGE_LABEL,
                    verdict.measures,
                )
                .map_err(JudgeError::from)?;
            judged += 1;
        }
        kernel.shutdown();
        Ok((sent, judged))
    }

    /// The tasks as the store holds them, read without a kernel.
    fn lines<'a>(&self, seed: u64, tasks: &[&'a WorldTask]) -> Result<Vec<Line<'a>>, RunError> {
        let root = self.stores.join(TEAM_STORE);
        let not_begun = |task: &'a WorldTask| Line {
            task,
            finished: false,
            logged: Logged::default(),
            judged: None,
        };
        let Some(read) = Read::of(&root)? else {
            return Ok(tasks.iter().map(|task| not_begun(task)).collect());
        };
        let runs = read.runs();
        tasks
            .iter()
            .map(|task| {
                let Some(run) = runs.get(&task.name) else {
                    return Ok(not_begun(task));
                };
                let ended = read
                    .model
                    .run_status(run)
                    .is_some_and(RunStatus::is_terminal);
                let score = score_under(read.model.scores(), run, WORLD_JUDGE_LABEL);
                let (Some(score), true) = (score, ended) else {
                    return Ok(not_begun(task));
                };
                line_as_stored(seed, task, Logged::of(&read.log, run), &score.measures)
            })
            .collect()
    }

    /// Thirty tasks, drawn by the plan's seed across the kinds of task,
    /// each with every reply as the store holds it.
    fn replies(&self, lines: &[Line<'_>], recorded: &RecordedReplies) -> String {
        use std::fmt::Write as _;
        let mut strata: BTreeMap<String, Vec<&Line<'_>>> = BTreeMap::new();
        for line in lines.iter().filter(|line| line.finished) {
            strata.entry(line.task.kind.clone()).or_default().push(line);
        }
        let seed = self.plan.replies_seed;
        let keys: Vec<String> = Draws::named(seed, &[&self.plan.name, "strata"])
            .shuffled(strata.keys().cloned().collect());
        let mut drawn = Vec::new();
        let mut round = 0;
        while drawn.len() < REPLIES_DRAWN && strata.values().any(|lines| !lines.is_empty()) {
            for key in &keys {
                if drawn.len() == REPLIES_DRAWN {
                    break;
                }
                let lines = strata.get_mut(key).expect("a stratum");
                if lines.is_empty() {
                    continue;
                }
                let mut draws = Draws::named(seed, &[&self.plan.name, key, &round.to_string()]);
                let at = usize::try_from(draws.below(lines.len() as u64)).expect("within the list");
                drawn.push(lines.remove(at));
            }
            round += 1;
        }
        let mut text = String::new();
        let _ = writeln!(
            text,
            "# {}: {} tasks of the team, to be read by hand\n\n\
             Drawn by seed {seed} across the kinds of task, from the tasks that are finished. \
             Each reply is as the store holds it. The router's is read by `{ROUTER_READING}`, \
             a specialist's by `{NEEDLE_READING}`, and the task is judged by `{WORLD_JUDGE_LABEL}`.\n",
            self.plan.name,
            drawn.len(),
        );
        for (number, line) in drawn.iter().enumerate() {
            let task = line.task;
            let logged = &line.logged;
            let _ = writeln!(text, "## {}. `{}`\n", number + 1, task.name);
            let _ = writeln!(text, "- **Words:** {}", task.words);
            let _ = writeln!(
                text,
                "- **Expected:** {}",
                task.right
                    .as_ref()
                    .map_or_else(|| "no call".to_owned(), |call| format!("`{call}`"))
            );
            for also in &task.also {
                let _ = writeln!(text, "- **Also accepted:** `{}`", also.call);
            }
            let from = |asked: &Asked| {
                if asked.taken_from_a_record() {
                    format!(
                        "taken from the record `{}`",
                        recorded
                            .holds(&asked.request)
                            .unwrap_or("that is not named now")
                    )
                } else {
                    "asked for".to_owned()
                }
            };
            if let Some(asked) = logged.asked_by(ROUTER_NODE) {
                let _ = writeln!(
                    text,
                    "- **The router's tools, in their order:** {}",
                    names_of(&asked.request.tools).join(", ")
                );
                let _ = writeln!(
                    text,
                    "- **The router's reply, {}:**\n\n```json\n{}\n```\n",
                    from(asked),
                    logged.router_reply.as_deref().unwrap_or("no reply")
                );
            }
            if let Some(routed) = &logged.routed {
                let _ = writeln!(text, "- **The dispatcher:** {routed}");
            }
            for asked in logged
                .asked
                .iter()
                .filter(|asked| domain_of_node(&asked.node).is_some())
            {
                let _ = writeln!(
                    text,
                    "- **`{}` was given:** {}",
                    asked.node,
                    names_of(&asked.request.tools).join(", ")
                );
                let _ = writeln!(
                    text,
                    "- **Its reply, {}:**\n\n```json\n{}\n```\n",
                    from(asked),
                    logged
                        .answer
                        .as_ref()
                        .map_or("no reply", |(_, text)| text.as_str())
                );
            }
            if let Some((of, kind, error)) = &logged.no_answer {
                let _ = writeln!(text, "- **No reply from `{of}`:** {kind}: {error}");
            }
            let judged = line.judged.as_ref().expect("a finished task is judged");
            let _ = writeln!(
                text,
                "- **Judged:** {}{}\n",
                if line.passed() { "passed" } else { "failed" },
                judged
                    .said
                    .get("failure")
                    .and_then(Value::as_str)
                    .map_or_else(String::new, |failure| format!(", as `{failure}`")),
            );
        }
        text
    }
}

/// The sums of a team's tasks.
fn sum_of(lines: &[Line<'_>], recorded: &RecordedReplies) -> Value {
    let finished: Vec<&Line<'_>> = lines.iter().filter(|line| line.finished).collect();
    let mut by: BTreeMap<&str, BTreeMap<String, (u64, u64)>> = BTreeMap::new();
    let mut routes: BTreeMap<String, u64> = BTreeMap::new();
    let mut failures: BTreeMap<String, u64> = BTreeMap::new();
    let mut asked: BTreeMap<String, (u64, u64)> = model_nodes()
        .into_iter()
        .map(|node| (node, (0, 0)))
        .collect();
    let mut taken_from: BTreeMap<String, u64> = BTreeMap::new();
    for line in &finished {
        let task = line.task;
        for (name, value) in [
            ("kind", task.kind.clone()),
            (
                "domain",
                task.domain.clone().unwrap_or_else(|| "outside".to_owned()),
            ),
            (
                "served",
                if task.is_served() {
                    "served"
                } else {
                    "unserved"
                }
                .to_owned(),
            ),
        ] {
            let counted = by.entry(name).or_default().entry(value).or_default();
            counted.0 += 1;
            counted.1 += u64::from(line.passed());
        }
        if let Some(route) = line.logged.route() {
            *routes.entry(route.as_str().to_owned()).or_default() += 1;
        }
        if let Some(failure) = line
            .judged
            .as_ref()
            .and_then(|judged| judged.said.get("failure"))
            .and_then(Value::as_str)
        {
            *failures.entry(failure.to_owned()).or_default() += 1;
        }
        for request in &line.logged.asked {
            let counted = asked.entry(request.node.clone()).or_default();
            counted.0 += 1;
            if request.taken_from_a_record() {
                counted.1 += 1;
                *taken_from
                    .entry(
                        recorded
                            .holds(&request.request)
                            .unwrap_or("a record that is not named now")
                            .to_owned(),
                    )
                    .or_default() += 1;
            }
        }
    }
    json!({
        "tasks": lines.len(),
        "finished": finished.len(),
        "passed": finished.iter().filter(|line| line.passed()).count(),
        "by": by.into_iter().map(|(name, values)| {
            (name.to_owned(), values.into_iter().map(|(value, (tasks, passed))| {
                (value, json!({ "finished": tasks, "passed": passed }))
            }).collect::<Map<String, Value>>().into())
        }).collect::<Map<String, Value>>(),
        "routes": routes,
        "failures": failures,
        "requests": asked.into_iter().map(|(node, (requests, taken))| {
            (node, json!({
                "made": requests,
                "taken_from_a_record": taken,
                "asked_for": requests - taken,
            }))
        }).collect::<Map<String, Value>>(),
        "taken_from": taken_from,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{EngineIdentity, ModelIdentity, AS_SHIPPED};

    fn asked(node: &str) -> Asked {
        Asked {
            node: node.to_owned(),
            request: NeedleRequest {
                model: ModelIdentity::named("stand-in").with_digest("sha256:00"),
                engine: EngineIdentity {
                    version: "stand-in/1".to_owned(),
                    library: "sha256:01".to_owned(),
                    program: "sha256:02".to_owned(),
                },
                facts: FACTS.to_owned(),
                tools: "[]".to_owned(),
                words: "turn on the light".to_owned(),
                max_tokens: 512,
                depth: 20,
                gate: AS_SHIPPED.to_owned(),
                threads: 2,
                call_limit_ms: 60_000,
            },
            counters: None,
        }
    }

    /// What a store holds of a task: the router's reply, the route the
    /// dispatcher said, and the nodes that were asked.
    fn held(reply: Option<&str>, said: Option<&str>, nodes: &[&str]) -> Logged {
        Logged {
            asked: nodes.iter().map(|node| asked(node)).collect(),
            router_reply: reply.map(str::to_owned),
            routed: said.map(|route| json!({ "route": route, "reading": ROUTER_READING })),
            ..Logged::default()
        }
    }

    #[test]
    fn a_stored_route_stands_only_as_the_rule_reads_the_reply_now() {
        let home = r#"{"function_calls":[{"name":"route_to_home","arguments":{}}]}"#;
        let none = r#"{"function_calls":[{"name":"no_domain_serves_this","arguments":{}}]}"#;
        let not_a_reply = r#"{"calls":[]}"#;
        let to_home = specialist_node("home");
        let to_phone = specialist_node("phone");
        let stands = |reply, said, nodes: &[&str]| route_stands(&held(reply, said, nodes));
        // As the rule reads it, and sent to that route's specialist.
        assert!(stands(Some(home), Some("home"), &[ROUTER_NODE, &to_home]));
        assert!(stands(Some(none), Some("none"), &[ROUTER_NODE]));
        assert!(stands(Some(not_a_reply), Some("not_read"), &[ROUTER_NODE]));
        // The router's call failed for good: no reply, no word of a
        // route, and no specialist.
        assert!(stands(None, None, &[ROUTER_NODE]));
        // Another word than the rule reads now, or none, or a word
        // with no reply.
        assert!(!stands(
            Some(home),
            Some("phone"),
            &[ROUTER_NODE, &to_phone]
        ));
        assert!(!stands(Some(home), Some("none"), &[ROUTER_NODE]));
        assert!(!stands(Some(none), Some("home"), &[ROUTER_NODE, &to_home]));
        assert!(!stands(Some(not_a_reply), Some("none"), &[ROUTER_NODE]));
        assert!(!stands(Some(home), None, &[ROUTER_NODE, &to_home]));
        assert!(!stands(None, Some("home"), &[ROUTER_NODE, &to_home]));
        // The word the rule reads, and another specialist asked, or
        // none, or one where no domain was named.
        assert!(!stands(Some(home), Some("home"), &[ROUTER_NODE, &to_phone]));
        assert!(!stands(Some(home), Some("home"), &[ROUTER_NODE]));
        assert!(!stands(Some(none), Some("none"), &[ROUTER_NODE, &to_home]));
    }

    /// A task that ended in a store is read back only as the rules give
    /// it now: its score is the judge's, and its route the reading
    /// rule's.
    #[test]
    fn a_stored_task_is_refused_where_its_score_or_its_route_does_not_stand() {
        use crate::level1::{tasks, LEVEL1_SEED};
        let tasks = tasks(LEVEL1_SEED);
        // A request outside every domain, which the router declined:
        // no specialist was asked, and no call passes it.
        let task = tasks
            .iter()
            .find(|task| task.name == "level-1/none-outside/18")
            .unwrap();
        let none = r#"{"function_calls":[{"name":"no_domain_serves_this","arguments":{}}]}"#;
        let logged = held(Some(none), Some("none"), &[ROUTER_NODE]);
        let scored = judge(LEVEL1_SEED, task, &logged).measures;
        assert_eq!(scored[PASSED], Measure::YesNo(true));
        let line = line_as_stored(LEVEL1_SEED, task, logged.clone(), &scored).unwrap();
        assert!(line.finished && line.passed());
        assert_eq!(line.logged, logged);

        // Scored as failed in the store: the judge does not give that.
        let mut other = scored.clone();
        other.insert(PASSED.to_owned(), Measure::YesNo(false));
        let refused = |logged: &Logged, scored: &BTreeMap<String, Measure>| match line_as_stored(
            LEVEL1_SEED,
            task,
            logged.clone(),
            scored,
        ) {
            Err(RunError::Plan(why)) => why,
            _ => panic!("the line was not refused"),
        };
        assert!(refused(&logged, &other).contains(
            "holds a score for `level-1/none-outside/18` under `world-judge/2` that the judge does not give now"
        ));
        // Routed to home in the store by the same reply: the rule does
        // not read that. The score is still the judge's: no specialist
        // was asked.
        let routed_to_home = held(Some(none), Some("home"), &[ROUTER_NODE]);
        assert!(refused(&routed_to_home, &scored).contains(
            "holds a route for `level-1/none-outside/18` that `router-reply/1` does not read in the router's reply now"
        ));
    }
}
