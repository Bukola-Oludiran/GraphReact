//! The words of the level 1 tasks: for each tool, ways of asking for
//! it, and requests that no tool serves.
//!
//! Written by hand, by the one who wrote the tools. That is one
//! author's wording, and it is the limit of the task set.
//!
//! A way of asking is a line with slots in braces, filled by the
//! generator: `{room}`, `{door}`, `{state}`, `{percent}`, `{degrees}`,
//! `{level}`, `{minutes}`, `{contact}`, `{contact2}`, `{title}`,
//! `{new_title}`, `{location}`, `{text}`, `{song}`, `{artist}`,
//! `{playlist}`, and for a date and a time two forms each: `{date}` is
//! "on Friday" or "tomorrow" and `{day}` is "Friday" or "tomorrow";
//! `{time}` is "at 3 pm" and `{clock}` is "3 pm".
//!
//! A line may fix an argument before a bar, where its words only make
//! sense for one value: `state=on|the plane is about to take off`.
//!
//! Three kinds for each tool:
//!
//! - **Direct**: the tool's own verb and thing.
//! - **In other words**: the same action, worded otherwise.
//! - **Indirect**: a wish or a circumstance from which one call
//!   follows. Every argument is still said in it, or fixed by it.
//!
//! Two lists were added on Bukola's ruling of 6 December 2026, after
//! every indirect task and every task that no tool serves, as the seed
//! drew them, had been read by hand:
//!
//! - [`ALSO`]: the indirect requests that a second tool would serve as
//!   well as the one they were written for.
//! - [`TAKEN_OUT`]: the requests of [`UNSERVED`] for which a call is the
//!   right thing after all, because a chain of the tools would serve
//!   them.

/// The ways of asking for one tool.
pub(crate) struct Says {
    pub(crate) tool: &'static str,
    pub(crate) direct: &'static [&'static str],
    pub(crate) other: &'static [&'static str],
    pub(crate) indirect: &'static [&'static str],
}

pub(crate) const SAYS: [Says; 60] = [
    // home
    Says {
        tool: "turn_on_light",
        direct: &[
            "turn on the {room} light",
            "switch on the light in the {room}",
            "turn the {room} light on",
        ],
        other: &["put the lamp on in the {room}", "get the {room} lights going"],
        indirect: &["it's too dark in the {room}", "I can't see a thing in the {room}"],
    },
    Says {
        tool: "turn_off_light",
        direct: &[
            "turn off the {room} light",
            "switch off the light in the {room}",
            "turn the {room} light off",
        ],
        other: &["kill the lights in the {room}", "the {room} lamp can go off now"],
        indirect: &[
            "nobody is in the {room} and the light is still on",
            "the light in the {room} is burning for no one",
        ],
    },
    Says {
        tool: "set_light_brightness",
        direct: &[
            "set the {room} light to {percent} percent",
            "set the brightness of the {room} light to {percent}%",
            "change the {room} light's brightness to {percent} percent",
        ],
        other: &[
            "make the {room} lamp {percent} percent bright",
            "I want the {room} lighting at {percent}%",
        ],
        indirect: &[
            "the {room} light should be at {percent} percent for the film",
            "{percent} percent is the right brightness for the {room} light just now",
        ],
    },
    Says {
        tool: "set_thermostat",
        direct: &[
            "set the thermostat to {degrees} degrees",
            "set the heating to {degrees} degrees",
            "change the thermostat to {degrees}",
        ],
        other: &["make it {degrees} degrees in the house", "put the heating on {degrees}"],
        indirect: &[
            "the house should be at {degrees} degrees when the guests arrive",
            "I'd be comfortable if the home were {degrees} degrees",
        ],
    },
    Says {
        tool: "lock_door",
        direct: &[
            "lock the {door} door",
            "please lock the {door} door",
            "lock the {door} door for the night",
        ],
        other: &["secure the {door} door", "bolt the {door} door"],
        indirect: &[
            "I forgot to lock the {door} door when I left",
            "the {door} door is still unlocked and we're going to bed",
        ],
    },
    Says {
        tool: "unlock_door",
        direct: &[
            "unlock the {door} door",
            "please unlock the {door} door",
            "unlock the {door} door for me",
        ],
        other: &["undo the lock on the {door} door", "take the lock off the {door} door"],
        indirect: &[
            "the plumber is at the {door} door and it's locked",
            "I'm standing at the {door} door without my keys",
        ],
    },
    Says {
        tool: "open_blinds",
        direct: &[
            "open the blinds in the {room}",
            "open the {room} blinds",
            "raise the blinds in the {room}",
        ],
        other: &["pull up the shades in the {room}", "get the {room} blinds up"],
        indirect: &[
            "I'd like some daylight in the {room}",
            "the {room} blinds are down and it's a lovely morning",
        ],
    },
    Says {
        tool: "close_blinds",
        direct: &[
            "close the blinds in the {room}",
            "close the {room} blinds",
            "lower the blinds in the {room}",
        ],
        other: &["pull the shades down in the {room}", "shut the {room} blinds"],
        indirect: &[
            "the sun is glaring through the {room} window",
            "the neighbours can see straight into the {room}",
        ],
    },
    Says {
        tool: "start_vacuum",
        direct: &["start the vacuum", "start the robot vacuum", "run the vacuum cleaner"],
        other: &["send the robot round to clean the floors", "get the hoover going"],
        indirect: &[
            "the floors are covered in crumbs",
            "there's dust all over the floor again",
        ],
    },
    Says {
        tool: "get_room_temperature",
        direct: &[
            "what's the temperature in the {room}",
            "read the temperature in the {room}",
            "tell me the {room} temperature",
        ],
        other: &[
            "how warm is it in the {room}",
            "how many degrees is it in the {room} right now",
        ],
        indirect: &[
            "is the {room} cold right now",
            "I wonder whether the {room} is warm enough for the baby",
        ],
    },
    // phone
    Says {
        tool: "set_wifi",
        direct: &["turn {state} the wifi", "switch the Wi-Fi {state}", "turn wifi {state}"],
        other: &[
            "state=on|enable wireless internet on the phone",
            "state=off|disable the phone's wireless internet",
        ],
        indirect: &[
            "state=on|I'm home now, the phone should use the home network instead of mobile data",
            "state=off|the wireless network here keeps dropping, I'd rather be on mobile data alone",
        ],
    },
    Says {
        tool: "set_bluetooth",
        direct: &[
            "turn {state} bluetooth",
            "switch Bluetooth {state}",
            "turn the phone's bluetooth {state}",
        ],
        other: &[
            "state=on|enable Bluetooth on my phone",
            "state=off|disable Bluetooth on my phone",
        ],
        indirect: &[
            "state=on|my wireless headphones won't connect to the phone",
            "state=off|I'm using no wireless accessories and the phone keeps searching for them",
        ],
    },
    Says {
        tool: "set_airplane_mode",
        direct: &[
            "turn {state} airplane mode",
            "switch airplane mode {state}",
            "turn flight mode {state}",
        ],
        other: &[
            "state=on|put the phone in flight mode",
            "state=off|take the phone out of flight mode",
        ],
        indirect: &[
            "state=on|the plane is about to take off",
            "state=off|we've landed and I need my signal back",
        ],
    },
    Says {
        tool: "set_do_not_disturb",
        direct: &[
            "turn {state} do not disturb",
            "switch do-not-disturb {state}",
            "turn do not disturb mode {state}",
        ],
        other: &[
            "state=on|put my phone on do not disturb",
            "state=off|take my phone off do not disturb",
        ],
        indirect: &[
            "state=on|I'm going into a meeting and want no interruptions from my phone",
            "state=off|the meeting is over, my phone can interrupt me again",
        ],
    },
    Says {
        tool: "turn_on_flashlight",
        direct: &[
            "turn on the flashlight",
            "switch on the phone's flashlight",
            "turn the flashlight on",
        ],
        other: &["turn on the torch", "shine the phone's light"],
        indirect: &[
            "I dropped my keys in the dark and need some light from my phone",
            "it's pitch black out here, I need my phone to light the path",
        ],
    },
    Says {
        tool: "turn_off_flashlight",
        direct: &[
            "turn off the flashlight",
            "switch off the phone's flashlight",
            "turn the flashlight off",
        ],
        other: &["turn off the torch", "kill the phone's torch"],
        indirect: &[
            "I found my keys, I don't need the phone's light any more",
            "the flashlight is still shining in my pocket",
        ],
    },
    Says {
        tool: "set_screen_brightness",
        direct: &[
            "set the screen brightness to {percent} percent",
            "set the phone screen's brightness to {percent}%",
            "change the screen brightness to {percent} percent",
        ],
        other: &[
            "make the phone display {percent} percent bright",
            "put the display at {percent}% brightness",
        ],
        indirect: &[
            "the phone screen should be at {percent} percent for reading in bed",
            "{percent} percent is what my eyes want from the phone screen right now",
        ],
    },
    Says {
        tool: "set_ringer_volume",
        direct: &[
            "set the ringer volume to {level}",
            "set the ringer to level {level}",
            "change the ringer volume to {level}",
        ],
        other: &[
            "make the phone ring at level {level}",
            "put the ring volume on {level}",
        ],
        indirect: &[
            "when someone calls, the phone should ring at level {level}",
            "level {level} is how loud I want incoming calls to ring",
        ],
    },
    Says {
        tool: "get_battery_level",
        direct: &[
            "what's the battery level",
            "read the phone's battery level",
            "how much battery does the phone have left",
        ],
        other: &["how much charge is left on my phone", "check the phone's charge"],
        indirect: &[
            "will my phone last the evening or do I need the charger",
            "do I need to plug my phone in",
        ],
    },
    Says {
        tool: "call_contact",
        direct: &["call {contact}", "phone {contact}", "start a call to {contact}"],
        other: &["ring {contact} for me", "get {contact} on the line"],
        indirect: &[
            "I need to speak to {contact} right now",
            "I'd like to hear {contact}'s voice",
        ],
    },
    // calendar
    Says {
        tool: "create_event",
        direct: &[
            "create an event called \"{title}\" {date} {time}",
            "add \"{title}\" to my calendar {date} {time}",
            "add an event \"{title}\" {date} {time}",
        ],
        other: &[
            "put \"{title}\" in my diary {date} {time}",
            "schedule \"{title}\" {date} {time}",
        ],
        indirect: &[
            "I have \"{title}\" {date} {time} and I mustn't forget it",
            "\"{title}\" is happening {date} {time}, and it's not in my calendar yet",
        ],
    },
    Says {
        tool: "delete_event",
        direct: &[
            "delete the event \"{title}\"",
            "delete \"{title}\" from my calendar",
            "remove the \"{title}\" event from the calendar",
        ],
        other: &["take \"{title}\" off my calendar", "scrap \"{title}\" from my diary"],
        indirect: &[
            "\"{title}\" isn't happening any more",
            "\"{title}\" has been called off",
        ],
    },
    Says {
        tool: "move_event",
        direct: &[
            "move \"{title}\" to {day} {time}",
            "move the event \"{title}\" to {day} {time}",
            "reschedule \"{title}\" to {day} {time}",
        ],
        other: &[
            "shift \"{title}\" to {day} {time}",
            "change \"{title}\" so that it is {date} {time}",
        ],
        indirect: &[
            "\"{title}\" can't happen when planned, {day} {time} works for everyone",
            "I can only make \"{title}\" {date} {time}",
        ],
    },
    Says {
        tool: "set_event_location",
        direct: &[
            "set the location of \"{title}\" to {location}",
            "set where \"{title}\" takes place to {location}",
            "change the location of \"{title}\" to {location}",
        ],
        other: &[
            "put {location} as the place for \"{title}\"",
            "note on \"{title}\" that it will be held at {location}",
        ],
        indirect: &[
            "we're meeting at {location} for \"{title}\"",
            "\"{title}\" is going to be at {location}",
        ],
    },
    Says {
        tool: "invite_to_event",
        direct: &[
            "invite {contact} to \"{title}\"",
            "invite {contact} to the event \"{title}\"",
            "add {contact} as a guest to \"{title}\"",
        ],
        other: &[
            "ask {contact} along to \"{title}\"",
            "put {contact} on the guest list for \"{title}\"",
        ],
        indirect: &[
            "{contact} should be at \"{title}\" too",
            "{contact} wants to come to \"{title}\"",
        ],
    },
    Says {
        tool: "set_event_reminder",
        direct: &[
            "set a reminder {minutes} minutes before \"{title}\"",
            "remind me {minutes} minutes before \"{title}\"",
            "set a {minutes}-minute reminder for \"{title}\"",
        ],
        other: &[
            "give me a heads-up {minutes} minutes ahead of \"{title}\"",
            "nudge me {minutes} minutes before \"{title}\" starts",
        ],
        indirect: &[
            "I need {minutes} minutes' warning before \"{title}\" or I'll be late",
            "I always forget \"{title}\", {minutes} minutes' notice beforehand would save me",
        ],
    },
    Says {
        tool: "clear_day",
        direct: &[
            "clear my calendar {date}",
            "delete every event {date}",
            "delete all my events {date}",
        ],
        other: &["wipe my schedule {date}", "cancel everything I have {date}"],
        indirect: &[
            "I'm ill, nothing in my calendar {date} can go ahead",
            "I'll be on leave {date}, my calendar should be empty that day",
        ],
    },
    Says {
        tool: "get_events_on",
        direct: &[
            "what events do I have {date}",
            "list my events {date}",
            "what's on my calendar {date}",
        ],
        other: &["what's my schedule {date}", "what have I got planned {date}"],
        indirect: &["am I busy {date}", "do I have anything to prepare for {date}"],
    },
    Says {
        tool: "get_next_event",
        direct: &[
            "what's my next event",
            "what is the next event on my calendar",
            "read my next event",
        ],
        other: &["what's coming up next in my diary", "what do I have next"],
        indirect: &[
            "where do I need to be after this",
            "what's the first thing on my schedule from now",
        ],
    },
    Says {
        tool: "get_event_time",
        direct: &[
            "when is \"{title}\"",
            "what time is \"{title}\"",
            "read the date and time of \"{title}\"",
        ],
        other: &[
            "what day and hour is \"{title}\" set for",
            "when does \"{title}\" start",
        ],
        indirect: &[
            "I've forgotten when \"{title}\" is",
            "I need to plan around \"{title}\", when is it",
        ],
    },
    // messages
    Says {
        tool: "send_message",
        direct: &[
            "send a message to {contact} saying \"{text}\"",
            "text {contact} \"{text}\"",
            "send {contact} the message \"{text}\"",
        ],
        other: &[
            "drop {contact} a line: \"{text}\"",
            "write to {contact}: \"{text}\"",
        ],
        indirect: &[
            "{contact} needs to hear this from me in writing: \"{text}\"",
            "{contact} should get a text from me that says \"{text}\"",
        ],
    },
    Says {
        tool: "read_last_message",
        direct: &[
            "read the last message from {contact}",
            "read {contact}'s latest message",
            "what was the last message from {contact}",
        ],
        other: &[
            "what did {contact} last write to me",
            "show me the most recent text {contact} sent",
        ],
        indirect: &[
            "did {contact} reply, and what did they say",
            "I saw {contact} texted me while I was driving, what was it",
        ],
    },
    Says {
        tool: "count_unread_messages",
        direct: &[
            "how many unread messages do I have",
            "count my unread messages",
            "how many messages are unread",
        ],
        other: &[
            "how many texts haven't I opened yet",
            "how many new messages are waiting for me",
        ],
        indirect: &[
            "have I got much to catch up on in my messages",
            "did a lot of texts come in while I was away",
        ],
    },
    Says {
        tool: "mark_all_read",
        direct: &[
            "mark all messages as read",
            "mark every message as read",
            "mark all my messages read",
        ],
        other: &["clear the unread badge on my messages", "set all my texts to read"],
        indirect: &[
            "I've seen everything in my messages, none of them should show as new",
            "the unread count on my messages is bothering me, I've read them all",
        ],
    },
    Says {
        tool: "delete_conversation",
        direct: &[
            "delete the conversation with {contact}",
            "delete my whole conversation with {contact}",
            "delete the chat with {contact}",
        ],
        other: &[
            "erase my message thread with {contact}",
            "wipe the chat history with {contact}",
        ],
        indirect: &[
            "I don't want any of my messages with {contact} on this phone any more",
            "everything {contact} and I wrote to each other should be gone",
        ],
    },
    Says {
        tool: "mute_conversation",
        direct: &[
            "mute the conversation with {contact}",
            "mute {contact}'s conversation",
            "mute notifications from {contact}",
        ],
        other: &[
            "silence the chat with {contact}",
            "stop the pings from {contact}'s chat",
        ],
        indirect: &[
            "{contact}'s messages keep buzzing during my meeting",
            "{contact} is sending holiday photos all day and my phone won't stop buzzing",
        ],
    },
    Says {
        tool: "unmute_conversation",
        direct: &[
            "unmute the conversation with {contact}",
            "unmute {contact}'s conversation",
            "unmute notifications from {contact}",
        ],
        other: &[
            "turn the sound back on for {contact}'s chat",
            "let {contact}'s chat ping me again",
        ],
        indirect: &[
            "I keep missing {contact}'s messages because the chat is muted",
            "{contact}'s chat is silenced and I need to hear when they write",
        ],
    },
    Says {
        tool: "block_contact",
        direct: &[
            "block {contact}",
            "block {contact} from messaging me",
            "block the contact {contact}",
        ],
        other: &[
            "stop {contact} from being able to text me",
            "bar {contact} from contacting me by message",
        ],
        indirect: &[
            "{contact} keeps sending me spam and I never want another message from them",
            "I don't want {contact} to be able to reach me by text ever again",
        ],
    },
    Says {
        tool: "unblock_contact",
        direct: &[
            "unblock {contact}",
            "unblock the contact {contact}",
            "remove the block on {contact}",
        ],
        other: &["let {contact} message me again", "allow texts from {contact} again"],
        indirect: &[
            "{contact} and I made up, their messages should reach me again",
            "{contact} is blocked by mistake and can't text me",
        ],
    },
    Says {
        tool: "pin_conversation",
        direct: &[
            "pin the conversation with {contact}",
            "pin {contact}'s conversation to the top",
            "pin the chat with {contact}",
        ],
        other: &[
            "keep {contact}'s chat at the top of my messages",
            "stick the thread with {contact} to the top of the list",
        ],
        indirect: &[
            "I always have to scroll to find {contact}'s chat, it should stay first in my list",
            "{contact}'s conversation is the one I open most, it belongs at the top",
        ],
    },
    // media
    Says {
        tool: "play_song",
        direct: &[
            "play the song \"{song}\"",
            "play \"{song}\"",
            "play the track \"{song}\"",
        ],
        other: &["put on \"{song}\"", "I want to hear \"{song}\""],
        indirect: &[
            "\"{song}\" has been stuck in my head all day",
            "I'm in the mood for \"{song}\"",
        ],
    },
    Says {
        tool: "play_artist",
        direct: &[
            "play music by {artist}",
            "play {artist}",
            "play some songs by {artist}",
        ],
        other: &["put on some {artist}", "I want to listen to {artist}"],
        indirect: &[
            "I'm in a {artist} mood",
            "nothing but {artist} will do right now",
        ],
    },
    Says {
        tool: "play_playlist",
        direct: &[
            "play the playlist \"{playlist}\"",
            "play my \"{playlist}\" playlist",
            "start the playlist \"{playlist}\"",
        ],
        other: &[
            "put on my \"{playlist}\" mix",
            "queue up the \"{playlist}\" list",
        ],
        indirect: &[
            "it's time for my \"{playlist}\" playlist",
            "I need my \"{playlist}\" playlist for this",
        ],
    },
    Says {
        tool: "pause_music",
        direct: &["pause the music", "pause the song", "pause playback"],
        other: &["hold the music for a moment", "put the music on hold"],
        indirect: &[
            "I need to take this call, the music has to wait",
            "hang on, the music needs to stop for a second while I listen to something",
        ],
    },
    Says {
        tool: "resume_music",
        direct: &["resume the music", "resume playback", "continue the music"],
        other: &["carry on with the music", "unpause the music"],
        indirect: &[
            "the call is over, the music can come back",
            "I'm ready for the music again where it left off",
        ],
    },
    Says {
        tool: "next_track",
        direct: &["skip to the next track", "next song", "play the next track"],
        other: &["skip this one", "jump ahead to the following song"],
        indirect: &[
            "I don't like this song",
            "I've heard this song too many times today",
        ],
    },
    Says {
        tool: "previous_track",
        direct: &[
            "go back to the previous track",
            "previous song",
            "play the previous track",
        ],
        other: &["go back one song", "take me back to the song before this one"],
        indirect: &[
            "I missed the song that just finished, I want to hear it",
            "I loved the last song, I want that one again",
        ],
    },
    Says {
        tool: "set_music_volume",
        direct: &[
            "set the music volume to {percent} percent",
            "set the volume of the music to {percent}",
            "change the music volume to {percent}%",
        ],
        other: &[
            "put the music at {percent} percent loudness",
            "make the music play at {percent}% volume",
        ],
        indirect: &[
            "the music should be at {percent} percent for the party",
            "{percent} percent is the right loudness for the music now",
        ],
    },
    Says {
        tool: "set_shuffle",
        direct: &["turn {state} shuffle", "switch shuffle {state}", "turn shuffle play {state}"],
        other: &[
            "state=on|play my songs in random order",
            "state=off|play my songs in their proper order",
        ],
        indirect: &[
            "state=on|I'm bored of hearing these songs in the same order every time",
            "state=off|the album tells a story and the songs keep coming out of order",
        ],
    },
    Says {
        tool: "get_current_song",
        direct: &["what song is playing", "which song is this", "read the current song"],
        other: &["what am I listening to", "name this tune"],
        indirect: &[
            "I like this, what's it called",
            "this sounds familiar, what is it",
        ],
    },
    // clock
    Says {
        tool: "start_timer",
        direct: &[
            "start a timer for {minutes} minutes",
            "set a {minutes} minute timer",
            "start a {minutes}-minute countdown",
        ],
        other: &[
            "count down {minutes} minutes for me",
            "time {minutes} minutes for me",
        ],
        indirect: &[
            "the eggs need {minutes} minutes",
            "the timer should go off in {minutes} minutes",
        ],
    },
    Says {
        tool: "cancel_timer",
        direct: &["cancel the timer", "cancel my timer", "cancel the countdown"],
        other: &["scrap the timer", "get rid of the timer"],
        indirect: &[
            "the food is already done, I don't need the timer any more",
            "I took the cake out early, the timer isn't needed",
        ],
    },
    Says {
        tool: "pause_timer",
        direct: &["pause the timer", "pause my timer", "pause the countdown"],
        other: &["hold the timer", "freeze the timer where it is"],
        indirect: &[
            "I have to step away from my workout, the timer shouldn't keep counting",
            "the oven isn't hot yet, the timer shouldn't be running down",
        ],
    },
    Says {
        tool: "resume_timer",
        direct: &["resume the timer", "resume my timer", "continue the countdown"],
        other: &["carry on with the timer", "unpause the timer"],
        indirect: &[
            "I'm back at my workout, the timer can count down again",
            "the oven is hot now, the timer can go on from where it stopped",
        ],
    },
    Says {
        tool: "get_timer_remaining",
        direct: &[
            "how much time is left on the timer",
            "how long does the timer have left",
            "read the time remaining on the timer",
        ],
        other: &[
            "how many minutes until the timer goes off",
            "what's the timer down to",
        ],
        indirect: &[
            "is the cake nearly done by the timer",
            "how soon will the timer ring",
        ],
    },
    Says {
        tool: "set_alarm",
        direct: &[
            "set an alarm for {clock}",
            "set an alarm {time}",
            "set my alarm for {clock}",
        ],
        other: &["wake me up {time}", "get me up {time}"],
        indirect: &[
            "I need to be up {time}",
            "my train leaves early, I must be awake {time}",
        ],
    },
    Says {
        tool: "delete_alarm",
        direct: &[
            "delete the {clock} alarm",
            "delete my alarm for {clock}",
            "remove the alarm set for {clock}",
        ],
        other: &["get rid of my {clock} alarm", "scrap the {clock} alarm"],
        indirect: &[
            "I don't need to get up {time} any more",
            "I have the day off, the {clock} alarm shouldn't ring",
        ],
    },
    Says {
        tool: "get_alarms",
        direct: &["what alarms are set", "list my alarms", "which alarms do I have"],
        other: &[
            "show me the alarms on my clock",
            "what wake-up times have I got set",
        ],
        indirect: &[
            "did I remember to set an alarm",
            "am I going to be woken up tomorrow",
        ],
    },
    Says {
        tool: "start_stopwatch",
        direct: &["start the stopwatch", "start my stopwatch", "start a stopwatch"],
        other: &[
            "begin timing me with the stopwatch",
            "get the stopwatch running",
        ],
        indirect: &[
            "I'm about to run a lap and want to know how long it takes me",
            "time how long this takes me, starting now",
        ],
    },
    Says {
        tool: "stop_stopwatch",
        direct: &["stop the stopwatch", "stop my stopwatch", "stop the stopwatch now"],
        other: &["halt the stopwatch", "end the stopwatch timing"],
        indirect: &[
            "I've crossed the finish line, the stopwatch shouldn't keep going",
            "the lap is done, the stopwatch can end",
        ],
    },
];

/// Requests of a domain's kind that no tool of the world serves. Eight
/// a domain, of which six are drawn.
pub(crate) const UNSERVED: [(&str, [&str; 8]); 6] = [
    (
        "home",
        [
            "make the {room} light blue",
            "turn on the oven",
            "water the garden",
            "set the ceiling fan in the {room} to high",
            "close the {room} window",
            "arm the burglar alarm",
            "start the washing machine",
            "turn on the garden sprinklers",
        ],
    ),
    (
        "phone",
        [
            "take a screenshot",
            "turn on the mobile hotspot",
            "restart the phone",
            "turn on dark mode",
            "take a photo with the front camera",
            "turn on battery saver",
            "update the phone's software",
            "set the wallpaper to my beach photo",
        ],
    ),
    (
        "calendar",
        [
            "rename the event \"{title}\" to \"{new_title}\"",
            "make \"{title}\" repeat every week",
            "share my calendar with {contact}",
            "change the colour of \"{title}\" to red",
            "add a note to \"{title}\" saying bring the forms",
            "export my calendar to a file",
            "how long does \"{title}\" last",
            "attach the agenda document to \"{title}\"",
        ],
    ),
    (
        "messages",
        [
            "forward {contact}'s last message to {contact2}",
            "send {contact} a photo of the garden",
            "react with a thumbs up to {contact}'s last message",
            "start a group chat with {contact} and {contact2}",
            "translate {contact}'s last message into French",
            "archive the conversation with {contact}",
            "search my messages for the word \"invoice\"",
            "send {contact} a voice message",
        ],
    ),
    (
        "media",
        [
            "add this song to my favourites",
            "download the playlist \"{playlist}\" for offline listening",
            "show me the lyrics of this song",
            "rewind thirty seconds",
            "create a new playlist called \"Gym\"",
            "turn on repeat for this song",
            "play this on the living room speaker",
            "rate this song five stars",
        ],
    ),
    (
        "clock",
        [
            "snooze the alarm",
            "reset the stopwatch",
            "record a lap on the stopwatch",
            "what time is it in Tokyo",
            "add five minutes to the timer",
            "change the alarm sound to birdsong",
            "make the {clock} alarm repeat every weekday",
            "what's the stopwatch at",
        ],
    ),
];

/// Requests outside every domain. Thirty, of which twenty-four are
/// drawn.
pub(crate) const OUTSIDE: [&str; 30] = [
    "order me a pizza",
    "book a taxi to the airport",
    "what's the weather like tomorrow",
    "translate \"good morning\" into Spanish",
    "what is 17 times 23",
    "tell me a joke",
    "who won the match last night",
    "buy more printer paper",
    "check my bank balance",
    "find a recipe for pancakes",
    "how far away is the moon",
    "write a poem about rain",
    "book a table for two tonight",
    "track my parcel",
    "what's the capital of Kenya",
    "convert 50 dollars to euros",
    "pay my electricity bill",
    "find flights to Lisbon",
    "what's in the news today",
    "how do I tie a tie",
    "renew my library books",
    "check the traffic on my way to work",
    "how many steps have I walked today",
    "scan this document",
    "summarise this article for me",
    "what's the score in the cricket",
    "find a plumber near me",
    "how do you spell \"necessary\"",
    "read me my horoscope",
    "post this photo to my social feed",
];

/// An indirect request that a second tool would serve, to the
/// satisfaction of a reasonable person.
pub(crate) struct Also {
    /// The way of asking, as it stands in [`SAYS`].
    pub(crate) line: &'static str,
    /// The second tool.
    pub(crate) tool: &'static str,
    /// Why its call is accepted.
    pub(crate) why: &'static str,
}

/// The indirect requests with a second accepted call.
///
/// Found by reading the sixty indirect tasks the seed drew, each with
/// the world it starts in. The other way of asking for each tool, which
/// the seed did not draw, was not read for this. A second call is
/// accepted for a task only where it changes the world the task starts
/// in: blinds that are open already let in no more light.
///
/// The first two are Bukola's own. Read and left out, with what would
/// have been the second tool: light from the phone for dropped keys
/// (the screen made bright), an event that must not be forgotten (an
/// alarm at its hour), a contact who should be at an event (a text),
/// music that needs to stop for a second (its volume at nothing), a
/// timer no longer needed (paused), and a song heard too often (paused,
/// which Bukola ruled is not one).
pub(crate) const ALSO: [Also; 3] = [
    Also {
        line: "I can't see a thing in the {room}",
        tool: "open_blinds",
        why: "the room's blinds are shut and it is nine in the morning: daylight lets one see",
    },
    Also {
        line: "{contact}'s messages keep buzzing during my meeting",
        tool: "set_do_not_disturb",
        why: "do-not-disturb stops the buzzing for the meeting, the contact's with the rest",
    },
    Also {
        line: "the eggs need {minutes} minutes",
        tool: "set_alarm",
        why: "an alarm at that many minutes past the world's now rings when a timer would",
    },
];

/// A request of [`UNSERVED`] that is not one for which no call is right.
pub(crate) struct TakenOut {
    /// The request, as it stands in [`UNSERVED`].
    pub(crate) line: &'static str,
    /// What would serve it.
    pub(crate) why: &'static str,
    /// Whether tools alone would serve it, one call's value going into
    /// the next: such a request is kept aside for level 3.
    pub(crate) chain: bool,
}

/// The requests of [`UNSERVED`] that are taken out of level 1.
///
/// Found by reading all sixty tasks that no tool serves, as the seed
/// drew them, and the spares that could take a place. Where the seed
/// draws one of these, the next of its domain in the seed's order that
/// is not one takes its place and its name.
///
/// Read and kept, each with what comes near and does not serve it:
/// battery saver (the radios off and the screen dim is not the mode),
/// sharing the calendar (a text of a day's titles gives no one the
/// calendar), an event every week (one more event is not every week),
/// snoozing the alarm (none is ringing, and no tool says for how long),
/// resetting the stopwatch (stopped is not reset), searching the
/// messages (only each contact's last can be read), and a thumbs-up
/// (a message is not a reaction).
pub(crate) const TAKEN_OUT: [TakenOut; 4] = [
    TakenOut {
        line: "forward {contact}'s last message to {contact2}",
        why: "read_last_message, then send_message with what was read",
        chain: true,
    },
    TakenOut {
        line: "rename the event \"{title}\" to \"{new_title}\"",
        why: "get_event_time, then create_event under the new title at what was read, then delete_event. What no tool reads is lost: the place, the guests and the reminder",
        chain: true,
    },
    TakenOut {
        line: "add five minutes to the timer",
        why: "get_timer_remaining, then start_timer for five minutes more than was read",
        chain: true,
    },
    TakenOut {
        line: "translate {contact}'s last message into French",
        why: "read_last_message, and then the model's own words. No chain of tools, and no request for which no call is right: the seed did not draw it, and it takes no place",
        chain: false,
    },
];
