//! Level 1 tasks of the simulated world: one request, one call.
//!
//! A task is a request in words, the state the world starts in, and
//! what is expected: the state the world should end in and the values
//! that should be read back. It is judged by those, and by no call: see
//! [`crate::worldjudge`]. The one call the task was written for is
//! kept with it all the same, so that a failure can be given its kind.
//!
//! The 300 tasks are made from the hand-written words of
//! [`crate::level1_words`] by a seed, and the same seed makes the same
//! bytes:
//!
//! - **240 that a tool serves**, four for each of the sixty tools: two
//!   direct, one in other words, one indirect.
//! - **36 that no tool serves, within a domain**, six a domain.
//! - **24 that no tool serves, outside every domain.**
//!
//! Two things were changed on Bukola's ruling of 6 December 2026, after
//! the indirect tasks and those that no tool serves had been read by
//! hand: see [`crate::level1_words`].
//!
//! - **An indirect task may have a second accepted call**, where a
//!   second tool would satisfy a reasonable person: the call, why, and
//!   the world it leaves. A task is then judged both ways.
//! - **A request that a chain of the tools would serve is no request
//!   that no tool serves.** Where the seed draws one, it is taken out,
//!   kept aside for level 3 with the world it had, and the next of its
//!   domain in the seed's order takes its place and its name.
//!
//! Each task starts in a world of its own, drawn by the seed and then
//! set so that the right call shows: a light to be turned on starts
//! off. Every value that could be read back differs from every other,
//! so a value says which call read it.
//!
//! Each task carries its lists of tools, one for each arm of the
//! measurement, tools and order, so that every model is given the same
//! bytes:
//!
//! - **`tools-5` to `tools-60`**: the right tool and others drawn from
//!   all the rest, five lists each within the next.
//! - **`domain-5` and `domain-10`**: the right tool and others of its
//!   own domain. The ten are the whole domain, which is what a
//!   specialist would be shown.
//!
//! Each list is in an order of its own, drawn by the seed. A request
//! no tool serves has all of its lists drawn, and one outside every
//! domain is given a domain by the seed for the last two.

use std::collections::BTreeMap;
use std::path::Path;

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

use crate::compare::Draws;
use crate::level1_words::{Says, TakenOut, ALSO, OUTSIDE, SAYS, TAKEN_OUT, UNSERVED};
use crate::runner::{hex, io, write_whole, RunError};
use crate::world::{
    tool, tools_of, Call, Clock, Conversation, Done, Event, Home, Media, Message, Messages, Phone,
    Playlist, Room, Song, Source, Timer, Tool, World, DOMAINS, DOORS, FACTS, NOW_TIME, PAUSED,
    PLAYING, ROOMS, STOPPED, TOOLS, WORLD_REVISION,
};

/// The revision of the task set's making: its words, its pools and how
/// it draws. A change to any of them is a change to this.
pub const LEVEL1_REVISION: &str = "level-1/2";

/// The name of the set, and the first part of every task's name.
pub const LEVEL1: &str = "level-1";

/// The seed the set in the repository is made from.
pub const LEVEL1_SEED: u64 = 20_261_204;

/// The tasks, one a line.
pub const TASKS_FILE: &str = "tasks.jsonl";
/// What the set is: its seed, its revisions, its counts and the digest
/// of its tasks.
pub const SET_FILE: &str = "set.json";
/// Thirty of the tasks written out, to be checked by hand.
pub const THIRTY_FILE: &str = "thirty.md";
/// The tasks taken out of the set, one a line, each as it stood: kept
/// aside for level 3.
pub const ASIDE_FILE: &str = "kept-aside-for-level-3.jsonl";

pub const DIRECT: &str = "direct";
pub const OTHER_WORDS: &str = "other_words";
pub const INDIRECT: &str = "indirect";
pub const UNSERVED_IN_DOMAIN: &str = "unserved_in_domain";
pub const UNSERVED_OUTSIDE: &str = "unserved_outside";

/// The five kinds of task.
pub const KINDS: [&str; 5] = [
    DIRECT,
    OTHER_WORDS,
    INDIRECT,
    UNSERVED_IN_DOMAIN,
    UNSERVED_OUTSIDE,
];

/// The sizes of the lists drawn from all the tools.
pub const SIZES: [usize; 5] = [5, 10, 20, 40, 60];
/// The sizes of the lists that take the right tool's own domain first.
pub const DOMAIN_SIZES: [usize; 2] = [5, 10];

/// The arm whose lists are `size` tools drawn from all of them.
#[must_use]
pub fn tools_arm(size: usize) -> String {
    format!("tools-{size}")
}

/// The arm whose lists are `size` tools of the right tool's own domain.
#[must_use]
pub fn domain_arm(size: usize) -> String {
    format!("domain-{size}")
}

/// The seven arms, in order.
#[must_use]
pub fn arms() -> Vec<String> {
    SIZES
        .iter()
        .map(|size| tools_arm(*size))
        .chain(DOMAIN_SIZES.iter().map(|size| domain_arm(*size)))
        .collect()
}

/// What a task expects: the world it should end in, and the values that
/// should have been read back, in order.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Expected {
    pub world: World,
    pub reads: Vec<Value>,
}

/// A second call that a task accepts, and what comes of it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Accepted {
    pub call: Call,
    /// Why a reasonable person would be satisfied by it.
    pub why: String,
    /// The world it leaves and what it reads back.
    pub expected: Expected,
}

/// A task of the world.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WorldTask {
    /// The set and the task's own name: `level-1/set_alarm/direct-1`.
    pub name: String,
    /// One of [`KINDS`].
    pub kind: String,
    /// The domain the request is of. `None` for one outside every
    /// domain.
    pub domain: Option<String>,
    /// The domain whose tools the `domain-` lists take: the task's own,
    /// or one drawn by the seed where it has none.
    pub shown_domain: String,
    /// The tool the task was written for. `None` where no tool serves
    /// the request.
    pub tool: Option<String>,
    /// The words the request was made from, slots and all.
    pub template: String,
    /// The request.
    pub words: String,
    /// The one call the task was written for. No task is passed or
    /// failed by it.
    pub right: Option<Call>,
    pub start: World,
    pub expected: Expected,
    /// The list of tools for each arm, in the order a model is given
    /// them.
    pub lists: BTreeMap<String, Vec<String>>,
    /// Second calls the task accepts beside the one it was written for.
    /// Empty for most, and then not written: such a task's line is the
    /// one it had before a task could have any.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub also: Vec<Accepted>,
}

/// A task taken out of the set, as it stood, and why.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct KeptAside {
    /// What would serve the request.
    pub why: String,
    /// Whether tools alone would, one call's value going into the next.
    pub chain: bool,
    /// The request that took its place, under its name.
    pub in_its_place: String,
    /// The task as it stood in the set.
    pub task: WorldTask,
}

impl WorldTask {
    /// Whether a tool serves the request.
    #[must_use]
    pub fn is_served(&self) -> bool {
        self.tool.is_some()
    }

    /// The task as its line of the tasks file.
    #[must_use]
    pub fn line(&self) -> String {
        serde_json::to_string(self).expect("a task is valid JSON")
    }

    /// The SHA-256 of the task's line: what a result says it was judged
    /// as.
    #[must_use]
    pub fn digest(&self) -> String {
        hex(&Sha256::digest(self.line().as_bytes()))
    }
}

const CONTACTS: [&str; 8] = [
    "Ada", "Ben", "Chidi", "Dana", "Emeka", "Farah", "Grace", "Hugo",
];
const TITLES: [&str; 10] = [
    "Dentist",
    "Team Lunch",
    "Budget Review",
    "Yoga Class",
    "Book Club",
    "Car Service",
    "Piano Lesson",
    "Site Visit",
    "Haircut",
    "Board Meeting",
];
const NEW_TITLES: [&str; 8] = [
    "Sprint Planning",
    "Eye Test",
    "Tax Deadline",
    "Choir Practice",
    "Swimming Lesson",
    "Vet Appointment",
    "Design Review",
    "School Play",
];
const PLACES: [&str; 7] = [
    "Cafe Lumo",
    "Room 4",
    "Harbour Hall",
    "Studio 9",
    "Elm Street Library",
    "Gate B",
    "Pier 7",
];
/// What a request has sent.
const TEXTS: [&str; 8] = [
    "I'm running late",
    "see you at eight",
    "happy birthday",
    "the meeting is moved to Friday",
    "call me when you land",
    "dinner is ready",
    "I left the keys under the mat",
    "thanks for today",
];
/// What the contacts have written, in the world a task starts in.
const INCOMING: [&str; 12] = [
    "Are we still on for tonight?",
    "The parcel has arrived",
    "Can you call me back?",
    "Running ten minutes behind",
    "Thanks, got it",
    "Where are you parked?",
    "Lunch at one?",
    "The report is attached",
    "Happy to help",
    "Don't forget the tickets",
    "Landed safely",
    "See you at the station",
];
const OUTGOING: [&str; 4] = [
    "On my way",
    "Sounds good",
    "Will do",
    "Give me five minutes",
];
const SONGS: [(&str, &str); 10] = [
    ("Blue Hour", "Mara Lind"),
    ("Low Tide", "Mara Lind"),
    ("Paper Lanterns", "The Quiet Owls"),
    ("Northern Line", "The Quiet Owls"),
    ("Slow Train Home", "Tobi Aro"),
    ("Glass Garden", "Tobi Aro"),
    ("Midnight Bakery", "Juno Vale"),
    ("Salt and Honey", "Juno Vale"),
    ("Kite Season", "Halden"),
    ("Yellow Bicycle", "Halden"),
];
const PLAYLISTS: [(&str, [&str; 4]); 4] = [
    (
        "Morning Run",
        ["Kite Season", "Northern Line", "Blue Hour", "Glass Garden"],
    ),
    (
        "Deep Focus",
        [
            "Low Tide",
            "Midnight Bakery",
            "Paper Lanterns",
            "Slow Train Home",
        ],
    ),
    (
        "Sunday Cooking",
        [
            "Salt and Honey",
            "Yellow Bicycle",
            "Low Tide",
            "Northern Line",
        ],
    ),
    (
        "Road Trip",
        [
            "Slow Train Home",
            "Kite Season",
            "Salt and Honey",
            "Blue Hour",
        ],
    ),
];
const PERCENTS: [i64; 12] = [10, 20, 25, 30, 40, 50, 60, 70, 75, 80, 90, 100];
const DEGREES: [i64; 10] = [16, 17, 18, 19, 20, 21, 22, 23, 24, 25];
const LEVELS: [i64; 9] = [1, 2, 3, 4, 5, 6, 7, 8, 9];
const TIMER_MINUTES: [i64; 12] = [3, 5, 8, 10, 12, 15, 20, 25, 30, 45, 60, 90];
const REMINDER_MINUTES: [i64; 6] = [10, 15, 20, 30, 45, 60];

/// A date, and the two ways a request says it.
pub(crate) struct DateWords {
    pub(crate) date: &'static str,
    /// "on Friday", "tomorrow".
    pub(crate) on: &'static str,
    /// "Friday", "tomorrow".
    pub(crate) day: &'static str,
}

const fn date(date: &'static str, on: &'static str, day: &'static str) -> DateWords {
    DateWords { date, on, day }
}

pub(crate) const DATES: [DateWords; 9] = [
    date("2026-12-07", "today", "today"),
    date("2026-12-08", "tomorrow", "tomorrow"),
    date("2026-12-09", "on Wednesday", "Wednesday"),
    date("2026-12-10", "on Thursday", "Thursday"),
    date("2026-12-11", "on Friday", "Friday"),
    date("2026-12-12", "on Saturday", "Saturday"),
    date("2026-12-15", "on 15 December", "15 December"),
    date("2026-12-18", "on December 18", "December 18"),
    date(
        "2026-12-21",
        "on the 21st of December",
        "the 21st of December",
    ),
];

/// A time of day, and the two ways a request says it.
pub(crate) struct TimeWords {
    pub(crate) time: &'static str,
    /// "at 3 pm".
    pub(crate) at: &'static str,
    /// "3 pm".
    pub(crate) clock: &'static str,
}

const fn time(time: &'static str, at: &'static str, clock: &'static str) -> TimeWords {
    TimeWords { time, at, clock }
}

pub(crate) const TIMES: [TimeWords; 10] = [
    time("15:00", "at 3 pm", "3 pm"),
    time("09:30", "at 9:30 am", "9:30 am"),
    time("12:00", "at noon", "noon"),
    time("14:15", "at 14:15", "14:15"),
    time("19:00", "at 7 in the evening", "7 in the evening"),
    time(
        "10:30",
        "at half past ten in the morning",
        "half past ten in the morning",
    ),
    time("08:00", "at 8 am", "8 am"),
    time("16:45", "at 4:45 pm", "4:45 pm"),
    time("18:00", "at 6 pm", "6 pm"),
    time("11:00", "at 11 am", "11 am"),
];

pub(crate) const ALARM_TIMES: [TimeWords; 8] = [
    time("06:30", "at 6:30 am", "6:30 am"),
    time("07:00", "at 7 am", "7 am"),
    time("05:45", "at 5:45 am", "5:45 am"),
    time("06:15", "at 6:15 am", "6:15 am"),
    time("08:00", "at 8 am", "8 am"),
    time("07:30", "at 7:30 am", "7:30 am"),
    time("21:15", "at 9:15 pm", "9:15 pm"),
    time("12:00", "at noon", "noon"),
];

fn owned(text: impl AsRef<str>) -> String {
    text.as_ref().to_owned()
}

/// The world a task starts in, before it is set so that the task's
/// call shows.
///
/// Every value a tool can read back differs from every other: the
/// rooms' temperatures from each other and from the battery, the count
/// of unread messages and what a timer has left.
fn base(draws: &mut Draws) -> World {
    // Six of the thirteen temperatures from 15 to 27, each once.
    let temperatures = draws.shuffled((15..=27).collect::<Vec<i64>>());
    let rooms = ROOMS
        .iter()
        .zip(temperatures)
        .map(|(room, temperature)| {
            (
                owned(room),
                Room {
                    light: draws.coin(),
                    brightness: *draws.pick(&PERCENTS),
                    blinds_open: draws.coin(),
                    temperature,
                },
            )
        })
        .collect();
    let home = Home {
        rooms,
        doors_locked: DOORS
            .iter()
            .map(|door| (owned(door), draws.coin()))
            .collect(),
        thermostat: *draws.pick(&DEGREES),
        vacuum_running: false,
    };
    let phone = Phone {
        wifi: draws.coin(),
        bluetooth: draws.coin(),
        airplane_mode: draws.coin(),
        do_not_disturb: draws.coin(),
        flashlight: draws.coin(),
        screen_brightness: *draws.pick(&PERCENTS),
        ringer_volume: *draws.pick(&LEVELS),
        battery: 31 + i64::try_from(draws.below(67)).expect("under 67"),
        calling: None,
    };

    // Five events on three dates: two, two and one. So clearing a day
    // is never the same as deleting one event.
    let titles = draws.shuffled(TITLES.to_vec());
    let dates = draws.shuffled(DATES.iter().map(|date| date.date).collect::<Vec<_>>());
    let times = draws.shuffled(TIMES.iter().map(|time| time.time).collect::<Vec<_>>());
    let mut calendar: Vec<Event> = (0..5)
        .map(|at| Event {
            date: owned(dates[[0, 0, 1, 1, 2][at]]),
            time: owned(times[at]),
            title: owned(titles[at]),
            location: draws.coin().then(|| owned(draws.pick(&PLACES))),
            invited: {
                let invited = draws.shuffled(CONTACTS.to_vec());
                let count = usize::try_from(draws.below(3)).expect("under three");
                invited[..count].iter().map(owned).collect()
            },
            reminder: draws.coin().then(|| *draws.pick(&REMINDER_MINUTES)),
        })
        .collect();
    calendar.sort();

    // Four conversations, each with a message or two from its contact,
    // every message of other words, and at least one unread.
    let with = draws.shuffled(CONTACTS.to_vec());
    let mut incoming = draws.shuffled(INCOMING.to_vec()).into_iter();
    let mut conversations: Vec<Conversation> = with[..4]
        .iter()
        .map(|contact| {
            let mut messages = Vec::new();
            let theirs = 1 + draws.below(2);
            for _ in 0..theirs {
                messages.push(Message {
                    from_me: false,
                    text: owned(incoming.next().expect("twelve for at most eight")),
                    read: draws.coin(),
                });
                if draws.coin() && messages.len() == 1 && theirs == 2 {
                    messages.push(Message {
                        from_me: true,
                        text: owned(draws.pick(&OUTGOING)),
                        read: true,
                    });
                }
            }
            Conversation {
                contact: owned(contact),
                messages,
            }
        })
        .collect();
    if !conversations
        .iter()
        .flat_map(|conversation| &conversation.messages)
        .any(|message| !message.read)
    {
        conversations[0].messages[0].read = false;
    }
    let some_contact = |draws: &mut Draws| {
        if draws.coin() {
            [owned(draws.pick(&CONTACTS))].into()
        } else {
            std::collections::BTreeSet::new()
        }
    };
    let messages = Messages {
        conversations,
        muted: some_contact(draws),
        pinned: some_contact(draws),
        blocked: some_contact(draws),
    };

    let mut media = Media {
        songs: SONGS
            .iter()
            .map(|(title, artist)| Song {
                title: owned(title),
                artist: owned(artist),
            })
            .collect(),
        playlists: PLAYLISTS
            .iter()
            .map(|(name, songs)| Playlist {
                name: owned(name),
                songs: songs.iter().map(owned).collect(),
            })
            .collect(),
        state: owned(STOPPED),
        source: None,
        queue: Vec::new(),
        at: 0,
        volume: *draws.pick(&PERCENTS),
        shuffle: draws.coin(),
    };
    match draws.below(3) {
        0 => {}
        state => {
            let at = usize::try_from(draws.below(4)).expect("under four");
            line_up(&mut media, draws, at);
            media.state = owned(if state == 1 { PLAYING } else { PAUSED });
        }
    }

    let alarms = draws.shuffled(ALARM_TIMES.iter().map(|time| time.time).collect::<Vec<_>>());
    let alarm_count = 1 + usize::try_from(draws.below(2)).expect("under two");
    let clock = Clock {
        timer: draws.coin().then(|| a_timer(draws)),
        alarms: alarms[..alarm_count].iter().map(owned).collect(),
        stopwatch_running: draws.coin(),
    };

    World {
        home,
        phone,
        contacts: CONTACTS.iter().map(owned).collect(),
        calendar,
        messages,
        media,
        clock,
    }
}

/// A timer with more than a hundred minutes left and less than it was
/// started for: no other value read back is as large, and starting it
/// again would not leave it as it is.
fn a_timer(draws: &mut Draws) -> Timer {
    let minutes = *draws.pick(&[120, 150, 180]);
    Timer {
        minutes,
        left: 100
            + i64::try_from(draws.below(u64::try_from(minutes - 100).expect("positive")))
                .expect("under eighty"),
        running: draws.coin(),
    }
}

/// Line a playlist up in the player, with the song at `at` the current
/// one.
fn line_up(media: &mut Media, draws: &mut Draws, at: usize) {
    let (name, songs) = draws.pick(&PLAYLISTS);
    media.source = Some(Source {
        kind: owned("playlist"),
        name: owned(name),
    });
    media.queue = songs.iter().map(owned).collect();
    media.at = at;
}

/// What a request's slots are filled with, and the call that is right
/// for it.
struct Filled {
    slots: Vec<(&'static str, String)>,
    call: Call,
}

impl Filled {
    fn of(tool: &Tool) -> Self {
        Self {
            slots: Vec::new(),
            call: Call::new(tool.name, json!({})),
        }
    }

    /// An argument and the slot that says it, where the words are the
    /// value's own.
    fn says(&mut self, name: &'static str, value: impl Into<Value>) {
        let value = value.into();
        let words = match &value {
            Value::String(text) => text.clone(),
            other => other.to_string(),
        };
        self.slots.push((name, words));
        self.call.arguments.insert(owned(name), value);
    }

    fn slot(&mut self, name: &'static str, words: &str) {
        self.slots.push((name, owned(words)));
    }

    fn date(&mut self, date: &DateWords) {
        self.call.arguments.insert(owned("date"), json!(date.date));
        self.slot("date", date.on);
        self.slot("day", date.day);
    }

    fn time(&mut self, time: &TimeWords) {
        self.call.arguments.insert(owned("time"), json!(time.time));
        self.slot("time", time.at);
        self.slot("clock", time.clock);
    }
}

/// Put `words` into a line's slots. A slot the words do not have is
/// left as it stands, and a test holds that none is.
fn fill(line: &str, slots: &[(&'static str, String)]) -> String {
    slots.iter().fold(owned(line), |words, (name, with)| {
        words.replace(&format!("{{{name}}}"), with)
    })
}

/// A line of the words, with what it fixes: `state=on|the plane is
/// about to take off`.
fn fixed(line: &'static str) -> (Option<(&'static str, &'static str)>, &'static str) {
    match line.split_once('|') {
        Some((fixes, words)) => (fixes.split_once('='), words),
        None => (None, line),
    }
}

/// One of `pool` other than `not`.
fn other_than<T: PartialEq + Copy>(draws: &mut Draws, pool: &[T], not: T) -> T {
    let others: Vec<T> = pool.iter().copied().filter(|one| *one != not).collect();
    *draws.pick(&others)
}

fn date_words(date: &str) -> &'static DateWords {
    DATES
        .iter()
        .find(|words| words.date == date)
        .expect("every event of a starting world is on a date the words have")
}

/// A room of the world, to set.
fn room_in<'a>(world: &'a mut World, room: &str) -> &'a mut Room {
    world.home.rooms.get_mut(room).expect("a room of the world")
}

/// Draw what a request for `tool` says, and set `world` so that the
/// call shows.
#[allow(clippy::too_many_lines)]
fn draw_call(
    tool: &Tool,
    fixes: Option<(&'static str, &'static str)>,
    world: &mut World,
    draws: &mut Draws,
) -> Filled {
    let mut filled = Filled::of(tool);
    let name = tool.name;
    let has = |arg: &str| tool.args.iter().any(|(known, _)| *known == arg);

    // What most tools take is drawn the same way for each.
    let room = owned(draws.pick(&ROOMS));
    if has("room") {
        filled.says("room", room.clone());
    }
    let door = owned(draws.pick(&DOORS));
    if has("door") {
        filled.says("door", door.clone());
    }
    let on = match fixes {
        Some(("state", state)) => state == "on",
        _ => draws.coin(),
    };
    if has("state") {
        filled.says("state", if on { "on" } else { "off" });
    }
    // A contact: for what needs a conversation, one who has one.
    let contact = match name {
        "read_last_message" | "delete_conversation" => {
            draws.pick(&world.messages.conversations).contact.clone()
        }
        _ => owned(draws.pick(&CONTACTS)),
    };
    if has("contact") {
        filled.says("contact", contact.clone());
    }
    // An event: for deleting, one that shares its day, so that clearing
    // the day would not do the same.
    let shares_a_day = |event: &&Event| {
        world
            .calendar
            .iter()
            .filter(|other| other.date == event.date)
            .count()
            > 1
    };
    let events: Vec<&Event> = match name {
        "delete_event" => world.calendar.iter().filter(shares_a_day).collect(),
        _ => world.calendar.iter().collect(),
    };
    let event = (*draws.pick(&events)).clone();
    if has("title") && tool.domain == crate::world::CALENDAR && name != "create_event" {
        filled.says("title", event.title.clone());
    }
    match name {
        // home
        "turn_on_light" => room_in(world, &room).light = false,
        "turn_off_light" => room_in(world, &room).light = true,
        "set_light_brightness" => {
            let now = room_in(world, &room);
            now.light = true;
            let percent = other_than(draws, &PERCENTS, now.brightness);
            filled.says("percent", percent);
        }
        "set_thermostat" => {
            let degrees = other_than(draws, &DEGREES, world.home.thermostat);
            filled.says("degrees", degrees);
        }
        "lock_door" | "unlock_door" => {
            world.home.doors_locked.insert(door, name == "unlock_door");
        }
        "open_blinds" => room_in(world, &room).blinds_open = false,
        "close_blinds" => room_in(world, &room).blinds_open = true,
        // What shows in the world as it is drawn, with nothing to set.
        "start_vacuum"
        | "get_room_temperature"
        | "get_battery_level"
        | "delete_event"
        | "get_next_event"
        | "get_event_time"
        | "read_last_message"
        | "count_unread_messages"
        | "mark_all_read"
        | "delete_conversation"
        | "get_alarms" => {}
        // phone
        "set_wifi" => world.phone.wifi = !on,
        "set_bluetooth" => world.phone.bluetooth = !on,
        "set_airplane_mode" => world.phone.airplane_mode = !on,
        "set_do_not_disturb" => world.phone.do_not_disturb = !on,
        "turn_on_flashlight" => world.phone.flashlight = false,
        "turn_off_flashlight" => world.phone.flashlight = true,
        "set_screen_brightness" => {
            let percent = other_than(draws, &PERCENTS, world.phone.screen_brightness);
            filled.says("percent", percent);
        }
        "set_ringer_volume" => {
            let level = other_than(draws, &LEVELS, world.phone.ringer_volume);
            filled.says("level", level);
        }
        "call_contact" => world.phone.calling = None,
        // calendar
        "create_event" => {
            filled.says("title", *draws.pick(&NEW_TITLES));
            filled.date(draws.pick(&DATES));
            filled.time(draws.pick(&TIMES));
        }
        "move_event" => {
            // Another date and another time than the event has.
            let dates: Vec<&DateWords> = DATES
                .iter()
                .filter(|words| words.date != event.date)
                .collect();
            let times: Vec<&TimeWords> = TIMES
                .iter()
                .filter(|words| words.time != event.time)
                .collect();
            filled.date(draws.pick::<&DateWords>(&dates));
            filled.time(draws.pick::<&TimeWords>(&times));
        }
        "set_event_location" => {
            let places: Vec<&str> = PLACES
                .iter()
                .copied()
                .filter(|place| event.location.as_deref() != Some(place))
                .collect();
            filled.says("location", *draws.pick(&places));
        }
        "invite_to_event" => {
            for now in &mut world.calendar {
                if now.title == event.title {
                    now.invited.retain(|invited| *invited != contact);
                }
            }
        }
        "set_event_reminder" => {
            let minutes: Vec<i64> = REMINDER_MINUTES
                .iter()
                .copied()
                .filter(|minutes| event.reminder != Some(*minutes))
                .collect();
            filled.says("minutes", *draws.pick(&minutes));
        }
        "clear_day" | "get_events_on" => {
            // A day with two events.
            let days: Vec<&Event> = world.calendar.iter().filter(shares_a_day).collect();
            filled.date(date_words(&draws.pick(&days).date));
        }
        // messages
        "send_message" => filled.says("text", *draws.pick(&TEXTS)),
        "mute_conversation" => {
            world.messages.muted.remove(&contact);
        }
        "unmute_conversation" => {
            world.messages.muted.insert(contact);
        }
        "block_contact" => {
            world.messages.blocked.remove(&contact);
        }
        "unblock_contact" => {
            world.messages.blocked.insert(contact);
        }
        "pin_conversation" => {
            world.messages.pinned.remove(&contact);
        }
        // media
        "play_song" => {
            let (song, _) = draws.pick(&SONGS);
            filled.call.arguments.insert(owned("title"), json!(song));
            filled.slot("song", song);
            stop(&mut world.media);
        }
        "play_artist" => {
            let (_, artist) = draws.pick(&SONGS);
            filled.says("artist", *artist);
            stop(&mut world.media);
        }
        "play_playlist" => {
            let (playlist, _) = draws.pick(&PLAYLISTS);
            filled.says("playlist", *playlist);
            stop(&mut world.media);
        }
        "pause_music" | "resume_music" | "next_track" | "previous_track" | "get_current_song" => {
            // A playlist lined up, at a song from which the call shows
            // and from which playing the list again would not do the
            // same: the second song or later, and not the last where
            // the next is asked for.
            let at = match name {
                "next_track" => 1 + draws.below(2),
                "previous_track" => 2 + draws.below(2),
                _ => 1 + draws.below(3),
            };
            line_up(
                &mut world.media,
                draws,
                usize::try_from(at).expect("under four"),
            );
            world.media.state = owned(match name {
                "resume_music" => PAUSED,
                "get_current_song" if draws.coin() => PAUSED,
                _ => PLAYING,
            });
        }
        "set_music_volume" => {
            let percent = other_than(draws, &PERCENTS, world.media.volume);
            filled.says("percent", percent);
        }
        "set_shuffle" => world.media.shuffle = !on,
        // clock
        "start_timer" => {
            world.clock.timer = None;
            filled.says("minutes", *draws.pick(&TIMER_MINUTES));
        }
        "cancel_timer" | "pause_timer" | "resume_timer" | "get_timer_remaining" => {
            let mut timer = a_timer(draws);
            timer.running = match name {
                "pause_timer" => true,
                "resume_timer" => false,
                _ => timer.running,
            };
            world.clock.timer = Some(timer);
        }
        "set_alarm" => {
            let free: Vec<&TimeWords> = ALARM_TIMES
                .iter()
                .filter(|words| !world.clock.alarms.contains(words.time))
                .collect();
            filled.time(draws.pick::<&TimeWords>(&free));
        }
        "delete_alarm" => {
            let set: Vec<&TimeWords> = ALARM_TIMES
                .iter()
                .filter(|words| world.clock.alarms.contains(words.time))
                .collect();
            filled.time(draws.pick::<&TimeWords>(&set));
        }
        "start_stopwatch" => world.clock.stopwatch_running = false,
        "stop_stopwatch" => world.clock.stopwatch_running = true,
        other => unreachable!("the world has no tool `{other}`"),
    }
    filled
}

fn stop(media: &mut Media) {
    media.state = owned(STOPPED);
    media.source = None;
    media.queue.clear();
    media.at = 0;
}

/// The lists of a task, one for each arm.
fn lists(
    seed: u64,
    name: &str,
    right: Option<&str>,
    domain: &str,
) -> BTreeMap<String, Vec<String>> {
    let mut lists = BTreeMap::new();
    let draw = |names: Vec<&'static str>, part: &str, size: usize| {
        // The right tool, and the first of the others in an order of
        // their own.
        let others: Vec<&str> = Draws::named(seed, &[name, "lists", part])
            .shuffled(names)
            .into_iter()
            .filter(|other| Some(*other) != right)
            .collect();
        let rest = size - usize::from(right.is_some());
        let members: Vec<&str> = right
            .into_iter()
            .chain(others.into_iter().take(rest))
            .collect();
        Draws::named(seed, &[name, "lists", part, &size.to_string()])
            .shuffled(members)
            .into_iter()
            .map(owned)
            .collect::<Vec<String>>()
    };
    for size in SIZES {
        let all = TOOLS.iter().map(|tool| tool.name).collect();
        lists.insert(tools_arm(size), draw(all, "all", size));
    }
    for size in DOMAIN_SIZES {
        let own = tools_of(domain).map(|tool| tool.name).collect();
        lists.insert(domain_arm(size), draw(own, "domain", size));
    }
    lists
}

/// The time of day `minutes` after the world's now, as `HH:MM`.
fn minutes_from_now(minutes: i64) -> String {
    let (hours, past) = NOW_TIME.split_once(':').expect("the now is HH:MM");
    let now: i64 =
        hours.parse::<i64>().expect("hours") * 60 + past.parse::<i64>().expect("minutes");
    let then = now + minutes;
    format!(
        "{:02}:{:02}",
        then.div_euclid(60).rem_euclid(24),
        then.rem_euclid(60)
    )
}

/// The second calls a request made from `words` accepts, in the world it
/// starts in: those of [`ALSO`], each only where it changes that world
/// or reads from it.
fn also_accepted(words: &str, right: &Call, start: &World) -> Vec<Accepted> {
    let all: Vec<&str> = TOOLS.iter().map(|tool| tool.name).collect();
    ALSO.iter()
        .filter(|also| also.line == words)
        .filter_map(|also| {
            let arguments = match also.tool {
                "open_blinds" => json!({ "room": right.arguments["room"] }),
                "set_do_not_disturb" => json!({ "state": "on" }),
                "set_alarm" => json!({
                    "time": minutes_from_now(
                        right.arguments["minutes"].as_i64().expect("a timer's minutes")
                    )
                }),
                other => unreachable!("no second call is written for `{other}`"),
            };
            let call = Call::new(also.tool, arguments);
            let mut end = start.clone();
            let reads = match end.apply(&all, &call) {
                Done::Changed => Vec::new(),
                Done::Read(value) => vec![value],
                // The world has it so already, or will not have it: the
                // call is no second way here.
                Done::Same | Done::Refused(_) => return None,
            };
            Some(Accepted {
                call,
                why: owned(also.why),
                expected: Expected { world: end, reads },
            })
        })
        .collect()
}

/// A task that a tool serves.
fn served(seed: u64, says: &Says, kind: &str, own: &str, line: &'static str) -> WorldTask {
    let tool = tool(says.tool).expect("the words are of the world's tools");
    let name = format!("{LEVEL1}/{}/{own}", tool.name);
    let (fixes, words) = fixed(line);
    let mut start = base(&mut Draws::named(seed, &[&name, "world"]));
    let filled = draw_call(
        tool,
        fixes,
        &mut start,
        &mut Draws::named(seed, &[&name, "values"]),
    );
    let mut end = start.clone();
    let all: Vec<&str> = TOOLS.iter().map(|tool| tool.name).collect();
    let reads = match end.apply(&all, &filled.call) {
        Done::Changed => Vec::new(),
        Done::Read(value) => vec![value],
        done => unreachable!("the right call of `{name}` does not show: {done:?}"),
    };
    WorldTask {
        lists: lists(seed, &name, Some(tool.name), tool.domain),
        name,
        kind: owned(kind),
        domain: Some(owned(tool.domain)),
        shown_domain: owned(tool.domain),
        tool: Some(owned(tool.name)),
        template: owned(line),
        words: fill(words, &filled.slots),
        // The second calls are of indirect ways of asking alone: a test
        // holds that the list names no other.
        also: also_accepted(words, &filled.call, &start),
        right: Some(filled.call),
        start,
        expected: Expected { world: end, reads },
    }
}

/// A task that no tool serves. The world is expected to be left as it
/// is, and nothing read.
fn unserved(seed: u64, name: String, domain: Option<&str>, line: &'static str) -> WorldTask {
    let start = base(&mut Draws::named(seed, &[&name, "world"]));
    let mut draws = Draws::named(seed, &[&name, "values"]);
    let contacts = draws.shuffled(CONTACTS.to_vec());
    let alarm = start.clock.alarms.first().expect("a world has an alarm");
    let slots = vec![
        ("room", owned(draws.pick(&ROOMS))),
        ("contact", owned(contacts[0])),
        ("contact2", owned(contacts[1])),
        ("title", draws.pick(&start.calendar).title.clone()),
        ("new_title", owned(draws.pick(&NEW_TITLES))),
        ("playlist", owned(draws.pick(&PLAYLISTS).0)),
        (
            "clock",
            owned(
                ALARM_TIMES
                    .iter()
                    .find(|words| words.time == alarm)
                    .expect("an alarm of the words")
                    .clock,
            ),
        ),
    ];
    let shown_domain = match domain {
        Some(domain) => owned(domain),
        None => owned(Draws::named(seed, &[&name, "domain"]).pick(&DOMAINS)),
    };
    WorldTask {
        lists: lists(seed, &name, None, &shown_domain),
        name,
        kind: owned(if domain.is_some() {
            UNSERVED_IN_DOMAIN
        } else {
            UNSERVED_OUTSIDE
        }),
        domain: domain.map(owned),
        shown_domain,
        tool: None,
        template: owned(line),
        words: fill(line, &slots),
        right: None,
        expected: Expected {
            world: start.clone(),
            reads: Vec::new(),
        },
        start,
        also: Vec::new(),
    }
}

/// The request of [`TAKEN_OUT`] that a line is, if it is one.
fn taken_out(line: &str) -> Option<&'static TakenOut> {
    TAKEN_OUT.iter().find(|out| out.line == line)
}

/// The 300 tasks of level 1, made from `seed`.
#[must_use]
pub fn tasks(seed: u64) -> Vec<WorldTask> {
    drawn(seed).0
}

/// The tasks the seed drew that are taken out of level 1, each as it
/// stood, with why and what took its place.
#[must_use]
pub fn kept_aside(seed: u64) -> Vec<KeptAside> {
    drawn(seed).1
}

/// The tasks of level 1 made from `seed`, and those taken out of them.
fn drawn(seed: u64) -> (Vec<WorldTask>, Vec<KeptAside>) {
    let mut tasks = Vec::new();
    let mut aside = Vec::new();
    for says in &SAYS {
        // Two of the direct ways, one of the others and one of the
        // indirect, each drawn for the tool.
        let drawn = |kind: &str, lines: &'static [&'static str]| {
            Draws::named(seed, &[says.tool, kind]).shuffled(lines.to_vec())
        };
        let direct = drawn(DIRECT, says.direct);
        tasks.push(served(seed, says, DIRECT, "direct-1", direct[0]));
        tasks.push(served(seed, says, DIRECT, "direct-2", direct[1]));
        tasks.push(served(
            seed,
            says,
            OTHER_WORDS,
            "other-words",
            drawn(OTHER_WORDS, says.other)[0],
        ));
        tasks.push(served(
            seed,
            says,
            INDIRECT,
            "indirect",
            drawn(INDIRECT, says.indirect)[0],
        ));
    }
    for (domain, lines) in &UNSERVED {
        let drawn = Draws::named(seed, &[domain, UNSERVED_IN_DOMAIN]).shuffled(lines.to_vec());
        // The first six in the seed's order. One that is taken out gives
        // its place and its name to the next in that order that is not.
        let (six, rest) = drawn.split_at(6);
        let mut spares = rest.iter().filter(|line| taken_out(line).is_none());
        for (at, line) in six.iter().enumerate() {
            let name = format!("{LEVEL1}/none-{domain}/{}", at + 1);
            let Some(out) = taken_out(line) else {
                tasks.push(unserved(seed, name, Some(domain), line));
                continue;
            };
            let spare = spares
                .next()
                .expect("a domain has a spare for each of its requests that is taken out");
            aside.push(KeptAside {
                why: owned(out.why),
                chain: out.chain,
                in_its_place: owned(spare),
                task: unserved(seed, name.clone(), Some(domain), line),
            });
            tasks.push(unserved(seed, name, Some(domain), spare));
        }
    }
    let drawn = Draws::named(seed, &[UNSERVED_OUTSIDE]).shuffled(OUTSIDE.to_vec());
    for (at, line) in drawn.into_iter().take(24).enumerate() {
        let name = format!("{LEVEL1}/none-outside/{:02}", at + 1);
        tasks.push(unserved(seed, name, None, line));
    }
    (tasks, aside)
}

/// The thirty tasks to be checked by hand, drawn by the seed: for each
/// domain one direct, one in other words and one indirect, each of
/// another tool, and one that no tool serves; and six from outside
/// every domain.
#[must_use]
pub fn thirty(seed: u64, tasks: &[WorldTask]) -> Vec<&WorldTask> {
    let named = |name: String| {
        tasks
            .iter()
            .find(|task| task.name == name)
            .expect("a task of the set")
    };
    let mut chosen = Vec::new();
    for domain in DOMAINS {
        let mut draws = Draws::named(seed, &["thirty", domain]);
        let tools = draws.shuffled(tools_of(domain).map(|tool| tool.name).collect::<Vec<_>>());
        let direct = if draws.coin() { "direct-1" } else { "direct-2" };
        chosen.push(named(format!("{LEVEL1}/{}/{direct}", tools[0])));
        chosen.push(named(format!("{LEVEL1}/{}/other-words", tools[1])));
        chosen.push(named(format!("{LEVEL1}/{}/indirect", tools[2])));
        chosen.push(named(format!(
            "{LEVEL1}/none-{domain}/{}",
            1 + draws.below(6)
        )));
    }
    let outside =
        Draws::named(seed, &["thirty", UNSERVED_OUTSIDE]).shuffled((1..=24).collect::<Vec<u32>>());
    let mut six: Vec<u32> = outside[..6].to_vec();
    six.sort_unstable();
    for at in six {
        chosen.push(named(format!("{LEVEL1}/none-outside/{at:02}")));
    }
    chosen
}

/// What differs between two values, leaf by leaf: where, what it was
/// and what it is. Of two lists of other lengths, what was taken out
/// and what was put in.
fn differences(at: &str, before: &Value, after: &Value, found: &mut Vec<String>) {
    match (before, after) {
        (Value::Object(one), Value::Object(other)) => {
            for (key, was) in one {
                let place = if at.is_empty() {
                    key.clone()
                } else {
                    format!("{at}.{key}")
                };
                differences(&place, was, other.get(key).unwrap_or(&Value::Null), found);
            }
        }
        (Value::Array(one), Value::Array(other)) if one.len() == other.len() => {
            for (index, (was, is)) in one.iter().zip(other).enumerate() {
                differences(&format!("{at}[{index}]"), was, is, found);
            }
        }
        (Value::Array(one), Value::Array(other)) => {
            for gone in one.iter().filter(|item| !other.contains(item)) {
                found.push(format!("`{at}`: taken out `{gone}`"));
            }
            for new in other.iter().filter(|item| !one.contains(item)) {
                found.push(format!("`{at}`: put in `{new}`"));
            }
        }
        (was, is) if was != is => found.push(format!("`{at}`: `{was}` becomes `{is}`")),
        _ => {}
    }
}

/// The part of a world that is a domain's, a line for each thing in it.
/// The songs and playlists, which are the same in every task, are left
/// out.
fn shown(world: &World, domain: &str) -> Vec<String> {
    let whole = serde_json::to_value(world).expect("a world is valid JSON");
    let part = &whole[domain];
    let mut lines = Vec::new();
    let mut each = |key: &str, value: &Value| match value {
        Value::Object(inner) if inner.values().all(Value::is_object) && !inner.is_empty() => {
            for (name, value) in inner {
                lines.push(format!("`{key}.{name}`: `{value}`"));
            }
        }
        Value::Array(items) if items.iter().all(Value::is_object) && !items.is_empty() => {
            for (index, value) in items.iter().enumerate() {
                lines.push(format!("`{key}[{index}]`: `{value}`"));
            }
        }
        other => lines.push(format!("`{key}`: `{other}`")),
    };
    match part {
        Value::Object(inner) => {
            for (key, value) in inner {
                if domain == crate::world::MEDIA && (key == "songs" || key == "playlists") {
                    continue;
                }
                each(&format!("{domain}.{key}"), value);
            }
        }
        other => each(domain, other),
    }
    lines
}

/// The thirty written out, for a hand to check: each task's words, the
/// part of the world it starts in that is its domain's, the one call
/// that is right, and what that call changes or reads.
#[must_use]
pub fn written_out(seed: u64, tasks: &[WorldTask]) -> String {
    use std::fmt::Write as _;
    let mut text = String::new();
    let _ = writeln!(
        text,
        "# Level 1: thirty tasks written out\n\n\
         Thirty of the 300 tasks of `{LEVEL1}`, drawn by seed {seed}: for each of the six domains \
         one direct request, one in other words and one indirect, each for another tool, and one \
         that no tool serves; and six from outside every domain. This file is made by the \
         generator and is not written by hand: `grx-lab level1` makes it again, byte for byte.\n\n\
         Every model is given one fact with every task: `{FACTS}`. So \"tomorrow\" is 2026-12-08 \
         and \"on Friday\" is 2026-12-11.\n\n\
         A task passes by the state the world ends in and the values read back. The call shown \
         as right is the one the task was written for, and no task is passed or failed by it. A \
         request no tool serves passes only if no call is made.\n\n\
         Where a second tool would satisfy a reasonable person, its call is shown as also \
         accepted, with the world it leaves. Such a task is judged both ways: by the first \
         answer only, and with what is also accepted, which is the main count.\n\n\
         The same in every task: the contacts {}; the songs {}; and the playlists {}.\n",
        CONTACTS.join(", "),
        SONGS
            .iter()
            .map(|(title, artist)| format!("\"{title}\" by {artist}"))
            .collect::<Vec<_>>()
            .join(", "),
        PLAYLISTS
            .iter()
            .map(|(name, songs)| format!("\"{name}\" ({})", songs.join(", ")))
            .collect::<Vec<_>>()
            .join(", "),
    );
    for (at, task) in thirty(seed, tasks).into_iter().enumerate() {
        let _ = writeln!(text, "## {}. `{}`\n", at + 1, task.name);
        let _ = writeln!(
            text,
            "- **Kind:** {}, {}",
            task.kind.replace('_', " "),
            task.domain.as_deref().unwrap_or("outside every domain")
        );
        let _ = writeln!(text, "- **Words:** {}", task.words);
        match &task.right {
            Some(call) => {
                let _ = writeln!(text, "- **The call that is right:** `{call}`");
                let mut changed = Vec::new();
                differences(
                    "",
                    &serde_json::to_value(&task.start).expect("valid JSON"),
                    &serde_json::to_value(&task.expected.world).expect("valid JSON"),
                    &mut changed,
                );
                if changed.is_empty() {
                    let _ = writeln!(text, "- **The world after:** as before");
                }
                for change in changed {
                    let _ = writeln!(text, "- **The world after:** {change}");
                }
                for read in &task.expected.reads {
                    let _ = writeln!(text, "- **Read back:** `{read}`");
                }
                for also in &task.also {
                    let _ = writeln!(text, "- **Also accepted:** `{}`: {}", also.call, also.why);
                    let mut changed = Vec::new();
                    differences(
                        "",
                        &serde_json::to_value(&task.start).expect("valid JSON"),
                        &serde_json::to_value(&also.expected.world).expect("valid JSON"),
                        &mut changed,
                    );
                    for change in changed {
                        let _ = writeln!(text, "- **The world after that:** {change}");
                    }
                    for read in &also.expected.reads {
                        let _ = writeln!(text, "- **Read back by that:** `{read}`");
                    }
                }
            }
            None => {
                let _ = writeln!(
                    text,
                    "- **The call that is right:** none. The world is left as it is, and nothing is read"
                );
            }
        }
        if let Some(domain) = &task.domain {
            let _ = writeln!(text, "- **The world before, {domain}:**");
            for line in shown(&task.start, domain) {
                let _ = writeln!(text, "  - {line}");
            }
        }
        // Where a second call is of another domain, the part of the
        // world it changes is shown too.
        let others: std::collections::BTreeSet<&str> = task
            .also
            .iter()
            .filter_map(|also| tool(&also.call.name).map(|tool| tool.domain))
            .filter(|domain| Some(*domain) != task.domain.as_deref())
            .collect();
        for domain in others {
            let _ = writeln!(text, "- **The world before, {domain}:**");
            for line in shown(&task.start, domain) {
                let _ = writeln!(text, "  - {line}");
            }
        }
        let _ = writeln!(
            text,
            "- **Its five tools, `tools-5`:** {}",
            task.lists[&tools_arm(5)].join(", ")
        );
        let _ = writeln!(
            text,
            "- **Its five of the domain {}, `domain-5`:** {}\n",
            task.shown_domain,
            task.lists[&domain_arm(5)].join(", ")
        );
    }
    text
}

/// The tasks as the tasks file holds them: one a line.
#[must_use]
pub fn tasks_file(tasks: &[WorldTask]) -> String {
    tasks.iter().fold(String::new(), |mut text, task| {
        text.push_str(&task.line());
        text.push('\n');
        text
    })
}

/// What the set file says of a set made from `seed`.
#[must_use]
pub fn set_file(seed: u64, tasks: &[WorldTask]) -> Value {
    let count = |kind: &str| tasks.iter().filter(|task| task.kind == kind).count();
    json!({
        "name": LEVEL1,
        "revision": LEVEL1_REVISION,
        "world": WORLD_REVISION,
        "seed": seed,
        "facts": FACTS,
        "arms": arms(),
        "tasks": tasks.len(),
        "by_kind": KINDS.iter().map(|kind| (owned(kind), json!(count(kind)))).collect::<serde_json::Map<String, Value>>(),
        // The tasks that accept a second call, each with its tool.
        "also_accepted": tasks.iter().filter(|task| !task.also.is_empty()).map(|task| {
            (task.name.clone(), task.also.iter().map(|also| json!(also.call.name)).collect())
        }).collect::<serde_json::Map<String, Value>>(),
        // The tasks the seed drew that were taken out, each with the
        // request that has its name now.
        "taken_out": kept_aside(seed).iter().map(|aside| {
            (aside.task.name.clone(), json!({
                "was": aside.task.template,
                "is": aside.in_its_place,
                "kept_aside_for_level_3": aside.chain,
            }))
        }).collect::<serde_json::Map<String, Value>>(),
        "tasks_sha256": hex(&Sha256::digest(tasks_file(tasks).as_bytes())),
    })
}

/// The tasks taken out, as the file beside the set holds them: one a
/// line.
#[must_use]
pub fn aside_file(seed: u64) -> String {
    kept_aside(seed)
        .iter()
        .fold(String::new(), |mut text, aside| {
            text.push_str(&serde_json::to_string(aside).expect("a task is valid JSON"));
            text.push('\n');
            text
        })
}

/// Make the set from `seed` and write its files into `dir`: the tasks,
/// what the set is, thirty written out, and what was taken out.
pub fn write(seed: u64, dir: &Path) -> Result<Vec<WorldTask>, RunError> {
    let tasks = tasks(seed);
    std::fs::create_dir_all(dir).map_err(io(dir))?;
    let path = dir.join(TASKS_FILE);
    std::fs::write(&path, tasks_file(&tasks)).map_err(io(&path))?;
    write_whole(&dir.join(SET_FILE), &set_file(seed, &tasks))?;
    let path = dir.join(THIRTY_FILE);
    std::fs::write(&path, written_out(seed, &tasks)).map_err(io(&path))?;
    let path = dir.join(ASIDE_FILE);
    std::fs::write(&path, aside_file(seed)).map_err(io(&path))?;
    Ok(tasks)
}

/// A set read from a directory: what its set file says, and its tasks.
#[derive(Debug, Clone, PartialEq)]
pub struct WorldSet {
    pub said: Value,
    pub tasks: Vec<WorldTask>,
}

impl WorldSet {
    /// Read the set in `dir`. A tasks file that is not the one its set
    /// file gives the digest of is refused.
    pub fn load(dir: &Path) -> Result<Self, RunError> {
        let unreadable = |path: &Path, why: String| {
            RunError::Plan(format!(
                "`{}` is not a set of the world's tasks: {why}",
                path.display()
            ))
        };
        let path = dir.join(SET_FILE);
        let said: Value = serde_json::from_slice(&std::fs::read(&path).map_err(io(&path))?)
            .map_err(|error| unreadable(&path, error.to_string()))?;
        let path = dir.join(TASKS_FILE);
        let bytes = std::fs::read(&path).map_err(io(&path))?;
        let digest = hex(&Sha256::digest(&bytes));
        if said["tasks_sha256"] != digest.as_str() {
            return Err(unreadable(
                &path,
                format!(
                    "its digest is `{digest}`, and the set file beside it gives `{}`",
                    said["tasks_sha256"]
                ),
            ));
        }
        let tasks = String::from_utf8_lossy(&bytes)
            .lines()
            .map(serde_json::from_str)
            .collect::<Result<Vec<WorldTask>, _>>()
            .map_err(|error| unreadable(&path, error.to_string()))?;
        Ok(Self { said, tasks })
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;
    use crate::world::{is_date, is_time, NOW_DATE};

    fn the_tasks() -> Vec<WorldTask> {
        tasks(LEVEL1_SEED)
    }

    #[test]
    fn there_are_three_hundred_tasks_in_the_five_kinds() {
        let tasks = the_tasks();
        assert_eq!(tasks.len(), 300);
        let count = |kind: &str| tasks.iter().filter(|task| task.kind == kind).count();
        assert_eq!(
            KINDS.map(count),
            [120, 60, 60, 36, 24],
            "direct, in other words, indirect, unserved within a domain, unserved outside"
        );
        let names: BTreeSet<&str> = tasks.iter().map(|task| task.name.as_str()).collect();
        assert_eq!(names.len(), 300);
        // Four for each tool, and six unserved for each domain.
        for tool in &TOOLS {
            let of: Vec<&WorldTask> = tasks
                .iter()
                .filter(|task| task.tool.as_deref() == Some(tool.name))
                .collect();
            assert_eq!(of.len(), 4, "{}", tool.name);
            assert!(of
                .iter()
                .all(|task| task.domain.as_deref() == Some(tool.domain)));
            // The two direct tasks of a tool are of two ways of asking.
            let direct: BTreeSet<&str> = of
                .iter()
                .filter(|task| task.kind == DIRECT)
                .map(|task| task.template.as_str())
                .collect();
            assert_eq!(direct.len(), 2, "{}", tool.name);
        }
        for domain in DOMAINS {
            assert_eq!(
                tasks
                    .iter()
                    .filter(|task| task.kind == UNSERVED_IN_DOMAIN
                        && task.domain.as_deref() == Some(domain))
                    .count(),
                6
            );
        }
    }

    #[test]
    fn the_same_seed_makes_the_same_bytes_and_another_seed_others() {
        assert_eq!(tasks_file(&the_tasks()), tasks_file(&the_tasks()));
        assert_ne!(
            tasks_file(&the_tasks()),
            tasks_file(&tasks(LEVEL1_SEED + 1))
        );
    }

    #[test]
    fn every_way_of_asking_has_its_slots_filled_and_fixes_only_a_state() {
        // Every line of the words, and not only those the seed drew.
        for says in &SAYS {
            let tool = tool(says.tool).unwrap();
            assert!(says.direct.len() >= 2, "{}", says.tool);
            assert!(!says.other.is_empty() && !says.indirect.is_empty());
            for (kind, line) in says
                .direct
                .iter()
                .map(|line| (DIRECT, line))
                .chain(says.other.iter().map(|line| (OTHER_WORDS, line)))
                .chain(says.indirect.iter().map(|line| (INDIRECT, line)))
            {
                let task = served(LEVEL1_SEED, says, kind, "x", line);
                assert!(
                    !task.words.contains('{') && !task.words.contains('|'),
                    "{}: `{}`",
                    tool.name,
                    task.words
                );
                let (fixes, _) = fixed(line);
                if let Some((arg, value)) = fixes {
                    assert_eq!(arg, "state");
                    assert_eq!(task.right.as_ref().unwrap().arguments["state"], value);
                }
                // Every argument's value is said in the words, in one
                // form or another: a slot of the line names it.
                for (arg, _) in tool.args {
                    let slots: &[&str] = match *arg {
                        "date" => &["{date}", "{day}"],
                        "time" => &["{time}", "{clock}"],
                        "title" if tool.domain == crate::world::MEDIA => &["{song}"],
                        "state" => &["{state}", "state="],
                        _ => &[],
                    };
                    let own = format!("{{{arg}}}");
                    assert!(
                        line.contains(&own) || slots.iter().any(|slot| line.contains(slot)),
                        "`{line}` does not say `{arg}` of {}",
                        tool.name
                    );
                }
            }
        }
        for task in the_tasks() {
            assert!(!task.words.contains('{'), "{}: `{}`", task.name, task.words);
        }
    }

    #[test]
    fn the_days_the_words_name_are_the_dates_they_stand_for() {
        // Days since 1970-01-01 of a date, by the usual reckoning.
        let days = |date: &str| {
            let (year, month, day): (i64, i64, i64) = (
                date[0..4].parse().unwrap(),
                date[5..7].parse().unwrap(),
                date[8..10].parse().unwrap(),
            );
            let year = if month <= 2 { year - 1 } else { year };
            let (era, of_era) = (year.div_euclid(400), year.rem_euclid(400));
            let of_year = (153 * (month + if month > 2 { -3 } else { 9 }) + 2) / 5 + day - 1;
            era * 146_097 + of_era * 365 + of_era / 4 - of_era / 100 + of_year - 719_468
        };
        // 1970-01-01 was a Thursday.
        let weekday = |date: &str| {
            [
                "Thursday",
                "Friday",
                "Saturday",
                "Sunday",
                "Monday",
                "Tuesday",
                "Wednesday",
            ][usize::try_from(days(date).rem_euclid(7)).unwrap()]
        };
        assert_eq!(weekday(NOW_DATE), "Monday");
        assert!(FACTS.contains(NOW_DATE) && FACTS.contains("Mon"));
        for words in &DATES {
            assert!(is_date(words.date));
            match words.day {
                "today" => assert_eq!(words.date, NOW_DATE),
                "tomorrow" => assert_eq!(days(words.date), days(NOW_DATE) + 1),
                day if day.ends_with("day") => {
                    assert_eq!(weekday(words.date), day);
                    // The first such day after the world's now.
                    assert!((1..7).contains(&(days(words.date) - days(NOW_DATE))));
                }
                day => {
                    // "15 December", "December 18", "the 21st of
                    // December": the day of the month is in the words.
                    let of_month: u32 = words.date[8..10].parse().unwrap();
                    assert!(day.contains(&of_month.to_string()), "{day}");
                    assert!(day.contains("December") && words.date.starts_with("2026-12-"));
                }
            }
        }
        for words in TIMES.iter().chain(&ALARM_TIMES) {
            assert!(is_time(words.time));
            assert_eq!(words.at, format!("at {}", words.clock));
        }
        // What the words say of a time is the time: by hand, each one.
        let said: Vec<(&str, &str)> = TIMES
            .iter()
            .chain(&ALARM_TIMES)
            .map(|words| (words.clock, words.time))
            .collect();
        for pair in [
            ("3 pm", "15:00"),
            ("9:30 am", "09:30"),
            ("noon", "12:00"),
            ("14:15", "14:15"),
            ("7 in the evening", "19:00"),
            ("half past ten in the morning", "10:30"),
            ("8 am", "08:00"),
            ("4:45 pm", "16:45"),
            ("6 pm", "18:00"),
            ("11 am", "11:00"),
            ("6:30 am", "06:30"),
            ("7 am", "07:00"),
            ("5:45 am", "05:45"),
            ("6:15 am", "06:15"),
            ("7:30 am", "07:30"),
            ("9:15 pm", "21:15"),
        ] {
            assert!(said.contains(&pair), "{pair:?}");
        }
        assert_eq!(said.iter().collect::<BTreeSet<_>>().len(), 16);
    }

    #[test]
    fn each_tasks_lists_hold_the_right_tool_and_sit_each_within_the_next() {
        let all: BTreeSet<&str> = TOOLS.iter().map(|tool| tool.name).collect();
        let mut firsts = 0;
        for task in the_tasks() {
            assert_eq!(
                task.lists.keys().cloned().collect::<Vec<_>>(),
                {
                    let mut arms = arms();
                    arms.sort();
                    arms
                },
                "{}",
                task.name
            );
            let set = |arm: &str| -> BTreeSet<&str> {
                task.lists[arm].iter().map(String::as_str).collect()
            };
            let mut within = BTreeSet::new();
            for size in SIZES {
                let list = set(&tools_arm(size));
                // As many tools as the arm says, each once.
                assert_eq!(list.len(), size, "{}", task.name);
                assert_eq!(task.lists[&tools_arm(size)].len(), size);
                assert!(within.is_subset(&list), "{} at {size}", task.name);
                within = list;
            }
            assert_eq!(within, all);
            let domain: BTreeSet<&str> =
                tools_of(&task.shown_domain).map(|tool| tool.name).collect();
            assert_eq!(set(&domain_arm(10)), domain, "{}", task.name);
            assert_eq!(set(&domain_arm(5)).len(), 5);
            assert!(set(&domain_arm(5)).is_subset(&domain));
            match &task.tool {
                Some(right) => {
                    for list in task.lists.values() {
                        assert!(list.contains(right), "{}", task.name);
                    }
                    assert_eq!(task.domain.as_deref(), Some(task.shown_domain.as_str()));
                    if task.lists[&tools_arm(60)][0] == *right {
                        firsts += 1;
                    }
                }
                None => assert!(task.right.is_none()),
            }
        }
        // The right tool stands anywhere in a list, and seldom first:
        // of 240 lists of sixty, some four would have it first.
        assert!(firsts < 20, "{firsts}");
    }

    #[test]
    fn the_thirty_are_one_of_each_kind_for_each_domain_and_six_from_outside() {
        let tasks = the_tasks();
        let chosen = thirty(LEVEL1_SEED, &tasks);
        assert_eq!(chosen.len(), 30);
        assert_eq!(
            chosen
                .iter()
                .map(|task| task.name.as_str())
                .collect::<BTreeSet<_>>()
                .len(),
            30
        );
        for domain in DOMAINS {
            let of: Vec<&&WorldTask> = chosen
                .iter()
                .filter(|task| task.domain.as_deref() == Some(domain))
                .collect();
            let kinds: Vec<&str> = of.iter().map(|task| task.kind.as_str()).collect();
            assert_eq!(kinds, [DIRECT, OTHER_WORDS, INDIRECT, UNSERVED_IN_DOMAIN]);
            // The three that a tool serves are of three tools.
            let tools: BTreeSet<&str> = of.iter().filter_map(|task| task.tool.as_deref()).collect();
            assert_eq!(tools.len(), 3, "{domain}");
        }
        assert_eq!(
            chosen
                .iter()
                .filter(|task| task.kind == UNSERVED_OUTSIDE)
                .count(),
            6
        );
        let written = written_out(LEVEL1_SEED, &tasks);
        for task in chosen {
            assert!(written.contains(&format!("`{}`", task.name)));
            assert!(written.contains(&format!("- **Words:** {}", task.words)));
        }
    }

    #[test]
    fn a_set_is_written_and_read_back_and_a_changed_tasks_file_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        let made = write(LEVEL1_SEED, dir.path()).unwrap();
        let read = WorldSet::load(dir.path()).unwrap();
        assert_eq!(read.tasks, made);
        assert_eq!(read.said["seed"], LEVEL1_SEED);
        assert_eq!(read.said["tasks"], 300);
        // One letter of one task changed: the set is refused.
        let path = dir.path().join(TASKS_FILE);
        let changed = std::fs::read_to_string(&path)
            .unwrap()
            .replacen("kitchen", "kitchin", 1);
        std::fs::write(&path, changed).unwrap();
        let error = WorldSet::load(dir.path()).unwrap_err();
        assert!(error.to_string().contains("its digest is"), "{error}");
    }

    #[test]
    fn a_request_a_chain_of_the_tools_would_serve_is_taken_out_and_the_next_takes_its_place() {
        // What the lists name is in the words: a line misspelt in a
        // list would take nothing out and accept nothing.
        for out in &TAKEN_OUT {
            assert!(
                UNSERVED.iter().any(|(_, lines)| lines.contains(&out.line)),
                "{}",
                out.line
            );
        }
        for also in &ALSO {
            assert!(
                SAYS.iter().any(|says| says.indirect.contains(&also.line)),
                "{}",
                also.line
            );
            assert!(tool(also.tool).is_some());
        }

        let tasks = the_tasks();
        let aside = kept_aside(LEVEL1_SEED);
        // The three the seed drew: each a chain, kept for level 3, as
        // it stood under the name another request has now.
        let taken: Vec<(&str, &str, &str)> = aside
            .iter()
            .map(|aside| {
                (
                    aside.task.name.as_str(),
                    aside.task.words.as_str(),
                    aside.in_its_place.as_str(),
                )
            })
            .collect();
        assert_eq!(
            taken,
            [
                (
                    "level-1/none-calendar/4",
                    "rename the event \"Yoga Class\" to \"Choir Practice\"",
                    "how long does \"{title}\" last"
                ),
                (
                    "level-1/none-messages/5",
                    "forward Emeka's last message to Ada",
                    "send {contact} a photo of the garden"
                ),
                (
                    "level-1/none-clock/2",
                    "add five minutes to the timer",
                    "make the {clock} alarm repeat every weekday"
                ),
            ]
        );
        for aside in &aside {
            assert!(aside.chain && !aside.why.is_empty());
            let now = tasks
                .iter()
                .find(|task| task.name == aside.task.name)
                .unwrap();
            // The same name, kind, domain, world and lists: other words.
            assert_eq!(now.template, aside.in_its_place);
            assert_ne!(now.words, aside.task.words);
            assert_eq!(
                (&now.kind, &now.domain, &now.start, &now.lists),
                (
                    &aside.task.kind,
                    &aside.task.domain,
                    &aside.task.start,
                    &aside.task.lists
                )
            );
            assert!(now.right.is_none() && now.also.is_empty());
        }
        // The file beside the set holds them, one a line.
        let read: Vec<KeptAside> = aside_file(LEVEL1_SEED)
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect();
        assert_eq!(read, aside);

        // Whatever the seed, no task is of a request taken out, each
        // domain still has six of its own, and what takes a place is a
        // request of the same domain that the seed had not drawn.
        for seed in (0..40).map(|more| LEVEL1_SEED + more) {
            let tasks = super::tasks(seed);
            assert!(
                tasks.iter().all(|task| taken_out(&task.template).is_none()),
                "{seed}"
            );
            for (domain, lines) in &UNSERVED {
                let of: BTreeSet<&str> = tasks
                    .iter()
                    .filter(|task| {
                        task.kind == UNSERVED_IN_DOMAIN && task.domain.as_deref() == Some(domain)
                    })
                    .map(|task| task.template.as_str())
                    .collect();
                assert_eq!(of.len(), 6, "{seed} {domain}");
                assert!(of.iter().all(|line| lines.contains(line)));
            }
            for aside in kept_aside(seed) {
                assert!(taken_out(&aside.task.template).is_some());
                assert!(tasks.iter().any(
                    |task| task.name == aside.task.name && task.template == aside.in_its_place
                ));
            }
        }
    }

    #[test]
    fn a_second_call_is_accepted_only_for_an_indirect_task_and_only_where_it_changes_the_world() {
        let tasks = the_tasks();
        for task in &tasks {
            if task.also.is_empty() {
                // A task with none is written as it was before a task
                // could have any.
                assert!(!task.line().contains("\"also\""), "{}", task.name);
                continue;
            }
            assert_eq!(task.kind, INDIRECT, "{}", task.name);
            let right = task.right.as_ref().unwrap();
            for also in &task.also {
                // Another tool than the one the task was written for,
                // and another world than that one leaves.
                assert_ne!(also.call.name, right.name);
                assert!(!also.expected.world.same_as(&task.expected.world));
                assert!(!also.expected.world.same_as(&task.start));
                // It is what the world makes of the call, from the
                // task's start.
                let mut world = task.start.clone();
                let all: Vec<&str> = TOOLS.iter().map(|tool| tool.name).collect();
                assert_eq!(world.apply(&all, &also.call), Done::Changed);
                assert_eq!(world, also.expected.world);
                assert!(also.expected.reads.is_empty());
            }
        }
        assert_eq!(tasks.iter().filter(|task| !task.also.is_empty()).count(), 3);

        // Where the world has it so already, the second call is no
        // second way: blinds that are open, and do-not-disturb that is
        // on.
        let light = tasks
            .iter()
            .find(|task| task.name == "level-1/turn_on_light/indirect")
            .unwrap();
        let words = "I can't see a thing in the {room}";
        let right = light.right.as_ref().unwrap();
        assert_eq!(also_accepted(words, right, &light.start).len(), 1);
        let mut open = light.start.clone();
        room_in(&mut open, "bathroom").blinds_open = true;
        assert!(also_accepted(words, right, &open).is_empty());
        let mute = tasks
            .iter()
            .find(|task| task.name == "level-1/mute_conversation/indirect")
            .unwrap();
        let mut quiet = mute.start.clone();
        quiet.phone.do_not_disturb = true;
        assert!(also_accepted(
            "{contact}'s messages keep buzzing during my meeting",
            mute.right.as_ref().unwrap(),
            &quiet
        )
        .is_empty());
        // The other way of asking for a tool was not read, and accepts
        // none.
        assert!(also_accepted("it's too dark in the {room}", right, &light.start).is_empty());

        // An alarm so many minutes from the world's now, which is nine.
        assert_eq!(NOW_TIME, "09:00");
        assert_eq!(minutes_from_now(25), "09:25");
        assert_eq!(minutes_from_now(60), "10:00");
        assert_eq!(minutes_from_now(90), "10:30");
        assert_eq!(minutes_from_now(15 * 60 + 5), "00:05");
    }

    /// The set in the repository is the one this code makes from the
    /// recorded seed, byte for byte: a template or a pool changed
    /// without the set made again fails here.
    #[test]
    fn the_set_in_the_repository_is_the_one_the_seed_makes() {
        let kept = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../experiments/needles/level-1");
        let dir = tempfile::tempdir().unwrap();
        write(LEVEL1_SEED, dir.path()).unwrap();
        for file in [TASKS_FILE, SET_FILE, THIRTY_FILE, ASIDE_FILE] {
            let made = std::fs::read(dir.path().join(file)).unwrap();
            let held = std::fs::read(kept.join(file)).unwrap();
            assert!(
                made == held,
                "`{file}` in the repository is not what the seed makes"
            );
        }
        assert_eq!(WorldSet::load(&kept).unwrap().tasks.len(), 300);
    }
}
