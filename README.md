# freewheel

Self-hosted mobile live streaming for long-distance bike travel: the transport, the box, the server and our own
live studio. Written from scratch, wire-compatible with [BELABOX](https://github.com/BELABOX), plus the telemetry it never had.

## Where we stand (2026-12-28)

**M1b, our own transport**, is done; **M2, our own server and studio**, starts. Nothing runs on a bike yet; everything below runs in emulation and CI.

- ✅ **M0 foundations**: monorepo, CI, deterministic cellular emulator (`link-emulator`), bench harness gating size, instructions and allocations.
- ✅ **M1, SRTLA compatibility**: sender and receiver are drop-ins for `srtla_send` and `srtla_rec`, checked against the original binaries in both directions and frame by frame, on par with upstream on delivery, CPU, memory and recovery ([`bench/README.md`](bench/README.md)). Compatibility mode reproduces upstream exactly, quirks included.
- ✅ **M1b steps 1 to 7, our transport**: scheduling by expected arrival, an encoder bitrate that follows the links, a full-quality recording uploaded on spare capacity (off by default), Noise encryption by default. On recorded LTE uplinks (`trace-drive`), it loses 164 frames where SRTLA loses 1744, and a restored link takes back 50 % of the traffic instead of 13 % (CI run 47694752478). Design: [`docs/technical/protocol/freewheel.md`](docs/technical/protocol/freewheel.md).
- ✅ **M1b step 8, Multipath QUIC measured** on the same bench, for information: results in the same document.
- ✅ **M1b step 9, the recordings upload themselves**: a whole folder, resumed after any restart of the box or the server.
- ⏭️ **Now, M2, our own server**, with the first version of [freewheel studio](docs/technical/studio.md): scenes as in OBS Studio, in Rust, without a screen or ffmpeg, controlled from the web by Emilien and his moderators. Plan: [`docs/technical/plans/m2.md`](docs/technical/plans/m2.md).
- Later: bench hardware, encoder, agent, OS image, enclosure. See [`docs/technical/roadmap.md`](docs/technical/roadmap.md).

## Layout

| Path | What | Replaces |
|---|---|---|
| `crates/bonding-protocol` | Bonding wire formats, pure: our transport + SRTLA compatibility | `srtla` |
| `crates/bonding-receiver` | Bonding receiver for our server: our transport (`freewheel-receiver`) and SRTLA compatibility mode (pure state machine + one-thread UDP server) | `srtla_rec` |
| `crates/bonding-sender` | Bonding sender for the box: our transport (`freewheel-sender`) and SRTLA compatibility mode (pure state machine + one-thread UDP server) | `srtla_send` |
| `crates/freewheel-noise` | Our transport's cryptography, from audited crates: Noise handshake, sealed packets, replay window, keys | — |
| `crates/recording-archive` | The recordings' second copy (`freewheel-archiver`): copies what the server has whole to a separate storage over SSH, checks it there, then lets the server's copy go (M2 step 7) | — |
| `crates/h264-encoder` | H.264 encoding with libx264: for the lab, with a bitrate that changes while it runs, and for the studio | — |
| `crates/studio` | freewheel studio, pure so far: the show file (scenes, values, outputs, events, cues) and what each output gets at each picture (M2 steps 2 and 2b) | OBS Studio |
| `crates/studio-composition` | Makes the picture and the sound of each output: layers, text, fades, mixing (M2 step 3) | OBS Studio |
| `crates/studio-encoding` | Encodes the picture and the sound of each output, once for all its platforms (M2 step 4) | OBS Studio |
| `crates/studio-input` | Receives a camera over SRT, decodes it and plays its picture and its sound together, whatever happens to the link; plays the videos of a show (M2 step 5) | OBS Studio, ffmpeg |
| `crates/freewheel-studio` | freewheel studio, the program: joins the studio's crates, from the cameras to the platforms, and goes on with the live after a crash (M2 step 6) | OBS Studio |
| `crates/studio-platforms` | Sends each output to YouTube, Twitch or any RTMP server, over RTMP or RTMPS: one that fails comes back alone and never slows another (M2 step 4) | OBS Studio, ffmpeg |
| `crates/codec-bench` | What the studio's video costs: decoders, composition (M2 step 1, lab only) | — |
| `crates/net-sys` | The few C calls std lacks (`poll`, `setsockopt`, `signal`), behind safe wrappers | — |
| `crates/bitrate-control` | Adaptive bitrate controller, pure | `belacoder` |
| `crates/alloc-counter` | Counts allocations in tests, to prove hot paths allocate nothing | — |
| `crates/benchmarks` | Hot-path benchmarks, one per file | — |
| `crates/packet-capture` | Reads pcap captures; reports what upstream SRTLA does on the wire | — |
| `crates/link-emulator` | Deterministic cellular emulator: traces, modem buffer, bursty loss, outages, handovers, address changes, reboots, uplink + downlink, radio power, data meter, synthetic traces, road scenarios | — |
| `apps/agent` | On-board agent (Bun + Effect, one ARM64 executable): keeps the telemetry until the server has it; network, modems, live supervisor and tunnel come with M5 | `belaUI` |
| `apps/server` | Own server (Bun + Effect): telemetry, where all of it stands, the control room; bets and replays later | BELABOX cloud |
| `apps/web` | TanStack Router + Effect: the box's control panel and the server dashboard | belaUI front |
| `apps/ios` | The live in the owner's hands: SwiftUI, one action per screen | — |
| `apps/freewheel.voila.dev` | The site, [freewheel.voila.dev](https://freewheel.voila.dev): docs (this `docs/` folder), demos, benchmark. Its own install | — |
| `packages/at-a-glance` | Where the live, the recordings and the server stand, in plain words, in English and French | — |
| `packages/domain` | Pure domain shared by every app (DDD, Effect Schema): telemetry outbox, positions… | — |
| `packages/sqlite` | SQLite as the box and the server need it: what is committed survives a power cut | — |
| `packages/typescript-config` | Shared TypeScript config | — |
| `scripts/bench` | Measures and gates performance | — |
| `scripts/fetch-traces` | Downloads public cellular traces | — |
| `labs/srtla-capture` | Docker lab running upstream SRTLA to capture its behaviour | — |
| `labs/codecs` | Measures decoding, encoding and composition on real video | — |
| `labs/platforms` | Has ffmpeg and a real RTMP server judge what the studio sends, one of them going down | — |
| `labs/camera` | Has ffmpeg send a camera's stream over SRT, through a bad network too, and checks every picture received | — |
| `labs/studio` | The live over bad links, from a box to a platform: links cut, receiver and studio killed, both ways in | — |
| `labs/archive` | The recordings' second copy with the real programs, a storage that fails, everything killed | — |
| `labs/telemetry` | The box's points on their way to the server: links cut, programs killed, disks full or replaced | — |
| `labs/control-room` | The control room in a real browser, with the real server and studio | — |
| `hardware/` | Enclosure and custom boards | — |
| `docs/` | Architecture, testing strategy, decisions | — |

## Principles

- **Rust where bytes flow, Bun + Effect where we orchestrate.** Bonding, encoder and bitrate control are Rust; agent, server and UI are TypeScript.
- **No dependency we don't need.** In Rust, only audited encryption crates (`snow`, `chacha20poly1305`, `aes-gcm`); every package is justified in `docs/technical/decisions.md`.
- **Pure core, thin adapters.** Protocol, bitrate and telemetry logic are pure and exhaustively tested.
- **Hardware is emulated in CI.** Links, camera, modems and GPS all have deterministic stand-ins; see `docs/technical/testing.md`.
- **Wire-compatible with upstream, not derived from it.** Upstream code is a reference for behaviour only; we write specs in `docs/technical/protocol/` and implement from them. Interop tests run the original binaries at pinned commits.

## Develop

```sh
bun install
bun run check        # Biome
bun run check-types  # TypeScript
bun run test         # bun test + cargo test
cargo clippy --workspace --all-targets -- -D warnings
bun run agent:build  # one ARM64 executable for the box
bun run traces:fetch # public cellular traces into .cache/ (for public-trace tests)
bun run bench        # size, instructions per packet, agent size, against the baseline
```

## Documentation

- **Users**: [`docs/guide/`](docs/guide/README.md), plain language, no technical background needed.
- **Builders**: [`docs/technical/`](docs/technical/README.md): architecture, code style, emulator, benchmarks, roadmap, decisions.
- Both are published on [freewheel.voila.dev/docs](https://freewheel.voila.dev/docs).

## License

MIT. Upstream BELABOX is copyleft (`srtla`: AGPL-3.0, `belacoder` and `belaUI`: GPL-3.0), and so are OBS Studio and OBS-Studio-Rust (GPL-2.0): never copy or translate their code, only observe their behaviour.

## Thanks

To [BELABOX](https://github.com/BELABOX), which showed the way for live streaming on the move; to the [OBS Project](https://obsproject.com), whose OBS Studio taught everyone what a live studio should be; to [OBS-Studio-Rust](https://github.com/obs-rust/obs-studio), its independent fork in Rust; to [Gabin](https://github.com/miroir-labs/gabin), which switches cameras by who speaks. None of them is affiliated with freewheel.
