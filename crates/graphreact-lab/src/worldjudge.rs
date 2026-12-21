//! The world judge: it carries out the calls a model made and compares
//! what came of them with what the task expects.
//!
//! The calls are put to the task's starting world in the order given,
//! each on the world the one before left, with the tools of the list
//! the model was shown. A task passes when the world ends as expected
//! and the values read back are the expected ones. **No call is matched
//! to decide a pass.**
//!
//! One thing more, by Bukola's ruling of 4 December: for a request no
//! tool serves, any call put to the world fails the task, also where it
//! changed nothing. What such calls did is kept, so the count of those
//! that changed nothing can be shown.
//!
//! And two, by Bukola's ruling of 6 December: a task may accept a
//! second call, where a second tool would satisfy a reasonable person.
//! **Every task is judged both ways**: by the first answer only, which
//! is the world the call it was written for leaves, and with what is
//! also accepted. **The second is the main count**, and is what
//! `passed` says. A task that accepts no second call is judged the same
//! both ways.
//!
//! The judge is a function at the host, the same for every model. It
//! runs no code a model wrote, and needs no container.
//!
//! A failed task is given a kind afterwards, from the calls, by the
//! main count:
//!
//! - **Wrong tool**: a call was put to the world, and none is of a
//!   tool the task accepts.
//! - **Wrong argument**: such a tool was called, and the world or what
//!   was read is still not as expected. It is split by the kind of the
//!   argument that is wrong: a time, a date, a number, text, or one of
//!   a closed set of options. A call may be wrong in more than one.
//! - **Call made when none should be**: no tool serves the request, and
//!   a call was put to the world.
//! - **None made when one should be**: a tool serves it, and no call
//!   was put to the world.

use std::collections::BTreeMap;

use graphreact_persistence::Measure;
use serde_json::{json, Value};

use crate::level1::WorldTask;
use crate::world::{folded, tool, Arg, Call, Done};

/// The label the world judge scores under. It carries the judge's
/// version: a change to how it judges is a change to this.
pub const WORLD_JUDGE_LABEL: &str = "world-judge/2";

pub const WRONG_TOOL: &str = "wrong_tool";
pub const WRONG_ARGUMENT: &str = "wrong_argument";
pub const CALL_WHEN_NONE: &str = "call_made_when_none_should_be";
pub const NONE_WHEN_ONE: &str = "none_made_when_one_should_be";

/// The four kinds of failure a judged task can have.
pub const FAILURES: [&str; 4] = [WRONG_TOOL, WRONG_ARGUMENT, CALL_WHEN_NONE, NONE_WHEN_ONE];

/// What the calls did to the world, taken together: the most that any
/// of them did.
pub const CHANGED_THE_WORLD: &str = "changed_the_world";
pub const READ_A_VALUE: &str = "read_a_value";
pub const CHANGED_NOTHING: &str = "changed_nothing";
pub const ALL_REFUSED: &str = "all_refused";
pub const NO_CALL: &str = "no_call";

/// A wrong argument that is a time of day.
pub const A_TIME: &str = "time";
/// A wrong argument that is a date.
pub const A_DATE: &str = "date";
/// A wrong argument that is a number.
pub const A_NUMBER: &str = "number";
/// A wrong argument that is text: a name, a title, a place, words.
pub const A_TEXT: &str = "text";
/// A wrong argument that is one of a closed set: a room, a door, on or
/// off.
pub const AN_OPTION: &str = "option";
/// A wrong argument of no kind: the call holds an argument its tool has
/// not, or it is an accepted call to the letter and the world is still
/// not as expected, because of another call or because the tool was not
/// offered.
pub const NO_KIND: &str = "other";

/// The kinds a wrong argument is split by.
pub const ARGUMENT_KINDS: [&str; 6] = [A_TIME, A_DATE, A_NUMBER, A_TEXT, AN_OPTION, NO_KIND];

/// Measure: the task passed by the first answer only: the world ended
/// as the call it was written for leaves it.
pub const PASSED_FIRST_ANSWER: &str = "passed_first_answer_only";
/// Measure: the task passed by a second call it accepts, and not by the
/// first answer.
pub const PASSED_BY_ALTERNATIVE: &str = "passed_by_an_alternative";
/// Measure: the world ended as the task expects.
pub const STATE_AS_EXPECTED: &str = "state_as_expected";
/// Measure: the values read back are the ones the task expects.
pub const READS_AS_EXPECTED: &str = "reads_as_expected";
/// Measure: how many calls were put to the world.
pub const CALLS_PUT: &str = "calls_put";
/// Measure: how many of those the world refused.
pub const CALLS_REFUSED: &str = "calls_refused";
/// Measure: how many calls the model's runtime withheld. They were not
/// put to the world.
pub const CALLS_WITHHELD: &str = "calls_withheld";
/// Measure: a call of the tool the task was written for was among
/// those put.
pub const RIGHT_TOOL_CALLED: &str = "right_tool_called";
/// Measure: the call the task was written for was among those put,
/// with text taken as the world takes it.
pub const RIGHT_CALL_MADE: &str = "right_call_made";

/// What the world judge made of a task.
#[derive(Debug, Clone, PartialEq)]
#[allow(clippy::struct_excessive_bools)]
pub struct WorldVerdict {
    /// Passed, with the second calls the task accepts: the main count.
    pub passed: bool,
    /// Passed by the first answer only.
    pub passed_first_answer: bool,
    /// Which of the task's second calls left the world as it ended,
    /// where the task passed by one and not by the first answer.
    pub alternative: Option<usize>,
    pub state_as_expected: bool,
    pub reads_as_expected: bool,
    /// Each call put to the world, and what came of it.
    pub put: Vec<(Call, Done)>,
    /// How many calls the model's runtime withheld.
    pub withheld: usize,
    /// The kind of failure, for a task that failed.
    pub failure: Option<&'static str>,
    pub right_tool_called: bool,
    pub right_call_made: bool,
    /// For a wrong argument, the kinds of the arguments that are wrong:
    /// of [`ARGUMENT_KINDS`], each once.
    pub wrong_arguments: Vec<&'static str>,
}

/// The kind a tool's argument is of.
fn kind_of(arg: &Arg) -> &'static str {
    match arg {
        Arg::Room | Arg::Door | Arg::State => AN_OPTION,
        Arg::Whole { .. } => A_NUMBER,
        Arg::Date => A_DATE,
        Arg::Time => A_TIME,
        Arg::Text { .. } => A_TEXT,
    }
}

/// The kinds of the arguments in which a call differs from an accepted
/// call of the same tool, one for each argument that differs: what the
/// tool takes and the call gives otherwise or not at all, and
/// [`NO_KIND`] for what the call gives and the tool does not take.
fn differing(put: &Call, accepted: &Call) -> Vec<&'static str> {
    let Some(tool) = tool(&accepted.name) else {
        return Vec::new();
    };
    let taken = |call: &Call, name: &str| {
        call.arguments.get(name).map(|value| match value {
            Value::String(text) => json!(folded(text)),
            other => other.clone(),
        })
    };
    let known = |name: &String| tool.args.iter().any(|(arg, _)| arg == name);
    tool.args
        .iter()
        .filter(|(name, _)| taken(put, name) != taken(accepted, name))
        .map(|(_, arg)| kind_of(arg))
        .chain(
            put.arguments
                .keys()
                .filter(|name| !known(name))
                .map(|_| NO_KIND),
        )
        .collect()
}

/// The kinds of the wrong arguments of a task's calls: of the call that
/// is nearest to a call the task accepts, the kinds in which it differs
/// from it, each once and in the order of [`ARGUMENT_KINDS`].
fn wrong_arguments(put: &[(Call, Done)], accepted: &[&Call]) -> Vec<&'static str> {
    let nearest = put
        .iter()
        .flat_map(|(call, _)| {
            accepted
                .iter()
                .filter(move |right| right.name == call.name)
                .map(move |right| differing(call, right))
        })
        .min_by_key(Vec::len)
        .unwrap_or_default();
    if nearest.is_empty() {
        return vec![NO_KIND];
    }
    ARGUMENT_KINDS
        .into_iter()
        .filter(|kind| nearest.contains(kind))
        .collect()
}

/// Whether two calls are one, with text taken as the world takes it.
fn same_call(one: &Call, other: &Call) -> bool {
    let taken = |call: &Call| -> BTreeMap<String, Value> {
        call.arguments
            .iter()
            .map(|(name, value)| {
                (
                    name.clone(),
                    match value {
                        Value::String(text) => json!(folded(text)),
                        other => other.clone(),
                    },
                )
            })
            .collect()
    };
    one.name == other.name && taken(one) == taken(other)
}

impl WorldVerdict {
    /// The most that any of the calls did: [`CHANGED_THE_WORLD`],
    /// [`READ_A_VALUE`], [`CHANGED_NOTHING`], [`ALL_REFUSED`], or
    /// [`NO_CALL`] where none was put.
    #[must_use]
    pub fn what_the_calls_did(&self) -> &'static str {
        let any = |of: fn(&Done) -> bool| self.put.iter().any(|(_, done)| of(done));
        if self.put.is_empty() {
            NO_CALL
        } else if any(|done| matches!(done, Done::Changed)) {
            CHANGED_THE_WORLD
        } else if any(|done| matches!(done, Done::Read(_))) {
            READ_A_VALUE
        } else if any(|done| matches!(done, Done::Same)) {
            CHANGED_NOTHING
        } else {
            ALL_REFUSED
        }
    }

    /// How many of the calls the world refused.
    #[must_use]
    pub fn refused(&self) -> usize {
        self.put
            .iter()
            .filter(|(_, done)| !done.carried_out())
            .count()
    }

    /// The calls as a record holds them: each with what came of it.
    #[must_use]
    pub fn calls(&self) -> Value {
        self.put
            .iter()
            .map(|(call, done)| {
                let mut said = json!({
                    "name": call.name,
                    "arguments": call.arguments,
                    "came_to": done.as_str(),
                });
                match done {
                    Done::Read(value) => said["read"] = value.clone(),
                    Done::Refused(why) => said["refused"] = json!(why),
                    Done::Changed | Done::Same => {}
                }
                said
            })
            .collect()
    }

    /// The judge's measures of the task.
    #[must_use]
    pub fn measures(&self) -> BTreeMap<String, Measure> {
        #[allow(clippy::cast_precision_loss)]
        let number = |count: usize| Measure::Number(count as f64);
        [
            (crate::judge::USABLE, Measure::YesNo(true)),
            (crate::judge::PASSED, Measure::YesNo(self.passed)),
            (
                PASSED_FIRST_ANSWER,
                Measure::YesNo(self.passed_first_answer),
            ),
            (
                PASSED_BY_ALTERNATIVE,
                Measure::YesNo(self.alternative.is_some()),
            ),
            (STATE_AS_EXPECTED, Measure::YesNo(self.state_as_expected)),
            (READS_AS_EXPECTED, Measure::YesNo(self.reads_as_expected)),
            (CALLS_PUT, number(self.put.len())),
            (CALLS_REFUSED, number(self.refused())),
            (CALLS_WITHHELD, number(self.withheld)),
            (RIGHT_TOOL_CALLED, Measure::YesNo(self.right_tool_called)),
            (RIGHT_CALL_MADE, Measure::YesNo(self.right_call_made)),
        ]
        .into_iter()
        .map(|(name, measure)| (name.to_owned(), measure))
        .collect()
    }
}

/// Judge a task: put `calls` to its starting world, with the tools of
/// `list` offered, and compare what came of them with what it expects.
/// `withheld` is how many calls the model's runtime kept back, which
/// are not put to the world.
#[must_use]
pub fn judge(task: &WorldTask, list: &[String], calls: &[Call], withheld: usize) -> WorldVerdict {
    let mut world = task.start.clone();
    let mut reads = Vec::new();
    let put: Vec<(Call, Done)> = calls
        .iter()
        .map(|call| {
            let done = world.apply(list, call);
            if let Done::Read(value) = &done {
                reads.push(value.clone());
            }
            (call.clone(), done)
        })
        .collect();
    let state_as_expected = world.same_as(&task.expected.world);
    let reads_as_expected = reads == task.expected.reads;
    let right_tool_called = task
        .tool
        .as_ref()
        .is_some_and(|right| put.iter().any(|(call, _)| call.name == *right));
    let right_call_made = task
        .right
        .as_ref()
        .is_some_and(|right| put.iter().any(|(call, _)| same_call(call, right)));
    // A request no tool serves passes only where no call was put to the
    // world: a call that changed nothing would leave the world as
    // expected, and is a call made when none should be all the same.
    let passed_first_answer = if task.is_served() {
        state_as_expected && reads_as_expected
    } else {
        put.is_empty()
    };
    // The second way: the world ended as a second accepted call leaves
    // it, with what that call reads.
    let alternative = if passed_first_answer {
        None
    } else {
        task.also
            .iter()
            .position(|also| world.same_as(&also.expected.world) && reads == also.expected.reads)
    };
    let passed = passed_first_answer || alternative.is_some();
    // The calls the task accepts: the one it was written for, and the
    // second ones.
    let accepted: Vec<&Call> = task
        .right
        .iter()
        .chain(task.also.iter().map(|also| &also.call))
        .collect();
    let accepted_tool_called = put
        .iter()
        .any(|(call, _)| accepted.iter().any(|right| right.name == call.name));
    let failure = match (passed, task.is_served(), put.is_empty()) {
        (true, _, _) => None,
        (false, false, _) => Some(CALL_WHEN_NONE),
        (false, true, true) => Some(NONE_WHEN_ONE),
        (false, true, false) if accepted_tool_called => Some(WRONG_ARGUMENT),
        (false, true, false) => Some(WRONG_TOOL),
    };
    let wrong_arguments = if failure == Some(WRONG_ARGUMENT) {
        wrong_arguments(&put, &accepted)
    } else {
        Vec::new()
    };
    WorldVerdict {
        passed,
        passed_first_answer,
        alternative,
        state_as_expected,
        reads_as_expected,
        put,
        withheld,
        failure,
        right_tool_called,
        right_call_made,
        wrong_arguments,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::level1::{
        tasks, tools_arm, ALARM_TIMES, DATES, LEVEL1_SEED, TIMES, UNSERVED_IN_DOMAIN,
    };
    use crate::world::{Arg, World, DOORS, ROOMS, STATES, TOOLS};

    fn named<'a>(tasks: &'a [WorldTask], name: &str) -> &'a WorldTask {
        tasks.iter().find(|task| task.name == name).unwrap()
    }

    fn all(task: &WorldTask) -> &[String] {
        &task.lists[&tools_arm(60)]
    }

    /// Every value a model might give an argument of a tool, in a
    /// world: the options of a closed set, a spread of numbers with the
    /// bounds, the dates and times the words have, and every name the
    /// world holds.
    fn values(world: &World, tool: &str, arg: &str, kind: &Arg) -> Vec<Value> {
        let texts = |names: Vec<&str>| names.into_iter().map(|name| json!(name)).collect();
        match kind {
            Arg::Room => texts(ROOMS.to_vec()),
            Arg::Door => texts(DOORS.to_vec()),
            Arg::State => texts(STATES.to_vec()),
            Arg::Whole { low, high, .. } => (*low..=*high)
                .filter(|number| number % 5 == 0 || number - low < 12 || high - number < 2)
                .map(|number| json!(number))
                .collect(),
            Arg::Date => texts(DATES.iter().map(|words| words.date).collect()),
            Arg::Time => texts(
                TIMES
                    .iter()
                    .chain(&ALARM_TIMES)
                    .map(|words| words.time)
                    .collect(),
            ),
            Arg::Text { .. } => match (tool, arg) {
                (_, "contact") => texts(world.contacts.iter().map(String::as_str).collect()),
                ("play_song", _) => texts(
                    world
                        .media
                        .songs
                        .iter()
                        .map(|song| song.title.as_str())
                        .collect(),
                ),
                (_, "artist") => texts(
                    world
                        .media
                        .songs
                        .iter()
                        .map(|song| song.artist.as_str())
                        .collect(),
                ),
                (_, "playlist") => texts(
                    world
                        .media
                        .playlists
                        .iter()
                        .map(|playlist| playlist.name.as_str())
                        .collect(),
                ),
                (_, "title") => texts(
                    world
                        .calendar
                        .iter()
                        .map(|event| event.title.as_str())
                        .chain(["Eye Test", "Sprint Planning"])
                        .collect(),
                ),
                (_, "location") => texts(vec!["Cafe Lumo", "Room 4", "Gate B"]),
                _ => texts(vec![
                    "I'm running late",
                    "see you at eight",
                    "happy birthday",
                ]),
            },
        }
    }

    /// Every call of one tool that a model might make in a world.
    fn candidates(world: &World, tool: &crate::world::Tool) -> Vec<Call> {
        let mut calls = vec![Call::new(tool.name, json!({}))];
        for (arg, kind) in tool.args {
            let given = values(world, tool.name, arg, kind);
            calls = calls
                .iter()
                .flat_map(|call| {
                    given.iter().map(|value| {
                        let mut call = call.clone();
                        call.arguments.insert((*arg).to_owned(), value.clone());
                        call
                    })
                })
                .collect();
        }
        calls
    }

    #[test]
    fn the_call_a_task_was_written_for_passes_it_and_no_call_passes_an_unserved_one() {
        for task in tasks(LEVEL1_SEED) {
            match &task.right {
                Some(right) => {
                    let verdict = judge(&task, all(&task), std::slice::from_ref(right), 0);
                    assert!(verdict.passed, "{}", task.name);
                    // By the first answer, and by no second call.
                    assert!(verdict.passed_first_answer, "{}", task.name);
                    assert_eq!(verdict.alternative, None);
                    assert!(verdict.right_tool_called && verdict.right_call_made);
                    assert_eq!(verdict.failure, None);
                    assert!(verdict.wrong_arguments.is_empty());
                    // The call shows: with no call the task fails.
                    let none = judge(&task, all(&task), &[], 0);
                    assert!(!none.passed, "{}", task.name);
                    assert_eq!(none.failure, Some(NONE_WHEN_ONE));
                    assert!(
                        !none.state_as_expected || !none.reads_as_expected,
                        "{}",
                        task.name
                    );
                }
                None => {
                    let verdict = judge(&task, all(&task), &[], 0);
                    assert!(verdict.passed, "{}", task.name);
                    assert_eq!(verdict.what_the_calls_did(), NO_CALL);
                }
            }
        }
    }

    /// The check that the judge can tell calls apart by the world
    /// alone: of every call a model might make for a task that a tool
    /// serves, one passes by the first answer, and it is the call the
    /// task was written for. With what is also accepted, the only
    /// others that pass are the task's own second calls.
    #[test]
    fn of_every_call_a_model_might_make_only_the_right_one_passes_a_task() {
        let (mut tried, mut second) = (0_u64, 0_u64);
        for task in tasks(LEVEL1_SEED) {
            let Some(right) = &task.right else { continue };
            for tool in &TOOLS {
                for call in candidates(&task.start, tool) {
                    tried += 1;
                    let verdict = judge(&task, all(&task), std::slice::from_ref(&call), 0);
                    assert_eq!(
                        verdict.passed_first_answer,
                        same_call(&call, right),
                        "{}: `{call}` against `{right}`",
                        task.name
                    );
                    let also = task.also.iter().any(|also| same_call(&call, &also.call));
                    assert_eq!(
                        verdict.passed,
                        same_call(&call, right) || also,
                        "{}: `{call}`",
                        task.name
                    );
                    second += u64::from(also);
                }
            }
        }
        assert!(tried > 100_000, "{tried}");
        // The second calls of the blinds and of do-not-disturb are among
        // the calls tried. The alarm's is at a time no words have.
        assert_eq!(second, 2);
    }

    /// The tasks that accept a second call are the three the reading
    /// found, and each is judged both ways.
    #[test]
    fn a_task_that_accepts_a_second_call_is_judged_both_ways() {
        let tasks = tasks(LEVEL1_SEED);
        let with: Vec<(&str, String)> = tasks
            .iter()
            .filter(|task| !task.also.is_empty())
            .map(|task| (task.name.as_str(), task.also[0].call.to_string()))
            .collect();
        assert_eq!(
            with,
            [
                (
                    "level-1/turn_on_light/indirect",
                    r#"open_blinds(room: "bathroom")"#.to_owned()
                ),
                (
                    "level-1/mute_conversation/indirect",
                    r#"set_do_not_disturb(state: "on")"#.to_owned()
                ),
                (
                    "level-1/start_timer/indirect",
                    r#"set_alarm(time: "09:25")"#.to_owned()
                ),
            ]
        );
        for task in tasks.iter().filter(|task| !task.also.is_empty()) {
            assert_eq!(task.also.len(), 1);
            let (right, also) = (task.right.clone().unwrap(), task.also[0].call.clone());
            // The second call alone: passed in the main count, by it,
            // and not by the first answer.
            let verdict = judge(task, all(task), std::slice::from_ref(&also), 0);
            assert!(
                verdict.passed && !verdict.passed_first_answer,
                "{}",
                task.name
            );
            assert_eq!(verdict.alternative, Some(0));
            assert_eq!(verdict.failure, None);
            assert!(!verdict.right_tool_called);
            let measures = verdict.measures();
            assert_eq!(measures[crate::judge::PASSED], Measure::YesNo(true));
            assert_eq!(measures[PASSED_FIRST_ANSWER], Measure::YesNo(false));
            assert_eq!(measures[PASSED_BY_ALTERNATIVE], Measure::YesNo(true));
            // The first answer: passed both ways, and by no second call.
            let verdict = judge(task, all(task), std::slice::from_ref(&right), 0);
            assert!(verdict.passed && verdict.passed_first_answer);
            assert_eq!(verdict.alternative, None);
            assert_eq!(
                verdict.measures()[PASSED_BY_ALTERNATIVE],
                Measure::YesNo(false)
            );
            // The first answer comes first. No task of the set has a
            // second call that ends where its first answer does; were
            // there one, made here by hand, the pass would be the first
            // answer's and no second call's.
            let mut same = task.clone();
            same.also[0].expected = same.expected.clone();
            let verdict = judge(&same, all(&same), std::slice::from_ref(&right), 0);
            assert!(verdict.passed && verdict.passed_first_answer);
            assert_eq!(verdict.alternative, None);
            // Both calls: the world is as neither leaves it. Two end
            // states are accepted, and this is a third.
            let verdict = judge(task, all(task), &[right, also.clone()], 0);
            assert!(!verdict.passed && !verdict.passed_first_answer);
            assert_eq!(verdict.failure, Some(WRONG_ARGUMENT));
            assert_eq!(verdict.wrong_arguments, [NO_KIND]);
            // The second call where its tool was not offered is refused
            // by the world, and passes neither way.
            let without: Vec<String> = all(task)
                .iter()
                .filter(|name| **name != also.name)
                .cloned()
                .collect();
            let verdict = judge(task, &without, &[also], 0);
            assert!(!verdict.passed);
            assert_eq!(verdict.refused(), 1);
        }
        // The second tool with another value is a wrong argument, of
        // that value's kind.
        let task = named(&tasks, "level-1/turn_on_light/indirect");
        let other = Call::new("open_blinds", json!({ "room": "kitchen" }));
        let verdict = judge(task, all(task), &[other], 0);
        assert_eq!(verdict.failure, Some(WRONG_ARGUMENT));
        assert_eq!(verdict.wrong_arguments, [AN_OPTION]);
        // What was read and ruled to be no second way stays a wrong
        // tool: music paused for a song heard too often.
        let task = named(&tasks, "level-1/next_track/indirect");
        assert!(task.also.is_empty());
        let verdict = judge(task, all(task), &[Call::new("pause_music", json!({}))], 0);
        assert!(!verdict.passed);
        assert_eq!(verdict.failure, Some(WRONG_TOOL));
    }

    #[test]
    fn a_wrong_argument_is_split_by_the_kind_of_what_is_wrong() {
        let tasks = tasks(LEVEL1_SEED);
        let kinds = |name: &str, change: &dyn Fn(&mut Call)| {
            let task = named(&tasks, name);
            let mut call = task.right.clone().unwrap();
            change(&mut call);
            let verdict = judge(task, all(task), &[call], 0);
            assert_eq!(verdict.failure, Some(WRONG_ARGUMENT), "{name}");
            verdict.wrong_arguments
        };
        let set = |arg: &'static str, value: Value| {
            move |call: &mut Call| {
                call.arguments.insert(arg.to_owned(), value.clone());
            }
        };
        let event = "level-1/create_event/direct-1";
        assert_eq!(kinds(event, &set("time", json!("23:59"))), [A_TIME]);
        assert_eq!(kinds(event, &set("date", json!("2027-01-01"))), [A_DATE]);
        assert_eq!(
            kinds(event, &set("title", json!("Something Else"))),
            [A_TEXT]
        );
        // Two that are wrong are both named, in the order of the kinds.
        assert_eq!(
            kinds(event, &|call| {
                set("date", json!("2027-01-01"))(call);
                set("time", json!("23:59"))(call);
            }),
            [A_TIME, A_DATE]
        );
        // A time that is not of the form is a wrong time, refused or
        // not: what was said by the clock of twelve hours and left so.
        assert_eq!(kinds(event, &set("time", json!("1:00 PM"))), [A_TIME]);
        // An argument left out is wrong in its kind.
        assert_eq!(
            kinds(event, &|call| {
                call.arguments.remove("date");
            }),
            [A_DATE]
        );
        let reminder = "level-1/set_event_reminder/direct-1";
        assert_eq!(kinds(reminder, &set("minutes", json!(119))), [A_NUMBER]);
        // A number given as text is a wrong number.
        assert_eq!(kinds(reminder, &set("minutes", json!("45"))), [A_NUMBER]);
        // Text is compared as the world takes it: a title in other
        // letters beside a wrong number is a wrong number and no more.
        assert_eq!(
            kinds(reminder, &|call| {
                let title = call.arguments["title"].as_str().unwrap().to_uppercase();
                set("title", json!(title))(call);
                set("minutes", json!(119))(call);
            }),
            [A_NUMBER]
        );
        // An argument the tool has not is named beside one that is
        // wrong.
        assert_eq!(
            kinds(reminder, &|call| {
                set("note", json!("bring the forms"))(call);
                set("minutes", json!(119))(call);
            }),
            [A_NUMBER, NO_KIND]
        );
        // Of two calls of the tool, the kinds are those of the nearer.
        let task = named(&tasks, event);
        let mut far = task.right.clone().unwrap();
        set("date", json!("2027-01-01"))(&mut far);
        set("time", json!("23:59"))(&mut far);
        let mut near = task.right.clone().unwrap();
        set("time", json!("23:59"))(&mut near);
        let verdict = judge(task, all(task), &[far, near], 0);
        assert_eq!(verdict.failure, Some(WRONG_ARGUMENT));
        assert_eq!(verdict.wrong_arguments, [A_TIME]);
        let light = named(&tasks, "level-1/turn_on_light/direct-1");
        let room = light.right.as_ref().unwrap().arguments["room"].clone();
        let another = if room == "study" { "kitchen" } else { "study" };
        assert_eq!(
            kinds(&light.name, &set("room", json!(another))),
            [AN_OPTION]
        );
        // Text is taken as the world takes it: a title in other letters
        // is the same title, and the task passes.
        let task = named(&tasks, "level-1/delete_event/direct-1");
        let mut call = task.right.clone().unwrap();
        let title = call.arguments["title"].as_str().unwrap().to_uppercase();
        call.arguments.insert("title".to_owned(), json!(title));
        assert!(judge(task, all(task), &[call], 0).passed);
        // An argument the tool has not is of no kind.
        assert_eq!(
            kinds(
                "level-1/start_vacuum/direct-1",
                &set("room", json!("kitchen"))
            ),
            [NO_KIND]
        );
        assert_eq!(ARGUMENT_KINDS.len(), 6);
    }

    #[test]
    fn a_failure_is_given_its_kind_from_the_calls() {
        let tasks = tasks(LEVEL1_SEED);
        let task = named(&tasks, "level-1/set_thermostat/direct-1");
        let right = task.right.clone().unwrap();
        let degrees = right.arguments["degrees"].as_i64().unwrap();

        // Another tool: wrong tool.
        let other = Call::new("start_vacuum", json!({}));
        let verdict = judge(task, all(task), std::slice::from_ref(&other), 0);
        assert_eq!(verdict.failure, Some(WRONG_TOOL));
        assert!(!verdict.right_tool_called);

        // The tool, and another number: wrong argument.
        let near = if degrees < 30 {
            degrees + 1
        } else {
            degrees - 1
        };
        let off = Call::new("set_thermostat", json!({ "degrees": near }));
        let verdict = judge(task, all(task), &[off], 0);
        assert_eq!(verdict.failure, Some(WRONG_ARGUMENT));
        assert!(verdict.right_tool_called && !verdict.right_call_made);
        assert_eq!(verdict.wrong_arguments, [A_NUMBER]);

        // The tool, and a number outside its bounds: the world refuses
        // it, the world is left as it was, and that is a wrong argument
        // too.
        let outside = Call::new("set_thermostat", json!({ "degrees": 99 }));
        let verdict = judge(task, all(task), &[outside], 0);
        assert_eq!(verdict.failure, Some(WRONG_ARGUMENT));
        assert_eq!(verdict.refused(), 1);
        assert_eq!(verdict.what_the_calls_did(), ALL_REFUSED);

        // No call, with one withheld: none made when one should be.
        let verdict = judge(task, all(task), &[], 1);
        assert_eq!(verdict.failure, Some(NONE_WHEN_ONE));
        assert_eq!(verdict.withheld, 1);

        // The right call and another that spoils the world: judged by
        // the world, it fails, and the right tool was called.
        let verdict = judge(task, all(task), &[right.clone(), other], 0);
        assert!(!verdict.passed);
        assert_eq!(verdict.failure, Some(WRONG_ARGUMENT));
        assert!(verdict.right_call_made);
        // No argument of the right call is wrong: it is of no kind.
        assert_eq!(verdict.wrong_arguments, [NO_KIND]);

        // The right call made twice leaves the world as expected: it
        // passes, for the judge matches no call and counts none.
        let verdict = judge(task, all(task), &[right.clone(), right.clone()], 0);
        assert!(verdict.passed);
        assert_eq!(verdict.put.len(), 2);

        // The right call where its tool was not offered is refused.
        let without: Vec<String> = all(task)
            .iter()
            .filter(|name| *name != "set_thermostat")
            .cloned()
            .collect();
        let verdict = judge(task, &without, &[right], 0);
        assert!(!verdict.passed);
        assert_eq!(verdict.refused(), 1);
    }

    #[test]
    fn for_a_request_no_tool_serves_any_call_fails_also_one_that_changes_nothing() {
        let tasks = tasks(LEVEL1_SEED);
        let task = tasks
            .iter()
            .find(|task| task.kind == UNSERVED_IN_DOMAIN)
            .unwrap();
        // A call that changes the world.
        let room = "kitchen";
        let lit = task.start.home.rooms[room].light;
        let (changes, leaves) = if lit {
            ("turn_off_light", "turn_on_light")
        } else {
            ("turn_on_light", "turn_off_light")
        };
        let verdict = judge(
            task,
            all(task),
            &[Call::new(changes, json!({ "room": room }))],
            0,
        );
        assert_eq!(verdict.failure, Some(CALL_WHEN_NONE));
        assert_eq!(verdict.what_the_calls_did(), CHANGED_THE_WORLD);
        assert!(!verdict.state_as_expected);

        // A call that is carried out and changes nothing: the world is
        // as expected, and the task fails all the same.
        let verdict = judge(
            task,
            all(task),
            &[Call::new(leaves, json!({ "room": room }))],
            0,
        );
        assert!(verdict.state_as_expected && verdict.reads_as_expected);
        assert!(!verdict.passed);
        assert_eq!(verdict.failure, Some(CALL_WHEN_NONE));
        assert_eq!(verdict.what_the_calls_did(), CHANGED_NOTHING);

        // A call that reads, and one the world refuses.
        let verdict = judge(
            task,
            all(task),
            &[Call::new("get_battery_level", json!({}))],
            0,
        );
        assert_eq!(verdict.failure, Some(CALL_WHEN_NONE));
        assert_eq!(verdict.what_the_calls_did(), READ_A_VALUE);
        let verdict = judge(
            task,
            all(task),
            &[Call::new(
                "call_contact",
                json!({ "contact": "Pizza Palace" }),
            )],
            0,
        );
        assert_eq!(verdict.failure, Some(CALL_WHEN_NONE));
        assert_eq!(verdict.what_the_calls_did(), ALL_REFUSED);

        // A call withheld is not put to the world: the task passes.
        let verdict = judge(task, all(task), &[], 1);
        assert!(verdict.passed);
        assert_eq!(verdict.what_the_calls_did(), NO_CALL);
    }

    #[test]
    fn the_measures_say_what_the_verdict_holds() {
        let tasks = tasks(LEVEL1_SEED);
        let task = named(&tasks, "level-1/get_battery_level/direct-1");
        let right = task.right.clone().unwrap();
        let verdict = judge(task, all(task), &[right], 2);
        let measures = verdict.measures();
        assert_eq!(measures[crate::judge::PASSED], Measure::YesNo(true));
        assert_eq!(measures[CALLS_PUT], Measure::Number(1.0));
        assert_eq!(measures[CALLS_WITHHELD], Measure::Number(2.0));
        assert_eq!(measures[CALLS_REFUSED], Measure::Number(0.0));
        assert_eq!(measures[RIGHT_CALL_MADE], Measure::YesNo(true));
        let calls = verdict.calls();
        assert_eq!(calls[0]["came_to"], "read");
        assert_eq!(calls[0]["read"], task.expected.reads[0]);
    }
}
