# freewheel

Self-hosted mobile live streaming for long-distance bike travel. Written from scratch,
wire-compatible with [BELABOX](https://github.com/BELABOX), plus the telemetry it never had.

## Where we stand (2026-12-27)

**M1b, our own transport**, is on its last step. Nothing runs on a bike yet; everything below runs in emulation and CI.

- ✅ **M0 foundations**: monorepo, CI, deterministic cellular emulator (`link-emulator`), bench harness gating size, instructions and allocations.
- ✅ **M1, SRTLA compatibility**: sender and receiver are drop-ins for `srtla_send` and `srtla_rec`, checked against the original binaries in both directions and frame by frame, on par with upstream on delivery, CPU, memory and recovery ([`bench/README.md`](bench/README.md)). Compatibility mode reproduces upstream exactly, quirks included.
- ✅ **M1b steps 1 to 7, our transport**: scheduling by expected arrival, an encoder bitrate that follows the links, a full-quality recording uploaded on spare capacity (off by default), Noise encryption by default. On recorded LTE uplinks (`trace-drive`), it loses 164 frames where SRTLA loses 1744, and a restored link takes back 50 % of the traffic instead of 13 % (CI run 47694752478). Design: [`docs/technical/protocol/freewheel.md`](docs/technical/protocol/freewheel.md).
- ✅ **M1b step 8, Multipath QUIC measured** on the same bench, for information: results in the same document.
- ⏭️ **Next, M1b step 9**: the recording upload resumes after the box or the server restarts.
- Then **M2, our own server**: receiver, relay to YouTube and Twitch, telemetry, WireGuard.
- Later: bench hardware, encoder, agent, OS image, enclosure. See [`docs/technical/roadmap.md`](docs/technical/roadmap.md).

## Layout

| Path | What | Replaces |
|---|---|---|
| `crates/bonding-protocol` | Bonding wire formats, pure: our transport + SRTLA compatibility | `srtla` |
| `crates/bonding-receiver` | Bonding receiver for our server: our transport (`freewheel-receiver`) and SRTLA compatibility mode (pure state machine + one-thread UDP server) | `srtla_rec` |
| `crates/bonding-sender` | Bonding sender for the box: our transport (`freewheel-sender`) and SRTLA compatibility mode (pure state machine + one-thread UDP server) | `srtla_send` |
| `crates/freewheel-noise` | Our transport's cryptography, from audited crates: Noise handshake, sealed packets, replay window, keys | — |
| `crates/h264-encoder` | H.264 encoder for the lab whose bitrate changes while it runs (libx264) | — |
| `crates/net-sys` | The few C calls std lacks (`poll`, `setsockopt`, `signal`), behind safe wrappers | — |
| `crates/bitrate-control` | Adaptive bitrate controller, pure | `belacoder` |
| `crates/alloc-counter` | Counts allocations in tests, to prove hot paths allocate nothing | — |
| `crates/benchmarks` | Hot-path benchmarks, one per file | — |
| `crates/packet-capture` | Reads pcap captures; reports what upstream SRTLA does on the wire | — |
| `crates/link-emulator` | Deterministic cellular emulator: traces, modem buffer, bursty loss, outages, handovers, address changes, reboots, uplink + downlink, radio power, data meter, synthetic traces, road scenarios | — |
| `apps/agent` | On-board agent (Bun + Effect, one ARM64 executable): network, modems, live supervisor, telemetry, tunnel | `belaUI` |
| `apps/server` | Own server (Bun + Effect): telemetry ingest, outage scenes, bets, replays | BELABOX cloud |
| `apps/web` | TanStack Router + Effect: the box's control panel and the server dashboard | belaUI front |
| `apps/freewheel.voila.dev` | The site, [freewheel.voila.dev](https://freewheel.voila.dev): docs (this `docs/` folder), demos, benchmark. Its own install | — |
| `packages/domain` | Pure domain shared by every app (DDD, Effect Schema): telemetry outbox, positions… | — |
| `packages/typescript-config` | Shared TypeScript config | — |
| `scripts/bench` | Measures and gates performance | — |
| `scripts/fetch-traces` | Downloads public cellular traces | — |
| `labs/srtla-capture` | Docker lab running upstream SRTLA to capture its behaviour | — |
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

MIT. Upstream BELABOX is copyleft (`srtla`: AGPL-3.0, `belacoder` and `belaUI`: GPL-3.0): never copy or translate its code, only observe its behaviour.
