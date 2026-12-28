# freewheel studio

Our own live studio, in Rust: scenes, sound, encoding and sending to the platforms, without a screen and without ffmpeg. It runs on a server or on a computer, and is controlled from anywhere.

Validated by Emilien on 2026-12-28. Version 1 is [M2](plans/m2.md), under way: `crates/studio` decides what is on air, but draws and sends nothing yet.

## The idea

OBS Studio is a program one person runs, on a computer with a screen. We want the same comfort with the studio running where the stream must never stop, and several people able to hold the controls: Emilien on his bike, a moderator on a phone, a computer at home.

- **One engine**, `freewheel-studio`: no window, no graphics card needed. The same one on a server and, later, on a computer.
- **Any number of controls**: the web page, the phone, the desktop app. They all speak the same API, and all see the same state.
- **Useful without the box**: the studio takes a video stream in and does not know about bikes. Our transport is one way in among others.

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

## Versions

**Version 1, the live from the bike** ([M2](plans/m2.md)): the engine on a server, the control room, moderators; layers for the camera, pictures, video, text and live data; YouTube and Twitch at once; a waiting scene when the box drops. Scenes are JSON files.

**Version 2, a real studio**: a drag-and-drop scene editor in the browser; import of OBS scenes; transitions, filters, alerts, web pages as layers; the `obs-websocket` protocol, so that remote controls made for OBS work with ours.

**Version 3, on a computer**: a desktop app for macOS, Windows and Linux; screen, webcam and microphone capture; encoding by the graphics card.

Versions 2 and 3 start only once a real live from the bike has worked with version 1.

**Never planned**: running OBS plugins, or promising that every OBS scene comes over whole.

## OBS scenes

Our scene format is our own, made from the first day to hold what an OBS scene says of a layer: position, size, rotation, crop, order, visibility, volume, and scenes used inside scenes.

The import (version 2) reads the file OBS exports and writes ours. It takes scenes, pictures, videos, texts, colours, positions and volumes. What it cannot take (plugins, some filters, captures of a screen that does not exist on a server) is **listed by name**, never dropped in silence.

## Licence

- Our code is **MIT**, like the rest of the repository.
- OBS Studio and OBS-Studio-Rust are GPL-2.0. We learn from what they do, their documentation and their file formats. **No code of theirs is copied or translated**, the same rule as for BELABOX.
- `libx264`, called for the encoding, is GPL: nothing to do on our own server, but a program given to others with it inside falls under the GPL. To settle before version 3: hardware encoders, or a separate download.

## Thanks

To the [OBS Project](https://obsproject.com), whose OBS Studio taught everyone what a scene, a source and a mixer should be. To [OBS-Studio-Rust](https://github.com/obs-rust/obs-studio), an independent fork moving it to Rust. Neither is affiliated with freewheel, nor endorses it.
