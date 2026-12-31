# freewheel studio

Our own live studio, in Rust: scenes, sound, encoding and sending to the platforms, without a screen and without ffmpeg. It runs on a server or on a computer, and is controlled from anywhere.

Validated by Emilien on 2026-12-28. Version 1 is [M2](plans/m2.md), under way: `crates/studio` decides what each output shows, `crates/studio-composition` makes its picture and its sound, `crates/studio-encoding` encodes them, `crates/studio-platforms` sends them to YouTube and Twitch, `crates/studio-input` receives and decodes the camera and the videos, and `crates/freewheel-studio` is the program that joins them: `freewheel-studio <config.json>` ([an example](../../labs/studio/config.json)). It is held from a phone, by the page of `apps/web` ([studio-control.md](protocol/studio-control.md)). Neither a real camera nor a real platform was tried yet.

## The idea

OBS Studio is a program one person runs, on a computer with a screen. We want the same comfort with the studio running where the stream must never stop, and several people able to hold the controls: Emilien on his bike, a moderator on a phone, a computer at home.

- **One engine**, `freewheel-studio`: no window, no graphics card needed. The same one on a server and, later, on a computer.
- **Any number of controls**: the web page, the phone, the desktop app. They all speak the same API, and all see the same state.
- **Generic**: the studio takes video streams in, and knows about no bike, no football and no podcast. Our transport is one way in among others.

## The ecosystem

Everything lives in this repository, each part usable alone:

| Part | What it does | Where |
|---|---|---|
| Transport | Carries the live stream over several connections | `crates/bonding-*`, `crates/freewheel-noise` |
| **Studio** | Scenes, sound, encoding, YouTube and Twitch | `crates/` (M2) |
| Control room | The web page for the owner and the moderators | `apps/web` |
| Server | Recordings, telemetry, accounts, installation | `apps/server`, `infra/server/` |
| Box | What runs on the bike | `apps/agent` |

**Why one repository**: the studio is tested with our transport, our lab and our CI, and changes with them. The rule that keeps it separable: **the studio's crates never depend on the box, the server or the bike**. Moving them to a repository of their own stays a small job, if the studio finds users of its own.

## A control room, not only scenes

Asked by Emilien on 2026-12-28: the same studio for a live from a bike, a football match, a podcast. What changes from one to the other is **what happens** and **what it sets off**. The engine knows five things, and no sport:

| | What it is | Bike | Football match | Podcast |
|---|---|---|---|---|
| **Sources** | Cameras, files, texts, each with a name | One camera, two ways in | Wide, close, bench | One per guest, one wide |
| **Values** | Named texts and numbers, given from outside | Speed, distance | Score, minute, player's name | Guest's name, subject |
| **Events** | Something happened, with its details | "tunnel" | "goal", player 10 | "guest 2 speaks" |
| **Cues** | What an event sets off | Waiting music | Goal scene, sound, 8 s, then back | Close shot of guest 2 |
| **Outputs** | Where pictures go | YouTube, Twitch | The stream, the stadium's screen | The stream, a recording |

A **show** is one file with all of that: scenes, values, events, cues. Changing job is changing show, never the engine. "Goal" and "km/h" are words of a show; none is in the studio's code.

Two example shows are played by the engine's tests: [a match](https://github.com/voila-voila-dev/freewheel/blob/main/packages/domain/fixtures/show-match.json) and [a podcast](https://github.com/voila-voila-dev/freewheel/blob/main/packages/domain/fixtures/show-podcast.json).

### A goal by number 10

1. The event comes in: `goal`, with `player: 10`.
2. Its cue looks up number 10 in the show's list: name, photo, own sound if there is one.
3. The *Goal* scene comes on air, filled with them, with its sound; the score goes up by one.
4. Eight seconds later, back to what was on air before.

An event can come from a button on the control room, a Stream Deck, a keyboard, a scoreboard, another program (Tries, for a match) or, later, from software that watches or listens. **The studio does not care which**: a cue is written once, and a button can be replaced by a detector without touching it.

### Several outputs, several screens

Validated by Emilien on 2026-12-28: the stream and the screens on site are run from the same place. An **output** is a picture and its sound going somewhere. There can be several at once, and each has:

- **its own scene**, chosen for it alone; or it follows another output, scene for scene;
- **its own size and sound**: a giant screen without the commentary, a screen in the hall without any sound;
- **its own destinations**: YouTube and Twitch share one output, so one encoding serves both.

A cue names the outputs it acts on. For one goal: the player's card on the giant screen, the replay on the stream, nothing on the screen of the bar. An event can also be a time: "at 20:45", "10 minutes after kick-off". A list of cues in order makes the **running order** of an evening, one button to go to the next.

- ***Private* acts on every output at once**, unless a person asks for one only.
- **An output that fails never slows or stops another.** A screen that loses the studio shows its own waiting picture and comes back alone.
- **How a screen gets its picture**: version 2, over the network, on a small computer or a television with a browser; version 4, on the HDMI or SDI port of the computer running the studio.
- **What it costs**: every different picture sent over a network is one more encoding, about 1.5 CPUs in 1080p30 (step 1 of M2, on CI's machines). Four different screens do not fit the server of M2: they ask for a computer on site or a bigger server.
- **Delay**: a screen in front of the public must follow the match closely; the way to send it is chosen by a measure in version 2, not before.

### Who wins

Several hands on the controls, some of them automatic. For each output, always in this order:

1. ***Private***: nothing takes it off but a person.
2. **A person**: a scene locked by hand stays; cues and automatic switching wait.
3. **A cue**, for as long as it lasts. One at a time: the most important, then the oldest. A cue that waited too long is dropped: a goal shown two minutes late is worse than none.
4. **Automatic switching** between cameras.

A person **choosing** a scene ends the cue under way on that output; **holding** it (the lock) also makes the next ones wait. Choosing a scene while the output is private only prepares it: leaving *Private* is always a gesture of its own.

What an event says (the player, their photo) holds only in the scene of its cue, so two goals in a row never mix. What a cue changes for good (the score) changes at the event, even if its scene is late, dropped or hidden.

The waiting scene replaces whatever needs a camera that is not there. Everything set off is kept with its time and its author, person or program: after a match, that list is where to find the highlights.

### What can be automatic, honestly

| Event | How sure | What we do |
|---|---|---|
| Somebody speaks (podcast) | Good, with one microphone each: Gabin has done it for years | Automatic, version 2 |
| Score and time, from a scoreboard or a match's data | Good, if the ground has one that gives them | Automatic, version 2 |
| A goal, seen by one camera | **Not enough to put it on air alone**: research on whole broadcast matches still misses or invents some, and a single fixed camera sees less | Later: the software proposes, a person confirms with one touch |
| Which player scored | The hardest: a number often hidden, small or blurred. No reliable figure found | A person taps the number |

So for a match, version 2 is **one person with a phone**: tap "goal", tap "10", the rest plays by itself.

### A match in professional football

Within reach: a club's own stream, its giant screen, a match of a lower division. Not promised: replacing the truck of a television channel, which means a dozen or more cameras over SDI, slow motion from special cameras, and people for each job. Two things to settle before any match, outside the software: the **right to broadcast** it, and the players' **image and data**, minors above all.

## Versions

**Version 1, the live from the bike** ([M2](plans/m2.md)): the engine on a server, the control room, moderators; layers for the camera, pictures, video, text and values; **events and cues, set off by a button or a program**; YouTube and Twitch at once; a waiting scene when the box drops. A show is a JSON file.

**Version 2, the control room for a match or a podcast**: several cameras; automatic switching by who speaks; instant replay; several outputs and screens, each with its own scene; the running order; recording of each camera apart; scoreboards; Stream Deck through Bitfocus Companion. Cameras arrive over the network (SRT). Two shows to prove it: a match and a podcast.

**Version 3, a real editor**: a drag-and-drop scene editor in the browser; import of OBS scenes; transitions, filters, web pages as layers; the `obs-websocket` protocol, so that remote controls made for OBS work with ours.

**Version 4, on a computer**: a desktop app for macOS, Windows and Linux; screen, webcam, microphone and HDMI or SDI capture; encoding by the graphics card; detectors that propose events.

Version 2 and the next start only once a real live from the bike has worked with version 1.

**Never planned**: running OBS plugins, or promising that every OBS scene comes over whole.

## OBS scenes

Our scene format is our own, made from the first day to hold what an OBS scene says of a layer: position, size, rotation, crop, order, visibility, volume, and scenes used inside scenes.

The import (version 3) reads the file OBS exports and writes ours. It takes scenes, pictures, videos, texts, colours, positions and volumes. What it cannot take (plugins, some filters, captures of a screen that does not exist on a server) is **listed by name**, never dropped in silence.

## Licence

- Our code is **MIT**, like the rest of the repository.
- OBS Studio and OBS-Studio-Rust are GPL-2.0. We learn from what they do, their documentation and their file formats. **No code of theirs is copied or translated**, the same rule as for BELABOX.
- `libx264`, called for the encoding, is GPL: nothing to do on our own server, but a program given to others with it inside falls under the GPL. To settle before version 4: hardware encoders, or a separate download.

## Thanks

To the [OBS Project](https://obsproject.com), whose OBS Studio taught everyone what a scene, a source and a mixer should be. To [OBS-Studio-Rust](https://github.com/obs-rust/obs-studio), an independent fork moving it to Rust. To [Gabin](https://github.com/miroir-labs/gabin) (MIT), by [Miroir](https://miroir.co), which switches cameras by who speaks, and whose public guides show how simple a studio can be for the people in it. To [Bitfocus Companion](https://github.com/bitfocus/companion), which taught small studios to think in buttons, triggers and actions. None is affiliated with freewheel, nor endorses it.
