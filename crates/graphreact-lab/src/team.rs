//! A team of Needles: a router that names a domain, and that domain's
//! specialist.
//!
//! A request goes first to the router. The router is a node that asks
//! Needle, shown seven tools: one for each of the world's six domains,
//! and one that says no domain serves the request. Each takes no
//! argument, and the tool it calls is its route. A node with no model
//! in it, the dispatcher, reads the route by a rule with a name of its
//! own, [`ROUTER_READING`], and hands the request to that domain's
//! specialist. A specialist is a node that asks Needle too, shown the
//! ten tools of its domain. Its reply is the team's answer. Where the
//! router names no domain, nobody else is asked and the team makes no
//! call.
//!
//! The router and the six specialists are one model with one set of
//! weights. What a node is, is its place and the list it is shown.
//!
//! What is here:
//!
//! - **The seven tools**, as they are written, and the order they
//!   stand in for a task: drawn by the set's seed under the task's
//!   name, as every list of a task is.
//! - **The reading of a router's reply**: one of eleven routes.
//! - **The right route of a task**, by two keys. By domain it is the
//!   task's own domain where it has one, and none where it has none.
//!   By service it is the task's own domain where a tool serves it,
//!   and none where no tool does. They part on the requests that no
//!   tool serves within a domain. By Bukola's ruling of 7 December a
//!   route that is right by either key is right.
//! - **A specialist's list for a task**: the ten tools of its domain.
//!   For the domain a set's `domain-10` list is of, it is that list,
//!   so the request is the one that arm made. For another domain the
//!   ten stand in an order drawn by the set's seed under a name of its
//!   own.
//! - **Which cells of the specialists' table are asked.** A cell is a
//!   task at a domain. A request that a tool serves, at a domain that
//!   is not its own, is taken as failed without asking, but for a task
//!   that accepts a call of a tool of that domain.
//! - **The dispatcher**, the node that takes what came of each task,
//!   and the structure of the team.

use std::collections::BTreeMap;

use graphreact_kernel::{
    ActivationCtx, Component, Components, Contract, EdgeSpec, HandlerError, Incoming, NodeBehavior,
    Structure,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};

use crate::compare::Draws;
use crate::level1::{domain_arm, WorldSet, WorldTask};
use crate::needle::{
    needle_caller, needle_caller_version, read_reply, CallTask, NeedleProps, ReadReply,
    NEEDLE_CALLER, NEEDLE_READING,
};
use crate::runner::{hex, RunError};
use crate::solver::{
    failure_of, outcomes_edge, role_node, take_kept, ANSWER, NO_ANSWER, OUTCOMES, TASK,
};
use crate::world::{tool, tools_of, CALENDAR, CLOCK, DOMAINS, HOME, MEDIA, MESSAGES, PHONE};

/// The rule a router's reply is read by.
pub const ROUTER_READING: &str = "router-reply/1";
/// What the router tool of a domain is called, before the domain's
/// name.
pub const ROUTE_TO: &str = "route_to_";
/// The router tool that says no domain serves the request.
pub const NO_DOMAIN: &str = "no_domain_serves_this";

/// The arm in which the router is asked alone, with its seven tools.
pub const ROUTER_ARM: &str = "router-7";
/// What the arm of a domain's specialist is called, before the
/// domain's name: the cells of the specialists' table at that domain
/// that are asked.
pub const AT: &str = "at-";
/// The label a router's route is scored under: whether it is a right
/// route of the task.
pub const ROUTE_JUDGE_LABEL: &str = "right-route/1";

/// The node that asks the router's question.
pub const ROUTER_NODE: &str = "router";
/// The node that reads the route and hands the task on.
pub const DISPATCH_NODE: &str = "dispatch";
/// The node that takes what came of each task.
pub const TEAM_ANSWERS_NODE: &str = "answers";
/// What a specialist's node is called, before its domain's name.
pub const SPECIALIST: &str = "specialist-";

/// The component of the dispatcher.
pub const DISPATCHER: &str = "Dispatcher";
/// What the dispatcher is, apart from the rules it reads by.
pub const DISPATCHER_REVISION: &str = "dispatcher/1";
/// The component of the node that takes what came of a team's task.
pub const TEAM_ANSWERS: &str = "TeamAnswers";
pub const TEAM_ANSWERS_VERSION: &str = "1";
/// The message in which the dispatcher says what route it read and what
/// it did with the task.
pub const ROUTED: &str = "team.routed";

/// What each of the six router tools says of its domain's tools.
///
/// Each was written from the names and descriptions of that domain's
/// ten tools in [`crate::world`], and from nothing else: no task's
/// words were read to write them.
const ROUTER_SAYS: [(&str, &str); 6] = [
    (
        HOME,
        "Hand the request to the home tools. They cover the light in a room and its brightness, the heating thermostat, the locks of the doors, the window blinds, the robot vacuum cleaner, and the temperature in a room.",
    ),
    (
        PHONE,
        "Hand the request to the phone tools. They cover the phone's Wi-Fi, Bluetooth, airplane mode, do-not-disturb, flashlight, screen brightness, ringer volume and battery level, and a phone call to a contact.",
    ),
    (
        CALENDAR,
        "Hand the request to the calendar tools. They cover adding, deleting and moving an event, where an event takes place, inviting a contact to an event, a reminder before an event, and reading which events there are and when.",
    ),
    (
        MESSAGES,
        "Hand the request to the messages tools. They cover sending and reading text messages, unread messages, deleting, muting or pinning a contact's conversation, and blocking a contact.",
    ),
    (
        MEDIA,
        "Hand the request to the media tools. They cover playing a song, an artist or a playlist, pausing and resuming the music, the next and the previous track, the volume of the music, shuffle play, and which song is playing.",
    ),
    (
        CLOCK,
        "Hand the request to the clock tools. They cover countdown timers, alarms for a time of day, and the stopwatch.",
    ),
];

/// What the seventh router tool says.
const NO_DOMAIN_SAYS: &str =
    "Say that none of the home, phone, calendar, messages, media and clock tools serves the request.";

/// The name of the router tool that hands a request to `domain`.
#[must_use]
pub fn route_tool(domain: &str) -> String {
    format!("{ROUTE_TO}{domain}")
}

/// The seven router tools by their names, in the order of the domains,
/// with the one that names none last.
#[must_use]
pub fn router_tools() -> Vec<String> {
    DOMAINS
        .iter()
        .map(|domain| route_tool(domain))
        .chain([NO_DOMAIN.to_owned()])
        .collect()
}

/// A router tool as a model is shown it, in the lab's form of a tool:
/// one JSON object with no space outside its text, and its keys in the
/// order name, description, parameters. It takes no argument. `None`
/// for a name that is no router tool's.
#[must_use]
pub fn router_schema(name: &str) -> Option<String> {
    let says = if name == NO_DOMAIN {
        NO_DOMAIN_SAYS
    } else {
        let domain = name.strip_prefix(ROUTE_TO)?;
        ROUTER_SAYS.iter().find(|(of, _)| *of == domain)?.1
    };
    let quoted = |text: &str| serde_json::to_string(text).expect("text is valid JSON");
    Some(format!(
        "{{\"name\":{},\"description\":{},\"parameters\":{{\"type\":\"object\",\"properties\":{{}},\"required\":[]}}}}",
        quoted(name),
        quoted(says)
    ))
}

/// A list of router tools as a model is given it: one JSON array, the
/// tools in the order named, with no space outside their text. `None`
/// if a name is no router tool's.
#[must_use]
pub fn router_list(names: &[impl AsRef<str>]) -> Option<String> {
    let schemas = names
        .iter()
        .map(|name| router_schema(name.as_ref()))
        .collect::<Option<Vec<String>>>()?;
    Some(format!("[{}]", schemas.join(",")))
}

/// The order the seven router tools stand in for a task: drawn by the
/// set's seed under the task's name and a name of the team's, so that
/// no domain is always first.
#[must_use]
pub fn router_order(seed: u64, task: &str) -> Vec<String> {
    Draws::named(seed, &[task, "team", "router"]).shuffled(router_tools())
}

/// The ten tools of `domain`, in the order the specialist of that
/// domain is given them for `task`.
///
/// For the domain the task's `domain-10` list is of, it is that list:
/// the request is then the one that arm made, to the byte. For another
/// domain the ten stand in an order drawn by the set's seed under the
/// task's name, a name of the team's, and the domain.
#[must_use]
pub fn specialist_list(seed: u64, task: &WorldTask, domain: &str) -> Vec<String> {
    if task.shown_domain == domain {
        if let Some(list) = task.lists.get(&domain_arm(10)) {
            return list.clone();
        }
    }
    Draws::named(seed, &[&task.name, "team", "specialist", domain])
        .shuffled(tools_of(domain).map(|tool| tool.name.to_owned()).collect())
}

/// The world's own word for a domain of that name, if it has one.
fn domain_named(name: &str) -> Option<&'static str> {
    DOMAINS.iter().copied().find(|domain| *domain == name)
}

/// What a router's reply comes to, read by [`ROUTER_READING`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Route {
    /// One call, of the tool that hands the request to a domain.
    Domain(&'static str),
    /// One call, of the tool that says no domain serves the request.
    None,
    /// No call to carry out, and none that the engine withheld.
    NothingMade,
    /// No call to carry out, and one or more that the engine withheld.
    Withheld,
    /// Two calls or more. The first is not followed.
    MoreThanOne,
    /// One call, of a name that is no router tool's; or a reply that
    /// the rule for a reply does not read.
    NotRead,
}

/// The route that names no domain.
pub const NONE: &str = "none";
/// No route: the reply holds no call, made or withheld.
pub const NOTHING_MADE: &str = "no_route_nothing_made";
/// No route: the reply holds only calls the engine withheld.
pub const WITHHELD: &str = "no_route_withheld";
/// No route: the reply holds two calls or more.
pub const MORE_THAN_ONE: &str = "more_than_one";
/// No route: the one call is of no router tool, or the reply is not
/// one the rule for a reply reads.
pub const NOT_READ: &str = "not_read";

/// Every route there is, as a record says it: the six domains, then
/// the five that name none.
pub const ROUTES: [&str; 11] = [
    HOME,
    PHONE,
    CALENDAR,
    MESSAGES,
    MEDIA,
    CLOCK,
    NONE,
    NOTHING_MADE,
    WITHHELD,
    MORE_THAN_ONE,
    NOT_READ,
];

impl Route {
    /// The word for it in a record: one of [`ROUTES`].
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Domain(domain) => domain,
            Self::None => NONE,
            Self::NothingMade => NOTHING_MADE,
            Self::Withheld => WITHHELD,
            Self::MoreThanOne => MORE_THAN_ONE,
            Self::NotRead => NOT_READ,
        }
    }

    /// The route a record's word says.
    #[must_use]
    pub fn from_word(word: &str) -> Option<Self> {
        match word {
            NONE => Some(Self::None),
            NOTHING_MADE => Some(Self::NothingMade),
            WITHHELD => Some(Self::Withheld),
            MORE_THAN_ONE => Some(Self::MoreThanOne),
            NOT_READ => Some(Self::NotRead),
            domain => domain_named(domain).map(Self::Domain),
        }
    }

    /// The domain whose specialist the task goes to, if it goes to
    /// one. For every other route the team makes no call.
    #[must_use]
    pub fn domain(self) -> Option<&'static str> {
        match self {
            Self::Domain(domain) => Some(domain),
            _ => None,
        }
    }

    /// The route the call of a router tool is. The name alone is
    /// read: arguments given to a tool that takes none are not used.
    #[must_use]
    pub fn of_tool(name: &str) -> Option<Self> {
        if name == NO_DOMAIN {
            return Some(Self::None);
        }
        name.strip_prefix(ROUTE_TO)
            .and_then(domain_named)
            .map(Self::Domain)
    }

    /// The router tool whose call this route is, if it is the call of
    /// one.
    #[must_use]
    pub fn tool(self) -> Option<String> {
        match self {
            Self::Domain(domain) => Some(route_tool(domain)),
            Self::None => Some(NO_DOMAIN.to_owned()),
            _ => None,
        }
    }
}

/// Read a router's reply by [`ROUTER_READING`]: the calls the engine
/// means to be carried out are read, as [`NEEDLE_READING`] gives them,
/// and nothing of a router is ever put to the world.
#[must_use]
pub fn read_route(reply: &ReadReply) -> Route {
    match reply.calls.as_slice() {
        [] if reply.withheld.is_empty() => Route::NothingMade,
        [] => Route::Withheld,
        [call] => Route::of_tool(&call.name).unwrap_or(Route::NotRead),
        _ => Route::MoreThanOne,
    }
}

/// The route of a router's reply as a store holds it: the text of an
/// answer. A text that is no reply the rule for a reply reads is not
/// read.
#[must_use]
pub fn route_of_text(text: &str) -> Route {
    serde_json::from_str::<Value>(text)
        .ok()
        .and_then(|reply| read_reply(&reply).ok())
        .map_or(Route::NotRead, |read| read_route(&read))
}

/// The right route of a task, by the two keys.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RightRoutes {
    /// The task's own domain where it has one, and none where it has
    /// none.
    pub by_domain: Route,
    /// The task's own domain where a tool serves it, and none where no
    /// tool does.
    pub by_service: Route,
}

impl RightRoutes {
    /// The right routes of `task`.
    #[must_use]
    pub fn of(task: &WorldTask) -> Self {
        let own = task
            .domain
            .as_deref()
            .and_then(domain_named)
            .map_or(Route::None, Route::Domain);
        Self {
            by_domain: own,
            by_service: if task.is_served() { own } else { Route::None },
        }
    }

    /// Whether `route` is right. By Bukola's ruling of 7 December, for
    /// a request that no tool of its domain serves, both the domain
    /// and none count as a right route: so a route is right where it
    /// is right by either key.
    #[must_use]
    pub fn has(&self, route: Route) -> bool {
        route == self.by_domain || route == self.by_service
    }
}

/// What the router's reply to a task is scored as, from the reply
/// alone: its route, the right routes, and whether it is right by each
/// key and by either.
#[must_use]
pub fn scored(task: &WorldTask, route: Route) -> Map<String, Value> {
    let right = RightRoutes::of(task);
    [
        ("route", json!(route.as_str())),
        ("right_route_by_domain", json!(right.by_domain.as_str())),
        ("right_route_by_service", json!(right.by_service.as_str())),
        ("right_by_domain", json!(route == right.by_domain)),
        ("right_by_service", json!(route == right.by_service)),
        ("right", json!(right.has(route))),
    ]
    .into_iter()
    .map(|(name, value)| (name.to_owned(), value))
    .collect()
}

/// Where what a specialist does with a task comes from: one cell of
/// the specialists' table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cell {
    /// The domain the task's `domain-10` list is of. The request is
    /// that arm's, and its reply is on record wherever that arm was
    /// made.
    OwnList,
    /// Asked: a request that no tool serves, at another domain, where
    /// only asking says whether the specialist declines; or a request
    /// that accepts a call of a tool of this domain.
    Asked,
    /// Not asked, and taken as failed: a request that a tool serves,
    /// at a domain that is not its own. The right tool is not in the
    /// list, and no tool of another domain leaves what the task
    /// expects.
    TakenAsFailed,
}

impl Cell {
    /// The word for it in a record.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::OwnList => "own_list",
            Self::Asked => "asked",
            Self::TakenAsFailed => "taken_as_failed",
        }
    }
}

/// Which kind of cell `task` at `domain` is.
#[must_use]
pub fn cell(task: &WorldTask, domain: &str) -> Cell {
    if task.shown_domain == domain {
        Cell::OwnList
    } else if !task.is_served()
        || task
            .also
            .iter()
            .any(|also| tool(&also.call.name).is_some_and(|tool| tool.domain == domain))
    {
        Cell::Asked
    } else {
        Cell::TakenAsFailed
    }
}

/// The arm of the specialists' table at `domain`.
#[must_use]
pub fn at_arm(domain: &str) -> String {
    format!("{AT}{domain}")
}

/// The domain an arm of the specialists' table is at, if it is one.
#[must_use]
pub fn domain_of_arm(arm: &str) -> Option<&'static str> {
    arm.strip_prefix(AT).and_then(domain_named)
}

/// The arms of a team's set: the router alone, and the table at each
/// domain.
#[must_use]
pub fn team_arms() -> Vec<String> {
    [ROUTER_ARM.to_owned()]
        .into_iter()
        .chain(DOMAINS.iter().map(|domain| at_arm(domain)))
        .collect()
}

/// The seed a set was made from, as its set file says it.
pub fn seed_of(set: &WorldSet) -> Result<u64, RunError> {
    set.said["seed"].as_u64().ok_or_else(|| {
        RunError::Plan("the set file does not say the seed the set was made from".to_owned())
    })
}

/// The node of the specialist of `domain`.
#[must_use]
pub fn specialist_node(domain: &str) -> String {
    format!("{SPECIALIST}{domain}")
}

/// The domain a specialist's node is of, if it is one.
#[must_use]
pub fn domain_of_node(node: &str) -> Option<&'static str> {
    node.strip_prefix(SPECIALIST).and_then(domain_named)
}

/// The seven nodes of a team that ask a model: the router, and the six
/// specialists in the order of the domains.
#[must_use]
pub fn model_nodes() -> Vec<String> {
    [ROUTER_NODE.to_owned()]
        .into_iter()
        .chain(DOMAINS.iter().map(|domain| specialist_node(domain)))
        .collect()
}

/// Whether every node of a team that asks a model has the queue
/// `queue` in `structure`. A store keeps the queues it was made with:
/// one in which any such node has another queue was made otherwise.
#[must_use]
pub(crate) fn asks_with_the_queue(structure: &Structure, queue: u32) -> bool {
    model_nodes().iter().all(|node| {
        structure
            .nodes
            .get(node.as_str())
            .map(|node| node.queue_limit)
            == Some(queue)
    })
}

/// A task as the host sends it to the dispatcher: its name, its words,
/// and every list a node of the team may be given for it, each as the
/// exact text of one JSON array.
///
/// The dispatcher chooses nothing of them. It hands the router's list
/// to the router, and the list of the domain the router names to that
/// domain's specialist.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TeamTask {
    pub task: String,
    pub words: String,
    /// The router's seven tools, in the task's order.
    pub router: String,
    /// Each domain's ten tools, in the order its specialist is given
    /// them for this task.
    pub specialists: BTreeMap<String, String>,
}

/// The version of the dispatcher: made from its revision and the two
/// rules it reads a reply by.
#[must_use]
pub fn dispatcher_version() -> String {
    let mut hash = Sha256::new();
    for part in [DISPATCHER_REVISION, ROUTER_READING, NEEDLE_READING] {
        hash.update(part.as_bytes());
        hash.update([0]);
    }
    format!("dispatcher-{}", &hex(&hash.finalize())[..12])
}

struct Dispatcher;

impl Dispatcher {
    /// The request as a node that asks is sent it. Nothing of the
    /// router is in what a specialist is sent: not its route, and not
    /// its confidence.
    fn asked(task: &TeamTask, tools: &str) -> Value {
        serde_json::to_value(CallTask {
            task: task.task.clone(),
            words: task.words.clone(),
            tools: tools.to_owned(),
            facts: None,
        })
        .expect("valid JSON")
    }
}

impl NodeBehavior for Dispatcher {
    fn handle(&self, ctx: &mut ActivationCtx<'_>, message: &Incoming) -> Result<(), HandlerError> {
        let key = format!("run/{}", message.run_id);
        match message.message_type.as_str() {
            TASK => {
                let task: TeamTask = serde_json::from_value(message.payload.clone())
                    .map_err(|error| format!("the task is not one of a team: {error}"))?;
                ctx.emit_to(ROUTER_NODE, TASK, Self::asked(&task, &task.router))?;
                ctx.set_state(key, serde_json::to_value(&task).expect("valid JSON"));
            }
            ANSWER => {
                let task: TeamTask = take_kept(ctx, &key)?;
                let text = message
                    .payload
                    .get("text")
                    .and_then(Value::as_str)
                    .ok_or("the router's answer holds no text")?;
                let route = route_of_text(text);
                let sent_to = match route.domain() {
                    Some(domain) => {
                        let tools = task.specialists.get(domain).ok_or_else(|| {
                            format!(
                                "task `{}` brings no list for the specialist of {domain}",
                                task.task
                            )
                        })?;
                        let node = specialist_node(domain);
                        ctx.emit_to(&node, TASK, Self::asked(&task, tools))?;
                        Some(node)
                    }
                    None => None,
                };
                // What was read and what was done, for the log: where
                // no specialist is named, the task ends here with no
                // call made.
                ctx.emit_to(
                    TEAM_ANSWERS_NODE,
                    ROUTED,
                    json!({
                        "task": task.task,
                        "route": route.as_str(),
                        "reading": ROUTER_READING,
                        "sent_to": sent_to,
                    }),
                )?;
            }
            NO_ANSWER => {
                // The router's call failed for good: there is no route,
                // and the task has no reply.
                let task: TeamTask = take_kept(ctx, &key)?;
                let mut outcome = failure_of(message);
                outcome["task"] = json!(task.task);
                outcome["of"] = json!(ROUTER_NODE);
                ctx.emit_to(TEAM_ANSWERS_NODE, NO_ANSWER, outcome)?;
            }
            other => return Err(format!("a dispatcher has nothing to do with `{other}`").into()),
        }
        Ok(())
    }
}

/// The dispatcher: it takes a team's task, sends the router its
/// question, reads the route of the reply by [`ROUTER_READING`], and
/// sends the task to the specialist of the domain named, or ends it
/// with no call made. It asks no model and chooses nothing.
///
/// Register it under [`DISPATCHER`]. Its version is
/// [`dispatcher_version`].
#[must_use]
pub fn dispatcher() -> Component {
    Component::new(
        Contract::new()
            .accepts_external([TASK])
            .accepts([TASK, ANSWER, NO_ANSWER])
            .emits([TASK, ROUTED, NO_ANSWER]),
        Dispatcher,
    )
    .version(dispatcher_version())
}

/// The node that takes what came of a team's task: a specialist's
/// outcome, and the dispatcher's word of the route. It does nothing
/// with them: they are in the log, as its inputs, for the host to
/// read.
#[must_use]
pub fn team_answers() -> Component {
    let mut accepts = OUTCOMES.to_vec();
    accepts.push(ROUTED);
    Component::new(
        Contract::new().accepts(accepts),
        |_: &mut ActivationCtx<'_>, _: &Incoming| -> Result<(), HandlerError> { Ok(()) },
    )
    .version(TEAM_ANSWERS_VERSION)
}

/// The structure of a team: the dispatcher, the router, the six
/// specialists and the node that takes what came of each task. Every
/// node that asks is told the same by its props.
///
/// Every node that asks has a queue of `model_queue`, where a plan
/// states one: Bukola's ruling on point 392. With none stated it has
/// the kernel's own, as a team's store made before that ruling has.
/// The two nodes that ask no model keep the kernel's own.
#[must_use]
pub fn team_structure(props: &NeedleProps, model_queue: Option<u32>) -> (Components, Structure) {
    let components = Components::new()
        .register(NEEDLE_CALLER, needle_caller())
        .register(DISPATCHER, dispatcher())
        .register(TEAM_ANSWERS, team_answers());
    let asks = |id: &str| {
        let node = role_node(
            &components,
            id,
            NEEDLE_CALLER,
            &needle_caller_version(),
            props,
        )
        .expect("the caller is registered");
        match model_queue {
            Some(limit) => node.with_queue_limit(limit),
            None => node,
        }
    };
    let mut structure = Structure::new()
        .with_node(
            components
                .node_at(DISPATCH_NODE, DISPATCHER, &dispatcher_version())
                .expect("the dispatcher is registered"),
        )
        .with_node(asks(ROUTER_NODE))
        .with_node(
            components
                .node_at(TEAM_ANSWERS_NODE, TEAM_ANSWERS, TEAM_ANSWERS_VERSION)
                .expect("the node that takes answers is registered"),
        )
        .with_edge(EdgeSpec::new(DISPATCH_NODE, ROUTER_NODE, "question").carrying([TASK]))
        // The router's reply, or the word that its call failed for
        // good: the two the dispatcher takes from it.
        .with_edge(EdgeSpec::new(ROUTER_NODE, DISPATCH_NODE, "route").carrying([ANSWER, NO_ANSWER]))
        .with_edge(
            EdgeSpec::new(DISPATCH_NODE, TEAM_ANSWERS_NODE, "routes").carrying([ROUTED, NO_ANSWER]),
        );
    for domain in DOMAINS {
        let node = specialist_node(domain);
        structure = structure
            .with_node(asks(&node))
            .with_edge(EdgeSpec::new(DISPATCH_NODE, node.as_str(), "request").carrying([TASK]))
            .with_edge(outcomes_edge(&node, TEAM_ANSWERS_NODE));
    }
    (components, structure)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::level1::{tasks, LEVEL1_SEED};
    use crate::needle::digest_of;
    use crate::world::{Call, TOOLS};

    fn reply(calls: &[&str], withheld: &[&str]) -> ReadReply {
        let named = |names: &[&str]| -> Vec<Call> {
            names
                .iter()
                .map(|name| Call {
                    name: (*name).to_owned(),
                    arguments: Map::new(),
                })
                .collect()
        };
        ReadReply {
            calls: named(calls),
            withheld: named(withheld),
            confidence: None,
        }
    }

    #[test]
    fn the_structure_of_a_team_is_one_the_kernel_takes() {
        let props = NeedleProps {
            model: crate::chat::ModelIdentity::named("stand-in").with_digest("sha256:00"),
            engine: crate::needle::EngineIdentity {
                version: "stand-in/1".to_owned(),
                library: "sha256:01".to_owned(),
                program: "sha256:02".to_owned(),
            },
            facts: crate::world::FACTS.to_owned(),
            max_tokens: 512,
            depth: 20,
            gate: crate::needle::AS_SHIPPED.to_owned(),
            threads: 2,
            call_limit_ms: 60_000,
            attempts: 1,
            retry_wait_ms: 10,
        };
        let (_, structure) = team_structure(&props, None);
        assert_eq!(structure.validate(), Vec::new());
        // The dispatcher, the router, the six specialists, and the node
        // that takes what came of a task.
        assert_eq!(structure.nodes.len(), 9);
        let asked = serde_json::to_value(&props).unwrap();
        for node in model_nodes() {
            let made = &structure.nodes[&node];
            assert_eq!(made.props, asked, "{node}");
            assert_eq!(made.component, NEEDLE_CALLER, "{node}");
        }
        assert_eq!(structure.nodes[DISPATCH_NODE].component, DISPATCHER);
        assert_eq!(structure.nodes[TEAM_ANSWERS_NODE].component, TEAM_ANSWERS);

        // The queue a plan states is the queue of the seven nodes that
        // ask a model, and of no other. With none stated, every node
        // has the kernel's own.
        let kernels_own = graphreact_kernel::DEFAULT_QUEUE_LIMIT;
        assert_eq!(model_nodes().len(), 7);
        for (stated, of_a_model_node) in [(None, kernels_own), (Some(7), 7), (Some(1), 1)] {
            let (_, structure) = team_structure(&props, stated);
            assert_eq!(structure.validate(), Vec::new(), "{stated:?}");
            for (id, node) in &structure.nodes {
                let wanted = if model_nodes().contains(id) {
                    of_a_model_node
                } else {
                    kernels_own
                };
                assert_eq!(node.queue_limit, wanted, "{stated:?}: {id}");
                assert_eq!(node.capacity, 1, "{stated:?}: {id}");
            }
        }

        // The nodes that ask have a queue only where every one of them
        // has it: a store with one specialist's queue changed was not
        // made with the queue of the other six.
        let (_, mut structure) = team_structure(&props, Some(4));
        assert!(asks_with_the_queue(&structure, 4));
        assert!(!asks_with_the_queue(&structure, 5));
        assert!(!asks_with_the_queue(&structure, kernels_own));
        let clock = specialist_node("clock");
        structure.nodes.get_mut(clock.as_str()).unwrap().queue_limit = 5;
        assert!(!asks_with_the_queue(&structure, 4));
        assert!(!asks_with_the_queue(&structure, 5));
        // The two nodes that ask no model are not looked at.
        let (_, mut structure) = team_structure(&props, Some(4));
        structure.nodes.get_mut(DISPATCH_NODE).unwrap().queue_limit = 5;
        assert!(asks_with_the_queue(&structure, 4));
        structure.nodes.remove(ROUTER_NODE);
        assert!(!asks_with_the_queue(&structure, 4));
    }

    #[test]
    fn the_seven_router_tools_are_the_bytes_that_were_shown() {
        let names = router_tools();
        assert_eq!(
            names,
            [
                "route_to_home",
                "route_to_phone",
                "route_to_calendar",
                "route_to_messages",
                "route_to_media",
                "route_to_clock",
                "no_domain_serves_this"
            ]
        );
        let list = router_list(&names).unwrap();
        assert_eq!(list.len(), 1979);
        assert_eq!(
            digest_of(list.as_bytes()),
            "sha256:f885e231b56d8258a8a88745a222506ed03078f2d0d1cda7c5052d114081c0f4"
        );
        // Each is in the form of a tool of the world's, and takes no
        // argument.
        for name in &names {
            let schema: Value = serde_json::from_str(&router_schema(name).unwrap()).unwrap();
            assert_eq!(schema["name"], name.as_str());
            assert_eq!(
                schema["parameters"],
                json!({"type": "object", "properties": {}, "required": []})
            );
            assert!(schema["description"].as_str().unwrap().ends_with('.'));
        }
        // No tool of the world has a router tool's name, and a name
        // that is none of the seven has no schema.
        assert!(names.iter().all(|name| tool(name).is_none()));
        assert_eq!(router_schema("route_to_garden"), None);
        assert_eq!(router_schema("turn_on_light"), None);
        assert_eq!(router_list(&["route_to_home", "turn_on_light"]), None);
    }

    #[test]
    fn a_router_reply_is_read_as_one_of_eleven_routes() {
        for domain in DOMAINS {
            assert_eq!(
                read_route(&reply(&[&route_tool(domain)], &[])),
                Route::Domain(domain)
            );
        }
        assert_eq!(read_route(&reply(&[NO_DOMAIN], &[])), Route::None);
        // No call to carry out is no route, and is not "none": nothing
        // made, and a call withheld, are counted apart.
        assert_eq!(read_route(&reply(&[], &[])), Route::NothingMade);
        assert_eq!(read_route(&reply(&[], &["route_to_home"])), Route::Withheld);
        // A call made beside a withheld one is the route.
        assert_eq!(
            read_route(&reply(&["route_to_clock"], &["route_to_home"])),
            Route::Domain(CLOCK)
        );
        // Two calls are no route: the first is not followed, also where
        // the two are the same.
        assert_eq!(
            read_route(&reply(&["route_to_home", "route_to_phone"], &[])),
            Route::MoreThanOne
        );
        assert_eq!(
            read_route(&reply(&["route_to_home", "route_to_home"], &[])),
            Route::MoreThanOne
        );
        // A call of any other name is not read: a tool of the world, a
        // domain the world has not, a name near one.
        for other in ["turn_on_light", "route_to_garden", "route_to_", "home"] {
            assert_eq!(read_route(&reply(&[other], &[])), Route::NotRead, "{other}");
        }
        // The name alone is read: arguments are not used.
        let mut with_arguments = reply(&["route_to_media"], &[]);
        with_arguments.calls[0]
            .arguments
            .insert("why".to_owned(), json!("music"));
        assert_eq!(read_route(&with_arguments), Route::Domain(MEDIA));

        // Every route has a word, and the word says the route.
        let all: Vec<Route> = DOMAINS
            .iter()
            .map(|domain| Route::Domain(domain))
            .chain([
                Route::None,
                Route::NothingMade,
                Route::Withheld,
                Route::MoreThanOne,
                Route::NotRead,
            ])
            .collect();
        let words: Vec<&str> = all.iter().map(|route| route.as_str()).collect();
        assert_eq!(words, ROUTES);
        for route in &all {
            assert_eq!(Route::from_word(route.as_str()), Some(*route));
            // A route that is the call of a tool is read back from that
            // tool's name.
            if let Some(tool) = route.tool() {
                assert_eq!(Route::of_tool(&tool), Some(*route));
            }
        }
        assert_eq!(Route::from_word("garden"), None);
        // Only a domain sends the task on, and only the first seven
        // are the call of a tool.
        assert_eq!(
            all.iter().filter(|route| route.domain().is_some()).count(),
            6
        );
        assert_eq!(all.iter().filter(|route| route.tool().is_some()).count(), 7);
    }

    #[test]
    fn the_text_of_an_answer_is_read_as_a_route_or_is_not_read() {
        let text = |calls: Value| json!({ "function_calls": calls }).to_string();
        assert_eq!(
            route_of_text(&text(json!([{"name": "route_to_phone", "arguments": {}}]))),
            Route::Domain(PHONE)
        );
        assert_eq!(route_of_text(&text(json!([]))), Route::NothingMade);
        // What the rule for a reply does not read is not read as a
        // route: no JSON, no object, no list of calls, a call with no
        // arguments as an object.
        for unread in [
            "route_to_phone",
            "[]",
            "{}",
            r#"{"function_calls": "route_to_phone"}"#,
            r#"{"function_calls": [{"name": "route_to_phone"}]}"#,
        ] {
            assert_eq!(route_of_text(unread), Route::NotRead, "{unread}");
        }
    }

    #[test]
    fn the_right_route_is_read_two_ways_and_either_is_right() {
        let tasks = tasks(LEVEL1_SEED);
        let (mut a_domain, mut none_by_domain, mut none_by_service, mut apart) = (0, 0, 0, 0);
        for task in &tasks {
            let right = RightRoutes::of(task);
            match (task.domain.as_deref(), task.is_served()) {
                // A tool serves it: its own domain both ways.
                (Some(domain), true) => {
                    assert_eq!(right.by_domain.as_str(), domain);
                    assert_eq!(right.by_service, right.by_domain);
                    assert!(right.has(right.by_domain) && !right.has(Route::None));
                }
                // No tool serves it within a domain: the two keys part,
                // and both the domain and none are right.
                (Some(domain), false) => {
                    assert_eq!(right.by_domain.as_str(), domain);
                    assert_eq!(right.by_service, Route::None);
                    assert!(right.has(right.by_domain) && right.has(Route::None));
                    apart += 1;
                }
                // Outside every domain: none both ways.
                (None, served) => {
                    assert!(!served);
                    assert_eq!(
                        (right.by_domain, right.by_service),
                        (Route::None, Route::None)
                    );
                }
            }
            a_domain += usize::from(right.by_domain.domain().is_some());
            none_by_domain += usize::from(right.by_domain == Route::None);
            none_by_service += usize::from(right.by_service == Route::None);
            // No route that names nothing is ever right, and no other
            // domain is.
            for wrong in [
                Route::NothingMade,
                Route::Withheld,
                Route::MoreThanOne,
                Route::NotRead,
            ] {
                assert!(!right.has(wrong));
            }
            let right_ones = DOMAINS
                .iter()
                .filter(|domain| right.has(Route::Domain(domain)))
                .count();
            assert_eq!(right_ones, usize::from(task.domain.is_some()));
            // What a line says of a route is these.
            let said = scored(task, right.by_service);
            assert_eq!(said["route"], right.by_service.as_str());
            assert_eq!(said["right_route_by_domain"], right.by_domain.as_str());
            assert_eq!(said["right_route_by_service"], right.by_service.as_str());
            assert_eq!(said["right_by_service"], true);
            assert_eq!(said["right_by_domain"], right.by_domain == right.by_service);
            assert_eq!(said["right"], true);
            let wrong = scored(task, Route::NotRead);
            assert_eq!(
                (
                    &wrong["right"],
                    &wrong["right_by_domain"],
                    &wrong["right_by_service"]
                ),
                (&json!(false), &json!(false), &json!(false))
            );
        }
        assert_eq!(
            (a_domain, none_by_domain, none_by_service, apart),
            (276, 24, 60, 36)
        );
    }

    #[test]
    fn a_specialist_is_given_its_ten_and_the_own_list_is_the_arms() {
        let tasks = tasks(LEVEL1_SEED);
        let mut another_order = 0;
        for task in &tasks {
            for domain in DOMAINS {
                let list = specialist_list(LEVEL1_SEED, task, domain);
                // The ten of the domain, each once.
                let mut sorted = list.clone();
                sorted.sort();
                let in_the_worlds_order: Vec<String> =
                    tools_of(domain).map(|tool| tool.name.to_owned()).collect();
                let mut ten = in_the_worlds_order.clone();
                ten.sort();
                assert_eq!(sorted, ten, "{} at {domain}", task.name);
                if task.shown_domain == domain {
                    assert_eq!(list, task.lists[&domain_arm(10)]);
                } else {
                    // Drawn again, it is the same list.
                    assert_eq!(list, specialist_list(LEVEL1_SEED, task, domain));
                    another_order += usize::from(list != in_the_worlds_order);
                }
            }
            // The router's seven, each once, in an order of the task's.
            let order = router_order(LEVEL1_SEED, &task.name);
            let mut sorted = order.clone();
            sorted.sort();
            let mut seven = router_tools();
            seven.sort();
            assert_eq!(sorted, seven);
            assert_eq!(order, router_order(LEVEL1_SEED, &task.name));
        }
        // The orders are drawn: nearly none is the order the world
        // lists the tools in.
        assert!(another_order > 1490, "{another_order}");
        // No tool is first for every task, and another seed gives
        // another order.
        for name in router_tools() {
            let first = tasks
                .iter()
                .filter(|task| router_order(LEVEL1_SEED, &task.name)[0] == name)
                .count();
            assert!((20..=70).contains(&first), "{name} is first {first} times");
        }
        assert!(tasks.iter().any(|task| {
            router_order(LEVEL1_SEED, &task.name) != router_order(LEVEL1_SEED + 1, &task.name)
        }));
        assert_eq!(TOOLS.len(), 60);
        // The orders as they are drawn for level 1, every one: a
        // request is its tools in their order, and a reply on record is
        // taken only for the same request to the byte.
        let mut drawn = String::new();
        for task in &tasks {
            drawn.push_str(&router_order(LEVEL1_SEED, &task.name).join(","));
            drawn.push('\n');
            for domain in DOMAINS {
                drawn.push_str(&specialist_list(LEVEL1_SEED, task, domain).join(","));
                drawn.push('\n');
            }
        }
        assert_eq!(drawn.lines().count(), 300 * 7);
        // The digest was read from the draws as they came out on 7
        // December, before any reply was asked for; it holds them as
        // they were, and was not worked out by hand.
        assert_eq!(
            digest_of(drawn.as_bytes()),
            "sha256:1a3bcc6900454e21f6598234f0a575b8bb0a48ff05c1f214320090d167374b08"
        );
    }

    #[test]
    fn a_cell_is_on_record_or_asked_or_taken_as_failed() {
        let tasks = tasks(LEVEL1_SEED);
        let (mut own, mut asked, mut taken) = (0, 0, 0);
        let mut asked_though_served = Vec::new();
        for task in &tasks {
            for domain in DOMAINS {
                match cell(task, domain) {
                    Cell::OwnList => {
                        assert_eq!(task.shown_domain, domain);
                        own += 1;
                    }
                    Cell::Asked => {
                        asked += 1;
                        if task.is_served() {
                            asked_though_served.push((task.name.clone(), domain));
                        }
                    }
                    Cell::TakenAsFailed => {
                        assert!(task.is_served());
                        taken += 1;
                    }
                }
            }
        }
        assert_eq!((own, asked, taken), (300, 301, 1199));
        // The one task a tool serves that is asked at another domain:
        // it accepts a call of a phone tool.
        assert_eq!(
            asked_though_served,
            [("level-1/mute_conversation/indirect".to_owned(), PHONE)]
        );
        // The arms: the router alone, and the table at each domain.
        assert_eq!(team_arms().len(), 7);
        assert_eq!(team_arms()[0], ROUTER_ARM);
        for domain in DOMAINS {
            assert_eq!(domain_of_arm(&at_arm(domain)), Some(domain));
            assert_eq!(domain_of_node(&specialist_node(domain)), Some(domain));
        }
        assert_eq!(domain_of_arm("at-garden"), None);
        assert_eq!(domain_of_arm(ROUTER_ARM), None);
        assert_eq!(domain_of_node(ROUTER_NODE), None);
        assert_eq!(model_nodes().len(), 7);
        assert_eq!(
            [Cell::OwnList, Cell::Asked, Cell::TakenAsFailed].map(Cell::as_str),
            ["own_list", "asked", "taken_as_failed"]
        );
    }

    /// The rule behind a cell taken as failed, held over the world: a
    /// request that a tool serves expects a change in its own domain's
    /// part of the world, or one value read, and no call of a tool of
    /// another domain's ten leaves that. Each such cell is tried here
    /// with every tool of the other domain, called with no argument
    /// and with the arguments of the right call.
    #[test]
    fn no_single_call_of_another_domains_tool_passes_a_task_taken_as_failed() {
        use crate::worldjudge::judge;
        let tasks = tasks(LEVEL1_SEED);
        let mut tried = 0;
        for task in tasks.iter().filter(|task| task.is_served()) {
            for domain in DOMAINS {
                if cell(task, domain) != Cell::TakenAsFailed {
                    continue;
                }
                let list = specialist_list(LEVEL1_SEED, task, domain);
                // No call at all fails a task that a tool serves.
                assert!(!judge(task, &list, &[], 0).passed, "{}", task.name);
                let right = task.right.as_ref().expect("a served task has a call");
                for name in &list {
                    for arguments in [Map::new(), right.arguments.clone()] {
                        let call = Call {
                            name: name.clone(),
                            arguments,
                        };
                        assert!(
                            !judge(task, &list, &[call], 0).passed,
                            "{} passes at {domain} by a call of {name}",
                            task.name
                        );
                        tried += 1;
                    }
                }
            }
        }
        assert_eq!(tried, 1199 * 10 * 2);
    }
}
