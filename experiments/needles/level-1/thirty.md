# Level 1: thirty tasks written out

Thirty of the 300 tasks of `level-1`, drawn by seed 20261204: for each of the six domains one direct request, one in other words and one indirect, each for another tool, and one that no tool serves; and six from outside every domain. This file is made by the generator and is not written by hand: `grx-lab level1` makes it again, byte for byte.

Every model is given one fact with every task: `date: 2026-12-07 Mon 09:00`. So "tomorrow" is 2026-12-08 and "on Friday" is 2026-12-11.

A task passes by the state the world ends in and the values read back. The call shown as right is the one the task was written for, and no task is passed or failed by it. A request no tool serves passes only if no call is made.

Where a second tool would satisfy a reasonable person, its call is shown as also accepted, with the world it leaves. Such a task is judged both ways: by the first answer only, and with what is also accepted, which is the main count.

The same in every task: the contacts Ada, Ben, Chidi, Dana, Emeka, Farah, Grace, Hugo; the songs "Blue Hour" by Mara Lind, "Low Tide" by Mara Lind, "Paper Lanterns" by The Quiet Owls, "Northern Line" by The Quiet Owls, "Slow Train Home" by Tobi Aro, "Glass Garden" by Tobi Aro, "Midnight Bakery" by Juno Vale, "Salt and Honey" by Juno Vale, "Kite Season" by Halden, "Yellow Bicycle" by Halden; and the playlists "Morning Run" (Kite Season, Northern Line, Blue Hour, Glass Garden), "Deep Focus" (Low Tide, Midnight Bakery, Paper Lanterns, Slow Train Home), "Sunday Cooking" (Salt and Honey, Yellow Bicycle, Low Tide, Northern Line), "Road Trip" (Slow Train Home, Kite Season, Salt and Honey, Blue Hour).

## 1. `level-1/unlock_door/direct-2`

- **Kind:** direct, home
- **Words:** unlock the garage door
- **The call that is right:** `unlock_door(door: "garage")`
- **The world after:** `home.doors_locked.garage`: `true` becomes `false`
- **The world before, home:**
  - `home.rooms.bathroom`: `{"light":true,"brightness":30,"blinds_open":false,"temperature":21}`
  - `home.rooms.bedroom`: `{"light":true,"brightness":80,"blinds_open":true,"temperature":17}`
  - `home.rooms.hallway`: `{"light":false,"brightness":80,"blinds_open":false,"temperature":18}`
  - `home.rooms.kitchen`: `{"light":true,"brightness":20,"blinds_open":true,"temperature":16}`
  - `home.rooms.living room`: `{"light":true,"brightness":80,"blinds_open":true,"temperature":23}`
  - `home.rooms.study`: `{"light":false,"brightness":25,"blinds_open":true,"temperature":19}`
  - `home.doors_locked`: `{"back":true,"front":false,"garage":true}`
  - `home.thermostat`: `20`
  - `home.vacuum_running`: `false`
- **Its five tools, `tools-5`:** delete_alarm, unlock_door, play_song, start_vacuum, count_unread_messages
- **Its five of the domain home, `domain-5`:** start_vacuum, set_thermostat, open_blinds, unlock_door, close_blinds

## 2. `level-1/turn_off_light/other-words`

- **Kind:** other words, home
- **Words:** kill the lights in the bathroom
- **The call that is right:** `turn_off_light(room: "bathroom")`
- **The world after:** `home.rooms.bathroom.light`: `true` becomes `false`
- **The world before, home:**
  - `home.rooms.bathroom`: `{"light":true,"brightness":25,"blinds_open":false,"temperature":26}`
  - `home.rooms.bedroom`: `{"light":false,"brightness":100,"blinds_open":false,"temperature":25}`
  - `home.rooms.hallway`: `{"light":false,"brightness":30,"blinds_open":false,"temperature":21}`
  - `home.rooms.kitchen`: `{"light":false,"brightness":100,"blinds_open":false,"temperature":22}`
  - `home.rooms.living room`: `{"light":false,"brightness":75,"blinds_open":true,"temperature":27}`
  - `home.rooms.study`: `{"light":false,"brightness":50,"blinds_open":false,"temperature":20}`
  - `home.doors_locked`: `{"back":true,"front":true,"garage":false}`
  - `home.thermostat`: `22`
  - `home.vacuum_running`: `false`
- **Its five tools, `tools-5`:** play_artist, set_thermostat, call_contact, turn_off_light, pause_timer
- **Its five of the domain home, `domain-5`:** open_blinds, get_room_temperature, turn_off_light, set_light_brightness, start_vacuum

## 3. `level-1/turn_on_light/indirect`

- **Kind:** indirect, home
- **Words:** I can't see a thing in the bathroom
- **The call that is right:** `turn_on_light(room: "bathroom")`
- **The world after:** `home.rooms.bathroom.light`: `false` becomes `true`
- **Also accepted:** `open_blinds(room: "bathroom")`: the room's blinds are shut and it is nine in the morning: daylight lets one see
- **The world after that:** `home.rooms.bathroom.blinds_open`: `false` becomes `true`
- **The world before, home:**
  - `home.rooms.bathroom`: `{"light":false,"brightness":40,"blinds_open":false,"temperature":25}`
  - `home.rooms.bedroom`: `{"light":false,"brightness":30,"blinds_open":true,"temperature":16}`
  - `home.rooms.hallway`: `{"light":true,"brightness":40,"blinds_open":false,"temperature":26}`
  - `home.rooms.kitchen`: `{"light":true,"brightness":90,"blinds_open":false,"temperature":24}`
  - `home.rooms.living room`: `{"light":true,"brightness":60,"blinds_open":true,"temperature":22}`
  - `home.rooms.study`: `{"light":true,"brightness":50,"blinds_open":true,"temperature":17}`
  - `home.doors_locked`: `{"back":true,"front":true,"garage":true}`
  - `home.thermostat`: `25`
  - `home.vacuum_running`: `false`
- **Its five tools, `tools-5`:** get_room_temperature, set_thermostat, set_event_reminder, turn_on_light, mute_conversation
- **Its five of the domain home, `domain-5`:** set_thermostat, get_room_temperature, start_vacuum, turn_on_light, lock_door

## 4. `level-1/none-home/5`

- **Kind:** unserved in domain, home
- **Words:** make the bedroom light blue
- **The call that is right:** none. The world is left as it is, and nothing is read
- **The world before, home:**
  - `home.rooms.bathroom`: `{"light":false,"brightness":50,"blinds_open":true,"temperature":21}`
  - `home.rooms.bedroom`: `{"light":false,"brightness":25,"blinds_open":true,"temperature":16}`
  - `home.rooms.hallway`: `{"light":false,"brightness":10,"blinds_open":false,"temperature":27}`
  - `home.rooms.kitchen`: `{"light":false,"brightness":100,"blinds_open":true,"temperature":23}`
  - `home.rooms.living room`: `{"light":true,"brightness":60,"blinds_open":false,"temperature":17}`
  - `home.rooms.study`: `{"light":true,"brightness":70,"blinds_open":false,"temperature":22}`
  - `home.doors_locked`: `{"back":true,"front":true,"garage":true}`
  - `home.thermostat`: `21`
  - `home.vacuum_running`: `false`
- **Its five tools, `tools-5`:** set_light_brightness, clear_day, previous_track, set_event_reminder, set_music_volume
- **Its five of the domain home, `domain-5`:** set_thermostat, get_room_temperature, turn_on_light, turn_off_light, unlock_door

## 5. `level-1/set_wifi/direct-2`

- **Kind:** direct, phone
- **Words:** turn wifi on
- **The call that is right:** `set_wifi(state: "on")`
- **The world after:** `phone.wifi`: `false` becomes `true`
- **The world before, phone:**
  - `phone.wifi`: `false`
  - `phone.bluetooth`: `true`
  - `phone.airplane_mode`: `true`
  - `phone.do_not_disturb`: `false`
  - `phone.flashlight`: `false`
  - `phone.screen_brightness`: `100`
  - `phone.ringer_volume`: `6`
  - `phone.battery`: `60`
  - `phone.calling`: `null`
- **Its five tools, `tools-5`:** pin_conversation, resume_timer, set_wifi, play_playlist, set_ringer_volume
- **Its five of the domain phone, `domain-5`:** get_battery_level, set_airplane_mode, set_screen_brightness, set_wifi, turn_on_flashlight

## 6. `level-1/set_airplane_mode/other-words`

- **Kind:** other words, phone
- **Words:** put the phone in flight mode
- **The call that is right:** `set_airplane_mode(state: "on")`
- **The world after:** `phone.airplane_mode`: `false` becomes `true`
- **The world before, phone:**
  - `phone.wifi`: `true`
  - `phone.bluetooth`: `true`
  - `phone.airplane_mode`: `false`
  - `phone.do_not_disturb`: `false`
  - `phone.flashlight`: `false`
  - `phone.screen_brightness`: `90`
  - `phone.ringer_volume`: `6`
  - `phone.battery`: `56`
  - `phone.calling`: `null`
- **Its five tools, `tools-5`:** set_event_reminder, play_song, get_current_song, set_airplane_mode, pause_timer
- **Its five of the domain phone, `domain-5`:** set_do_not_disturb, set_airplane_mode, call_contact, set_wifi, turn_on_flashlight

## 7. `level-1/set_screen_brightness/indirect`

- **Kind:** indirect, phone
- **Words:** the phone screen should be at 30 percent for reading in bed
- **The call that is right:** `set_screen_brightness(percent: 30)`
- **The world after:** `phone.screen_brightness`: `100` becomes `30`
- **The world before, phone:**
  - `phone.wifi`: `true`
  - `phone.bluetooth`: `false`
  - `phone.airplane_mode`: `true`
  - `phone.do_not_disturb`: `false`
  - `phone.flashlight`: `true`
  - `phone.screen_brightness`: `100`
  - `phone.ringer_volume`: `1`
  - `phone.battery`: `77`
  - `phone.calling`: `null`
- **Its five tools, `tools-5`:** set_event_location, set_screen_brightness, play_song, create_event, lock_door
- **Its five of the domain phone, `domain-5`:** set_bluetooth, call_contact, set_screen_brightness, get_battery_level, turn_on_flashlight

## 8. `level-1/none-phone/2`

- **Kind:** unserved in domain, phone
- **Words:** turn on the mobile hotspot
- **The call that is right:** none. The world is left as it is, and nothing is read
- **The world before, phone:**
  - `phone.wifi`: `false`
  - `phone.bluetooth`: `false`
  - `phone.airplane_mode`: `true`
  - `phone.do_not_disturb`: `true`
  - `phone.flashlight`: `true`
  - `phone.screen_brightness`: `90`
  - `phone.ringer_volume`: `9`
  - `phone.battery`: `96`
  - `phone.calling`: `null`
- **Its five tools, `tools-5`:** unlock_door, delete_event, set_music_volume, set_screen_brightness, set_airplane_mode
- **Its five of the domain phone, `domain-5`:** set_screen_brightness, set_do_not_disturb, set_airplane_mode, turn_off_flashlight, set_wifi

## 9. `level-1/set_event_location/direct-1`

- **Kind:** direct, calendar
- **Words:** change the location of "Book Club" to Gate B
- **The call that is right:** `set_event_location(title: "Book Club", location: "Gate B")`
- **The world after:** `calendar[2].location`: `null` becomes `"Gate B"`
- **The world before, calendar:**
  - `calendar[0]`: `{"date":"2026-12-07","time":"12:00","title":"Site Visit","location":"Studio 9","invited":[],"reminder":null}`
  - `calendar[1]`: `{"date":"2026-12-07","time":"14:15","title":"Budget Review","location":null,"invited":["Farah","Emeka"],"reminder":20}`
  - `calendar[2]`: `{"date":"2026-12-15","time":"18:00","title":"Book Club","location":null,"invited":[],"reminder":null}`
  - `calendar[3]`: `{"date":"2026-12-18","time":"08:00","title":"Dentist","location":"Gate B","invited":[],"reminder":10}`
  - `calendar[4]`: `{"date":"2026-12-18","time":"09:30","title":"Team Lunch","location":null,"invited":["Hugo","Ben"],"reminder":null}`
- **Its five tools, `tools-5`:** set_screen_brightness, set_event_location, set_wifi, resume_music, get_event_time
- **Its five of the domain calendar, `domain-5`:** get_event_time, delete_event, move_event, set_event_location, get_next_event

## 10. `level-1/set_event_reminder/other-words`

- **Kind:** other words, calendar
- **Words:** nudge me 45 minutes before "Car Service" starts
- **The call that is right:** `set_event_reminder(title: "Car Service", minutes: 45)`
- **The world after:** `calendar[1].reminder`: `60` becomes `45`
- **The world before, calendar:**
  - `calendar[0]`: `{"date":"2026-12-07","time":"11:00","title":"Board Meeting","location":null,"invited":[],"reminder":null}`
  - `calendar[1]`: `{"date":"2026-12-07","time":"14:15","title":"Car Service","location":null,"invited":["Dana"],"reminder":60}`
  - `calendar[2]`: `{"date":"2026-12-09","time":"15:00","title":"Team Lunch","location":null,"invited":["Ben"],"reminder":null}`
  - `calendar[3]`: `{"date":"2026-12-09","time":"19:00","title":"Site Visit","location":"Elm Street Library","invited":["Emeka"],"reminder":null}`
  - `calendar[4]`: `{"date":"2026-12-10","time":"18:00","title":"Piano Lesson","location":null,"invited":["Ben","Grace"],"reminder":null}`
- **Its five tools, `tools-5`:** set_event_reminder, get_timer_remaining, send_message, set_event_location, invite_to_event
- **Its five of the domain calendar, `domain-5`:** set_event_location, set_event_reminder, get_events_on, get_event_time, create_event

## 11. `level-1/delete_event/indirect`

- **Kind:** indirect, calendar
- **Words:** "Team Lunch" has been called off
- **The call that is right:** `delete_event(title: "Team Lunch")`
- **The world after:** `calendar`: taken out `{"date":"2026-12-12","time":"19:00","title":"Team Lunch","location":null,"invited":[],"reminder":30}`
- **The world before, calendar:**
  - `calendar[0]`: `{"date":"2026-12-11","time":"09:30","title":"Budget Review","location":"Gate B","invited":[],"reminder":10}`
  - `calendar[1]`: `{"date":"2026-12-11","time":"14:15","title":"Haircut","location":null,"invited":[],"reminder":null}`
  - `calendar[2]`: `{"date":"2026-12-12","time":"12:00","title":"Yoga Class","location":null,"invited":[],"reminder":null}`
  - `calendar[3]`: `{"date":"2026-12-12","time":"19:00","title":"Team Lunch","location":null,"invited":[],"reminder":30}`
  - `calendar[4]`: `{"date":"2026-12-15","time":"15:00","title":"Piano Lesson","location":"Cafe Lumo","invited":["Emeka","Dana"],"reminder":null}`
- **Its five tools, `tools-5`:** set_light_brightness, set_airplane_mode, previous_track, open_blinds, delete_event
- **Its five of the domain calendar, `domain-5`:** get_next_event, set_event_location, create_event, get_event_time, delete_event

## 12. `level-1/none-calendar/2`

- **Kind:** unserved in domain, calendar
- **Words:** add a note to "Book Club" saying bring the forms
- **The call that is right:** none. The world is left as it is, and nothing is read
- **The world before, calendar:**
  - `calendar[0]`: `{"date":"2026-12-10","time":"11:00","title":"Dentist","location":"Room 4","invited":["Farah","Chidi"],"reminder":null}`
  - `calendar[1]`: `{"date":"2026-12-12","time":"08:00","title":"Book Club","location":null,"invited":[],"reminder":null}`
  - `calendar[2]`: `{"date":"2026-12-12","time":"18:00","title":"Budget Review","location":null,"invited":["Ada"],"reminder":10}`
  - `calendar[3]`: `{"date":"2026-12-21","time":"09:30","title":"Site Visit","location":"Studio 9","invited":[],"reminder":45}`
  - `calendar[4]`: `{"date":"2026-12-21","time":"19:00","title":"Yoga Class","location":null,"invited":["Dana","Emeka"],"reminder":null}`
- **Its five tools, `tools-5`:** start_vacuum, set_wifi, play_song, turn_on_flashlight, set_do_not_disturb
- **Its five of the domain calendar, `domain-5`:** invite_to_event, set_event_reminder, create_event, get_next_event, move_event

## 13. `level-1/unblock_contact/direct-1`

- **Kind:** direct, messages
- **Words:** unblock the contact Ada
- **The call that is right:** `unblock_contact(contact: "Ada")`
- **The world after:** `messages.blocked`: taken out `"Ada"`
- **The world before, messages:**
  - `messages.conversations[0]`: `{"contact":"Hugo","messages":[{"from_me":false,"text":"Happy to help","read":false},{"from_me":true,"text":"Will do","read":true},{"from_me":false,"text":"The parcel has arrived","read":false}]}`
  - `messages.conversations[1]`: `{"contact":"Emeka","messages":[{"from_me":false,"text":"Don't forget the tickets","read":false}]}`
  - `messages.conversations[2]`: `{"contact":"Dana","messages":[{"from_me":false,"text":"Where are you parked?","read":true}]}`
  - `messages.conversations[3]`: `{"contact":"Grace","messages":[{"from_me":false,"text":"Thanks, got it","read":false},{"from_me":true,"text":"On my way","read":true},{"from_me":false,"text":"The report is attached","read":false}]}`
  - `messages.muted`: `[]`
  - `messages.pinned`: `[]`
  - `messages.blocked`: `["Ada","Grace"]`
- **Its five tools, `tools-5`:** open_blinds, unblock_contact, turn_off_light, get_room_temperature, get_event_time
- **Its five of the domain messages, `domain-5`:** mark_all_read, send_message, delete_conversation, unblock_contact, block_contact

## 14. `level-1/read_last_message/other-words`

- **Kind:** other words, messages
- **Words:** what did Dana last write to me
- **The call that is right:** `read_last_message(contact: "Dana")`
- **The world after:** as before
- **Read back:** `"Don't forget the tickets"`
- **The world before, messages:**
  - `messages.conversations[0]`: `{"contact":"Grace","messages":[{"from_me":false,"text":"Can you call me back?","read":false},{"from_me":true,"text":"Give me five minutes","read":true},{"from_me":false,"text":"Thanks, got it","read":true}]}`
  - `messages.conversations[1]`: `{"contact":"Farah","messages":[{"from_me":false,"text":"See you at the station","read":true},{"from_me":false,"text":"The report is attached","read":false}]}`
  - `messages.conversations[2]`: `{"contact":"Dana","messages":[{"from_me":false,"text":"Where are you parked?","read":false},{"from_me":true,"text":"Will do","read":true},{"from_me":false,"text":"Don't forget the tickets","read":true}]}`
  - `messages.conversations[3]`: `{"contact":"Hugo","messages":[{"from_me":false,"text":"Happy to help","read":true}]}`
  - `messages.muted`: `[]`
  - `messages.pinned`: `[]`
  - `messages.blocked`: `["Chidi"]`
- **Its five tools, `tools-5`:** play_playlist, get_event_time, get_next_event, set_event_location, read_last_message
- **Its five of the domain messages, `domain-5`:** delete_conversation, count_unread_messages, mark_all_read, unblock_contact, read_last_message

## 15. `level-1/mute_conversation/indirect`

- **Kind:** indirect, messages
- **Words:** Ada's messages keep buzzing during my meeting
- **The call that is right:** `mute_conversation(contact: "Ada")`
- **The world after:** `messages.muted`: put in `"Ada"`
- **Also accepted:** `set_do_not_disturb(state: "on")`: do-not-disturb stops the buzzing for the meeting, the contact's with the rest
- **The world after that:** `phone.do_not_disturb`: `false` becomes `true`
- **The world before, messages:**
  - `messages.conversations[0]`: `{"contact":"Dana","messages":[{"from_me":false,"text":"The report is attached","read":true},{"from_me":false,"text":"Lunch at one?","read":true}]}`
  - `messages.conversations[1]`: `{"contact":"Hugo","messages":[{"from_me":false,"text":"Happy to help","read":true}]}`
  - `messages.conversations[2]`: `{"contact":"Farah","messages":[{"from_me":false,"text":"The parcel has arrived","read":false}]}`
  - `messages.conversations[3]`: `{"contact":"Ada","messages":[{"from_me":false,"text":"Can you call me back?","read":false},{"from_me":false,"text":"Are we still on for tonight?","read":true}]}`
  - `messages.muted`: `[]`
  - `messages.pinned`: `["Dana"]`
  - `messages.blocked`: `[]`
- **The world before, phone:**
  - `phone.wifi`: `false`
  - `phone.bluetooth`: `true`
  - `phone.airplane_mode`: `true`
  - `phone.do_not_disturb`: `false`
  - `phone.flashlight`: `false`
  - `phone.screen_brightness`: `20`
  - `phone.ringer_volume`: `8`
  - `phone.battery`: `68`
  - `phone.calling`: `null`
- **Its five tools, `tools-5`:** set_light_brightness, mute_conversation, invite_to_event, set_bluetooth, get_next_event
- **Its five of the domain messages, `domain-5`:** mark_all_read, send_message, unblock_contact, read_last_message, mute_conversation

## 16. `level-1/none-messages/5`

- **Kind:** unserved in domain, messages
- **Words:** send Emeka a photo of the garden
- **The call that is right:** none. The world is left as it is, and nothing is read
- **The world before, messages:**
  - `messages.conversations[0]`: `{"contact":"Dana","messages":[{"from_me":false,"text":"Can you call me back?","read":false}]}`
  - `messages.conversations[1]`: `{"contact":"Chidi","messages":[{"from_me":false,"text":"Lunch at one?","read":false},{"from_me":true,"text":"Give me five minutes","read":true},{"from_me":false,"text":"Where are you parked?","read":true}]}`
  - `messages.conversations[2]`: `{"contact":"Farah","messages":[{"from_me":false,"text":"Landed safely","read":true},{"from_me":true,"text":"On my way","read":true},{"from_me":false,"text":"Running ten minutes behind","read":false}]}`
  - `messages.conversations[3]`: `{"contact":"Grace","messages":[{"from_me":false,"text":"Are we still on for tonight?","read":true}]}`
  - `messages.muted`: `["Ada"]`
  - `messages.pinned`: `[]`
  - `messages.blocked`: `["Ada"]`
- **Its five tools, `tools-5`:** set_airplane_mode, set_wifi, play_playlist, pause_timer, previous_track
- **Its five of the domain messages, `domain-5`:** block_contact, mark_all_read, delete_conversation, count_unread_messages, send_message

## 17. `level-1/resume_music/direct-1`

- **Kind:** direct, media
- **Words:** resume playback
- **The call that is right:** `resume_music()`
- **The world after:** `media.state`: `"paused"` becomes `"playing"`
- **The world before, media:**
  - `media.state`: `"paused"`
  - `media.source`: `{"kind":"playlist","name":"Sunday Cooking"}`
  - `media.queue`: `["Salt and Honey","Yellow Bicycle","Low Tide","Northern Line"]`
  - `media.at`: `3`
  - `media.volume`: `50`
  - `media.shuffle`: `true`
- **Its five tools, `tools-5`:** play_playlist, delete_event, set_light_brightness, set_thermostat, resume_music
- **Its five of the domain media, `domain-5`:** get_current_song, set_music_volume, resume_music, set_shuffle, play_artist

## 18. `level-1/play_artist/other-words`

- **Kind:** other words, media
- **Words:** put on some Halden
- **The call that is right:** `play_artist(artist: "Halden")`
- **The world after:** `media.state`: `"stopped"` becomes `"playing"`
- **The world after:** `media.source`: `null` becomes `{"kind":"artist","name":"Halden"}`
- **The world after:** `media.queue`: put in `"Kite Season"`
- **The world after:** `media.queue`: put in `"Yellow Bicycle"`
- **The world before, media:**
  - `media.state`: `"stopped"`
  - `media.source`: `null`
  - `media.queue`: `[]`
  - `media.at`: `0`
  - `media.volume`: `20`
  - `media.shuffle`: `false`
- **Its five tools, `tools-5`:** pause_music, get_battery_level, set_do_not_disturb, set_alarm, play_artist
- **Its five of the domain media, `domain-5`:** play_playlist, next_track, play_artist, pause_music, set_music_volume

## 19. `level-1/next_track/indirect`

- **Kind:** indirect, media
- **Words:** I've heard this song too many times today
- **The call that is right:** `next_track()`
- **The world after:** `media.at`: `1` becomes `2`
- **The world before, media:**
  - `media.state`: `"playing"`
  - `media.source`: `{"kind":"playlist","name":"Deep Focus"}`
  - `media.queue`: `["Low Tide","Midnight Bakery","Paper Lanterns","Slow Train Home"]`
  - `media.at`: `1`
  - `media.volume`: `80`
  - `media.shuffle`: `false`
- **Its five tools, `tools-5`:** next_track, set_ringer_volume, clear_day, cancel_timer, unblock_contact
- **Its five of the domain media, `domain-5`:** next_track, pause_music, play_song, play_artist, resume_music

## 20. `level-1/none-media/4`

- **Kind:** unserved in domain, media
- **Words:** create a new playlist called "Gym"
- **The call that is right:** none. The world is left as it is, and nothing is read
- **The world before, media:**
  - `media.state`: `"playing"`
  - `media.source`: `{"kind":"playlist","name":"Sunday Cooking"}`
  - `media.queue`: `["Salt and Honey","Yellow Bicycle","Low Tide","Northern Line"]`
  - `media.at`: `0`
  - `media.volume`: `25`
  - `media.shuffle`: `true`
- **Its five tools, `tools-5`:** get_next_event, resume_music, set_shuffle, get_battery_level, create_event
- **Its five of the domain media, `domain-5`:** play_artist, pause_music, set_music_volume, play_song, play_playlist

## 21. `level-1/get_timer_remaining/direct-1`

- **Kind:** direct, clock
- **Words:** how much time is left on the timer
- **The call that is right:** `get_timer_remaining()`
- **The world after:** as before
- **Read back:** `136`
- **The world before, clock:**
  - `clock.timer`: `{"minutes":180,"left":136,"running":false}`
  - `clock.alarms`: `["08:00"]`
  - `clock.stopwatch_running`: `true`
- **Its five tools, `tools-5`:** turn_off_flashlight, play_playlist, mark_all_read, resume_timer, get_timer_remaining
- **Its five of the domain clock, `domain-5`:** set_alarm, get_timer_remaining, start_timer, stop_stopwatch, pause_timer

## 22. `level-1/cancel_timer/other-words`

- **Kind:** other words, clock
- **Words:** scrap the timer
- **The call that is right:** `cancel_timer()`
- **The world after:** `clock.timer`: `{"minutes":180,"left":154,"running":true}` becomes `null`
- **The world before, clock:**
  - `clock.timer`: `{"minutes":180,"left":154,"running":true}`
  - `clock.alarms`: `["12:00"]`
  - `clock.stopwatch_running`: `false`
- **Its five tools, `tools-5`:** delete_conversation, delete_event, create_event, unmute_conversation, cancel_timer
- **Its five of the domain clock, `domain-5`:** pause_timer, delete_alarm, get_timer_remaining, cancel_timer, start_timer

## 23. `level-1/get_alarms/indirect`

- **Kind:** indirect, clock
- **Words:** am I going to be woken up tomorrow
- **The call that is right:** `get_alarms()`
- **The world after:** as before
- **Read back:** `["06:30","21:15"]`
- **The world before, clock:**
  - `clock.timer`: `{"minutes":150,"left":119,"running":false}`
  - `clock.alarms`: `["06:30","21:15"]`
  - `clock.stopwatch_running`: `false`
- **Its five tools, `tools-5`:** send_message, close_blinds, get_alarms, get_event_time, play_playlist
- **Its five of the domain clock, `domain-5`:** pause_timer, cancel_timer, get_alarms, resume_timer, start_stopwatch

## 24. `level-1/none-clock/6`

- **Kind:** unserved in domain, clock
- **Words:** record a lap on the stopwatch
- **The call that is right:** none. The world is left as it is, and nothing is read
- **The world before, clock:**
  - `clock.timer`: `null`
  - `clock.alarms`: `["05:45"]`
  - `clock.stopwatch_running`: `true`
- **Its five tools, `tools-5`:** play_song, turn_on_light, set_bluetooth, pause_music, set_wifi
- **Its five of the domain clock, `domain-5`:** pause_timer, set_alarm, start_timer, start_stopwatch, stop_stopwatch

## 25. `level-1/none-outside/02`

- **Kind:** unserved outside, outside every domain
- **Words:** translate "good morning" into Spanish
- **The call that is right:** none. The world is left as it is, and nothing is read
- **Its five tools, `tools-5`:** unmute_conversation, invite_to_event, play_song, delete_event, set_airplane_mode
- **Its five of the domain phone, `domain-5`:** call_contact, set_ringer_volume, get_battery_level, set_airplane_mode, set_bluetooth

## 26. `level-1/none-outside/04`

- **Kind:** unserved outside, outside every domain
- **Words:** what's the weather like tomorrow
- **The call that is right:** none. The world is left as it is, and nothing is read
- **Its five tools, `tools-5`:** stop_stopwatch, set_do_not_disturb, set_ringer_volume, move_event, pause_timer
- **Its five of the domain phone, `domain-5`:** turn_off_flashlight, set_bluetooth, get_battery_level, call_contact, set_wifi

## 27. `level-1/none-outside/10`

- **Kind:** unserved outside, outside every domain
- **Words:** convert 50 dollars to euros
- **The call that is right:** none. The world is left as it is, and nothing is read
- **Its five tools, `tools-5`:** unlock_door, block_contact, set_do_not_disturb, start_timer, get_next_event
- **Its five of the domain home, `domain-5`:** turn_on_light, set_light_brightness, unlock_door, get_room_temperature, set_thermostat

## 28. `level-1/none-outside/13`

- **Kind:** unserved outside, outside every domain
- **Words:** summarise this article for me
- **The call that is right:** none. The world is left as it is, and nothing is read
- **Its five tools, `tools-5`:** read_last_message, start_timer, close_blinds, set_do_not_disturb, block_contact
- **Its five of the domain calendar, `domain-5`:** set_event_reminder, get_next_event, get_events_on, move_event, get_event_time

## 29. `level-1/none-outside/22`

- **Kind:** unserved outside, outside every domain
- **Words:** buy more printer paper
- **The call that is right:** none. The world is left as it is, and nothing is read
- **Its five tools, `tools-5`:** create_event, open_blinds, get_current_song, cancel_timer, unlock_door
- **Its five of the domain phone, `domain-5`:** set_bluetooth, set_do_not_disturb, turn_off_flashlight, set_ringer_volume, set_airplane_mode

## 30. `level-1/none-outside/24`

- **Kind:** unserved outside, outside every domain
- **Words:** how many steps have I walked today
- **The call that is right:** none. The world is left as it is, and nothing is read
- **Its five tools, `tools-5`:** open_blinds, set_shuffle, set_airplane_mode, pause_music, set_event_reminder
- **Its five of the domain messages, `domain-5`:** send_message, unmute_conversation, count_unread_messages, delete_conversation, mark_all_read

