//! The simulated world: sixty tools in six domains over plain data.
//!
//! The world is one value, [`World`], made of maps, lists, numbers and
//! text. A tool is a function of the lab over that value, run at the
//! host: it changes the world or reads something of it. No code a model
//! wrote is run, so nothing here needs a container.
//!
//! A model is shown tools as schemas and answers with calls. A call is
//! put to the world with [`World::apply`], which says what came of it:
//!
//! - **It changed the world**, or it was carried out and changed
//!   nothing, as turning on a light that is on does.
//! - **It read a value**, which is given back.
//! - **The world refused it**, and nothing changed: the tool is not
//!   among those offered, an argument is missing or outside its schema,
//!   or it names a contact, an event, a song or an alarm that is not
//!   there.
//!
//! A name is taken whatever the case of its letters and with the spaces
//! at its ends removed, and nothing looser. Two worlds are the same,
//! [`World::same_as`], when they hold the same things with text taken
//! that way.
//!
//! The world has one "now", [`NOW`], the same for every task, so that
//! "tomorrow" has an answer. No time passes in it.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};

/// The revision of the world: its tools, what each does, and how text
/// is taken. A change to any of them is a change to this.
pub const WORLD_REVISION: &str = "world/1";

/// The world's one "now": a Monday morning.
pub const NOW_DATE: &str = "2026-12-07";
pub const NOW_TIME: &str = "09:00";

/// The fact every model is given with a task of the world, in the form
/// Needle's own guide gives for one.
pub const FACTS: &str = "date: 2026-12-07 Mon 09:00";

pub const HOME: &str = "home";
pub const PHONE: &str = "phone";
pub const CALENDAR: &str = "calendar";
pub const MESSAGES: &str = "messages";
pub const MEDIA: &str = "media";
pub const CLOCK: &str = "clock";

/// The six domains, in the order the tools are listed in.
pub const DOMAINS: [&str; 6] = [HOME, PHONE, CALENDAR, MESSAGES, MEDIA, CLOCK];

pub const ROOMS: [&str; 6] = [
    "kitchen",
    "living room",
    "bedroom",
    "bathroom",
    "study",
    "hallway",
];
pub const DOORS: [&str; 3] = ["front", "back", "garage"];
pub const STATES: [&str; 2] = ["on", "off"];

/// What an argument of a tool is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Arg {
    /// One of [`ROOMS`].
    Room,
    /// One of [`DOORS`].
    Door,
    /// `on` or `off`.
    State,
    /// A whole number within bounds, both ends included.
    Whole {
        low: i64,
        high: i64,
        says: &'static str,
    },
    /// A date, `YYYY-MM-DD`.
    Date,
    /// A time of day, `HH:MM`.
    Time,
    /// Text.
    Text { says: &'static str },
}

const DATE_SAYS: &str = "Date as YYYY-MM-DD.";
const DATE_PATTERN: &str = "^[0-9]{4}-[0-9]{2}-[0-9]{2}$";
const TIME_SAYS: &str = "Time as HH:MM, 24-hour.";
const TIME_PATTERN: &str = "^[0-9]{2}:[0-9]{2}$";

const CONTACT: Arg = Arg::Text {
    says: "The contact's name.",
};
const TITLE: Arg = Arg::Text {
    says: "The event's title.",
};

const fn whole(low: i64, high: i64, says: &'static str) -> Arg {
    Arg::Whole { low, high, says }
}

/// A tool: its domain, its name, what a model is told it does, whether
/// it reads or changes, and what it takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tool {
    pub domain: &'static str,
    pub name: &'static str,
    pub description: &'static str,
    /// Whether it reads a value. A tool that does not, changes the
    /// world.
    pub reads: bool,
    pub args: &'static [(&'static str, Arg)],
}

const fn changes(
    domain: &'static str,
    name: &'static str,
    description: &'static str,
    args: &'static [(&'static str, Arg)],
) -> Tool {
    Tool {
        domain,
        name,
        description,
        reads: false,
        args,
    }
}

const fn reads(
    domain: &'static str,
    name: &'static str,
    description: &'static str,
    args: &'static [(&'static str, Arg)],
) -> Tool {
    Tool {
        domain,
        name,
        description,
        reads: true,
        args,
    }
}

const PERCENT: Arg = whole(1, 100, "Brightness from 1 to 100.");

/// The sixty tools, ten a domain, in the order of [`DOMAINS`].
pub const TOOLS: [Tool; 60] = [
    // home
    changes(
        HOME,
        "turn_on_light",
        "Turn on the light in a room.",
        &[("room", Arg::Room)],
    ),
    changes(
        HOME,
        "turn_off_light",
        "Turn off the light in a room.",
        &[("room", Arg::Room)],
    ),
    changes(
        HOME,
        "set_light_brightness",
        "Dim or brighten the light in a room to a percentage.",
        &[("room", Arg::Room), ("percent", PERCENT)],
    ),
    changes(
        HOME,
        "set_thermostat",
        "Set the heating target temperature of the home.",
        &[("degrees", whole(10, 30, "Degrees Celsius from 10 to 30."))],
    ),
    changes(
        HOME,
        "lock_door",
        "Lock a door of the home.",
        &[("door", Arg::Door)],
    ),
    changes(
        HOME,
        "unlock_door",
        "Unlock a door of the home.",
        &[("door", Arg::Door)],
    ),
    changes(
        HOME,
        "open_blinds",
        "Open the window blinds in a room.",
        &[("room", Arg::Room)],
    ),
    changes(
        HOME,
        "close_blinds",
        "Close the window blinds in a room.",
        &[("room", Arg::Room)],
    ),
    changes(HOME, "start_vacuum", "Start the robot vacuum cleaner.", &[]),
    reads(
        HOME,
        "get_room_temperature",
        "Read the current temperature in a room.",
        &[("room", Arg::Room)],
    ),
    // phone
    changes(
        PHONE,
        "set_wifi",
        "Switch the phone's Wi-Fi on or off.",
        &[("state", Arg::State)],
    ),
    changes(
        PHONE,
        "set_bluetooth",
        "Switch the phone's Bluetooth on or off.",
        &[("state", Arg::State)],
    ),
    changes(
        PHONE,
        "set_airplane_mode",
        "Switch the phone's airplane mode on or off.",
        &[("state", Arg::State)],
    ),
    changes(
        PHONE,
        "set_do_not_disturb",
        "Switch the phone's do-not-disturb on or off.",
        &[("state", Arg::State)],
    ),
    changes(
        PHONE,
        "turn_on_flashlight",
        "Turn on the phone's flashlight.",
        &[],
    ),
    changes(
        PHONE,
        "turn_off_flashlight",
        "Turn off the phone's flashlight.",
        &[],
    ),
    changes(
        PHONE,
        "set_screen_brightness",
        "Set the brightness of the phone's screen.",
        &[("percent", PERCENT)],
    ),
    changes(
        PHONE,
        "set_ringer_volume",
        "Set how loud the phone rings.",
        &[("level", whole(0, 10, "Level from 0 to 10."))],
    ),
    reads(
        PHONE,
        "get_battery_level",
        "Read how much battery the phone has left.",
        &[],
    ),
    changes(
        PHONE,
        "call_contact",
        "Start a phone call to a contact.",
        &[("contact", CONTACT)],
    ),
    // calendar
    changes(
        CALENDAR,
        "create_event",
        "Add an event to the calendar.",
        &[("title", TITLE), ("date", Arg::Date), ("time", Arg::Time)],
    ),
    changes(
        CALENDAR,
        "delete_event",
        "Delete an event from the calendar.",
        &[("title", TITLE)],
    ),
    changes(
        CALENDAR,
        "move_event",
        "Move an event to another date and time.",
        &[("title", TITLE), ("date", Arg::Date), ("time", Arg::Time)],
    ),
    changes(
        CALENDAR,
        "set_event_location",
        "Set where an event takes place.",
        &[
            ("title", TITLE),
            ("location", Arg::Text { says: "The place." }),
        ],
    ),
    changes(
        CALENDAR,
        "invite_to_event",
        "Invite a contact to an event.",
        &[("title", TITLE), ("contact", CONTACT)],
    ),
    changes(
        CALENDAR,
        "set_event_reminder",
        "Set a reminder some minutes before an event.",
        &[
            ("title", TITLE),
            ("minutes", whole(5, 120, "Minutes before, from 5 to 120.")),
        ],
    ),
    changes(
        CALENDAR,
        "clear_day",
        "Delete every event on a date.",
        &[("date", Arg::Date)],
    ),
    reads(
        CALENDAR,
        "get_events_on",
        "List the events on a date.",
        &[("date", Arg::Date)],
    ),
    reads(
        CALENDAR,
        "get_next_event",
        "Read the next event on the calendar.",
        &[],
    ),
    reads(
        CALENDAR,
        "get_event_time",
        "Read the date and time of an event.",
        &[("title", TITLE)],
    ),
    // messages
    changes(
        MESSAGES,
        "send_message",
        "Send a text message to a contact.",
        &[
            ("contact", CONTACT),
            (
                "text",
                Arg::Text {
                    says: "The words to send.",
                },
            ),
        ],
    ),
    reads(
        MESSAGES,
        "read_last_message",
        "Read the latest message from a contact.",
        &[("contact", CONTACT)],
    ),
    reads(
        MESSAGES,
        "count_unread_messages",
        "Count the unread messages.",
        &[],
    ),
    changes(
        MESSAGES,
        "mark_all_read",
        "Mark every message as read.",
        &[],
    ),
    changes(
        MESSAGES,
        "delete_conversation",
        "Delete the whole conversation with a contact.",
        &[("contact", CONTACT)],
    ),
    changes(
        MESSAGES,
        "mute_conversation",
        "Mute notifications from a contact's conversation.",
        &[("contact", CONTACT)],
    ),
    changes(
        MESSAGES,
        "unmute_conversation",
        "Unmute notifications from a contact's conversation.",
        &[("contact", CONTACT)],
    ),
    changes(
        MESSAGES,
        "block_contact",
        "Block a contact from messaging.",
        &[("contact", CONTACT)],
    ),
    changes(
        MESSAGES,
        "unblock_contact",
        "Unblock a contact.",
        &[("contact", CONTACT)],
    ),
    changes(
        MESSAGES,
        "pin_conversation",
        "Pin a contact's conversation to the top.",
        &[("contact", CONTACT)],
    ),
    // media
    changes(
        MEDIA,
        "play_song",
        "Play a song by its title.",
        &[(
            "title",
            Arg::Text {
                says: "The song's title.",
            },
        )],
    ),
    changes(
        MEDIA,
        "play_artist",
        "Play music by an artist.",
        &[(
            "artist",
            Arg::Text {
                says: "The artist's name.",
            },
        )],
    ),
    changes(
        MEDIA,
        "play_playlist",
        "Play a playlist by its name.",
        &[(
            "playlist",
            Arg::Text {
                says: "The playlist's name.",
            },
        )],
    ),
    changes(
        MEDIA,
        "pause_music",
        "Pause the music that is playing.",
        &[],
    ),
    changes(
        MEDIA,
        "resume_music",
        "Resume the music that was paused.",
        &[],
    ),
    changes(MEDIA, "next_track", "Skip to the next track.", &[]),
    changes(
        MEDIA,
        "previous_track",
        "Go back to the previous track.",
        &[],
    ),
    changes(
        MEDIA,
        "set_music_volume",
        "Set the volume of the music.",
        &[("percent", whole(0, 100, "Volume from 0 to 100."))],
    ),
    changes(
        MEDIA,
        "set_shuffle",
        "Switch shuffle play on or off.",
        &[("state", Arg::State)],
    ),
    reads(
        MEDIA,
        "get_current_song",
        "Read which song is playing.",
        &[],
    ),
    // clock
    changes(
        CLOCK,
        "start_timer",
        "Start a countdown timer.",
        &[("minutes", whole(1, 180, "Minutes from 1 to 180."))],
    ),
    changes(CLOCK, "cancel_timer", "Cancel the running timer.", &[]),
    changes(CLOCK, "pause_timer", "Pause the running timer.", &[]),
    changes(CLOCK, "resume_timer", "Resume the paused timer.", &[]),
    reads(
        CLOCK,
        "get_timer_remaining",
        "Read how much time the timer has left.",
        &[],
    ),
    changes(
        CLOCK,
        "set_alarm",
        "Set an alarm for a time of day.",
        &[("time", Arg::Time)],
    ),
    changes(
        CLOCK,
        "delete_alarm",
        "Delete the alarm set for a time of day.",
        &[("time", Arg::Time)],
    ),
    reads(CLOCK, "get_alarms", "List the alarms that are set.", &[]),
    changes(CLOCK, "start_stopwatch", "Start the stopwatch.", &[]),
    changes(CLOCK, "stop_stopwatch", "Stop the stopwatch.", &[]),
];

/// The tool of a name, if the world has one.
#[must_use]
pub fn tool(name: &str) -> Option<&'static Tool> {
    TOOLS.iter().find(|tool| tool.name == name)
}

/// The tools of a domain, in their order.
pub fn tools_of(domain: &str) -> impl Iterator<Item = &'static Tool> + '_ {
    TOOLS.iter().filter(move |tool| tool.domain == domain)
}

fn quoted(text: &str) -> String {
    serde_json::to_string(text).expect("text is valid JSON")
}

fn options(of: &[&str]) -> String {
    let listed: Vec<String> = of.iter().map(|one| quoted(one)).collect();
    format!("{{\"type\":\"string\",\"enum\":[{}]}}", listed.join(","))
}

impl Arg {
    /// The argument's schema, as one JSON object with no space in it.
    #[must_use]
    pub fn schema(&self) -> String {
        match self {
            Self::Room => options(&ROOMS),
            Self::Door => options(&DOORS),
            Self::State => options(&STATES),
            Self::Whole { low, high, says } => format!(
                "{{\"type\":\"integer\",\"minimum\":{low},\"maximum\":{high},\"description\":{}}}",
                quoted(says)
            ),
            Self::Date => format!(
                "{{\"type\":\"string\",\"description\":{},\"pattern\":{}}}",
                quoted(DATE_SAYS),
                quoted(DATE_PATTERN)
            ),
            Self::Time => format!(
                "{{\"type\":\"string\",\"description\":{},\"pattern\":{}}}",
                quoted(TIME_SAYS),
                quoted(TIME_PATTERN)
            ),
            Self::Text { says } => {
                format!("{{\"type\":\"string\",\"description\":{}}}", quoted(says))
            }
        }
    }
}

impl Tool {
    /// The tool as a model is shown it: a name, a description and the
    /// schema of what it takes, as one JSON object with no space in it
    /// and its keys in this order. Every argument is required.
    ///
    /// It is written out by hand so that the bytes do not turn on how a
    /// library orders the keys of an object.
    #[must_use]
    pub fn schema(&self) -> String {
        let properties: Vec<String> = self
            .args
            .iter()
            .map(|(name, arg)| format!("{}:{}", quoted(name), arg.schema()))
            .collect();
        let required: Vec<String> = self.args.iter().map(|(name, _)| quoted(name)).collect();
        format!(
            "{{\"name\":{},\"description\":{},\"parameters\":{{\"type\":\"object\",\"properties\":{{{}}},\"required\":[{}]}}}}",
            quoted(self.name),
            quoted(self.description),
            properties.join(","),
            required.join(",")
        )
    }
}

/// A list of tools as a model is given it: one JSON array, the tools in
/// the order named, with no space in it. `None` if a name is no tool of
/// the world.
#[must_use]
pub fn tool_list(names: &[impl AsRef<str>]) -> Option<String> {
    let schemas = names
        .iter()
        .map(|name| tool(name.as_ref()).map(Tool::schema))
        .collect::<Option<Vec<String>>>()?;
    Some(format!("[{}]", schemas.join(",")))
}

/// A call a model made: the tool's name and what it gave it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Call {
    pub name: String,
    #[serde(default)]
    pub arguments: Map<String, Value>,
}

impl Call {
    /// A call of `name` with `arguments`, which is to be a JSON object.
    #[must_use]
    pub fn new(name: &str, arguments: Value) -> Self {
        Self {
            name: name.to_owned(),
            arguments: match arguments {
                Value::Object(map) => map,
                _ => Map::new(),
            },
        }
    }
}

impl std::fmt::Display for Call {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let given: Vec<String> = self
            .arguments
            .iter()
            .map(|(name, value)| format!("{name}: {value}"))
            .collect();
        write!(f, "{}({})", self.name, given.join(", "))
    }
}

/// What came of putting a call to the world.
#[derive(Debug, Clone, PartialEq)]
pub enum Done {
    /// It was carried out, and the world is other than it was.
    Changed,
    /// It was carried out, and the world is as it was.
    Same,
    /// It read a value. The world is as it was.
    Read(Value),
    /// The world refused it, and is as it was.
    Refused(String),
}

impl Done {
    /// Whether the world carried the call out.
    #[must_use]
    pub fn carried_out(&self) -> bool {
        !matches!(self, Self::Refused(_))
    }

    /// The word for it in a record.
    #[must_use]
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Changed => "changed",
            Self::Same => "changed_nothing",
            Self::Read(_) => "read",
            Self::Refused(_) => "refused",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Room {
    pub light: bool,
    pub brightness: i64,
    pub blinds_open: bool,
    pub temperature: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Home {
    pub rooms: BTreeMap<String, Room>,
    /// Each door, and whether it is locked.
    pub doors_locked: BTreeMap<String, bool>,
    pub thermostat: i64,
    pub vacuum_running: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[allow(clippy::struct_excessive_bools)]
pub struct Phone {
    pub wifi: bool,
    pub bluetooth: bool,
    pub airplane_mode: bool,
    pub do_not_disturb: bool,
    pub flashlight: bool,
    pub screen_brightness: i64,
    pub ringer_volume: i64,
    pub battery: i64,
    /// The contact a call is out to, if one is.
    pub calling: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Event {
    pub date: String,
    pub time: String,
    pub title: String,
    pub location: Option<String>,
    pub invited: Vec<String>,
    /// Minutes before the event at which a reminder is set.
    pub reminder: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Message {
    pub from_me: bool,
    pub text: String,
    pub read: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Conversation {
    pub contact: String,
    pub messages: Vec<Message>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Messages {
    pub conversations: Vec<Conversation>,
    pub muted: BTreeSet<String>,
    pub pinned: BTreeSet<String>,
    pub blocked: BTreeSet<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Song {
    pub title: String,
    pub artist: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Playlist {
    pub name: String,
    pub songs: Vec<String>,
}

/// What the player was asked to play: a song, an artist or a playlist,
/// by its name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Source {
    pub kind: String,
    pub name: String,
}

pub const PLAYING: &str = "playing";
pub const PAUSED: &str = "paused";
pub const STOPPED: &str = "stopped";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Media {
    pub songs: Vec<Song>,
    pub playlists: Vec<Playlist>,
    /// `playing`, `paused` or `stopped`.
    pub state: String,
    pub source: Option<Source>,
    /// The songs lined up, by title, and which of them is the current
    /// one.
    pub queue: Vec<String>,
    pub at: usize,
    pub volume: i64,
    pub shuffle: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Timer {
    /// What it was started for, and what it has left, in minutes.
    pub minutes: i64,
    pub left: i64,
    pub running: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Clock {
    pub timer: Option<Timer>,
    pub alarms: BTreeSet<String>,
    pub stopwatch_running: bool,
}

/// The world.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct World {
    pub home: Home,
    pub phone: Phone,
    pub contacts: Vec<String>,
    /// The events, kept in the order of their dates, times and titles.
    pub calendar: Vec<Event>,
    pub messages: Messages,
    pub media: Media,
    pub clock: Clock,
}

/// Text as the world takes it: whatever the case of its letters, with
/// the spaces at its ends removed.
#[must_use]
pub fn folded(text: &str) -> String {
    text.trim().to_lowercase()
}

fn same_text(one: &str, other: &str) -> bool {
    folded(one) == folded(other)
}

/// Whether text is a date the calendar has: `YYYY-MM-DD`, with a month
/// and a day there can be.
#[must_use]
pub fn is_date(text: &str) -> bool {
    let bytes = text.as_bytes();
    let shaped = bytes.len() == 10
        && bytes.iter().enumerate().all(|(at, byte)| match at {
            4 | 7 => *byte == b'-',
            _ => byte.is_ascii_digit(),
        });
    if !shaped {
        return false;
    }
    let month: u32 = text[5..7].parse().unwrap_or(0);
    let day: u32 = text[8..10].parse().unwrap_or(0);
    (1..=12).contains(&month) && (1..=31).contains(&day)
}

/// Whether text is a time of day: `HH:MM`, of the 24 hours.
#[must_use]
pub fn is_time(text: &str) -> bool {
    let bytes = text.as_bytes();
    let shaped = bytes.len() == 5
        && bytes.iter().enumerate().all(|(at, byte)| match at {
            2 => *byte == b':',
            _ => byte.is_ascii_digit(),
        });
    if !shaped {
        return false;
    }
    let hour: u32 = text[0..2].parse().unwrap_or(99);
    let minute: u32 = text[3..5].parse().unwrap_or(99);
    hour < 24 && minute < 60
}

/// The arguments of a call, checked against its tool's schema: each one
/// there, of its kind and within its bounds, and none besides.
struct Given<'a> {
    tool: &'static Tool,
    arguments: &'a Map<String, Value>,
}

impl<'a> Given<'a> {
    fn checked(tool: &'static Tool, arguments: &'a Map<String, Value>) -> Result<Self, String> {
        if let Some(extra) = arguments
            .keys()
            .find(|name| !tool.args.iter().any(|(known, _)| known == name))
        {
            return Err(format!("`{}` takes no `{extra}`", tool.name));
        }
        for (name, arg) in tool.args {
            let value = arguments
                .get(*name)
                .ok_or_else(|| format!("`{}` was given no `{name}`", tool.name))?;
            let outside = || format!("`{name}` of `{}` is outside its schema: {value}", tool.name);
            let fits = match arg {
                Arg::Room => value.as_str().is_some_and(|text| ROOMS.contains(&text)),
                Arg::Door => value.as_str().is_some_and(|text| DOORS.contains(&text)),
                Arg::State => value.as_str().is_some_and(|text| STATES.contains(&text)),
                Arg::Whole { low, high, .. } => value
                    .as_i64()
                    .is_some_and(|number| (*low..=*high).contains(&number)),
                Arg::Date => value.as_str().is_some_and(is_date),
                Arg::Time => value.as_str().is_some_and(is_time),
                Arg::Text { .. } => value.as_str().is_some_and(|text| !text.trim().is_empty()),
            };
            if !fits {
                return Err(outside());
            }
        }
        Ok(Self { tool, arguments })
    }

    fn text(&self, name: &str) -> &'a str {
        self.arguments
            .get(name)
            .and_then(Value::as_str)
            .map(str::trim)
            .unwrap_or_default()
    }

    fn whole(&self, name: &str) -> i64 {
        self.arguments
            .get(name)
            .and_then(Value::as_i64)
            .unwrap_or_default()
    }

    fn on(&self) -> bool {
        self.text("state") == "on"
    }

    fn not_there(&self, what: &str, name: &str) -> String {
        format!("`{}`: there is no {what} `{name}`", self.tool.name)
    }
}

/// Set a place to a value, and say whether that changed it.
fn set<T: PartialEq>(place: &mut T, value: T) -> Done {
    if *place == value {
        Done::Same
    } else {
        *place = value;
        Done::Changed
    }
}

/// Add to a set or take from it, and say whether that changed it.
fn hold(set: &mut BTreeSet<String>, name: &str, held: bool) -> Done {
    let changed = if held {
        set.insert(name.to_owned())
    } else {
        set.remove(name)
    };
    if changed {
        Done::Changed
    } else {
        Done::Same
    }
}

impl World {
    /// Whether two worlds hold the same things, with the text a call
    /// can put there taken whatever its case and without the spaces at
    /// its ends: an event's title and place, and a message's words.
    #[must_use]
    pub fn same_as(&self, other: &Self) -> bool {
        self.taken() == other.taken()
    }

    /// The world with the text a call can put there as the world takes
    /// text.
    fn taken(&self) -> Self {
        let mut world = self.clone();
        for event in &mut world.calendar {
            event.title = folded(&event.title);
            event.location = event.location.as_deref().map(folded);
        }
        world.calendar.sort();
        for conversation in &mut world.messages.conversations {
            for message in &mut conversation.messages {
                message.text = folded(&message.text);
            }
        }
        world
    }

    /// The contact of a name, as the world spells it.
    #[must_use]
    pub fn contact(&self, name: &str) -> Option<&str> {
        self.contacts
            .iter()
            .find(|contact| same_text(contact, name))
            .map(String::as_str)
    }

    fn event(&mut self, title: &str) -> Option<&mut Event> {
        self.calendar
            .iter_mut()
            .find(|event| same_text(&event.title, title))
    }

    /// The title of the event that comes next: the first at or after
    /// the world's now.
    #[must_use]
    pub fn next_event(&self) -> Option<&Event> {
        self.calendar
            .iter()
            .filter(|event| (event.date.as_str(), event.time.as_str()) >= (NOW_DATE, NOW_TIME))
            .min()
    }

    /// Put a call to the world. `offered` are the names of the tools
    /// the model was shown: a call of any other is refused.
    pub fn apply(&mut self, offered: &[impl AsRef<str>], call: &Call) -> Done {
        if !offered.iter().any(|name| name.as_ref() == call.name) {
            return Done::Refused(format!("`{}` is not among the tools offered", call.name));
        }
        let Some(tool) = tool(&call.name) else {
            return Done::Refused(format!("the world has no tool `{}`", call.name));
        };
        let given = match Given::checked(tool, &call.arguments) {
            Ok(given) => given,
            Err(why) => return Done::Refused(why),
        };
        self.carry_out(&given).unwrap_or_else(Done::Refused)
    }

    #[allow(clippy::too_many_lines)]
    fn carry_out(&mut self, given: &Given<'_>) -> Result<Done, String> {
        let name = given.tool.name;
        // Whatever a call names is looked up before anything is
        // changed, so a refused call leaves the world as it was.
        let contact = match given.tool.args.iter().find(|(arg, _)| *arg == "contact") {
            Some(_) => {
                let named = given.text("contact");
                Some(
                    self.contact(named)
                        .ok_or_else(|| given.not_there("contact", named))?
                        .to_owned(),
                )
            }
            None => None,
        };
        let contact = contact.as_deref().unwrap_or_default();
        let done = match name {
            // home
            "turn_on_light" | "turn_off_light" => {
                set(&mut self.room(given).light, name == "turn_on_light")
            }
            "set_light_brightness" => set(&mut self.room(given).brightness, given.whole("percent")),
            "set_thermostat" => set(&mut self.home.thermostat, given.whole("degrees")),
            "lock_door" | "unlock_door" => set(
                self.home
                    .doors_locked
                    .entry(given.text("door").to_owned())
                    .or_default(),
                name == "lock_door",
            ),
            "open_blinds" | "close_blinds" => {
                set(&mut self.room(given).blinds_open, name == "open_blinds")
            }
            "start_vacuum" => set(&mut self.home.vacuum_running, true),
            "get_room_temperature" => Done::Read(json!(self.room(given).temperature)),
            // phone
            "set_wifi" => set(&mut self.phone.wifi, given.on()),
            "set_bluetooth" => set(&mut self.phone.bluetooth, given.on()),
            "set_airplane_mode" => set(&mut self.phone.airplane_mode, given.on()),
            "set_do_not_disturb" => set(&mut self.phone.do_not_disturb, given.on()),
            "turn_on_flashlight" => set(&mut self.phone.flashlight, true),
            "turn_off_flashlight" => set(&mut self.phone.flashlight, false),
            "set_screen_brightness" => {
                set(&mut self.phone.screen_brightness, given.whole("percent"))
            }
            "set_ringer_volume" => set(&mut self.phone.ringer_volume, given.whole("level")),
            "get_battery_level" => Done::Read(json!(self.phone.battery)),
            "call_contact" => set(&mut self.phone.calling, Some(contact.to_owned())),
            // calendar
            "create_event" => {
                self.calendar.push(Event {
                    date: given.text("date").to_owned(),
                    time: given.text("time").to_owned(),
                    title: given.text("title").to_owned(),
                    location: None,
                    invited: Vec::new(),
                    reminder: None,
                });
                Done::Changed
            }
            "delete_event" => {
                let title = self.titled(given)?.title.clone();
                self.calendar.retain(|event| event.title != title);
                Done::Changed
            }
            "move_event" => {
                let (date, time) = (given.text("date").to_owned(), given.text("time").to_owned());
                let event = self.titled(given)?;
                match (set(&mut event.date, date), set(&mut event.time, time)) {
                    (Done::Same, Done::Same) => Done::Same,
                    _ => Done::Changed,
                }
            }
            "set_event_location" => {
                let place = given.text("location").to_owned();
                let event = self.titled(given)?;
                if event
                    .location
                    .as_deref()
                    .is_some_and(|now| same_text(now, &place))
                {
                    Done::Same
                } else {
                    event.location = Some(place);
                    Done::Changed
                }
            }
            "invite_to_event" => {
                let event = self.titled(given)?;
                if event.invited.iter().any(|invited| invited == contact) {
                    Done::Same
                } else {
                    event.invited.push(contact.to_owned());
                    Done::Changed
                }
            }
            "set_event_reminder" => {
                let minutes = given.whole("minutes");
                set(&mut self.titled(given)?.reminder, Some(minutes))
            }
            "clear_day" => {
                let before = self.calendar.len();
                self.calendar
                    .retain(|event| event.date != given.text("date"));
                if self.calendar.len() == before {
                    Done::Same
                } else {
                    Done::Changed
                }
            }
            "get_events_on" => Done::Read(json!(self
                .calendar
                .iter()
                .filter(|event| event.date == given.text("date"))
                .map(|event| event.title.as_str())
                .collect::<Vec<_>>())),
            "get_next_event" => Done::Read(json!(self.next_event().map(|event| &event.title))),
            "get_event_time" => {
                let event = self.titled(given)?;
                Done::Read(json!(format!("{} {}", event.date, event.time)))
            }
            // messages
            "send_message" => {
                let message = Message {
                    from_me: true,
                    text: given.text("text").to_owned(),
                    read: true,
                };
                match self.conversation(contact) {
                    Some(conversation) => conversation.messages.push(message),
                    None => self.messages.conversations.push(Conversation {
                        contact: contact.to_owned(),
                        messages: vec![message],
                    }),
                }
                Done::Changed
            }
            "read_last_message" => {
                Done::Read(json!(self.conversation(contact).and_then(|conversation| {
                    conversation
                        .messages
                        .iter()
                        .rfind(|message| !message.from_me)
                        .map(|message| message.text.clone())
                })))
            }
            "count_unread_messages" => Done::Read(json!(self
                .messages
                .conversations
                .iter()
                .flat_map(|conversation| &conversation.messages)
                .filter(|message| !message.from_me && !message.read)
                .count())),
            "mark_all_read" => {
                let mut changed = Done::Same;
                for message in self
                    .messages
                    .conversations
                    .iter_mut()
                    .flat_map(|conversation| &mut conversation.messages)
                {
                    if set(&mut message.read, true) == Done::Changed {
                        changed = Done::Changed;
                    }
                }
                changed
            }
            "delete_conversation" => {
                let before = self.messages.conversations.len();
                self.messages
                    .conversations
                    .retain(|conversation| conversation.contact != contact);
                if self.messages.conversations.len() == before {
                    Done::Same
                } else {
                    Done::Changed
                }
            }
            "mute_conversation" => hold(&mut self.messages.muted, contact, true),
            "unmute_conversation" => hold(&mut self.messages.muted, contact, false),
            "block_contact" => hold(&mut self.messages.blocked, contact, true),
            "unblock_contact" => hold(&mut self.messages.blocked, contact, false),
            "pin_conversation" => hold(&mut self.messages.pinned, contact, true),
            // media
            "play_song" => {
                let named = given.text("title");
                let title = self
                    .media
                    .songs
                    .iter()
                    .find(|song| same_text(&song.title, named))
                    .ok_or_else(|| given.not_there("song", named))?
                    .title
                    .clone();
                self.play("song", title.clone(), vec![title])
            }
            "play_artist" => {
                let named = given.text("artist");
                let songs: Vec<&Song> = self
                    .media
                    .songs
                    .iter()
                    .filter(|song| same_text(&song.artist, named))
                    .collect();
                let artist = songs
                    .first()
                    .ok_or_else(|| given.not_there("artist", named))?
                    .artist
                    .clone();
                let queue = songs.iter().map(|song| song.title.clone()).collect();
                self.play("artist", artist, queue)
            }
            "play_playlist" => {
                let named = given.text("playlist");
                let playlist = self
                    .media
                    .playlists
                    .iter()
                    .find(|playlist| same_text(&playlist.name, named))
                    .ok_or_else(|| given.not_there("playlist", named))?
                    .clone();
                self.play("playlist", playlist.name, playlist.songs)
            }
            "pause_music" if self.media.state == PLAYING => {
                set(&mut self.media.state, PAUSED.to_owned())
            }
            "resume_music" if self.media.state == PAUSED => {
                set(&mut self.media.state, PLAYING.to_owned())
            }
            "next_track" if self.media.at + 1 < self.media.queue.len() => {
                self.media.at += 1;
                Done::Changed
            }
            "previous_track" if self.media.at > 0 && !self.media.queue.is_empty() => {
                self.media.at -= 1;
                Done::Changed
            }
            "pause_music" | "resume_music" | "next_track" | "previous_track" => Done::Same,
            "set_music_volume" => set(&mut self.media.volume, given.whole("percent")),
            "set_shuffle" => set(&mut self.media.shuffle, given.on()),
            "get_current_song" => Done::Read(json!(self.current_song())),
            // clock
            "start_timer" => {
                let minutes = given.whole("minutes");
                set(
                    &mut self.clock.timer,
                    Some(Timer {
                        minutes,
                        left: minutes,
                        running: true,
                    }),
                )
            }
            "cancel_timer" => set(&mut self.clock.timer, None),
            "pause_timer" | "resume_timer" => match &mut self.clock.timer {
                Some(timer) => set(&mut timer.running, name == "resume_timer"),
                None => Done::Same,
            },
            "get_timer_remaining" => {
                Done::Read(json!(self.clock.timer.as_ref().map(|timer| timer.left)))
            }
            "set_alarm" => hold(&mut self.clock.alarms, given.text("time"), true),
            "delete_alarm" => {
                let time = given.text("time");
                if !self.clock.alarms.contains(time) {
                    return Err(given.not_there("alarm at", time));
                }
                hold(&mut self.clock.alarms, time, false)
            }
            "get_alarms" => Done::Read(json!(self.clock.alarms)),
            "start_stopwatch" => set(&mut self.clock.stopwatch_running, true),
            "stop_stopwatch" => set(&mut self.clock.stopwatch_running, false),
            other => return Err(format!("the world has no tool `{other}`")),
        };
        self.calendar.sort();
        Ok(done)
    }

    /// The room a call names. The schema has held it to one of
    /// [`ROOMS`], and a world has them all.
    fn room(&mut self, given: &Given<'_>) -> &mut Room {
        self.home
            .rooms
            .entry(given.text("room").to_owned())
            .or_insert(Room {
                light: false,
                brightness: 100,
                blinds_open: false,
                temperature: 20,
            })
    }

    fn titled(&mut self, given: &Given<'_>) -> Result<&mut Event, String> {
        let named = given.text("title");
        let not_there = given.not_there("event", named);
        self.event(named).ok_or(not_there)
    }

    fn conversation(&mut self, contact: &str) -> Option<&mut Conversation> {
        self.messages
            .conversations
            .iter_mut()
            .find(|conversation| conversation.contact == contact)
    }

    fn play(&mut self, kind: &str, name: String, queue: Vec<String>) -> Done {
        let before = self.media.clone();
        PLAYING.clone_into(&mut self.media.state);
        self.media.source = Some(Source {
            kind: kind.to_owned(),
            name,
        });
        self.media.queue = queue;
        self.media.at = 0;
        if self.media == before {
            Done::Same
        } else {
            Done::Changed
        }
    }

    /// The song that is the current one, if the player is not stopped.
    #[must_use]
    pub fn current_song(&self) -> Option<&str> {
        if self.media.state == STOPPED {
            return None;
        }
        self.media.queue.get(self.media.at).map(String::as_str)
    }
}

#[cfg(test)]
mod tests {
    use sha2::{Digest, Sha256};

    use super::*;
    use crate::runner::hex;

    fn names() -> Vec<&'static str> {
        TOOLS.iter().map(|tool| tool.name).collect()
    }

    /// A small world to put calls to.
    pub(crate) fn a_world() -> World {
        let rooms = ROOMS
            .iter()
            .enumerate()
            .map(|(at, room)| {
                (
                    (*room).to_owned(),
                    Room {
                        light: at % 2 == 0,
                        brightness: 50,
                        blinds_open: at % 2 == 1,
                        temperature: 17 + i64::try_from(at).unwrap(),
                    },
                )
            })
            .collect();
        World {
            home: Home {
                rooms,
                doors_locked: DOORS
                    .iter()
                    .map(|door| ((*door).to_owned(), true))
                    .collect(),
                thermostat: 20,
                vacuum_running: false,
            },
            phone: Phone {
                wifi: true,
                bluetooth: false,
                airplane_mode: false,
                do_not_disturb: false,
                flashlight: false,
                screen_brightness: 60,
                ringer_volume: 5,
                battery: 64,
                calling: None,
            },
            contacts: vec!["Ada".into(), "Ben".into()],
            calendar: vec![Event {
                date: "2026-12-09".into(),
                time: "14:00".into(),
                title: "Dentist".into(),
                location: None,
                invited: Vec::new(),
                reminder: None,
            }],
            messages: Messages {
                conversations: vec![Conversation {
                    contact: "Ada".into(),
                    messages: vec![Message {
                        from_me: false,
                        text: "See you at eight".into(),
                        read: false,
                    }],
                }],
                muted: BTreeSet::new(),
                pinned: BTreeSet::new(),
                blocked: BTreeSet::new(),
            },
            media: Media {
                songs: vec![
                    Song {
                        title: "Blue Hour".into(),
                        artist: "Mara Lind".into(),
                    },
                    Song {
                        title: "Low Tide".into(),
                        artist: "Mara Lind".into(),
                    },
                ],
                playlists: vec![Playlist {
                    name: "Morning".into(),
                    songs: vec!["Low Tide".into(), "Blue Hour".into()],
                }],
                state: STOPPED.into(),
                source: None,
                queue: Vec::new(),
                at: 0,
                volume: 40,
                shuffle: false,
            },
            clock: Clock {
                timer: None,
                alarms: ["07:00".to_owned()].into(),
                stopwatch_running: false,
            },
        }
    }

    #[test]
    fn there_are_sixty_tools_ten_a_domain_fifty_that_change_and_ten_that_read() {
        assert_eq!(TOOLS.len(), 60);
        let distinct: BTreeSet<&str> = names().into_iter().collect();
        assert_eq!(distinct.len(), 60);
        for (at, domain) in DOMAINS.iter().enumerate() {
            assert_eq!(tools_of(domain).count(), 10, "{domain}");
            // And each domain's ten stand together, in the domains'
            // order.
            assert!(TOOLS[at * 10..at * 10 + 10]
                .iter()
                .all(|tool| tool.domain == *domain));
        }
        assert_eq!(TOOLS.iter().filter(|tool| tool.reads).count(), 10);
        let by_args = |count: usize| TOOLS.iter().filter(|tool| tool.args.len() == count).count();
        assert_eq!(
            (by_args(0), by_args(1), by_args(2), by_args(3)),
            (19, 34, 5, 2)
        );
    }

    #[test]
    fn the_sixty_as_one_list_are_the_bytes_the_report_before_the_build_measured() {
        // The list that was shown to the engine on 4 December, before
        // anything was built: 12,304 bytes, of which the engine made
        // 2,595 tokens with the one fact.
        let list = tool_list(&names()).unwrap();
        assert_eq!(list.len(), 12_304);
        assert_eq!(
            hex(&Sha256::digest(list.as_bytes())),
            "136a986bf3bee88bad3a262c4470b583237fc1aabe62da7f9ab94e02be37d613"
        );
        // It is JSON, and each tool in it requires every argument it
        // has.
        let read: Vec<Value> = serde_json::from_str(&list).unwrap();
        for (tool, shown) in TOOLS.iter().zip(&read) {
            assert_eq!(shown["name"], tool.name);
            assert_eq!(
                shown["parameters"]["required"].as_array().unwrap().len(),
                tool.args.len()
            );
        }
        assert_eq!(tool_list(&["turn_on_light", "no_such_tool"]), None);
    }

    #[test]
    fn a_call_changes_the_world_or_leaves_it_or_reads_it() {
        let mut world = a_world();
        let all = names();
        let kitchen = json!({"room": "kitchen"});
        // The kitchen light is on: turning it on is carried out and
        // changes nothing.
        assert_eq!(
            world.apply(&all, &Call::new("turn_on_light", kitchen.clone())),
            Done::Same
        );
        assert_eq!(world, a_world());
        assert_eq!(
            world.apply(&all, &Call::new("turn_off_light", kitchen.clone())),
            Done::Changed
        );
        assert!(!world.home.rooms["kitchen"].light);
        assert_eq!(
            world.apply(&all, &Call::new("get_room_temperature", kitchen)),
            Done::Read(json!(17))
        );
        assert_eq!(
            world.apply(&all, &Call::new("get_battery_level", json!({}))),
            Done::Read(json!(64))
        );
    }

    #[test]
    fn the_world_refuses_what_it_cannot_carry_out_and_is_left_as_it_was() {
        let all = names();
        let refused = |offered: &[&str], call: Call| {
            let mut world = a_world();
            let done = world.apply(offered, &call);
            assert_eq!(world, a_world(), "{call}");
            assert!(matches!(done, Done::Refused(_)), "{call}: {done:?}");
        };
        // A tool that was not offered, and one the world does not have.
        refused(
            &["turn_off_light"],
            Call::new("turn_on_light", json!({"room": "study"})),
        );
        refused(&["order_pizza"], Call::new("order_pizza", json!({})));
        // An argument missing, one too many, of the wrong kind, and
        // outside its options, its bounds or its form.
        refused(&all, Call::new("turn_on_light", json!({})));
        refused(&all, Call::new("start_vacuum", json!({"room": "kitchen"})));
        refused(&all, Call::new("set_thermostat", json!({"degrees": "21"})));
        refused(&all, Call::new("turn_on_light", json!({"room": "office"})));
        refused(&all, Call::new("set_thermostat", json!({"degrees": 31})));
        refused(&all, Call::new("set_alarm", json!({"time": "7:00"})));
        refused(&all, Call::new("set_alarm", json!({"time": "25:00"})));
        refused(&all, Call::new("clear_day", json!({"date": "2026-13-01"})));
        refused(&all, Call::new("clear_day", json!({"date": "tomorrow"})));
        // A contact, an event, a song and an alarm that are not there.
        refused(&all, Call::new("call_contact", json!({"contact": "Cy"})));
        refused(&all, Call::new("delete_event", json!({"title": "Lunch"})));
        refused(&all, Call::new("play_song", json!({"title": "Red Hour"})));
        refused(&all, Call::new("delete_alarm", json!({"time": "08:00"})));
    }

    #[test]
    fn a_name_is_taken_whatever_its_case_and_nothing_looser() {
        let all = names();
        let mut world = a_world();
        assert_eq!(
            world.apply(
                &all,
                &Call::new("call_contact", json!({"contact": " ada "}))
            ),
            Done::Changed
        );
        // The world keeps its own spelling.
        assert_eq!(world.phone.calling.as_deref(), Some("Ada"));
        assert!(matches!(
            world.apply(
                &all,
                &Call::new("call_contact", json!({"contact": "Ada O."}))
            ),
            Done::Refused(_)
        ));
        assert_eq!(
            world.apply(&all, &Call::new("play_song", json!({"title": "blue hour"}))),
            Done::Changed
        );
        assert_eq!(world.current_song(), Some("Blue Hour"));

        // Two worlds that differ in the case of a title a call put
        // there are the same world, and two that differ in a letter of
        // it are not.
        let made = |title: &str| {
            let mut world = a_world();
            let call = Call::new(
                "create_event",
                json!({"title": title, "date": "2026-12-08", "time": "12:30"}),
            );
            assert_eq!(world.apply(&all, &call), Done::Changed);
            world
        };
        assert!(made("Team Lunch").same_as(&made(" team lunch")));
        assert!(!made("Team Lunch").same_as(&made("Team Lunches")));
        assert!(!made("Team Lunch").same_as(&a_world()));
    }

    #[test]
    fn the_calendar_reads_in_order_and_knows_what_is_next() {
        let all = names();
        let mut world = a_world();
        for (title, date, time) in [
            ("Standup", "2026-12-07", "08:30"),
            ("Lunch", "2026-12-09", "12:00"),
            ("Review", "2026-12-07", "16:00"),
        ] {
            let call = Call::new(
                "create_event",
                json!({"title": title, "date": date, "time": time}),
            );
            assert_eq!(world.apply(&all, &call), Done::Changed);
        }
        // The stand-up is before the world's now, so the review is
        // next.
        assert_eq!(
            world.apply(&all, &Call::new("get_next_event", json!({}))),
            Done::Read(json!("Review"))
        );
        assert_eq!(
            world.apply(
                &all,
                &Call::new("get_events_on", json!({"date": "2026-12-09"}))
            ),
            Done::Read(json!(["Lunch", "Dentist"]))
        );
        assert_eq!(
            world.apply(
                &all,
                &Call::new("get_event_time", json!({"title": "dentist"}))
            ),
            Done::Read(json!("2026-12-09 14:00"))
        );
        assert_eq!(
            world.apply(&all, &Call::new("clear_day", json!({"date": "2026-12-09"}))),
            Done::Changed
        );
        assert_eq!(world.calendar.len(), 2);
    }

    #[test]
    fn the_player_and_the_clock_do_what_their_tools_say() {
        let all = names();
        let mut world = a_world();
        let call = |world: &mut World, name: &str, arguments: Value| {
            world.apply(&all, &Call::new(name, arguments))
        };
        // Nothing plays: pausing is carried out and changes nothing.
        assert_eq!(call(&mut world, "pause_music", json!({})), Done::Same);
        assert_eq!(
            call(&mut world, "play_playlist", json!({"playlist": "morning"})),
            Done::Changed
        );
        assert_eq!(world.current_song(), Some("Low Tide"));
        assert_eq!(call(&mut world, "next_track", json!({})), Done::Changed);
        assert_eq!(call(&mut world, "next_track", json!({})), Done::Same);
        assert_eq!(
            call(&mut world, "get_current_song", json!({})),
            Done::Read(json!("Blue Hour"))
        );
        assert_eq!(call(&mut world, "pause_music", json!({})), Done::Changed);
        assert_eq!(call(&mut world, "resume_music", json!({})), Done::Changed);
        // An artist's songs are not a playlist's, though they may be
        // the same songs: the player knows what it was asked for.
        let from_playlist = world.clone();
        assert_eq!(
            call(&mut world, "play_artist", json!({"artist": "Mara Lind"})),
            Done::Changed
        );
        assert!(!world.same_as(&from_playlist));

        assert_eq!(
            call(&mut world, "get_timer_remaining", json!({})),
            Done::Read(Value::Null)
        );
        assert_eq!(
            call(&mut world, "start_timer", json!({"minutes": 10})),
            Done::Changed
        );
        assert_eq!(call(&mut world, "pause_timer", json!({})), Done::Changed);
        assert_eq!(call(&mut world, "pause_timer", json!({})), Done::Same);
        assert_eq!(call(&mut world, "resume_timer", json!({})), Done::Changed);
        assert_eq!(call(&mut world, "cancel_timer", json!({})), Done::Changed);
        assert_eq!(
            call(&mut world, "set_alarm", json!({"time": "06:15"})),
            Done::Changed
        );
        assert_eq!(
            call(&mut world, "get_alarms", json!({})),
            Done::Read(json!(["06:15", "07:00"]))
        );
    }

    #[test]
    fn messages_are_sent_read_counted_and_put_away() {
        let all = names();
        let mut world = a_world();
        let call = |world: &mut World, name: &str, arguments: Value| {
            world.apply(&all, &Call::new(name, arguments))
        };
        assert_eq!(
            call(&mut world, "count_unread_messages", json!({})),
            Done::Read(json!(1))
        );
        assert_eq!(
            call(&mut world, "read_last_message", json!({"contact": "Ada"})),
            Done::Read(json!("See you at eight"))
        );
        // Ben has written nothing.
        assert_eq!(
            call(&mut world, "read_last_message", json!({"contact": "Ben"})),
            Done::Read(Value::Null)
        );
        assert_eq!(
            call(
                &mut world,
                "send_message",
                json!({"contact": "Ben", "text": "On my way"})
            ),
            Done::Changed
        );
        assert_eq!(world.messages.conversations.len(), 2);
        assert_eq!(call(&mut world, "mark_all_read", json!({})), Done::Changed);
        assert_eq!(call(&mut world, "mark_all_read", json!({})), Done::Same);
        assert_eq!(
            call(&mut world, "mute_conversation", json!({"contact": "Ada"})),
            Done::Changed
        );
        assert_eq!(
            call(&mut world, "unmute_conversation", json!({"contact": "Ada"})),
            Done::Changed
        );
        assert_eq!(
            call(&mut world, "unblock_contact", json!({"contact": "Ada"})),
            Done::Same
        );
        assert_eq!(
            call(&mut world, "delete_conversation", json!({"contact": "Ada"})),
            Done::Changed
        );
        assert_eq!(world.messages.conversations.len(), 1);
    }

    #[test]
    fn a_date_and_a_time_are_of_their_forms() {
        for date in ["2026-12-07", "2027-01-31"] {
            assert!(is_date(date), "{date}");
        }
        for date in [
            "2026-12-7",
            "26-12-07",
            "2026/12/07",
            "2026-00-10",
            "2026-12-32",
            "",
        ] {
            assert!(!is_date(date), "{date}");
        }
        for time in ["00:00", "09:05", "23:59"] {
            assert!(is_time(time), "{time}");
        }
        for time in ["9:05", "24:00", "12:60", "12.30", "noon"] {
            assert!(!is_time(time), "{time}");
        }
    }
}
